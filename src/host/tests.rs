use super::*;
use std::fs;
use std::io::{BufRead, BufReader, Cursor, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

const ID: &str = "dev.mock.star-patrol";
const RAG: &str = "github.com/gizlet/runtime-rag";

fn app() -> Value {
    json!({"id": ID, "kind": "app", "name": "Star Patrol", "localized_name": "星际巡逻",
        "version": "1.0.0", "category": "game", "platform": "gb", "runner": RAG,
        "entry_extension": "gbc", "playability": "ready"})
}

fn hello(mode: &str, caps: &[&str]) -> Value {
    json!({"type": "hello", "version": 1, "mode": mode, "capabilities": caps,
        "profile": {"language": "zh-CN"}, "kids_mode": false,
        "return_context": {"reason": "app_exit", "app_id": ID}})
}

#[test]
fn identifies_rom_by_runner_and_entry_even_for_shared_platform() {
    let lib = Library::new(None);
    for (extension, platform) in [
        ("nes", Platform::Nes),
        ("fds", Platform::Nes),
        ("unf", Platform::Nes),
        ("unif", Platform::Nes),
        ("gb", Platform::Gb),
        ("GBC", Platform::Gbc),
        ("gba", Platform::Gba),
        ("sfc", Platform::Snes),
        ("SMC", Platform::Snes),
        ("pce", Platform::Pce),
        ("ws", Platform::Wswan),
        ("WSC", Platform::Wswan),
    ] {
        for runner in [RAG, "io.gizlet.runtime-rag"] {
            let mut row = app();
            row["runner"] = runner.into();
            row["entry_extension"] = extension.into();
            let game = lib.game(&row, 11).unwrap();
            assert_eq!(game.platform, platform);
            assert_eq!(game.serial, 11);
            assert_eq!(game.title, "星际巡逻");
            assert_eq!(game.subtitle, "Star Patrol");
        }
    }
}

#[test]
fn never_infers_runner_from_id_name_or_platform() {
    let lib = Library::new(None);
    for (key, value) in [
        ("runner", json!("github.com/gizlet/runtime-retroarch")),
        ("runner", json!("github.com/other/runtime-rag")),
        ("runner", json!("io.gizlet.runtime-rag-custom")),
        ("runner", Value::Null),
        ("entry_extension", Value::Null),
        ("entry_extension", json!("n64")),
        ("entry_extension", json!("bin/game.gbc")),
        ("kind", json!("service")),
        ("kind", json!("runtime")),
        ("category", json!("app")),
        ("installed", json!(false)),
        ("pending", json!(true)),
        ("pending_gzl", json!(true)),
        ("pending_gzl", json!("dropped.gzl")),
        ("kids_allowed", json!(false)),
        ("allowed", json!(false)),
        ("is_self", json!(true)),
        ("id", json!("io.gizlet.pocket-museum-launcher")),
        ("id", json!("../other.app")),
        ("id", json!("--preview")),
        ("id", json!("ab..cd")),
        ("id", json!("tour:star")),
    ] {
        let mut row = app();
        row[key] = value;
        assert!(lib.game(&row, 1).is_none(), "{row}");
    }
}

struct Fixture {
    lib: Library,
    dir: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let mut lib = Library::new(Some("zh-CN"));
        lib.root = env::temp_dir().join(format!(
            "pocket-museum-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&lib.root).unwrap();
        let dir = lib.root.join(ID);
        fs::create_dir(&dir).unwrap();
        Self { lib, dir }
    }

    fn manifest(&self, value: &Value) {
        fs::write(self.dir.join("manifest.json"), value.to_string()).unwrap();
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.lib.root);
    }
}

fn manifest() -> Value {
    json!({"id": ID, "name": "Star Patrol", "names": {"zh-CN": "星际巡逻"}, "version": "1.0.0",
        "kind": "app", "category": "game", "runner": RAG, "entry": "rom/play.GBC", "icon": "icon.png"})
}

fn cli_row() -> Value {
    secondary_rows(b"dev.mock.star-patrol\t1.0.0\tStar Patrol\n")
        .pop()
        .unwrap()
}

#[test]
fn old_host_and_broker_use_only_matching_public_manifests() {
    let f = Fixture::new();
    let mut old = cli_row();
    old["platform"] = json!("gba");
    assert!(f.lib.game(&old, 1).is_none());
    f.manifest(&manifest());
    let game = f.lib.game(&old, 1).unwrap();
    assert_eq!(game.platform, Platform::Gbc);
    assert_eq!(game.title, "星际巡逻");
    assert!(game.art.is_none());
    for (key, value) in [
        ("runner", Value::Null),
        ("entry_extension", Value::Null),
        ("runner", json!("io.gizlet.runtime-retroarch")),
        ("entry_extension", json!("nes")),
    ] {
        let mut denied = old.clone();
        denied[key] = value;
        assert!(f.lib.game(&denied, 1).is_none());
    }
    for (key, value) in [
        ("id", "dev.someone.else"),
        ("version", "2.0.0"),
        ("category", "app"),
        ("runner", "io.gizlet.runtime-retroarch"),
        ("kind", "service"),
        ("entry", "../other.gb"),
        ("entry", "/other.gb"),
        ("entry", "rom/game.n64"),
    ] {
        let mut wrong = manifest();
        wrong[key] = value.into();
        f.manifest(&wrong);
        assert!(f.lib.game(&old, 1).is_none(), "{wrong}");
    }
    for (entry, expected) in [
        ("rom/game.sfc", Platform::Snes),
        ("rom/game.smc", Platform::Snes),
        ("rom/game.pce", Platform::Pce),
        ("rom/game.ws", Platform::Wswan),
        ("rom/game.wsc", Platform::Wswan),
    ] {
        let mut valid = manifest();
        valid["entry"] = entry.into();
        f.manifest(&valid);
        assert_eq!(f.lib.game(&old, 1).unwrap().platform, expected, "{entry}");
    }
}

#[test]
fn ordinary_rom_requires_a_nonempty_public_file_or_payload() {
    use Availability::*;
    let f = Fixture::new();
    let mut meta = manifest();
    meta["assets"] = json!([{"required":false,"download":false,"kind":"file","mount":"bonus.bin"}]);
    f.manifest(&meta);
    let state = || f.lib.game(&cli_row(), 1).unwrap().availability;
    assert_eq!(state(), MissingRom);
    let dir = f.dir.join("rom");
    fs::create_dir(&dir).unwrap();
    let entry = dir.join("play.GBC");
    fs::write(&entry, []).unwrap();
    assert_eq!(state(), MissingRom);
    fs::write(&entry, [1]).unwrap();
    assert_eq!(state(), Ready);
    let mut missing = app();
    missing["playability"] = json!("missing");
    assert_eq!(f.lib.game(&missing, 1).unwrap().availability, MissingData);
    fs::remove_file(&entry).unwrap();
    std::os::unix::fs::symlink(f.dir.join("manifest.json"), &entry).unwrap();
    assert_eq!(state(), MissingRom);
    meta["payload"] = json!("game.sqfs");
    f.manifest(&meta);
    assert_eq!(state(), MissingRom);
    fs::write(f.dir.join("game.sqfs"), b"hsqs").unwrap();
    assert_eq!(state(), Ready);
}

#[test]
fn only_confirmed_required_mounts_can_supply_an_external_entry() {
    use Availability::*;
    let f = Fixture::new();
    for (kind, mount) in [("file", "rom/play.GBC"), ("dir", "rom"), ("dir", "")] {
        let mut meta = manifest();
        meta["schema"] = json!(5);
        meta["assets"] = json!([{"name":"game","kind":kind,"mount":mount,"download":false}]);
        f.manifest(&meta);
        assert_eq!(f.lib.game(&cli_row(), 1).unwrap().availability, ExternalRom);
        for (report, expected) in [
            ("ready", Ready),
            ("offline", Offline),
            ("missing", MissingRom),
            ("other", Unverified),
        ] {
            let mut row = app();
            row["playability"] = json!(report);
            assert_eq!(f.lib.game(&row, 1).unwrap().availability, expected);
        }
        meta["assets"][0]["required"] = json!(false);
        f.manifest(&meta);
        assert_eq!(f.lib.game(&app(), 1).unwrap().availability, MissingRom);
    }
    for (kind, mount) in [("dir", "ro"), ("file", "rom"), ("dir", "rom/play.GBC")] {
        let mut meta = manifest();
        meta["assets"] = json!([{"kind":kind,"mount":mount,"download":false}]);
        f.manifest(&meta);
        assert_eq!(f.lib.game(&app(), 1).unwrap().availability, MissingRom);
    }
}

#[test]
fn prefers_art_from_the_game_and_rejects_escaping_paths() {
    let f = Fixture::new();
    let mut meta = manifest();
    meta["cover"] = "../outside.jpg".into();
    f.manifest(&meta);
    let icon = f.dir.join("icon.png");
    let cover = f.dir.join("cover.png");
    let outside = f.lib.root.join("outside.jpg");
    fs::write(&icon, [1]).unwrap();
    fs::write(&outside, [2]).unwrap();
    let art = || f.lib.game(&cli_row(), 1).unwrap().art.unwrap();
    assert_eq!(art(), icon);
    fs::write(&cover, []).unwrap();
    assert_eq!(art(), icon);
    let webp = f.dir.join("cover.webp");
    fs::write(&webp, [3]).unwrap();
    assert_eq!(art(), webp);
    fs::remove_file(webp).unwrap();
    fs::write(&cover, [3]).unwrap();
    assert_eq!(art(), cover);
    fs::remove_file(&cover).unwrap();
    std::os::unix::fs::symlink(&outside, &cover).unwrap();
    assert_eq!(art(), icon);
    let mut row = app();
    row["icon_path"] = json!(icon);
    row["cover_path"] = json!(outside);
    assert_eq!(f.lib.game(&row, 1).unwrap().art.unwrap(), icon);
    let approved = f.dir.join("box.jpeg");
    fs::write(&approved, [5]).unwrap();
    row["cover_path"] = json!(approved);
    let game = f.lib.game(&row, 1).unwrap();
    assert_eq!(game.art.as_ref(), Some(&approved));
    assert_eq!(game.alternative_art, [icon]);
}

#[test]
fn verified_package_candidates_preserve_order_and_defer_screenshot_discovery() {
    let f = Fixture::new();
    let mut meta = manifest();
    meta["cover"] = "box.jpg".into();
    meta["screenshots"] = json!([
        "screenshots/02.WEBP",
        "screenshots/02.WEBP",
        "../outside.png",
        "/image.png"
    ]);
    f.manifest(&meta);
    let shots = f.dir.join("screenshots");
    fs::create_dir(&shots).unwrap();
    let primary = f.dir.join("box.jpg");
    let fallback = f.dir.join("cover.png");
    let shot = shots.join("02.WEBP");
    let icon = f.dir.join("icon.png");
    for path in [&primary, &fallback, &shot, &icon, &shots.join("01.png")] {
        fs::write(path, [1]).unwrap();
    }
    let mut current = app();
    current["icon_path"] = json!(icon);
    for row in [cli_row(), current] {
        let game = f.lib.game(&row, 1).unwrap();
        assert_eq!(game.art.as_ref(), Some(&primary));
        assert_eq!(
            game.alternative_art,
            [
                fallback.as_path(),
                shot.as_path(),
                shots.as_path(),
                icon.as_path()
            ]
        );
    }
}

#[test]
fn host_icon_is_usable_without_a_manifest_but_sibling_art_is_not_discovered() {
    let f = Fixture::new();
    let mut row = app();
    assert!(f.lib.game(&row, 1).unwrap().art.is_none());
    let icon = f.dir.join("approved.png");
    let cover = f.dir.join("cover.png");
    fs::write(&icon, [1]).unwrap();
    fs::write(&cover, [2]).unwrap();
    fs::create_dir(f.dir.join("screenshots")).unwrap();
    row["icon_path"] = json!(icon);
    row["cover_path"] = json!(cover);
    let game = f.lib.game(&row, 1).unwrap();
    assert_eq!(game.art, Some(icon));
    assert!(game.alternative_art.is_empty());
    row["icon_path"] = json!(f.dir.join("../").join(ID).join("approved.png"));
    assert!(f.lib.game(&row, 1).unwrap().art.is_none());
    row["icon_path"] = json!("icon.png");
    assert!(f.lib.game(&row, 1).unwrap().art.is_none());
}

#[test]
fn screenshot_links_and_mismatched_packages_never_supply_inferred_images() {
    let f = Fixture::new();
    let outside = f.lib.root.join("other.package");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("shot.png"), [1]).unwrap();
    std::os::unix::fs::symlink(&outside, f.dir.join("screenshots")).unwrap();
    let mut meta = manifest();
    fs::create_dir(f.dir.join(".gizlet")).unwrap();
    fs::write(f.dir.join(".gizlet/hidden.png"), [3]).unwrap();
    meta["screenshots"] = json!([
        "screenshots/shot.png",
        "../other.package/shot.png",
        ".gizlet/hidden.png"
    ]);
    f.manifest(&meta);
    assert!(f.lib.game(&app(), 1).unwrap().art.is_none());
    let mut row = app();
    row["icon_path"] = json!(f.dir.join("screenshots/shot.png"));
    assert!(f.lib.game(&row, 1).unwrap().art.is_none());
    meta["id"] = "dev.unlisted.other".into();
    f.manifest(&meta);
    fs::write(f.dir.join("cover.png"), [2]).unwrap();
    assert!(f.lib.game(&app(), 1).unwrap().art.is_none());
}

