//! All decoding, device transitions and streaming run off the render thread.
//! Runtime 1 owns the app socket. Only the window thread reads its cached flag.
#[cfg(test)]
mod export;
mod foley;
mod score;

use crate::catalog::Platform;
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
    QuickLatch,
    Unbox,
    Lift,
    Page,
}

const CUES: [Cue; 11] = [
    Cue::Tick,
    Cue::Hall,
    Cue::Snap,
    Cue::Bloom,
    Cue::Back,
    Cue::Detent,
    Cue::Favorite,
    Cue::QuickLatch,
    Cue::Unbox,
    Cue::Lift,
    Cue::Page,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shell {
    Fc,
    Nes,
    Gb,
    Gbc,
    Gba,
    Snes,
    Pce,
    Wswan,
}

const SHELLS: [Shell; 8] = [
    Shell::Fc,
    Shell::Nes,
    Shell::Gb,
    Shell::Gbc,
    Shell::Gba,
    Shell::Snes,
    Shell::Pce,
    Shell::Wswan,
];

impl Cue {
    fn interval(self) -> Duration {
        Duration::from_millis(match self {
            Self::Tick => 68,
            Self::Hall => 180,
            Self::Detent => 52,
            Self::Page => 147,
            _ => 0,
        })
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Mix {
    music: f32,
    effects: bool,
    shell: Shell,
}

impl Mix {
    const INITIAL: Self = Self {
        music: 0.0,
        effects: true,
        shell: Shell::Fc,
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

    /// Selecting a cartridge changes the next gesture and score phrase silently.
    pub fn platform(&self, platform: Platform, nes: bool) {
        let shell = match platform {
            Platform::Nes if nes => Shell::Nes,
            Platform::Nes => Shell::Fc,
            Platform::Gb => Shell::Gb,
            Platform::Gbc => Shell::Gbc,
            Platform::Gba => Shell::Gba,
            Platform::Snes => Shell::Snes,
            Platform::Pce => Shell::Pce,
            Platform::Wswan => Shell::Wswan,
        };
        let mix = self.requested.get();
        if shell != mix.shell {
            self.requested.set(Mix { shell, ..mix });
            self.update_mix();
        }
    }

    pub fn mix(&self, music: f32, effects: bool) {
        let music = if music.is_finite() {
            music.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let mix = Mix {
            music,
            effects,
            ..self.requested.get()
        };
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

// Each shared cue has just one PCM buffer, both here and in the device.
enum Voices<T> {
    Shared(T),
    PerShell([T; SHELLS.len()]),
}

impl<T> Voices<T> {
    fn get(&self, shell: Shell) -> &T {
        match self {
            Self::Shared(one) => one,
            Self::PerShell(all) => &all[shell as usize],
        }
    }

    fn all(&self) -> &[T] {
        match self {
            Self::Shared(one) => std::slice::from_ref(one),
            Self::PerShell(all) => all,
        }
    }
}

struct Bank<T> {
    effects: [Voices<T>; CUES.len()],
    phrases: [T; SHELLS.len()],
}

impl Bank<Clip> {
    fn load(dir: &Path) -> Self {
        use Voices::{PerShell, Shared};
        let source = |name: &str| decode(&dir.join(name), 1);
        let latch = source("sfx_cart_insert.mp3");
        let power = source("sfx_theater_bloom.mp3");
        let chime = source("sfx_hall_chime.mp3");

        // Tune the sustained tones to the D-major score. The power chord
        // starts at 66%, with enough room for its tail before handoff.
        let power_pitch = 1174.66 / 1400.0;
        let effects = CUES.map(|cue| match cue {
            Cue::Tick => Shared(Clip::shape(
                &source("sfx_shelf_tick.mp3"),
                880.0 / 905.0,
                0.063,
                0.30,
                60.0,
            )),
            Cue::Hall => PerShell(SHELLS.map(|shell| score::hall(shell, &chime))),
            Cue::Snap => PerShell(SHELLS.map(|shell| foley::snap(shell, &latch))),
            Cue::Bloom => PerShell(SHELLS.map(|shell| score::bloom(shell, &power, power_pitch))),
            Cue::Back => Shared(Clip::shape(
                &source("sfx_tray_back.mp3"),
                1.0,
                0.14,
                0.29,
                0.0,
            )),
            Cue::Detent => Shared(Clip::synth(0.064, detent)),
            Cue::Favorite => Shared(Clip::synth(0.38, favorite)),
            Cue::Unbox => Shared(foley::unbox()),
            Cue::Lift => PerShell(SHELLS.map(foley::lift)),
            Cue::Page => Shared(foley::page()),
            Cue::QuickLatch => {
                // In the 180 ms transition, both cues can share a video frame.
                // Mix them at the same sample rate so the click always leads.
                let attack = latch.get((RATE / 50) as usize..).unwrap_or_default();
                let mut folded = attack
                    .iter()
                    .take((RATE / 20) as usize)
                    .copied()
                    .collect::<Vec<_>>();
                let spring = attack.iter().skip((RATE * 380 / 1000) as usize);
                for (sample, rebound) in folded.iter_mut().zip(spring) {
                    *sample += 0.48 * *rebound;
                }
                // At 22 fps only four complete 10 ms mixer blocks may fit.
                let mut click = Clip::shape(&folded, power_pitch, 0.039, 0.34, 0.0);
                let chime = Clip::shape(&power, power_pitch, 0.024, 0.215, 52.0);
                let delay = (click.rate * 15 / 1000) as usize;
                for (sample, note) in click.samples.iter_mut().skip(delay).zip(chime.samples) {
                    *sample += note;
                }
                Shared(click)
            }
        });
        Self {
            effects,
            phrases: SHELLS.map(score::phrase),
        }
    }

    fn upload(&self) -> Bank<Option<rl::Sound>> {
        Bank {
            effects: self.effects.each_ref().map(|voices| match voices {
                Voices::Shared(clip) => Voices::Shared(clip.sound()),
                Voices::PerShell(all) => Voices::PerShell(all.each_ref().map(Clip::sound)),
            }),
            phrases: self.phrases.each_ref().map(Clip::sound),
        }
    }
}

impl Clip {
    fn shape(source: &[f32], pitch: f32, length: f32, gain: f32, decay: f32) -> Self {
        let rate = (RATE as f32 * pitch).round() as u32;
        let count = (length * rate as f32) as usize;
        let mut samples = source[..count.min(source.len())].to_vec();
        let last = samples.len().saturating_sub(1);
        for (i, sample) in samples.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let attack = (t / 0.002).min(1.0);
            let release = ((last - i) as f32 / (rate as f32 * 0.018)).min(1.0);
            *sample *= gain * attack * release * (-decay * t).exp();
        }
        Self { samples, rate }
    }

    fn synth(length: f32, mut tone: impl FnMut(f32) -> f32) -> Self {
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
    sounds: Bank<Option<rl::Sound>>,
    phrase: Option<(usize, rl::Sound)>,
    owned: bool,
    gain: f32,
    target: f32,
    updated: Instant,
    quiet_at: Instant,
}

impl<'a> Device<'a> {
    fn open(bytes: &'a [u8], clips: &Bank<Clip>) -> Option<Self> {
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
        let sounds = clips.upload();
        let now = Instant::now();
        Some(Self {
            _bytes: bytes,
            owned,
            music,
            sounds,
            phrase: None,
            gain: 0.0,
            target: 0.0,
            updated: now,
            quiet_at: now,
        })
    }

    fn play(&mut self, cue: Cue, shell: Shell) {
        if let Some(sound) = *self.sounds.effects[cue as usize].get(shell) {
            unsafe { rl::PlaySound(sound) };
            let duration =
                Duration::from_secs_f64(sound.frameCount as f64 / sound.stream.sampleRate as f64);
            self.quiet_at = self.quiet_at.max(Instant::now() + duration);
        }
    }

    fn stop_effects(&mut self) {
        for &sound in self.sounds.effects.iter().flat_map(Voices::all).flatten() {
            unsafe { rl::StopSound(sound) };
        }
        self.quiet_at = Instant::now();
    }

    // Phrases follow the music bus, independent of UI effects. A selection
    // change only affects the next note, even while a button is held down.
    fn score_phrase(&mut self, stream: rl::Music, shell: Shell, gain: f32) {
        if gain == 0.0 {
            if let Some((_, sound)) = self.phrase.take() {
                unsafe { rl::StopSound(sound) };
            }
            return;
        }
        let seconds = unsafe { rl::GetMusicTimePlayed(stream) };
        if self.target > 0.0
            && let Some((index, pitch)) = score::due(seconds, self.phrase.map(|(i, _)| i))
            && let Some(sound) = self.sounds.phrases[shell as usize]
        {
            unsafe {
                rl::SetSoundPitch(sound, pitch);
                rl::SetSoundVolume(sound, gain);
                rl::PlaySound(sound);
            }
            self.phrase = Some((index, sound));
        } else if self.gain != gain
            && let Some((_, sound)) = self.phrase
        {
            unsafe { rl::SetSoundVolume(sound, gain) };
        }
    }

    fn tick(&mut self, mix: Mix) -> Duration {
        let now = Instant::now();
        // A new target starts its ramp now. Never count a preceding idle
        // interval as elapsed fade time or the first sample will jump.
        let target = MUSIC_GAIN * mix.music;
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
            self.score_phrase(stream, mix.shell, next);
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
            for &sound in self
                .sounds
                .effects
                .iter()
                .flat_map(Voices::all)
                .chain(&self.sounds.phrases)
                .flatten()
            {
                rl::UnloadSound(sound);
            }
            if self.owned {
                rl::CloseAudioDevice();
            }
        }
    }
}

fn run(dir: &Path, rx: Receiver<Command>) {
    let clips = Bank::load(dir);
    let score = std::fs::read(dir.join("bgm_museum_loop.mp3")).unwrap_or_default();
    let mut device: Option<Device<'_>> = None;
    let mut mix = Mix::INITIAL;
    let mut retry = Instant::now();
    let mut wait = None;
    let mut play = [None; CUES.len()];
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
                        play.fill(None);
                        if let Some(output) = &mut device {
                            output.stop_effects();
                        }
                    }
                    mix = new;
                }
                Command::Play(cue) => play[cue as usize] = mix.effects.then_some(mix.shell),
            }
        }
        let wants_music = mix.music > 0.0 && !score.is_empty();
        if let Some(output) = &mut device {
            for cue in CUES {
                if let Some(shell) = play[cue as usize].take() {
                    output.play(cue, shell);
                }
            }
            let delay = output.tick(mix);
            if delay.is_zero() {
                device = None;
                wait = None;
            } else {
                wait = Some(delay);
            }
        } else if (wants_music || play.iter().any(Option::is_some)) && Instant::now() >= retry {
            device = Device::open(&score, &clips);
            if device.is_none() {
                retry = Instant::now() + Duration::from_secs(2);
                play.fill(None);
            }
            // Pick up changes (especially Quit and other-audio) that arrived
            // while the device was opening before starting any playback.
            wait = Some(Duration::ZERO);
        } else {
            play.fill(None);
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
    fn platform_changes_are_silent_and_only_sent_once() {
        let mut audio = Audio::new(Path::new(""), true);
        let (tx, rx) = mpsc::channel();
        audio.worker = Some((tx, thread::spawn(|| {})));
        audio.mix(0.4, false);
        audio.other_audio.set(true);
        for (platform, nes, shell) in [
            (Platform::Nes, true, Shell::Nes),
            (Platform::Gb, true, Shell::Gb),
            (Platform::Gbc, false, Shell::Gbc),
            (Platform::Gba, true, Shell::Gba),
            (Platform::Snes, false, Shell::Snes),
            (Platform::Pce, false, Shell::Pce),
            (Platform::Wswan, false, Shell::Wswan),
            (Platform::Nes, false, Shell::Fc),
        ] {
            for _ in 0..60 {
                audio.platform(platform, nes);
                audio.mix(0.4, false);
                audio.play(Cue::Lift);
            }
            assert_eq!(audio.requested.get().shell, shell);
        }
        let updates = rx
            .try_iter()
            .map(|cmd| {
                let Command::Mix(mix) = cmd else {
                    panic!("unexpected playback")
                };
                assert!(!mix.effects);
                (mix.shell, mix.music)
            })
            .collect::<Vec<_>>();
        assert_eq!(
            updates,
            [
                (Shell::Fc, 0.4),
                (Shell::Nes, 0.),
                (Shell::Gb, 0.),
                (Shell::Gbc, 0.),
                (Shell::Gba, 0.),
                (Shell::Snes, 0.),
                (Shell::Pce, 0.),
                (Shell::Wswan, 0.),
                (Shell::Fc, 0.)
            ]
        );
    }

    #[test]
    fn score_follows_the_stream_once_per_change_through_wrap() {
        for step_ms in [8, 40] {
            let mut last = None;
            let mut count = 0;
            for tick in (0..96_000).step_by(step_ms) {
                let seconds = (tick % 48_000) as f32 * 0.001;
                if let Some((index, pitch)) = score::due(seconds, last) {
                    assert_eq!(index, count % score::CHANGES.len());
                    assert!((0.74..1.34).contains(&pitch));
                    last = Some(index);
                    count += 1;
                }
            }
            assert_eq!(count, score::CHANGES.len() * 2);
        }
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
    fn latch_lands_with_the_cartridge_and_chime_clears_handoff() {
        let bank = Bank::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio"));
        let clips = bank.effects.each_ref().map(|voices| voices.get(Shell::Fc));
        let peak_ms = |clip: &Clip| {
            let (frame, _) = clip
                .samples
                .iter()
                .enumerate()
                .max_by(|(_, a), (_, b)| a.abs().total_cmp(&b.abs()))
                .unwrap();
            frame as f32 * 1000.0 / clip.rate as f32
        };
        let length_ms = |clip: &Clip| clip.samples.len() as f32 * 1000.0 / clip.rate as f32;
        let snap = clips[Cue::Snap as usize];
        let quick = clips[Cue::QuickLatch as usize];
        assert!(peak_ms(clips[Cue::Tick as usize]) < 6.0);
        assert!(length_ms(clips[Cue::Unbox as usize]) < 302.0);
        assert!((30.0..60.0).contains(&peak_ms(clips[Cue::Unbox as usize])));
        // A closed box has 302 ms before the same lift as an open box.
        // The cartridge seats at 61% of either transition.
        for shell in SHELLS {
            let lift = bank.effects[Cue::Lift as usize].get(shell);
            assert!(length_ms(lift) < 258.0);
            assert!((90.0..175.0).contains(&peak_ms(lift)));
            let latch = bank.effects[Cue::Snap as usize].get(shell);
            assert!((640.0 * 0.57 + peak_ms(latch) - 640.0 * 0.61).abs() < 3.0);
        }
        assert!((180.0 * 0.57 + peak_ms(quick) - 180.0 * 0.61).abs() < 3.0);
        // Both the spring rebound and the short power chord must be audible.
        let peak_between = |clip: &Clip, start: u32, end: u32| {
            let frame = |ms| (ms * clip.rate / 1000) as usize;
            clip.samples[frame(start)..frame(end)]
                .iter()
                .map(|x| x.abs())
                .fold(0.0, f32::max)
        };
        assert!(peak_between(snap, 37, 41) > 0.1);
        assert!(peak_between(quick, 25, 31) > 0.04);
        // Test the actual gap between the trigger frame and handoff, including
        // the frame on which the reduced-motion UI first advances its clock.
        for fps in [20.0_f32, 22.0, 30.0, 60.0] {
            let window = |ms: f32, trigger: f32| {
                let frames = ms * fps / 1000.0;
                let ms = (frames.ceil() - (trigger * frames).ceil()) * 1000.0 / fps;
                (ms / 10.0).floor() * 10.0
            };
            for power in bank.effects[Cue::Bloom as usize].all() {
                assert!(length_ms(power) < window(640.0, 0.66));
            }
            assert!(length_ms(quick) < window(180.0, 0.57));
        }
    }

    #[test]
    fn shell_variations_survive_level_matching() {
        let bank = Bank::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio"));
        // Compare waveforms at the same playback rate, ignoring gain and polarity.
        let check = |clips: &[Clip]| {
            assert_eq!(clips.len(), SHELLS.len());
            let waves = clips.iter().map(export::render).collect::<Vec<_>>();
            let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
            for (i, a) in waves.iter().enumerate() {
                for (j, b) in waves[..i].iter().enumerate() {
                    let similarity = dot(a, b).abs() / (dot(a, a) * dot(b, b)).sqrt();
                    assert!(
                        similarity < 0.92,
                        "{:?} and {:?}: {similarity}",
                        SHELLS[i],
                        SHELLS[j]
                    );
                }
            }
        };
        for cue in [Cue::Snap, Cue::Lift, Cue::Hall, Cue::Bloom] {
            check(bank.effects[cue as usize].all());
        }
        check(&bank.phrases);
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
        let bank = Bank::load(&dir);
        let mut stem = 0.0_f32;
        for phrase in &bank.phrases {
            let level = peak(&phrase.samples);
            assert!((0.035..0.08).contains(&level));
            assert_eq!(phrase.samples[0], 0.0);
            assert_eq!(*phrase.samples.last().unwrap(), 0.0);
            stem = stem.max(level);
        }
        let bed = (peak(&score) + stem) * MUSIC_GAIN;
        for (cue, voices) in CUES.into_iter().zip(&bank.effects) {
            for clip in voices.all() {
                let loudest = peak(&clip.samples);
                assert!(clip.samples.iter().all(|sample| sample.is_finite()));
                match cue {
                    Cue::Tick | Cue::Page => assert!(loudest < 0.09),
                    Cue::Hall => assert!((0.095..0.18).contains(&loudest), "Hall peak {loudest}"),
                    Cue::Lift | Cue::Unbox => assert!(loudest < 0.28),
                    _ => {}
                }
                assert!(
                    loudest > 0.03 && loudest + bed < 1.0,
                    "{cue:?} peak {loudest}"
                );
                assert!(clip.samples[0].abs() < 0.001);
                assert!(clip.samples.last().unwrap().abs() < 0.001);
            }
        }
    }
}
