//! Small replies to Museum Lounge. The original stereo loop keeps streaming.
use super::{Clip, Shell, TAU};

const D: f32 = 293.665;
const A: f32 = 440.0;

// Roots of selected chords in the 48 s edit. Follow the stream clock so
// there is no drift across loops, stalls, or a pause for foreground audio.
pub(super) const CHANGES: &[(f32, f32)] = &[
    (1.388, D),
    (4.485, D),
    (7.582, 329.628),
    (10.679, 329.628),
    (13.775, D),
    (17.646, A / 2.),
    (19.969, 392.),
    (23.066, 329.628),
    (24.614, D),
    (27.711, 246.942),
    (30.808, D),
    (32.356, 392.),
    (35.453, 329.628),
    (38.550, D),
    (41.647, 329.628),
    (43.195, D),
    (46.292, 246.942),
];

pub(super) fn due(seconds: f32, previous: Option<usize>) -> Option<(usize, f32)> {
    // Allow for the 40 ms steady-state worker tick and the soft attack.
    CHANGES.iter().enumerate().find_map(|(index, &(at, root))| {
        (previous != Some(index) && (-0.024..0.055).contains(&(seconds - at)))
            .then_some((index, root / D))
    })
}

// Open fifths and octaves transpose over both major and minor chords. The
// hall bell, power chord and quieter score share a contour for each shell.
fn motif(shell: Shell, t: f32, speed: f32) -> f32 {
    let note = |offset: f32, hz: f32, decay: f32, partial: f32| {
        let age = t - offset / speed;
        if age <= 0.0 {
            return 0.0;
        }
        let phase = TAU * hz * age;
        let envelope = (-decay * speed * age).exp();
        let attack = (age * 95. * speed).min(1.);
        let overtone = (phase * partial).sin() * 0.23 * envelope;
        (phase.sin() + overtone) * envelope * attack
    };
    match shell {
        // Warm mallet, a higher spring echo, a short hollow pulse, playful
        // skip and return, then a close two-note voicing for the thin shell.
        Shell::Fc => note(0., D, 7., 2.) + 0.56 * note(0.122, A, 9., 2.),
        Shell::Nes => note(0., A, 8., 3.02) + 0.64 * note(0.145, 2. * D, 9., 3.02),
        Shell::Gb => note(0., 2. * D, 14., 3.) + 0.58 * note(0.092, A, 16., 3.),
        Shell::Gbc => {
            0.81 * note(0., A, 11., 2.)
                + 0.61 * note(0.086, 2. * A, 15., 2.)
                + 0.70 * note(0.193, 2. * D, 11., 2.)
        }
        Shell::Gba => 0.81 * note(0., 2. * D, 10., 2.) + 0.63 * note(0.032, D, 8., 3.),
        Shell::Snes => {
            0.78 * note(0., D, 8., 2.)
                + 0.56 * note(0.085, A, 10., 2.)
                + 0.62 * note(0.180, 2. * D, 9., 2.)
        }
        Shell::Pce => 0.78 * note(0., 2. * A, 16., 3.) + 0.56 * note(0.068, 2. * D, 14., 2.),
        Shell::Wswan => {
            0.78 * note(0., A, 12., 3.)
                + 0.54 * note(0.058, 2. * D, 14., 2.)
                + 0.64 * note(0.158, A, 11., 2.)
        }
    }
}

pub(super) fn phrase(shell: Shell) -> Clip {
    Clip::synth(0.59, |t| {
        let fade = ((0.589 - t) / 0.071).clamp(0., 1.);
        0.064 * motif(shell, t, 1.) * fade
    })
}

fn layer(mut clip: Clip, shell: Shell, speed: f32, gain: f32) -> Clip {
    let last = clip.samples.len().saturating_sub(1);
    for (i, sample) in clip.samples.iter_mut().enumerate() {
        let t = i as f32 / clip.rate as f32;
        let release = ((last - i) as f32 / (clip.rate as f32 * 0.024)).min(1.);
        *sample += gain * motif(shell, t, speed) * release;
    }
    clip
}

pub(super) fn hall(shell: Shell, chime: &[f32]) -> Clip {
    // Give the bell a separate register from the first note of the motif.
    let hz = match shell {
        Shell::Nes | Shell::Pce => 2. * D,
        Shell::Gbc | Shell::Wswan => D,
        _ => A,
    };
    let bell = Clip::shape(chime, hz / 415., 0.63, 0.118, 5.3);
    layer(bell, shell, 1.13, 0.085)
}

pub(super) fn bloom(shell: Shell, power: &[f32], pitch: f32) -> Clip {
    let chord = Clip::shape(power, pitch, 0.165, 0.158, 21.);
    layer(chord, shell, 3.65, 0.115)
}