#[test]
fn renamed_package_uses_the_public_folder_identified_by_the_host() {
    let f = Fixture::new();
    f.manifest(&manifest());
    let renamed = f.lib.root.join("Library item");
    fs::rename(&f.dir, &renamed).unwrap();
    let icon = renamed.join("icon.png");
    let shots = renamed.join("screenshots");
    fs::create_dir(&shots).unwrap();
    fs::write(&icon, [3]).unwrap();
    let mut row = cli_row();
    row["icon_path"] = json!(icon);
    let game = f.lib.game(&row, 1).unwrap();
    assert_eq!(game.art, Some(shots));
    assert_eq!(game.alternative_art, [icon]);
}

// The launcher only inspects directory metadata. The body is an opaque test byte.
fn zip(entries: &[(&str, u32)]) -> Vec<u8> {
    let mut body = Vec::new();
    let mut directory = Vec::new();
    for &(name, size) in entries {
        let mut local = [0u8; 30];
        local[..4].copy_from_slice(b"PK\x03\x04");
        local[18..22].copy_from_slice(&1u32.to_le_bytes());
        local[22..26].copy_from_slice(&size.to_le_bytes());
        local[26..28].copy_from_slice(&(name.len() as u16).to_le_bytes());
        let mut header = [0u8; 46];
        header[..4].copy_from_slice(b"PK\x01\x02");
        header[6..32].copy_from_slice(&local[4..30]);
        header[42..46].copy_from_slice(&(body.len() as u32).to_le_bytes());
        body.extend_from_slice(&local);
        body.extend_from_slice(name.as_bytes());
        body.push(0);
        directory.extend_from_slice(&header);
        directory.extend_from_slice(name.as_bytes());
    }
    let mut end = [0u8; 22];
    end[..4].copy_from_slice(b"PK\x05\x06");
    end[8..10].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    end[10..12].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    end[12..16].copy_from_slice(&(directory.len() as u32).to_le_bytes());
    end[16..20].copy_from_slice(&(body.len() as u32).to_le_bytes());
    body.extend(directory);
    body.extend(end);
    body
}

