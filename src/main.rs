mod audio;
mod catalog;
mod controls;
mod covers;
mod exhibit;
mod host;
mod index;
mod insert;
mod journal;
mod paint;
mod state;
mod theater;
mod ui;

use audio::Audio;
use catalog::Availability;
use controls::Pad;
use gizlet_device_input::{Button, Input};
use host::{Handoff, Host, HostError};
use raylib_sys as rl;
use state::{Intent, Museum, Prefs, Source, Theme, View};
use std::{
    env,
    ffi::CString,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use ui::Renderer;

static QUIT: AtomicBool = AtomicBool::new(false);
extern "C" fn quit(_: i32) {
    QUIT.store(true, Ordering::Relaxed)
}
const KMS: bool = cfg!(feature = "gizlet-os");
struct Options {
    assets: PathBuf,
    save: Option<PathBuf>,
    size: (i32, i32),
    demo: bool,
    list: bool,
    silent: bool,
    zh: bool,
    capture: Option<PathBuf>,
    proof: bool,
    profile: usize,
}
impl Options {
    fn read() -> Result<Self, String> {
        let assets = env::var_os("GIZLET_APP_DIR")
            .map(PathBuf::from)
            .unwrap_or_default()
            .join("assets");
        let mut args = env::args().skip(1);
        let mut opts = Self {
            assets,
            save: env::var_os("GIZLET_SAVE_DIR")
                .filter(|s| !s.is_empty())
                .map(PathBuf::from),
            size: (1024, 768),
            demo: false,
            list: false,
            silent: false,
            zh: env::var("GIZLET_LANG")
                .unwrap_or_else(|_| "en".into())
                .starts_with("zh"),
            capture: None,
            proof: false,
            profile: 0,
        };
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .ok_or_else(|| format!("missing value after {arg}"))
            };
            match arg.as_str() {
                "--demo" => opts.demo = true,
                "--list" => opts.list = true,
                "--silent" => opts.silent = true,
                "--lang" if !KMS => opts.zh = value()?.starts_with("zh"),
                "--capture" | "--proof" if !KMS => {
                    opts.proof = arg == "--proof";
                    opts.demo = true;
                    opts.capture = Some(value()?.into())
                }
                "--size" if !KMS => {
                    let v = value()?;
                    let (w, h) = v.split_once('x').ok_or("--size WIDTHxHEIGHT")?;
                    opts.size = (
                        w.parse::<i32>()
                            .map_err(|_| "invalid width")?
                            .clamp(320, 4096),
                        h.parse::<i32>()
                            .map_err(|_| "invalid height")?
                            .clamp(240, 3072),
                    );
                }
                "--profile" => {
                    opts.profile = value()?
                        .parse::<usize>()
                        .map_err(|_| "invalid frame count")?
                        .clamp(60, 36000);
                    opts.demo = true
                }
                "--version" => {
                    println!("Pocket Museum {}", env!("MUSEUM_VERSION"));
                    std::process::exit(0)
                }
                _ => return Err(format!("unknown option {arg}")),
            }
        }
        Ok(opts)
    }
}

// The 3D pass flushes the 2D batch several times per frame. Rotate small
// buffers so a new header, shadow or caption never overwrites in-flight UI.
struct Window(Box<rl::rlRenderBatch>);
impl Window {
    fn open(args: &Options) -> Result<Self, String> {
        use rl::ConfigFlags::*;
        let flags = if KMS {
            0
        } else if args.capture.is_some() || args.profile > 0 {
            FLAG_WINDOW_HIDDEN as u32 | FLAG_WINDOW_ALWAYS_RUN as u32
        } else {
            FLAG_WINDOW_RESIZABLE as u32 | FLAG_WINDOW_HIGHDPI as u32
        };
        let (w, h) = if KMS { (0, 0) } else { args.size };
        unsafe {
            rl::SetTraceLogLevel(rl::TraceLogLevel::LOG_WARNING as i32);
            rl::SetConfigFlags(flags);
            rl::InitWindow(w, h, c"Pocket Museum".as_ptr());
            if !rl::IsWindowReady() {
                return Err("could not open the display".into());
            }
            if !KMS && flags & FLAG_WINDOW_RESIZABLE as u32 != 0 {
                rl::SetWindowMinSize(480, 360)
            }
            rl::SetExitKey(0);
            rl::SetTargetFPS(if args.profile > 0 || args.capture.is_some() {
                0
            } else {
                60
            });
            let mut batch = Box::new(rl::rlLoadRenderBatch(24, 1024));
            rl::rlSetRenderBatchActive(batch.as_mut());
            Ok(Self(batch))
        }
    }
    fn size(&self) -> (i32, i32) {
        unsafe { (rl::GetScreenWidth().max(1), rl::GetScreenHeight().max(1)) }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        // Restore raylib's default before freeing the batch it points at.
        unsafe {
            rl::rlSetRenderBatchActive(std::ptr::null_mut());
            rl::rlUnloadRenderBatch(*self.0);
            rl::CloseWindow();
        }
    }
}

