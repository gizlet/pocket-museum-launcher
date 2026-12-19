//! All decoding, device transitions and streaming run off the render thread.
//! Runtime 1 owns the app socket. Only the window thread reads its cached flag.
use raylib_sys as rl;
use std::cell::Cell;
use std::f32::consts::TAU;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub enum Cue {
    Tick,
    Hall,
    Snap,
    Bloom,
    Back,
    Detent,
    Favorite,
}

const CUES: [Cue; 7] = [
    Cue::Tick,
    Cue::Hall,
    Cue::Snap,
    Cue::Bloom,
    Cue::Back,
    Cue::Detent,
    Cue::Favorite,
];

impl Cue {
    fn interval(self) -> Duration {
        Duration::from_millis(match self {
            Self::Tick => 68,
            Self::Hall => 180,
            Self::Detent => 52,
            _ => 0,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Mix {
    music: f32,
    effects: bool,
}

impl Mix {
    const INITIAL: Self = Self {
        music: 0.0,
        effects: true,
    };

    fn foreground(self, other_audio: bool) -> Self {
        Self {
            music: if other_audio { 0.0 } else { self.music },
            ..self
        }
    }
}

enum Command {
    Mix(Mix),
    Play(Cue),
    Quit,
}

pub struct Audio {
    worker: Option<(Sender<Command>, JoinHandle<()>)>,
    requested: Cell<Mix>,
    other_audio: Cell<bool>,
    last: [Cell<Option<Instant>>; CUES.len()],
}

impl Audio {
    pub fn new(assets: &Path, silent: bool) -> Self {
        let worker = if silent {
            None
        } else {
            let dir = assets.join("audio");
            let (tx, rx) = mpsc::channel();
            thread::Builder::new()
                .name("museum-audio".into())
                .spawn(move || run(&dir, rx))
                .ok()
                .map(|handle| (tx, handle))
        };
        Self {
            other_audio: Cell::new(worker.is_some() && other_audio_playing()),
            worker,
            requested: Cell::new(Mix::INITIAL),
            last: Default::default(),
        }
    }

    /// Called on the window thread, including when gallery controls are idle.
    pub fn poll(&self) {
        if self.worker.is_some() {
            let other = other_audio_playing();
            if self.other_audio.replace(other) != other {
                self.update_mix();
            }
        }
    }

    pub fn mix(&self, music: f32, effects: bool) {
        let music = if music.is_finite() {
            music.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mix = Mix { music, effects };
        if self.requested.replace(mix) != mix {
            self.update_mix();
        }
    }

    fn update_mix(&self) {
        if let Some((tx, _)) = &self.worker {
            let mix = self.requested.get().foreground(self.other_audio.get());
            let _ = tx.send(Command::Mix(mix));
        }
    }

    pub fn play(&self, cue: Cue) {
        if let Some((tx, _)) = &self.worker
            && self.requested.get().effects
            && self.accept(cue, Instant::now())
        {
            let _ = tx.send(Command::Play(cue));
        }
    }

    // A fast turn must never suppress the following snap or back gesture.
    fn accept(&self, cue: Cue, now: Instant) -> bool {
        let when = &self.last[cue as usize];
        if when
            .get()
            .is_some_and(|t| now.duration_since(t) < cue.interval())
        {
            return false;
        }
        when.set(Some(now));
        true
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Some((tx, worker)) = self.worker.take() {
            let _ = tx.send(Command::Quit);
            let _ = worker.join();
        }
    }
}

#[cfg(target_os = "linux")]
fn other_audio_playing() -> bool {
    use std::ffi::{c_char, c_void};
    use std::sync::OnceLock;
    #[link(name = "dl")]
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    type Query = unsafe extern "C" fn() -> bool;
    static QUERY: OnceLock<Option<Query>> = OnceLock::new();
    // Runtime 1 reads `other-audio on/off` from /run/gizlet/app.sock during
    // PollInputEvents. Older runtimes have no such symbol. RTLD_DEFAULT on
    // Linux is NULL. The signature is from the runtime's gizlet_app.h.
    let query = QUERY.get_or_init(|| unsafe {
        let ptr = dlsym(std::ptr::null_mut(), c"GizletIsOtherAudioPlaying".as_ptr());
        (!ptr.is_null()).then(|| std::mem::transmute::<*mut c_void, Query>(ptr))
    });
    query.is_some_and(|f| unsafe { f() })
}

#[cfg(not(target_os = "linux"))]
fn other_audio_playing() -> bool {
    false
}

const RATE: u32 = 44_100;

struct Clip {
    samples: Vec<f32>,
    rate: u32,
}

impl Clip {
    fn prepare(dir: &Path, cue: Cue) -> Self {
        // Tune the sustained tones to the D-major score. Keep both distinct
        // contacts of the cartridge latch. Shorten the held shelf note so
        // repeated navigation sounds like separate, lightly damped taps.
        let (file, pitch, length, gain) = match cue {
            Cue::Tick => ("sfx_shelf_tick.mp3", 880.0 / 905.0, 0.086, 0.40),
            Cue::Hall => ("sfx_hall_chime.mp3", 440.0 / 415.0, 1.20, 0.21),
            Cue::Snap => ("sfx_cart_insert.mp3", 1.0, 0.62, 0.39),
            Cue::Bloom => ("sfx_theater_bloom.mp3", 1174.66 / 1400.0, 1.58, 0.25),
            Cue::Back => ("sfx_tray_back.mp3", 1.0, 0.14, 0.29),
            Cue::Detent => return Self::synth(0.064, detent),
            Cue::Favorite => return Self::synth(0.38, favorite),
        };
        let rate = (RATE as f32 * pitch).round() as u32;
        let mut samples = decode(&dir.join(file), 1);
        if matches!(cue, Cue::Snap) && samples.len() > 16_000 {
            // Remove the quiet middle so even the 180 ms reduced-motion
            // handoff includes the second contact at 140 ms.
            samples.drain(4_000..16_000);
        }
        samples.truncate((length * rate as f32) as usize);
        let last = samples.len().saturating_sub(1);
        for (i, sample) in samples.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let attack = (t / 0.002).min(1.0);
            let release = ((last - i) as f32 / (rate as f32 * 0.018)).min(1.0);
            let damping = match cue {
                Cue::Tick => (-48.0 * t).exp(),
                Cue::Hall => (-3.1 * t).exp(),
                Cue::Bloom => 0.16 + 0.84 * (-15.0 * t).exp(),
                _ => 1.0,
            };
            *sample *= gain * attack * release * damping;
        }
        Self { samples, rate }
    }

    fn synth(length: f32, tone: fn(f32) -> f32) -> Self {
        let samples = (0..(length * RATE as f32) as usize)
            .map(|i| tone(i as f32 / RATE as f32))
            .collect();
        Self {
            samples,
            rate: RATE,
        }
    }

    fn sound(&self) -> Option<rl::Sound> {
        if self.samples.is_empty() {
            return None;
        }
        let wave = rl::Wave {
            frameCount: self.samples.len() as u32,
            sampleRate: self.rate,
            sampleSize: 32,
            channels: 1,
            data: self.samples.as_ptr().cast_mut().cast(),
        };
        // LoadSoundFromWave reads these floats into a new device-owned buffer.
        unsafe {
            let sound = rl::LoadSoundFromWave(wave);
            if rl::IsSoundValid(sound) {
                Some(sound)
            } else {
                rl::UnloadSound(sound);
                None
            }
        }
    }
}

fn decode(file: &Path, channels: u32) -> Vec<f32> {
    let Ok(bytes) = std::fs::read(file) else {
        return Vec::new();
    };
    if bytes.is_empty() {
        return Vec::new();
    }
    // raylib's MP3 decoder returns interleaved 32-bit floats. Copy before
    // releasing the wave so the worker can reuse them after an idle close.
    unsafe {
        let wave = rl::LoadWaveFromMemory(c".mp3".as_ptr(), bytes.as_ptr(), bytes.len() as i32);
        let samples = if rl::IsWaveValid(wave)
            && wave.sampleSize == 32
            && wave.channels == channels
            && wave.sampleRate == RATE
        {
            let count = wave.frameCount as usize * channels as usize;
            std::slice::from_raw_parts(wave.data.cast::<f32>(), count).to_vec()
        } else {
            Vec::new()
        };
        rl::UnloadWave(wave);
        samples
    }
}

fn detent(t: f32) -> f32 {
    // A triangle falling from 1380 Hz towards 360 Hz, with a short wooden decay.
    let phase = 360.0 * t + 10.2 * (1.0 - (-100.0 * t).exp());
    let triangle = 1.0 - 4.0 * ((phase + 0.25).fract() - 0.5).abs();
    triangle * 0.084 * (-117.0 * t).exp()
}

fn favorite(t: f32) -> f32 {
    let bell = |t: f32, hz: f32| {
        let t = t.max(0.0);
        let phase = TAU * hz * t;
        let tone = phase.sin() + 0.18 * (phase * 2.01).sin() * (-28.0 * t).exp();
        tone * (1.0 - (-700.0 * t).exp()) * (-22.0 * t).exp()
    };
    0.110 * bell(t, 587.33) + 0.092 * bell(t - 0.074, 880.0)
}

fn ramp(current: f32, target: f32, elapsed: Duration) -> f32 {
    let tau = if target == 0.0 {
        0.040
    } else if target < current {
        0.075
    } else {
        0.120
    };
    let next = target + (current - target) * (-elapsed.as_secs_f32() / tau).exp();
    if (next - target).abs() < 0.0005 {
        target
    } else {
        next
    }
}

const IDLE: Duration = Duration::from_millis(600);
const MUSIC_GAIN: f32 = 0.55;

struct Device<'a> {
    // LoadMusicStreamFromMemory borrows this data until UnloadMusicStream.
    _bytes: &'a [u8],
    music: Option<rl::Music>,
    sounds: [Option<rl::Sound>; CUES.len()],
    owned: bool,
    gain: f32,
    target: f32,
    updated: Instant,
    quiet_at: Instant,
}

impl<'a> Device<'a> {
    fn open(bytes: &'a [u8], clips: &[Clip; CUES.len()]) -> Option<Self> {
        // Opening ALSA can take several frames. Only the audio worker does this.
        let owned = unsafe { !rl::IsAudioDeviceReady() };
        if owned {
            unsafe { rl::InitAudioDevice() };
            if !unsafe { rl::IsAudioDeviceReady() } {
                return None;
            }
        }
        let music = if bytes.is_empty() {
            None
        } else {
            unsafe {
                let stream = rl::LoadMusicStreamFromMemory(
                    c".mp3".as_ptr(),
                    bytes.as_ptr(),
                    bytes.len() as i32,
                );
                if rl::IsMusicValid(stream) && rl::IsAudioStreamValid(stream.stream) {
                    Some(stream)
                } else {
                    rl::UnloadMusicStream(stream);
                    None
                }
            }
        };
        let sounds = clips.each_ref().map(Clip::sound);
        let now = Instant::now();
        Some(Self {
            _bytes: bytes,
            owned,
            music,
            sounds,
            gain: 0.0,
            target: 0.0,
            updated: now,
            quiet_at: now,
        })
    }

    fn play(&mut self, cue: Cue) {
        if let Some(sound) = self.sounds[cue as usize] {
            unsafe { rl::PlaySound(sound) };
            let duration =
                Duration::from_secs_f64(sound.frameCount as f64 / sound.stream.sampleRate as f64);
            self.quiet_at = self.quiet_at.max(Instant::now() + duration);
        }
    }

    fn stop_effects(&mut self) {
        for &sound in self.sounds.iter().flatten() {
            unsafe { rl::StopSound(sound) };
        }
        self.quiet_at = Instant::now();
    }

    fn tick(&mut self, music: f32) -> Duration {
        let now = Instant::now();
        // A new target starts its ramp now. Never count a preceding idle
        // interval as elapsed fade time or the first sample will jump.
        let target = MUSIC_GAIN * music;
        let elapsed = if target == self.target {
            now.duration_since(self.updated)
        } else {
            Duration::ZERO
        };
        self.updated = now;
        self.target = target;
        if let Some(stream) = self.music
            && (target > 0.0 || self.gain > 0.0)
        {
            let next = ramp(self.gain, target, elapsed.min(Duration::from_millis(40)));
            unsafe {
                if self.gain != next {
                    rl::SetMusicVolume(stream, next);
                }
                if next > 0.0 {
                    if self.gain == 0.0 {
                        rl::PlayMusicStream(stream);
                    }
                    rl::UpdateMusicStream(stream);
                } else if self.gain > 0.0 {
                    rl::StopMusicStream(stream);
                }
            }
            self.gain = next;
            self.quiet_at = self.quiet_at.max(now);
            return Duration::from_millis(if next == target { 40 } else { 8 });
        }
        (self.quiet_at + IDLE).saturating_duration_since(now)
    }
}

impl Drop for Device<'_> {
    fn drop(&mut self) {
        unsafe {
            if let Some(stream) = self.music {
                rl::UnloadMusicStream(stream);
            }
            for &sound in self.sounds.iter().flatten() {
                rl::UnloadSound(sound);
            }
            if self.owned {
                rl::CloseAudioDevice();
            }
        }
    }
}

fn run(dir: &Path, rx: Receiver<Command>) {
    let clips = CUES.map(|cue| Clip::prepare(dir, cue));
    let score = std::fs::read(dir.join("bgm_museum_loop.mp3")).unwrap_or_default();
    let mut device: Option<Device<'_>> = None;
    let mut mix = Mix::INITIAL;
    let mut retry = Instant::now();
    let mut wait = None;
    let mut play = [false; CUES.len()];
    loop {
        let first = match wait {
            None => match rx.recv() {
                Ok(cmd) => Some(cmd),
                Err(_) => return,
            },
            Some(delay) => match rx.recv_timeout(delay) {
                Ok(cmd) => Some(cmd),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
        };
        for cmd in first.into_iter().chain(rx.try_iter()) {
            match cmd {
                Command::Quit => return,
                Command::Mix(new) => {
                    if !new.effects && mix.effects {
                        play.fill(false);
                        if let Some(output) = &mut device {
                            output.stop_effects();
                        }
                    }
                    mix = new;
                }
                Command::Play(cue) => play[cue as usize] = mix.effects,
            }
        }
        let wants_music = mix.music > 0.0 && !score.is_empty();
        if let Some(output) = &mut device {
            for cue in CUES {
                if std::mem::take(&mut play[cue as usize]) {
                    output.play(cue);
                }
            }
            let delay = output.tick(mix.music);
            if delay.is_zero() {
                device = None;
                wait = None;
            } else {
                wait = Some(delay);
            }
        } else if (wants_music || play.contains(&true)) && Instant::now() >= retry {
            device = Device::open(&score, &clips);
            if device.is_none() {
                retry = Instant::now() + Duration::from_secs(2);
                play.fill(false);
            }
            // Pick up changes (especially Quit and other-audio) that arrived
            // while the device was opening before starting any playback.
            wait = Some(Duration::ZERO);
        } else {
            play.fill(false);
            wait = wants_music.then(|| retry.saturating_duration_since(Instant::now()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_audio_only_mutes_the_score_and_keeps_live_preferences() {
        let audio = Audio::new(Path::new(""), true);
        assert!(audio.worker.is_none());
        audio.mix(0.8, true);
        let muted = audio.requested.get().foreground(true);
        assert_eq!(muted.music, 0.0);
        assert!(muted.effects);
        audio.mix(0.2, false);
        let restored = audio.requested.get().foreground(false);
        assert_eq!(restored.music, 0.2);
        assert!(!restored.effects);
    }

    #[test]
    fn turning_does_not_swallow_other_gestures() {
        let audio = Audio::new(Path::new(""), true);
        let t = Instant::now();
        assert!(audio.accept(Cue::Detent, t));
        assert!(!audio.accept(Cue::Detent, t + Duration::from_millis(20)));
        assert!(audio.accept(Cue::Snap, t + Duration::from_millis(21)));
        assert!(audio.accept(Cue::Detent, t + Duration::from_millis(55)));
        assert!(audio.accept(Cue::Tick, t));
        assert!(!audio.accept(Cue::Tick, t + Duration::from_millis(50)));
        assert!(audio.accept(Cue::Back, t + Duration::from_millis(51)));
    }

    #[test]
    fn fades_are_time_based_and_quiet_by_handoff() {
        let ms = Duration::from_millis;
        let single = ramp(0.0, MUSIC_GAIN, ms(80));
        let mut gain = 0.0;
        for _ in 0..10 {
            gain = ramp(gain, MUSIC_GAIN, ms(8));
        }
        assert!((single - gain).abs() < 1e-6);
        let duck = ramp(gain, 0.1, ms(40));
        assert!(0.1 < duck && duck < gain);
        assert!(ramp(MUSIC_GAIN, 0.0, ms(180)) < 0.007);
        assert_eq!(ramp(MUSIC_GAIN, 0.0, ms(460)), 0.0);
    }

    #[test]
    fn bundled_audio_decodes_without_hardware_and_leaves_headroom() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio");
        let peak = |samples: &[f32]| samples.iter().map(|v| v.abs()).fold(0.0, f32::max);
        let score = decode(&dir.join("bgm_museum_loop.mp3"), 2);
        assert_eq!(score.len(), 48 * RATE as usize * 2);
        for channel in 0..2 {
            assert!((score[channel] - score[score.len() - 2 + channel]).abs() < 0.02);
        }
        let bed = peak(&score) * MUSIC_GAIN;
        for cue in CUES {
            let clip = Clip::prepare(&dir, cue);
            let loudest = peak(&clip.samples);
            assert!(
                loudest > 0.03 && loudest + bed < 1.0,
                "{cue:?} peak {loudest}"
            );
            assert!(clip.samples[0].abs() < 0.001);
            assert!(clip.samples.last().unwrap().abs() < 0.001);
            if matches!(cue, Cue::Snap) {
                let latch = &clip.samples[RATE as usize / 10..RATE as usize * 18 / 100];
                assert!(peak(latch) > 0.2);
            }
        }
    }
}
