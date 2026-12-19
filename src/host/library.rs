use super::archive;
use crate::catalog::{Game, Platform};
use serde_json::Value;
use std::env;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub(super) struct Library {
    pub(super) root: PathBuf,
    language: String,
}

const SELF_ID: &str = "io.gizlet.pocket-museum-launcher";

pub(super) fn valid_id(id: &str) -> bool {
    id.len() <= 128
        && id.contains('.')
        && !id.starts_with('-')
        && id.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|c| {
                    c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'-' | b'_')
                })
        })
}

fn rag(runner: &Value) -> bool {
    matches!(
        runner.as_str(),
        Some("github.com/gizlet/runtime-rag" | "io.gizlet.runtime-rag")
    )
}

pub(super) fn rom_platform(ext: &str) -> Option<Platform> {
    match ext.to_ascii_lowercase().as_str() {
        "nes" | "fds" | "unf" | "unif" => Some(Platform::Nes),
        "gb" => Some(Platform::Gb),
        "gbc" => Some(Platform::Gbc),
        "gba" => Some(Platform::Gba),
        _ => None,
    }
}

fn text(value: &Value) -> Option<&str> {
    value.as_str().map(str::trim).filter(|s| !s.is_empty())
}

impl Library {
    pub(super) fn new(language: Option<&str>) -> Self {
        let root = env::var_os("GIZLET_APPS_DIR")
            .filter(|dir| !dir.is_empty())
            .map(PathBuf::from)
            .or_else(|| {
                let app_dir = PathBuf::from(env::var_os("GIZLET_APP_DIR")?);
                let parent = app_dir.parent()?;
                (parent.file_name()? == "apps").then(|| parent.to_owned())
            })
            .unwrap_or_else(|| {
                let tf1 = Path::new("/media/tf1/apps");
                if tf1.is_dir() {
                    tf1.to_owned()
                } else {
                    PathBuf::from("/data/device/packages/apps")
                }
            });
        let language = language
            .map(str::to_owned)
            .or_else(|| env::var("GIZLET_LANG").ok())
            .unwrap_or_else(|| "en".into());
        Self { root, language }
    }

    pub(super) fn game(&self, row: &Value, serial: usize) -> Option<Game> {
        let id = row["id"].as_str()?;
        if !valid_id(id)
            || id == SELF_ID
            || row["is_self"] == true
            || row["kind"] != "app"
            || row["installed"] == false
            || row["pending"] == true
            || (!row["pending_gzl"].is_null() && row["pending_gzl"] != false)
            || row["allowed"] == false
            || row["kids_allowed"] == false
            || (!row["category"].is_null() && row["category"] != "game")
        {
            return None;
        }
        // A null runner or extension is authoritative (e.g. a pending .gzl).
        // Only older hosts and `gizlet list` omit these fields altogether.
        if row.get("runner").is_some_and(|v| !rag(v))
            || row.get("entry_extension").is_some_and(|v| !v.is_string())
        {
            return None;
        }
        // A matching package can also supply the cover, translations and ZIP directory.
        let package = self.package(row, id);
        let manifest = package
            .as_ref()
            .map(|p| &p.manifest)
            .unwrap_or(&Value::Null);
        if row["category"] != "game" && manifest["category"] != "game" {
            return None;
        }
        let extension = match (row.get("runner"), row.get("entry_extension")) {
            (Some(_), Some(ext)) => ext.as_str()?,
            _ => {
                let ext = package.as_ref()?.entry()?.extension()?.to_str()?;
                if row["entry_extension"]
                    .as_str()
                    .is_some_and(|stated| !stated.eq_ignore_ascii_case(ext))
                {
                    return None;
                }
                ext
            }
        };
        let platform = if extension.eq_ignore_ascii_case("zip") {
            let archive = package.as_ref().and_then(|p| p.archive());
            if let Some(file) = archive {
                archive::platform(file)?
            } else {
                // An entry inside a mounted payload may only be readable by RAG itself.
                // This exception requires both a proven RAG runner and a ZIP entry.
                match row["platform"]
                    .as_str()
                    .or_else(|| manifest["platform"].as_str())?
                {
                    "nes" => Platform::Nes,
                    "gb" => Platform::Gb,
                    "gbc" => Platform::Gbc,
                    "gba" => Platform::Gba,
                    _ => return None,
                }
            }
        } else {
            rom_platform(extension)?
        };
        let name = text(&row["name"]).or_else(|| text(&manifest["name"]));
        let names = &manifest["names"];
        let language = self.language.split(['-', '_']).next()?;
        let title = text(&row["localized_name"])
            .or_else(|| text(&names[&self.language]))
            .or_else(|| text(&names[language]))
            .or(name)
            .unwrap_or(id);
        let subtitle = name.filter(|&s| s != title).unwrap_or_default();
        let art = host_image(&row["cover_path"])
            .or_else(|| {
                package.as_ref()?.image(
                    "cover",
                    &["cover.png", "cover.jpg", "cover.jpeg", "cover.webp"],
                )
            })
            .or_else(|| host_image(&row["icon_path"]))
            .or_else(|| package.as_ref()?.image("icon", &["icon.png"]));
        Some(Game {
            id: id.to_owned(),
            title: title.to_owned(),
            platform,
            art,
            subtitle: subtitle.to_owned(),
            serial,
        })
    }