// Store art is captured from the same native rendering paths as the handheld.
fn capture(
    dir: &Path,
    m: &mut Museum,
    render: &mut Renderer,
    w: i32,
    h: i32,
    proof: bool,
) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut save = |name: &str, m: &Museum| -> Result<(), String> {
        for _ in 0..3 {
            render.draw(m, w, h)
        }
        let path = dir.join(format!("{name}.png"));
        let c = CString::new(path.as_os_str().as_encoded_bytes()).map_err(|e| e.to_string())?;
        unsafe {
            let img = rl::LoadImageFromScreen();
            let ok = rl::IsImageValid(img)
                && img.width == w
                && img.height == h
                && rl::ExportImage(img, c.as_ptr());
            rl::UnloadImage(img);
            if !ok {
                return Err(format!("could not capture {}", path.display()));
            }
        }
        Ok(())
    };
    for (name, index, theme, view, boxed, inspect, yaw) in [
        (
            "01-gallery",
            0,
            Theme::Night,
            View::Stage,
            false,
            false,
            -0.10,
        ),
        ("02-open", 3, Theme::Night, View::Stage, true, true, 0.),
        ("03-box", 1, Theme::Ivory, View::Stage, true, false, 0.74),
        ("04-wall", 3, Theme::Walnut, View::Wall, false, false, 0.),
        (
            "05-journal",
            7,
            Theme::Walnut,
            View::List,
            false,
            false,
            -0.15,
        ),
        (
            "06-famicom",
            2,
            Theme::Walnut,
            View::Stage,
            false,
            false,
            0.57,
        ),
        ("07-search", 0, Theme::Night, View::Stage, false, false, 0.),
        ("08-theater", 0, Theme::Night, View::Stage, false, false, 0.),
    ] {
        m.cursor = index;
        m.prefs.theme = theme;
        m.prefs.view = view;
        m.prefs.boxed = boxed;
        m.inspect = inspect;
        m.zoom = f32::from(inspect);
        m.yaw = yaw;
        m.elapsed = 0.4;
        m.idle = 3.7;
        m.menu = (name == "07-search").then_some(0);
        m.search = m.menu.map(|_| state::Search {
            key: 0,
            text: "A".into(),
            ..Default::default()
        });
        m.find();
        m.detail = name == "05-journal";
        m.case_goal = name == "02-open";
        m.case_open = f32::from(m.case_goal);
        m.screening = name == "08-theater";
        save(name, m)?;
    }
    if proof {
        m.parallax = false;
        save("flat", m)?;
        m.screening = false;
        m.parallax = true;
        m.prefs.boxed = true;
        m.inspect = true;
        m.zoom = 1.;
        m.yaw = 3.74;
        save("back", m)?;
        m.yaw = 0.;
        for slot in 0..4 {
            m.cursor = slot;
            for (i, open) in [0.12, 0.32, 0.50, 0.72, 1.].into_iter().enumerate() {
                m.case_open = open;
                m.case_goal = true;
                save(&format!("case-{slot}-{i}"), m)?;
            }
        }
        m.cursor = 7;
        save("case-gb", m)?;
        m.cursor = 2;
        m.prefs.nes = true;
        save("case-nes", m)?;
        m.prefs.nes = false;
        m.case_open = 0.;
        m.case_goal = false;
        m.cursor = 0;
        for (i, p) in [-1., -0.8, -0.64, -0.46, -0.30, -0.14, -0.02]
            .into_iter()
            .enumerate()
        {
            m.launch = Some(p);
            save(&format!("unbox-{i}"), m)?;
        }
        m.inspect = false;
        m.zoom = 0.;
        m.prefs.boxed = false;
        for (i, p) in [0.0, 0.25, 0.47, 0.61, 0.71, 0.9].into_iter().enumerate() {
            m.launch = Some(p);
            save(&format!("insert-{i}"), m)?;
        }
        m.launch = None;
        m.prefs.still = true;
        m.source = Source::Library;
        m.clock = "15:28".into();
        m.device = host::DeviceStatus {
            percent: Some(76),
            charging: false,
            online: Some(true),
            clock_24h: true,
        };
        m.can_open = true;
        save("device", m)?;
        m.menu = Some(1);
        save("drawer", m)?;
        m.tab = state::Tab::System;
        save("system", m)?;
        m.tab = state::Tab::Options;
        m.menu = Some(2);
        save("preferences", m)?;
        m.tab = state::Tab::Library;
        m.menu = None;
        m.games[0].availability = Availability::MissingRom;
        save("rom-details", m)?;
        m.can_open = false;
        m.device = Default::default();
        m.games[1].availability = Availability::Offline;
        m.games[2].availability = Availability::ExternalRom;
        m.games[3].availability = Availability::MissingData;
        save("missing-rom", m)?;
        m.report_availability(Availability::MissingRom);
        save("rom-help", m)?;
        m.message = None;
        m.prefs.view = View::Wall;
        save("rom-wall", m)?;
        m.cursor = 1;
        m.prefs.view = View::List;
        save("rom-list", m)?;
        m.cursor = 2;
        m.inspect = true;
        m.report_availability(Availability::ExternalRom);
        save("rom-external", m)?;
        m.rom_prompt = false;
        m.report_availability(Availability::Unverified);
        save("rom-check", m)?;
        m.inspect = false;
        m.message = None;
        m.cursor = 0;
        m.prefs.view = View::Stage;
        for game in &mut m.games {
            game.availability = Availability::Ready;
        }
        m.items = (0..m.games.len()).collect();
        m.games[0].title =
            "Starbound Tales · The Forgotten Observatory Beyond the Cloud Mountains".into();
        save("long-still", m)?;
        m.prefs.still = false;
        m.idle = 0.;
        save("long-first", m)?;
        m.idle = 4.8;
        save("long-moving", m)?;
        m.games[0].title = "星尾物语 · 翡翠潮汐与晨星之剑 · 云上旅人 · 极光赛道".into();
        m.idle = 0.;
        save("long-zh", m)?;
        m.games[0].title = "星尾物语".into();
        for (i, g) in m.games.iter_mut().enumerate() {
            g.serial = i + 100;
            g.art = None;
            g.alternative_art.clear();
        }
        m.idle = 2.5;
        save("no-art", m)?;
        m.idle = 6.9;
        save("no-art-idle", m)?;
        m.prefs.view = View::Wall;
        save("no-art-wall", m)?;
        m.menu = Some(6);
        save("settings-full", m)?;
        m.menu = None;
        // Proof-only exhibits for SNES, PCE (HuCard) and WonderSwan, plus full 9-tab header check.
        let mut extended = m.games.clone();
        for (id, platform, title, subtitle) in [
            (
                "proof:snes",
                catalog::Platform::Snes,
                "琥珀编年",
                "AMBER CHRONICLE",
            ),
            (
                "proof:pce",
                catalog::Platform::Pce,
                "赤焰航线",
                "CRIMSON LANE",
            ),
            (
                "proof:wswan",
                catalog::Platform::Wswan,
                "白羽回廊",
                "SILVER ARCADE",
            ),
        ] {
            extended.push(catalog::Game {
                id: id.into(),
                title: if m.zh { title } else { subtitle }.into(),
                platform,
                availability: Availability::Ready,
                art: None,
                alternative_art: Vec::new(),
                subtitle: subtitle.into(),
                serial: extended.len() + 1,
                installed_at: 0,
                last_played_at: 0,
            });
        }
        let mut all = Museum::new(extended, Prefs::default(), Source::Tour, m.zh, None);
        all.elapsed = 0.4;
        all.idle = 2.5;
        all.prefs.theme = Theme::Night;
        for (slug, idx) in [("snes", 8), ("pce", 9), ("wswan", 10)] {
            all.cursor = idx;
            all.inspect = false;
            all.zoom = 0.;
            all.yaw = -0.20;
            all.prefs.boxed = false;
            all.case_open = 0.;
            all.case_goal = false;
            all.detail = false;
            all.launch = None;
            save(&format!("{slug}-stage"), &all)?;
            all.inspect = true;
            all.zoom = 1.;
            all.yaw = 3.64;
            save(&format!("{slug}-back"), &all)?;
            all.yaw = 0.;
            all.prefs.boxed = true;
            all.case_goal = true;
            all.case_open = 1.;
            save(&format!("{slug}-case"), &all)?;
            all.case_goal = false;
            all.case_open = 0.;
            all.prefs.boxed = false;
            all.launch = Some(0.65);
            save(&format!("{slug}-insert"), &all)?;
            all.launch = None;
            all.detail = true;
            save(&format!("{slug}-journal"), &all)?;
            all.detail = false;
        }
        all.cursor = 8;
        all.inspect = false;
        all.zoom = 0.;
        all.prefs.theme = Theme::Ivory;
        all.yaw = -0.18;
        save("all-halls", &all)?;
        m.items.clear();
        m.games.clear();
        save("empty", m)?;
        m.source = Source::Setup;
        save("denied", m)?;
    }
    Ok(())
}