#[test]
fn zip_directory_selects_the_first_rom_and_rejects_invalid_sizes() {
    let read = |bytes| archive::platform(Cursor::new(bytes));
    assert_eq!(
        read(zip(&[
            ("docs.txt", 1),
            ("game.gbc/", 1),
            ("rom/game.GBA", 64 << 20),
            ("second.gb", 1)
        ])),
        Some(Platform::Gba)
    );
    assert_eq!(
        read(zip(&[("rom/game.gb", (64 << 20) + 1), ("second.nes", 1)])),
        None
    );
    assert_eq!(read(zip(&[("rom/game.gb", 0)])), None);
    assert_eq!(read(zip(&[("other.n64", 1)])), None);
    for (name, expected) in [
        ("rom/game.sfc", Platform::Snes),
        ("rom/game.smc", Platform::Snes),
        ("rom/game.PCE", Platform::Pce),
        ("rom/game.ws", Platform::Wswan),
        ("rom/game.WSC", Platform::Wswan),
    ] {
        assert_eq!(read(zip(&[(name, 1)])), Some(expected), "{name}");
    }
    assert_eq!(read(zip(&[])), None);
    let mut truncated = zip(&[("rom/game.gb", 1)]);
    truncated.pop();
    assert_eq!(read(truncated), None);
}