    fn package(&self, row: &Value, id: &str) -> Option<Package> {
        // On TF1 the player can rename a folder. Use the host's icon to locate it
        // within the public volume, never enumerate sibling packages.
        let folder = row["icon_path"].as_str().and_then(|path| {
            let mut relative = Path::new(path).strip_prefix(&self.root).ok()?.components();
            let Component::Normal(first) = relative.next()? else {
                return None;
            };
            relative.next().map(|_| first)
        });
        let dir = self.root.join(folder.unwrap_or_else(|| id.as_ref()));
        if !fs::symlink_metadata(&dir).ok()?.is_dir() {
            return None;
        }
        let path = dir.join("manifest.json");
        let meta = fs::symlink_metadata(&path).ok()?;
        if !meta.is_file() || meta.len() > 64 << 10 {
            return None;
        }
        let manifest: Value = serde_json::from_slice(&fs::read(path).ok()?).ok()?;
        if manifest["id"] != id
            || manifest["kind"] != "app"
            || !rag(&manifest["runner"])
            || (manifest["category"] != "game" && !manifest["category"].is_null())
            || row["version"]
                .as_str()
                .is_some_and(|version| manifest["version"] != version)
        {
            return None;
        }
        Some(Package { dir, manifest })
    }
}

struct Package {
    dir: PathBuf,
    manifest: Value,
}

impl Package {
    fn entry(&self) -> Option<&Path> {
        let entry = self.manifest["entry"].as_str()?;
        relative(entry).then(|| Path::new(entry))
    }

    fn archive(&self) -> Option<fs::File> {
        let entry = self.entry()?;
        if !entry.extension()?.eq_ignore_ascii_case("zip") {
            return None;
        }
        fs::File::open(self.file(entry.to_str()?)?).ok()
    }

    fn image(&self, field: &str, filenames: &[&str]) -> Option<PathBuf> {
        self.manifest[field]
            .as_str()
            .into_iter()
            .chain(filenames.iter().copied())
            .filter(|name| image_extension(Path::new(name)))
            .filter_map(|name| self.file(name))
            .find(|path| path.metadata().is_ok_and(|meta| meta.len() > 0))
    }

    fn file(&self, relative_name: &str) -> Option<PathBuf> {
        if !relative(relative_name) {
            return None;
        }
        let mut path = self.dir.clone();
        for part in relative_name.split('/') {
            path.push(part);
            if fs::symlink_metadata(&path).ok()?.is_symlink() {
                return None;
            }
        }
        path.is_file().then_some(path)
    }
}

fn relative(name: &str) -> bool {
    !name.contains(['\\', '\0']) && !name.split('/').any(|part| matches!(part, "" | "." | ".."))
}

fn image_extension(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp"
            )
        })
}

fn host_image(value: &Value) -> Option<PathBuf> {
    let path = Path::new(value.as_str()?);
    if !path.is_absolute() || !image_extension(path) {
        return None;
    }
    let meta = fs::symlink_metadata(path).ok()?;
    (meta.is_file() && meta.len() > 0).then(|| path.to_owned())
}