fn tour(opts: &Options) -> Museum {
    let games = catalog::tour(&opts.assets, opts.zh);
    let mut prefs = Prefs::default();
    prefs.fav = [games[3].id.clone(), games[7].id.clone()].into();
    // Fictional exhibits have their own clearly marked sample log. This
    // instance never reads or writes the player's journal or invokes a game.
    for i in [0, 3, 7] {
        prefs.journal.sample(&games[i].id, i);
    }
    Museum::new(games, prefs, Source::Tour, opts.zh, None)
}
fn library(opts: &Options, host: Option<&mut Host>, mut prefs: Prefs, initial: bool) -> Museum {
    let Some(host) = host else {
        return Museum::new(vec![], prefs, Source::Unavailable, opts.zh, None);
    };
    let (games, source) = match host.games() {
        Ok(games) => (
            games,
            if host.preview() {
                Source::Preview
            } else if host.can_launch() {
                Source::Library
            } else {
                Source::Setup
            },
        ),
        Err(e) => {
            eprintln!("Collection unavailable: {e}");
            (vec![], Source::Setup)
        }
    };
    let mut dirty = false;
    let mut returned = None;
    if initial && !opts.list && source == Source::Library {
        returned = host.returned_id();
        dirty = prefs.journal.pending.is_some();
        let play = host
            .returned_play()
            .filter(|(id, _)| games.iter().any(|g| g.id == *id));
        prefs.journal.finish(play, journal::now());
    }
    let mut museum = Museum::new(games, prefs, source, opts.zh, returned);
    museum.dirty = dirty;
    museum.can_open = host.can_open();
    museum.device = host.status();
    museum
}
fn persist(m: &mut Museum, dir: Option<&Path>) {
    if !m.dirty || m.source != Source::Library {
        return;
    }
    if let Some(path) = dir
        && let Err(e) = m.prefs.save(path)
    {
        eprintln!("Gallery preferences: {e}");
        m.toast("保存失败", "Could not save preferences");
    }
    m.dirty = false;
}
fn measure(frames: &mut [f64]) {
    frames.sort_by(f64::total_cmp);
    let n = frames.len();
    eprintln!(
        "{} frames, frame time (ms) p50 {:.2}, p95 {:.2}, p99 {:.2}, max {:.2}, {} over 16.67 ms",
        n,
        frames[n / 2],
        frames[n * 95 / 100],
        frames[n * 99 / 100],
        frames[n - 1],
        frames.iter().filter(|x| **x > 16.67).count()
    );
}
fn session(opts: &Options, failed: bool) -> Result<Handoff, String> {
    let mut host = if opts.demo {
        None
    } else {
        Host::connect()
            .map_err(|e| eprintln!("Host connection: {e}"))
            .ok()
    };
    let prefs = opts.save.as_deref().map(Prefs::load).unwrap_or_default();
    let mut m = if opts.demo {
        tour(opts)
    } else {
        library(opts, host.as_mut(), prefs, true)
    };
    if opts.list {
        if matches!(m.source, Source::Unavailable | Source::Setup) && m.games.is_empty() {
            return Err("Gizlet host unavailable or app list denied".into());
        }
        for g in m.games {
            println!("{}\t{}\t{}", g.id, g.platform.label(), g.title)
        }
        return Ok(Handoff::Exit);
    }
    if let Some(h) = host.as_mut() {
        h.read_status();
    }
    persist(&mut m, opts.save.as_deref());
    if failed {
        m.toast("请检查游戏与 RAG", "Check game and RAG")
    }
    let window = Window::open(opts)?;
    let automate = opts.profile > 0 || opts.capture.is_some();
    let mut renderer = Renderer::new(&opts.assets, &m, automate);
    if let Some(dir) = &opts.capture {
        let (w, h) = window.size();
        capture(dir, &mut m, &mut renderer, w, h, opts.proof)?;
        return Ok(Handoff::Exit);
    }
    let audio = Audio::new(&opts.assets, opts.silent);
    audio.mix(m.volume(), m.prefs.fx);
    let mut input = Input::default();
    let mut pad = Pad::default();
    let mut last = Instant::now();
    let started = last;
    let mut guard = true;
    let mut frames = Vec::with_capacity(opts.profile);
    let mut slow = Vec::new();
    let mut counter = 0;
    let mut previous = None;
    let mut clock_minute = None;
    let mut save_wait = 0.;
    let result = loop {
        if QUIT.load(Ordering::Relaxed)
            || unsafe { rl::WindowShouldClose() }
            || host.as_mut().is_some_and(Host::should_exit)
        {
            break Handoff::Exit;
        }
        let now = Instant::now();
        let dt = if opts.profile > 0 {
            1. / 60.
        } else {
            (now - last).as_secs_f32().min(0.05)
        };
        last = now;
        let (w, h) = window.size();
        if m.source != Source::Tour
            && let Some(h) = &host
        {
            m.device = h.status();
            m.can_open = h.can_open();
            if !m.can_open && m.tab == state::Tab::System {
                m.tab = state::Tab::Library;
                m.menu = None;
            }
            let seconds = journal::now();
            if clock_minute != Some(seconds / 60) || m.clock.is_empty() {
                clock_minute = Some(seconds / 60);
                m.clock = journal::clock(seconds, m.device.clock_24h);
            }
        }
        m.wall_rows = if h * 640 > w * 570 { 3 } else { 2 };
        let columns = if m.prefs.view == View::List {
            state::list_rows(w, h)
        } else {
            state::cols(w, h)
        };
        audio.poll();
        let frame = input.read((now - started).as_secs_f64());
        let inspect = (m.inspect || m.screening) && m.menu.is_none() && !m.detail;
        let mut press = pad.sample(&frame, dt, inspect, m.can_page() && !guard);
        if guard {
            guard = frame.mapped.buttons.iter().any(|x| *x);
            press = Default::default()
        }
        if opts.profile > 0 {
            let i = counter % 600;
            press.action = match i {
                0 | 150 | 300 => Some(Button::R2),
                90 | 187 => Some(Button::X),
                210 | 265 => Some(Button::Y),
                116 | 315 | 375 | 435 => Some(Button::L2),
                230 => Some(Button::Start),
                232 | 238 | 438 => Some(Button::A),
                137 | 248 | 258 | 540 => Some(Button::B),
                _ if i % 7 == 0 && !m.inspect && m.menu.is_none() => Some(Button::Right),
                _ => None,
            };
            if m.inspect {
                press.orbit = (0.82, (i as f32 * 0.06).sin() * 0.72)
            }
        }
        if press.action.is_some() || press.page != 0 {
            save_wait = 0.9
        }
        let key = m.input(press, dt, columns);
        let time = m.tick(dt);
        if let Some(game) = m.selected() {
            audio.platform(game.platform, m.prefs.nes);
        }
        if time.intent == Intent::Stay {
            audio.mix(m.volume(), m.prefs.fx)
        }
        for signal in [key, time] {
            if let Some(cue) = signal.sound {
                audio.play(cue)
            }
            if signal.pulse > 0 && m.prefs.rumble && opts.profile == 0 {
                input.rumble(0.21, 0.36, signal.pulse)
            }
        }
        let intent = if time.intent != Intent::Stay {
            time.intent
        } else {
            key.intent
        };
        save_wait -= dt;
        if save_wait <= 0. || intent != Intent::Stay {
            persist(&mut m, opts.save.as_deref())
        }
        match intent {
            Intent::Check | Intent::Launch(_) => {
                if let (Some(h), Some(g)) = (host.as_mut(), m.selected()) {
                    let result = if let Intent::Launch(choice) = intent {
                        match h.launch(g, choice) {
                            Ok(handoff) => {
                                m.prefs.journal.pending = Some(g.id.clone());
                                m.dirty = true;
                                break handoff;
                            }
                            Err(error) => Err(error),
                        }
                    } else {
                        h.check(g)
                    };
                    match result {
                        Ok(status) | Err(HostError::Blocked(status)) => {
                            m.report_availability(status)
                        }
                        Err(e) => {
                            eprintln!("Game: {e}");
                            m.toast("请检查启动权限和游戏", "Check game and permissions");
                        }
                    }
                }
            }
            Intent::Open(page) => {
                if let Some(h) = host.as_mut()
                    && m.can_open
                    && m.source != Source::Tour
                {
                    match h.open(page, m.selected()) {
                        Ok(handoff) => break handoff,
                        Err(e) => {
                            eprintln!("System page: {e}");
                            m.toast("请在系统中打开", "Open from System Home");
                        }
                    }
                }
            }
            Intent::Leave if previous.is_none() => break Handoff::Exit,
            Intent::Leave | Intent::Refresh | Intent::Tour => {
                m = match intent {
                    Intent::Leave => previous.take().unwrap(),
                    Intent::Tour => {
                        let mut visit = tour(opts);
                        visit.prefs.music = m.prefs.music;
                        visit.prefs.fx = m.prefs.fx;
                        visit.prefs.rumble = m.prefs.rumble;
                        visit.prefs.still = m.prefs.still;
                        visit.prefs.theme = m.prefs.theme;
                        previous = Some(m);
                        visit
                    }
                    _ => {
                        if host.is_none() {
                            host = Host::connect().ok()
                        }
                        if let Some(h) = host.as_mut() {
                            h.read_status();
                        }
                        library(opts, host.as_mut(), m.prefs, false)
                    }
                };
                drop(renderer);
                renderer = Renderer::new(&opts.assets, &m, false);
                guard = true;
            }
            Intent::Stay => {}
        }
        let prepared = (opts.profile > 0).then(Instant::now);
        renderer.draw(&m, w, h);
        if let Some(prepared) = prepared {
            if counter >= 60 {
                let frame_ms = now.elapsed().as_secs_f64() * 1000.;
                frames.push(frame_ms);
                if frame_ms > 1000. / 60. && slow.len() < 16 {
                    let scene = if m.launch.is_some_and(|p| p < 0.) {
                        "unboxing"
                    } else if m.launch.is_some() {
                        "insertion"
                    } else if m.search.is_some() {
                        "keyboard"
                    } else if m.menu.is_some() {
                        "menu"
                    } else if m.detail {
                        "journal"
                    } else if m.case_open > 0. {
                        "hinge"
                    } else if m.screening {
                        "theater"
                    } else if m.inspect {
                        "inspection"
                    } else {
                        match m.prefs.view {
                            View::Wall => "wall",
                            View::Stage => "stage",
                            View::List => "catalog",
                        }
                    };
                    slow.push((
                        counter,
                        scene,
                        (prepared - now).as_secs_f64() * 1000.,
                        frame_ms,
                    ));
                }
            }
            counter += 1;
            if frames.len() == opts.profile {
                measure(&mut frames);
                for (index, scene, update, frame) in slow {
                    eprintln!(
                        "frame {index} (phase {}) {scene}: input/update {update:.2} ms, render/present {:.2} ms",
                        index % 600,
                        frame - update
                    );
                }
                break Handoff::Exit;
            }
        }
    };
    input.stop_rumble();
    persist(&mut m, opts.save.as_deref());
    // Fields drop in reverse order: audio joins, then textures and shaders are
    // destroyed while the EGL context still exists, before the game runs.
    Ok(result)
}
fn main() -> Result<(), String> {
    let opts = Options::read()?;
    unsafe {
        libc::signal(libc::SIGTERM, quit as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, quit as *const () as libc::sighandler_t);
    }
    let mut failed = false;
    while !QUIT.load(Ordering::Relaxed) {
        match session(&opts, failed)? {
            Handoff::Exit => break,
            Handoff::Secondary {
                id,
                platform,
                choice,
            } => {
                if QUIT.load(Ordering::Relaxed) {
                    break;
                }
                let started = Instant::now();
                failed = Host::run_secondary(&id, platform, choice)
                    .map_err(|e| eprintln!("Secondary launch: {e}"))
                    .is_err();
                if !failed && let Some(dir) = opts.save.as_deref() {
                    let mut prefs = Prefs::load(dir);
                    if prefs
                        .journal
                        .finish(Some((&id, started.elapsed().as_secs())), journal::now())
                        && let Err(e) = prefs.save(dir)
                    {
                        eprintln!("Play history: {e}");
                    }
                }
            }
        }
    }
    Ok(())
}