#[test]
fn explicit_zip_may_be_mounted_at_launch_but_empty_public_zip_is_rejected() {
    let f = Fixture::new();
    let mut meta = manifest();
    meta["entry"] = "game.zip".into();
    f.manifest(&meta);
    let mut row = app();
    row["entry_extension"] = "zip".into();
    row["platform"] = "native".into();
    assert!(f.lib.game(&row, 1).is_none());
    for (platform, expected) in [
        ("nes", Platform::Nes),
        ("gb", Platform::Gb),
        ("gbc", Platform::Gbc),
        ("gba", Platform::Gba),
        ("snes", Platform::Snes),
        ("pce", Platform::Pce),
        ("wswan", Platform::Wswan),
    ] {
        row["platform"] = platform.into();
        assert_eq!(
            f.lib.game(&row, 1).unwrap().platform,
            expected,
            "{platform}"
        );
    }
    let path = f.dir.join("game.zip");
    fs::write(&path, zip(&[])).unwrap();
    assert!(f.lib.game(&row, 1).is_none());
    fs::write(&path, zip(&[("rom/demo.gbc", 1)])).unwrap();
    assert_eq!(f.lib.game(&row, 1).unwrap().platform, Platform::Gbc);
    fs::write(&path, zip(&[("rom/demo.pce", 1)])).unwrap();
    assert_eq!(f.lib.game(&row, 1).unwrap().platform, Platform::Pce);
    fs::write(&path, zip(&[("rom/demo.sfc", 1)])).unwrap();
    assert_eq!(f.lib.game(&row, 1).unwrap().platform, Platform::Snes);
    fs::write(&path, zip(&[("rom/demo.wsc", 1)])).unwrap();
    assert_eq!(f.lib.game(&row, 1).unwrap().platform, Platform::Wswan);
}

#[test]
fn mock_broker_handles_playability_for_snes_pce_and_wswan() {
    let mut snes = app();
    snes["id"] = "dev.mock.snes-tale".into();
    snes["entry_extension"] = "sfc".into();
    snes["platform"] = "snes".into();
    snes["playability"] = "missing".into();
    let mut pce = app();
    pce["id"] = "dev.mock.pce-card".into();
    pce["entry_extension"] = "pce".into();
    pce["platform"] = "pce".into();
    pce["playability"] = "offline".into();
    let mut wswan = app();
    wswan["id"] = "dev.mock.ws-drift".into();
    wswan["entry_extension"] = "wsc".into();
    wswan["platform"] = "wswan".into();
    wswan["playability"] = "ready".into();
    session(
        hello("launcher", &["apps.read", "apps.launch"]),
        vec![
            (
                "apps.list",
                json!({}),
                json!({"apps": [snes.clone(), pce.clone(), wswan.clone()]}),
            ),
            (
                "apps.get",
                json!({"id": wswan["id"]}),
                json!({"app": wswan}),
            ),
            (
                "apps.launch",
                json!({"id": wswan["id"], "args": [MODE]}),
                json!({"handoff": "exit_to_run"}),
            ),
        ],
        |host| {
            let games = host.games().unwrap();
            assert_eq!(games.len(), 3);
            assert_eq!(games[0].platform, Platform::Snes);
            assert_eq!(games[0].availability, Availability::MissingRom);
            assert_eq!(games[1].platform, Platform::Pce);
            assert_eq!(games[1].availability, Availability::Offline);
            assert_eq!(games[2].platform, Platform::Wswan);
            assert_eq!(games[2].availability, Availability::Ready);
            assert!(matches!(
                host.launch(&games[2], Launch::Play),
                Ok(Handoff::Exit)
            ));
        },
    );
}

fn request(server: &mut BufReader<UnixStream>, method: &str, params: Value) -> u64 {
    let mut line = String::new();
    server.read_line(&mut line).unwrap();
    let request: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(request["method"], method);
    assert_eq!(request["params"], params);
    request["id"].as_u64().unwrap()
}

fn send(server: &mut BufReader<UnixStream>, message: Value) {
    writeln!(server.get_mut(), "{message}").unwrap();
}

fn socket_session(
    greeting: Value,
    serve: impl FnOnce(&mut BufReader<UnixStream>) + Send + 'static,
    run: impl FnOnce(&mut Host),
) {
    let (socket, server) = UnixStream::pair().unwrap();
    server
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    let worker = std::thread::spawn(move || {
        let mut server = BufReader::new(server);
        send(&mut server, greeting);
        serve(&mut server);
        assert!(server.lines().next().is_none(), "unexpected extra request");
    });
    let (proxy, greeting) = Proxy::connect(socket).unwrap();
    let mut host = Host::new(Connection::Socket(proxy), greeting);
    run(&mut host);
    drop(host);
    worker.join().unwrap();
}

