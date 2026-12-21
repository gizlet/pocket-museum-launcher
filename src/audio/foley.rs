//! Short physical gestures, rendered once on the audio worker.
use super::{Clip, RATE, Shell, TAU};

// Two damped, inharmonic modes give each shell a body and an edge. The
// spring in the front loader rings briefly after the plastic stops moving.
fn knock(shell: Shell, t: f32) -> f32 {
    let mode = |hz, decay| ring(t, hz, decay);
    match shell {
        Shell::Fc => 0.105 * mode(281., 81.) + 0.064 * mode(728., 121.),
        Shell::Nes => {
            0.068 * mode(396., 95.)
                + 0.052 * mode(1375., 126.)
                + 0.048 * ring(t - 0.012, 1930., 72.)
        }
        Shell::Gb => 0.082 * mode(891., 188.) + 0.070 * mode(2305., 258.),
        Shell::Gbc => {
            0.076 * mode(725., 155.)
                + 0.052 * mode(1787., 161.)
                + 0.056 * ring(t - 0.020, 1183., 146.)
        }
        Shell::Gba => 0.103 * mode(563., 206.) + 0.069 * mode(1535., 290.),
        Shell::Snes => {
            0.092 * mode(330., 88.)
                + 0.056 * mode(985., 142.)
                + 0.044 * ring(t - 0.015, 1540., 112.)
        }
        Shell::Pce => 0.072 * mode(1180., 265.) + 0.068 * mode(2940., 340.),
        Shell::Wswan => {
            0.088 * mode(648., 176.)
                + 0.054 * mode(1990., 230.)
                + 0.048 * ring(t - 0.014, 1410., 165.)
        }
    }
}

fn ring(t: f32, hz: f32, decay: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    (t * TAU * hz).sin() * (-t * decay).exp()
}

// The two recorded attacks are 393 ms apart. Resample about their peaks
// so even a heavier, lower pitched shell seats at 61% of the 640 ms shot.
pub(super) fn snap(shell: Shell, latch: &[f32]) -> Clip {
    let (pitch, rebound, strength) = match shell {
        Shell::Fc => (0.82, 0.039, 0.17),
        Shell::Nes => (0.94, 0.046, 0.24),
        Shell::Gb => (1.22, 0.036, 0.14),
        Shell::Gbc => (1.11, 0.042, 0.18),
        Shell::Gba => (1.04, 0.033, 0.14),
        Shell::Snes => (0.87, 0.044, 0.21),
        Shell::Pce => (1.31, 0.029, 0.11),
        Shell::Wswan => (1.16, 0.031, 0.16),
    };
    let read = |time: f32| {
        let pos = time.max(0.) * RATE as f32;
        let i = pos as usize;
        match latch.get(i..i + 2) {
            Some([a, b]) => a + (b - a) * pos.fract(),
            _ => 0.,
        }
    };
    Clip::synth(0.080, |t| {
        let hit = t - 0.0262;
        let front = 0.37 * read(0.0262 + pitch * hit);
        let back = strength * read(0.419 + pitch * (t - rebound));
        let envelope = (t / 0.002).min(1.) * ((0.0799 - t) / 0.018).clamp(0., 1.);
        (front + back + knock(shell, hit)) * envelope
    })
}

// Filtered, repeatable friction. The difference of two low passes removes
// DC and keeps the fine paper grain out of the top end of the spectrum.
fn grain(mut seed: u32, cutoff: f32) -> impl FnMut() -> f32 {
    let (mut fast, mut slow) = (0., 0.);
    move || {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let white = seed as i32 as f32 / i32::MAX as f32;
        fast += cutoff * (white - fast);
        slow += 0.065 * (fast - slow);
        fast - slow
    }
}

fn stroke(t: f32, duration: f32) -> f32 {
    if !(0.0..duration).contains(&t) {
        return 0.0;
    }
    let bell = (t * (TAU * 0.5 / duration)).sin();
    bell * bell
}

pub(super) fn unbox() -> Clip {
    // Tab flex, the clasp coming loose, then the lid folding on its crease.
    let mut paper = grain(29, 0.28);
    Clip::synth(0.256, |t| {
        let bend = stroke(t, 0.067) + 0.78 * stroke(t - 0.051, 0.174);
        let fibers = 0.8 + 0.2 * (TAU * t * (27. + 155. * t)).sin();
        let tab = t - 0.041;
        paper() * (0.112 * bend * fibers + 0.22 * stroke(tab + 0.004, 0.012))
            + 0.102 * ring(tab, 352., 85.)
            + 0.068 * ring(tab, 947., 182.)
            + 0.054 * ring(t - 0.176, 241., 88.)
    })
}

pub(super) fn lift(shell: Shell) -> Clip {
    // A larger tray drags longer before the lip releases the cartridge.
    let release = match shell {
        Shell::Fc => 0.139,
        Shell::Nes => 0.156,
        Shell::Gb => 0.121,
        Shell::Gbc => 0.127,
        Shell::Gba => 0.102,
        Shell::Snes => 0.149,
        Shell::Pce => 0.095,
        Shell::Wswan => 0.112,
    };
    let mut slide = grain(47, 0.37);
    Clip::synth(0.224, |t| {
        let slip = t - release;
        let drag = stroke(t, release * 1.15) * (0.077 + 0.022 * (TAU * t * (36. + t * 89.)).sin());
        slide() * (drag + 0.19 * stroke(slip + 0.003, 0.009)) + 0.88 * knock(shell, slip)
    })
}

pub(super) fn page() -> Clip {
    let mut paper = grain(53, 0.49);
    Clip::synth(0.147, |t| {
        let flutter = stroke(t, 0.076) + 0.64 * stroke(t - 0.052, 0.084);
        0.067 * paper() * flutter + 0.031 * ring(t - 0.094, 481., 145.)
    })
}
