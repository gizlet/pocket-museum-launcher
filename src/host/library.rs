use super::archive;
use crate::catalog::{Availability, Game, Platform};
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
        "sfc" | "smc" => Some(Platform::Snes),
        "pce" => Some(Platform::Pce),
        "ws" | "wsc" => Some(Platform::Wswan),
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
                    "snes" => Platform::Snes,
                    "pce" => Platform::Pce,
                    "wswan" => Platform::Wswan,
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
        // Only a verified package can contribute inferred paths. The exact icon
        // returned by apps.list is also usable on hosts without readable manifests.
        let icon = host_icon(row, &self.root);
        let mut art = match package {
            Some(ref package) => package.art(row, icon),
            None => icon.into_iter().collect(),
        }
        .into_iter();
        Some(Game {
            id: id.to_owned(),
            title: title.to_owned(),
            platform,
            availability: availability(row, package.as_ref()),
            installed_at: row["installed_at"].as_u64().unwrap_or_default(),
            last_played_at: row["last_played_at"].as_u64().unwrap_or_default(),
            art: art.next(),
            alternative_art: art.collect(),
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

/// The broker resolves bindings, removable media and hosted packs. An app
/// never sees another game's local bindings or scans the player's storage.
fn availability(row: &Value, package: Option<&Package>) -> Availability {
    use Availability::*;
    let confirmed = match row.get("playability") {
        Some(v) if v == "offline" => return Offline,
        Some(v) if v == "missing" => {
            return if package.is_some_and(Package::has_bundled_entry) {
                MissingData
            } else {
                MissingRom
            };
        }
        Some(v) if v == "ready" => true,
        Some(_) => return Unverified,
        None => false,
    };
    let Some(package) = package else {
        return if confirmed { Ready } else { Unverified };
    };
    // Old hosts omit playability. A local slot can be mounted at launch,
    // even when there is no file at its mount point while browsing.
    let required = package.manifest["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|slot| slot["required"] != false);
    let mut deferred_entry = false;
    let mut external_rom = false;
    for slot in required {
        let covers_entry = package.entry_in_slot(slot);
        if !confirmed && slot["download"] == false {
            // Older systems resolve the user's ROM only when starting RAG.
            // Keep a separate confirmation just for these verified ROM slots.
            if !covers_entry {
                return Unverified;
            }
            external_rom = true;
        }
        deferred_entry |= covers_entry;
    }
    if external_rom {
        ExternalRom
    } else if (confirmed && deferred_entry) || package.has_bundled_entry() {
        Ready
    } else if deferred_entry {
        Unverified
    } else {
        MissingRom
    }
}

impl Package {
    fn has_bundled_entry(&self) -> bool {
        let path = self.manifest["payload"]
            .as_str()
            .unwrap_or_else(|| self.manifest["entry"].as_str().unwrap_or_default());
        public_file(&self.dir, path).is_some_and(|(_, size)| size > 0)
    }

    fn entry_in_slot(&self, slot: &Value) -> bool {
        let Some(entry) = self.entry().and_then(Path::to_str) else {
            return false;
        };
        if !self.manifest["payload"].is_null() {
            return false;
        }
        let mount = slot["mount"].as_str().unwrap_or_default();
        match slot["kind"].as_str().unwrap_or("dir") {
            "file" => entry == mount,
            "dir" => {
                mount.is_empty()
                    || entry
                        .strip_prefix(mount)
                        .is_some_and(|s| s.starts_with('/'))
            }
            _ => false,
        }
    }

    fn entry(&self) -> Option<&Path> {
        let entry = self.manifest["entry"].as_str()?;
        relative(entry).then(|| Path::new(entry))
    }

    fn archive(&self) -> Option<fs::File> {
        let entry = self.entry()?;
        if !entry.extension()?.eq_ignore_ascii_case("zip") {
            return None;
        }
        let (path, _) = public_file(&self.dir, entry.to_str()?)?;
        fs::File::open(path).ok()
    }

    /// Keep the ordered candidates, including alternatives after a present but
    /// potentially undecodable cover. Directory enumeration is worker-only.
    fn art(&self, row: &Value, icon: Option<PathBuf>) -> Vec<PathBuf> {
        let mut paths = Vec::new();
        let host_cover = row["cover_path"]
            .as_str()
            .and_then(|path| Path::new(path).strip_prefix(&self.dir).ok())
            .and_then(Path::to_str);
        for name in host_cover
            .into_iter()
            .chain(self.manifest["cover"].as_str())
            .chain(["cover.png", "cover.jpg", "cover.jpeg", "cover.webp"])
        {
            self.add_image(&mut paths, name);
        }
        if let Some(shots) = self.manifest["screenshots"].as_array() {
            for name in shots.iter().take(8).filter_map(Value::as_str) {
                self.add_image(&mut paths, name);
            }
        }
        let screenshots = self.dir.join("screenshots");
        if fs::symlink_metadata(&screenshots).is_ok_and(|m| m.is_dir()) {
            paths.push(screenshots);
        }
        if let Some(icon) = icon
            && !paths.contains(&icon)
        {
            paths.push(icon);
        }
        for name in self.manifest["icon"]
            .as_str()
            .into_iter()
            .chain(["icon.png"])
        {
            self.add_image(&mut paths, name);
        }
        paths
    }

    fn add_image(&self, paths: &mut Vec<PathBuf>, name: &str) {
        // Bound metadata probes for deeply nested or repeated manifest entries.
        if name.len() <= 1024
            && name.split('/').take(9).count() <= 8
            && !name.split('/').any(|part| part.starts_with('.'))
            && image_extension(Path::new(name))
            && !paths
                .iter()
                .any(|path| path.strip_prefix(&self.dir) == Ok(Path::new(name)))
            && let Some((path, size)) = public_file(&self.dir, name)
            && size > 0
        {
            paths.push(path);
        }
    }
}

/// The volume root can be an OS alias such as /data. Refuse links at every
/// step below that root, including nested artwork and renamed app folders.
fn public_file(root: &Path, name: &str) -> Option<(PathBuf, u64)> {
    if !relative(name) {
        return None;
    }
    let mut path = root.to_owned();
    let mut parts = name.split('/').peekable();
    while let Some(part) = parts.next() {
        path.push(part);
        let meta = fs::symlink_metadata(&path).ok()?;
        if parts.peek().is_none() {
            return meta.is_file().then_some((path, meta.len()));
        }
        if !meta.is_dir() {
            return None;
        }
    }
    None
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

fn host_icon(row: &Value, root: &Path) -> Option<PathBuf> {
    let path = Path::new(row["icon_path"].as_str()?);
    if !path.is_absolute()
        || path.components().any(|c| c == Component::ParentDir)
        || !image_extension(path)
    {
        return None;
    }
    if let Ok(name) = path.strip_prefix(root) {
        let (file, size) = public_file(root, name.to_str()?)?;
        return (size > 0).then_some(file);
    }
    // A desktop mock or a host with a separate public icon cache can supply
    // this exact file. It does not authorize any lookup in the same directory.
    let meta = fs::symlink_metadata(path).ok()?;
    (meta.is_file() && meta.len() > 0).then(|| path.to_owned())
}