fn session(
    greeting: Value,
    exchanges: Vec<(&'static str, Value, Value)>,
    run: impl FnOnce(&mut Host),
) {
    socket_session(
        greeting,
        move |server| {
            for (method, params, reply) in exchanges {
                let id = request(server, method, params);
                let response = if reply["type"] == "event" {
                    reply
                } else if reply.get("error").is_some() {
                    json!({"id": id, "ok": false, "error": reply["error"]})
                } else {
                    json!({"id": id, "ok": true, "result": reply})
                };
                send(server, response);
            }
        },
        run,
    );
}

#[test]
fn filtered_library_restores_selection_and_launches_only_the_listed_game() {
    let mut greeting = hello("launcher", &["apps.read", "apps.launch"]);
    greeting["kids_mode"] = true.into();
    let mut other = app();
    other["runner"] = "github.com/gizlet/runtime-retroarch".into();
    let mut second = app();
    second["id"] = "dev.mock.twilight".into();
    session(
        greeting,
        vec![
            (
                "apps.list",
                json!({}),
                json!({"apps": [other, app(), app(), second]}),
            ),
            ("apps.get", json!({"id": ID}), json!({"app": app()})),
            (
                "apps.launch",
                json!({"id": ID, "args": ["--mode=hd2d-dynamic"]}),
                json!({"handoff": "exit_to_run"}),
            ),
        ],
        |host| {
            assert_eq!(host.returned_id(), Some(ID));
            let games = host.games().unwrap();
            assert_eq!(games.len(), 2);
            assert_eq!((games[0].serial, games[1].serial), (1, 2));
            let mut unknown = games[0].clone();
            unknown.id = "dev.mock.hidden".into();
            assert!(host.launch(&unknown, Launch::Play).is_err());
            assert!(matches!(
                host.launch(&games[0], Launch::Play),
                Ok(Handoff::Exit)
            ));
        },
    );
}

#[test]
fn a_shell_remains_visible_and_rechecking_does_not_auto_launch() {
    let mut missing = app();
    missing["playability"] = json!("missing");
    let mut offline = app();
    offline["playability"] = json!("offline");
    session(
        hello("launcher", &["apps.read", "apps.launch"]),
        vec![
            ("apps.list", json!({}), json!({"apps":[missing]})),
            ("apps.get", json!({"id":ID}), json!({"app":offline})),
            ("apps.get", json!({"id":ID}), json!({"app":app()})),
            ("apps.get", json!({"id":ID}), json!({"app":app()})),
            (
                "apps.launch",
                json!({"id":ID,"args":[MODE]}),
                json!({"handoff":"exit_to_run"}),
            ),
        ],
        |host| {
            let mut game = host.games().unwrap().pop().unwrap();
            assert_eq!(game.availability, Availability::MissingRom);
            assert!(matches!(
                host.launch(&game, Launch::Play),
                Err(HostError::Blocked(Availability::MissingRom))
            ));
            game.availability = host.check(&game).unwrap();
            assert_eq!(game.availability, Availability::Offline);
            assert!(matches!(
                host.launch(&game, Launch::Play),
                Err(HostError::Blocked(Availability::Offline))
            ));
            game.availability = host.check(&game).unwrap();
            assert_eq!(game.availability, Availability::Ready);
            assert!(matches!(
                host.launch(&game, Launch::Play),
                Ok(Handoff::Exit)
            ));
        },
    );
}

#[test]
fn external_rom_confirmation_requires_a_legacy_binding_and_never_overrides_the_host() {
    let f = Fixture::new();
    let mut meta = manifest();
    meta["schema"] = json!(5);
    meta["assets"] = json!([{"name":"rom","kind":"file","mount":"rom/play.GBC","download":false}]);
    f.manifest(&meta);
    for (reported, expected) in [
        (None, None),
        (Some("missing"), Some(Availability::MissingRom)),
        (Some("offline"), Some(Availability::Offline)),
    ] {
        let mut current = cli_row();
        if let Some(status) = reported {
            current["playability"] = json!(status);
        }
        let mut calls = vec![
            ("apps.list", json!({}), json!({"apps":[cli_row()]})),
            ("apps.get", json!({"id":ID}), json!({"app":current})),
        ];
        if expected.is_none() {
            calls.push((
                "apps.launch",
                json!({"id":ID,"args":[MODE]}),
                json!({"handoff":"exit_to_run"}),
            ));
        }
        session(
            hello("launcher", &["apps.read", "apps.launch", "system.open"]),
            calls,
            |host| {
                assert!(host.can_open());
                host.library.root = f.lib.root.clone();
                let game = host.games().unwrap().pop().unwrap();
                assert!(matches!(
                    host.launch(&game, Launch::Play),
                    Err(HostError::Blocked(Availability::ExternalRom))
                ));
                let result = host.launch(&game, Launch::LinkedRom);
                if let Some(status) = expected {
                    assert!(matches!(result, Err(HostError::Blocked(s)) if s == status));
                } else {
                    assert!(matches!(result, Ok(Handoff::Exit)));
                }
            },
        );
    }
}

#[test]
fn card_removal_before_or_during_handoff_keeps_the_museum_open() {
    for (report, code, expected) in [
        ("missing", "assets_missing", Availability::MissingRom),
        ("offline", "assets_offline", Availability::Offline),
    ] {
        for late in [false, true] {
            let mut detail = app();
            if !late {
                detail["playability"] = json!(report);
            }
            let mut calls = vec![
                ("apps.list", json!({}), json!({"apps":[app()]})),
                ("apps.get", json!({"id":ID}), json!({"app":detail})),
            ];
            if late {
                calls.push((
                    "apps.launch",
                    json!({"id":ID,"args":[MODE]}),
                    json!({"error":{"code":code}}),
                ));
            }
            session(hello("app", &["apps.read", "apps.launch"]), calls, |host| {
                let game = host.games().unwrap().pop().unwrap();
                assert!(
                    matches!(host.launch(&game, Launch::Play), Err(HostError::Blocked(status)) if status == expected)
                );
                assert!(!host.should_exit());
            });
        }
    }
}

#[test]
fn preview_and_missing_grants_never_attempt_launch() {
    for greeting in [
        hello("preview", &["apps.read", "apps.launch"]),
        hello("app", &["apps.read"]),
    ] {
        session(
            greeting,
            vec![("apps.list", json!({}), json!({"apps":[app()]}))],
            |host| {
                let games = host.games().unwrap();
                assert!(!host.can_launch());
                assert!(host.launch(&games[0], Launch::Play).is_err());
            },
        );
    }
    session(hello("launcher", &["apps.launch"]), Vec::new(), |host| {
        assert!(host.games().is_err());
        assert!(!host.can_launch());
    });
}

#[test]
fn rejected_or_replaced_game_cannot_receive_a_launch_argument() {
    let mut replacement = app();
    replacement["runner"] = "io.gizlet.runtime-retroarch".into();
    for reply in [
        json!({"app": replacement}),
        json!({"error": {"code":"kids_mode_blocked"}}),
    ] {
        session(
            hello("app", &["apps.read", "apps.launch"]),
            vec![
                ("apps.list", json!({}), json!({"apps": [app()]})),
                ("apps.get", json!({"id": ID}), reply),
            ],
            |host| {
                let games = host.games().unwrap();
                assert!(host.launch(&games[0], Launch::Play).is_err());
            },
        );
    }
}

#[test]
fn handoff_preempts_the_rpc_and_a_refusal_keeps_the_session_open() {
    for (reply, exit) in [
        (json!({"type": "event", "event": "session.handoff"}), true),
        (json!({"error": {"code": "permission_denied"}}), false),
        (json!({"handoff": "stay"}), false),
    ] {
        session(
            hello("launcher", &["apps.read", "apps.launch"]),
            vec![
                ("apps.list", json!({}), json!({"apps": [app()]})),
                ("apps.get", json!({"id": ID}), json!({"app": app()})),
                ("apps.launch", json!({"id": ID, "args": [MODE]}), reply),
            ],
            |host| {
                let games = host.games().unwrap();
                let result = host.launch(&games[0], Launch::Play);
                assert_eq!(matches!(result, Ok(Handoff::Exit)), exit);
                assert_eq!(host.should_exit(), exit);
            },
        );
    }
}

#[test]
fn malformed_refresh_discards_old_launch_eligibility() {
    session(
        hello("launcher", &["apps.read", "apps.launch"]),
        vec![
            ("apps.list", json!({}), json!({"apps": [app()]})),
            ("apps.list", json!({}), json!([])),
        ],
        |host| {
            let games = host.games().unwrap();
            assert!(host.games().is_err());
            assert!(host.launch(&games[0], Launch::Play).is_err());
        },
    );
}

#[test]
fn empty_shelf_permission_failure_and_session_handoff_stay_distinct() {
    session(
        hello("launcher", &["apps.read", "apps.launch"]),
        vec![
            ("apps.list", json!({}), json!({"apps": []})),
            (
                "apps.list",
                json!({}),
                json!({"error": {"code": "permission_denied"}}),
            ),
            (
                "apps.list",
                json!({}),
                json!({"type": "event", "event": "session.handoff"}),
            ),
        ],
        |host| {
            assert!(host.games().unwrap().is_empty());
            assert!(host.games().unwrap_err().contains("permission_denied"));
            assert!(!host.should_exit());
            assert!(host.games().is_err());
            assert!(host.should_exit());
        },
    );
}

#[test]
fn secondary_requires_verified_unconfigured_adult_app_and_exact_arguments() {
    let mut kid = hello("app", &[]);
    kid["kids_mode"] = true.into();
    for message in [
        kid,
        hello("preview", &[]),
        hello("launcher", &[]),
        hello("app", &["apps.read"]),
        hello("app", &["system.open"]),
        hello("app", &["status.read"]),
        json!({}),
    ] {
        assert!(check_secondary(message).is_err());
    }
    let greeting = check_secondary(hello("app", &[])).unwrap();
    let rows =
        secondary_rows(b"bad\n../invalid.id\t1\tSkip\ndev.mock.star-patrol\t1.0.0\tStar Patrol\n");
    assert_eq!(rows.len(), 1);
    let mut host = Host::new(Connection::Secondary, greeting);
    assert!(host.can_launch());
    assert!(!host.can_open());
    assert!(host.open(Page::Store, None).is_err());
    host.read_status();
    assert_eq!(host.status().percent, None);
    assert_eq!(host.status().online, None);
    let game = host.library.game(&app(), 1).unwrap();
    assert!(host.launch(&game, Launch::Play).is_err());
    host.listed.insert(ID.into(), game.platform);
    let mut shell = game;
    shell.availability = Availability::Unverified;
    assert!(matches!(
        host.launch(&shell, Launch::Play),
        Err(HostError::Blocked(Availability::Unverified))
    ));
    let command = secondary_command(ID);
    assert_eq!(command.get_program(), "gizlet");
    assert_eq!(
        command.get_args().collect::<Vec<_>>(),
        ["run", ID, "--mode=hd2d-dynamic"]
    );
}

#[test]
fn only_host_timestamps_are_used_and_unknown_dates_stay_zero() {
    let library = Library::new(None);
    let mut row = app();
    for (installed, played, expected) in [
        (
            json!(1797300000),
            json!(1797408720),
            (1797300000, 1797408720),
        ),
        (json!(-1), Value::Null, (0, 0)),
        (json!("42"), json!(0.5), (0, 0)),
    ] {
        row["installed_at"] = installed;
        row["last_played_at"] = played;
        let game = library.game(&row, 1).unwrap();
        assert_eq!((game.installed_at, game.last_played_at), expected);
    }
}

#[test]
fn only_a_successful_listed_launcher_return_counts_once_across_refreshes() {
    let mut greeting = hello("launcher", &["apps.read", "apps.launch"]);
    greeting["return_context"] = json!({"reason":"app_exit", "app_id":ID,
        "duration_secs":1420, "exit_code":0, "backgrounded":false});
    let list = ("apps.list", json!({}), json!({"apps":[app()]}));
    session(greeting.clone(), vec![list.clone(), list.clone()], |host| {
        assert_eq!(host.returned_play(), None);
        host.games().unwrap();
        assert_eq!(host.returned_play(), Some((ID, 1420)));
        host.games().unwrap();
        assert_eq!(host.returned_play(), None);
        assert_eq!(host.returned_id(), Some(ID));
    });
    for (key, value) in [
        ("reason", json!("app_background")),
        ("reason", json!("system_page")),
        ("backgrounded", json!(true)),
        ("skipped", json!(true)),
        ("exit_code", json!(1)),
        ("exit_code", Value::Null),
        ("duration_secs", json!(0)),
        ("duration_secs", json!(-2)),
        ("duration_secs", Value::Null),
        ("app_id", json!("tour:star")),
        ("app_id", json!("dev.mock.unlisted")),
    ] {
        let mut invalid = greeting.clone();
        invalid["return_context"][key] = value;
        session(invalid, vec![list.clone()], |host| {
            host.games().unwrap();
            assert_eq!(host.returned_play(), None, "{key}");
        });
    }
    for mode in ["app", "preview"] {
        greeting["mode"] = mode.into();
        session(greeting.clone(), vec![list.clone()], |host| {
            host.games().unwrap();
            assert_eq!(host.returned_play(), None);
        });
    }
}

#[test]
fn system_pages_are_unavailable_in_preview_kids_and_ungranted_sessions() {
    let mut kid = hello("launcher", &["system.open", "apps.read", "apps.launch"]);
    kid["kids_mode"] = true.into();
    for greeting in [
        kid,
        hello("preview", &["system.open"]),
        hello("app", &["apps.read", "apps.launch"]),
    ] {
        session(greeting, vec![], |host| {
            assert!(!host.can_open());
            for page in [Page::Settings, Page::Store, Page::Storage, Page::Details] {
                assert!(host.open(page, None).is_err());
            }
            assert!(!host.should_exit());
        });
    }
}

#[test]
fn system_pages_use_fixed_targets_and_require_the_exact_handoff() {
    for (page, target) in [
        (Page::Settings, "settings"),
        (Page::Store, "store"),
        (Page::Storage, "settings/assets"),
    ] {
        session(
            hello("app", &["system.open"]),
            vec![
                (
                    "system.open",
                    json!({"target":target}),
                    json!({"handoff":"exit_to_run"}),
                ),
                (
                    "system.open",
                    json!({"target":target}),
                    json!({"handoff":"exit_to_system"}),
                ),
            ],
            |host| {
                assert!(host.can_open());
                assert!(!host.can_launch());
                assert!(host.games().is_err());
                assert!(host.open(page, None).is_err());
                assert!(!host.should_exit());
                assert!(matches!(host.open(page, None), Ok(Handoff::Exit)));
            },
        );
    }
}

#[test]
fn details_rechecks_id_and_platform_without_requiring_a_playable_rom() {
    let mut missing = app();
    missing["playability"] = json!("missing");
    session(
        hello("launcher", &["system.open", "apps.read"]),
        vec![
            ("apps.list", json!({}), json!({"apps":[missing]})),
            ("apps.get", json!({"id":ID}), json!({"app":missing})),
            (
                "system.open",
                json!({"target":format!("app_detail/{ID}")}),
                json!({"handoff":"exit_to_system"}),
            ),
        ],
        |host| {
            let game = host.games().unwrap().pop().unwrap();
            assert!(!host.can_launch());
            assert_eq!(game.availability, Availability::MissingRom);
            assert!(host.open(Page::Details, None).is_err());
            let mut invalid = game.clone();
            invalid.platform = Platform::Nes;
            assert!(host.open(Page::Details, Some(&invalid)).is_err());
            invalid.platform = game.platform;
            for id in ["tour:star", "dev.mock.unlisted", "../store"] {
                invalid.id = id.into();
                assert!(host.open(Page::Details, Some(&invalid)).is_err());
            }
            assert!(matches!(
                host.open(Page::Details, Some(&game)),
                Ok(Handoff::Exit)
            ));
        },
    );
}

#[test]
fn details_rejects_replacements_and_lost_access_without_falling_back() {
    let mut calls = vec![("apps.list", json!({}), json!({"apps":[app()]}))];
    for (key, value) in [
        ("id", json!("dev.mock.replacement")),
        ("runner", json!("io.gizlet.runtime-retroarch")),
        ("entry_extension", json!("gba")),
        ("allowed", json!(false)),
        ("installed", json!(false)),
    ] {
        let mut current = app();
        current[key] = value;
        calls.push(("apps.get", json!({"id":ID}), json!({"app":current})));
    }
    calls.push((
        "apps.get",
        json!({"id":ID}),
        json!({"error":{"code":"permission_denied"}}),
    ));
    let attempts = calls.len() - 1;
    calls.push(("apps.list", json!({}), json!({"apps":[]})));
    session(
        hello("launcher", &["system.open", "apps.read"]),
        calls,
        |host| {
            let game = host.games().unwrap().pop().unwrap();
            for _ in 0..attempts {
                assert!(host.open(Page::Details, Some(&game)).is_err());
            }
            assert!(host.games().unwrap().is_empty());
            assert!(host.open(Page::Details, Some(&game)).is_err());
            assert!(!host.should_exit());
        },
    );
}

fn changed(percent: u64) -> Value {
    json!({"type":"event", "event":"status.changed", "data":{
        "battery":{"percent":percent,"charging":true}, "network":{"online":false}}})
}

#[test]
fn initial_status_is_async_and_changes_share_the_rpc_queue() {
    let mut greeting = hello("preview", &["apps.read", "status.read"]);
    greeting["profile"]["clock_24h"] = false.into();
    socket_session(
        greeting,
        |server| {
            let initial = request(server, "status.get", json!({}));
            // The list must be requested even while the initial snapshot is pending.
            let id = request(server, "apps.list", json!({}));
            assert_ne!(initial, id);
            send(
                server,
                json!({"id":initial,"ok":true,"result":{
            "battery":{"percent":83,"charging":false}, "network":{"online":true}}}),
            );
            send(server, json!({"id":id,"ok":true,"result":{"apps":[app()]}}));
            let id = request(server, "apps.list", json!({}));
            send(server, changed(82));
            send(
                server,
                json!({"type":"event","event":"downloads.changed","data":{}}),
            );
            send(server, json!({"id":id,"ok":true,"result":{"apps":[]}}));
        },
        |host| {
            host.read_status();
            host.read_status();
            assert_eq!(host.status().percent, None);
            assert_eq!(host.games().unwrap().len(), 1);
            let status = host.status();
            assert_eq!(
                (status.percent, status.charging, status.online),
                (Some(83), false, Some(true))
            );
            assert!(!status.clock_24h);
            host.read_status();
            assert!(host.games().unwrap().is_empty());
            let status = host.status();
            assert_eq!(
                (status.percent, status.charging, status.online),
                (Some(82), true, Some(false))
            );
            assert!(!status.clock_24h);
            assert!(!host.should_exit());
        },
    );
}

#[test]
fn a_busy_status_query_still_allows_later_updates_and_unknown_readings() {
    socket_session(
        hello("app", &["apps.read", "status.read"]),
        |server| {
            let id = request(server, "status.get", json!({}));
            send(server, json!({"id":id,"ok":false,"error":{"code":"busy"}}));
            for event in [
                changed(0),
                changed(101),
                json!({"type":"event", "event":"status.changed", "data":{"battery":null}}),
            ] {
                let id = request(server, "apps.list", json!({}));
                send(server, event);
                send(server, json!({"id":id,"ok":true,"result":{"apps":[]}}));
            }
        },
        |host| {
            host.read_status();
            for expected in [Some(0), None, None] {
                host.games().unwrap();
                assert_eq!(host.status().percent, expected);
                host.read_status();
            }
            assert!(!host.status().charging);
            assert_eq!(host.status().online, None);
        },
    );
}

#[test]
fn changes_while_idle_beat_stale_snapshots_and_never_drop_handoffs() {
    socket_session(
        hello("launcher", &["status.read"]),
        |server| {
            let id = request(server, "status.get", json!({}));
            for percent in 0..=12 {
                send(server, changed(percent));
            }
            send(
                server,
                json!({"id":id,"ok":true,"result":{"battery":{"percent":36}}}),
            );
            send(server, json!({"type":"event","event":"session.handoff"}));
        },
        |host| {
            host.read_status();
            let deadline = std::time::Instant::now() + Duration::from_secs(2);
            while !host.should_exit() {
                assert!(std::time::Instant::now() < deadline);
                std::thread::yield_now();
            }
            assert_eq!(host.status().percent, Some(12));
            assert!(host.should_exit());
        },
    );
}

#[test]
fn missing_or_lost_permissions_never_leak_status_or_allow_system_requests() {
    for granted in [false, true] {
        let mut greeting = hello("app", &["apps.read", "apps.launch", "system.open"]);
        if granted {
            greeting["capabilities"]
                .as_array_mut()
                .unwrap()
                .push(json!("status.read"));
        }
        greeting["profile"]["clock_24h"] = true.into();
        socket_session(
            greeting,
            move |server| {
                if granted {
                    let id = request(server, "status.get", json!({}));
                    send(server, changed(21));
                    send(
                        server,
                        json!({"id":id,"ok":false,"error":{"code":"permission_denied"}}),
                    );
                }
                let id = request(server, "system.open", json!({"target":"store"}));
                send(server, changed(33));
                send(
                    server,
                    json!({"id":id,"ok":false,"error":{"code":"permission_denied"}}),
                );
            },
            |host| {
                host.read_status();
                assert!(host.open(Page::Store, None).is_err());
                assert!(!host.can_open());
                assert!(host.open(Page::Settings, None).is_err());
                assert!(host.can_launch());
                host.read_status();
                let status = host.status();
                assert_eq!(
                    (status.percent, status.charging, status.online),
                    (None, false, None)
                );
                assert!(status.clock_24h);
                assert!(!host.should_exit());
            },
        );
    }
}

#[test]
fn system_handoff_can_interrupt_details_during_the_recheck() {
    session(
        hello("launcher", &["apps.read", "system.open"]),
        vec![
            ("apps.list", json!({}), json!({"apps":[app()]})),
            (
                "apps.get",
                json!({"id":ID}),
                json!({"type":"event","event":"session.handoff"}),
            ),
        ],
        |host| {
            let game = host.games().unwrap().pop().unwrap();
            assert!(matches!(
                host.open(Page::Details, Some(&game)),
                Ok(Handoff::Exit)
            ));
            assert!(host.should_exit());
            assert!(!host.can_open());
        },
    );
}
