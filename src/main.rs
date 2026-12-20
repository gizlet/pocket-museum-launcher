mod audio;
mod catalog;
mod controls;
mod covers;
mod exhibit;
mod host;
mod insert;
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

struct Window;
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
        }
        Ok(Self)
    }
    fn size(&self) -> (i32, i32) {
        unsafe { (rl::GetScreenWidth().max(1), rl::GetScreenHeight().max(1)) }
    }
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe { rl::CloseWindow() }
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
        (
            "02-inspect",
            3,
            Theme::Night,
            View::Stage,
            false,
            true,
            3.91,
        ),
        ("03-box", 1, Theme::Ivory, View::Stage, true, false, 0.74),
        ("04-wall", 3, Theme::Walnut, View::Wall, false, false, 0.),
        (
            "05-catalog",
            7,
            Theme::Ivory,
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
        (
            "07-settings",
            0,
            Theme::Night,
            View::Stage,
            false,
            false,
            0.,
        ),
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
        m.menu = (name == "07-settings").then_some(0);
        m.screening = name == "08-theater";
        save(name, m)?;
    }
    if proof {
        m.parallax = false;
        save("flat", m)?;
        m.screening = false;
        for (i, p) in [0.0, 0.25, 0.47, 0.61, 0.71, 0.9].into_iter().enumerate() {
            m.launch = Some(p);
            save(&format!("insert-{i}"), m)?;
        }
        m.launch = None;
        m.prefs.still = true;
        m.source = Source::Library;
        m.games[0].availability = Availability::MissingRom;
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
        m.menu = Some(8);
        save("settings-full", m)?;
        m.menu = None;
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
    let prefs = Prefs {
        fav: [games[3].id.clone(), games[7].id.clone()].into(),
        ..Prefs::default()
    };
    Museum::new(games, prefs, Source::Tour, opts.zh, None)
}
fn library(opts: &Options, host: Option<&mut Host>, prefs: Prefs) -> Museum {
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
    Museum::new(games, prefs, source, opts.zh, host.returned_id())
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
        library(opts, host.as_mut(), prefs)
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
        let columns = if m.prefs.view == View::List {
            state::list_rows(w, h)
        } else {
            state::cols(w, h)
        };
        audio.poll();
        let frame = input.read((now - started).as_secs_f64());
        let mut press = pad.read(&frame, dt, (m.inspect || m.screening) && m.menu.is_none());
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
                315 | 375 | 435 => Some(Button::L2),
                438 => Some(Button::A),
                540 => Some(Button::B),
                _ if i % 7 == 0 && !m.inspect => Some(Button::Right),
                _ => None,
            };
            if m.inspect {
                press.orbit = (0.82, (i as f32 * 0.06).sin() * 0.72)
            }
        }
        if press.action.is_some() {
            save_wait = 0.9
        }
        let key = m.input(press, dt, columns);
        let time = m.tick(dt);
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
                            Ok(handoff) => break handoff,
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
                        library(opts, host.as_mut(), m.prefs)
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
                    let scene = if m.launch.is_some() {
                        "insertion"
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
                failed = Host::run_secondary(&id, platform, choice)
                    .map_err(|e| eprintln!("Secondary launch: {e}"))
                    .is_err();
            }
        }
    }
    Ok(())
}
