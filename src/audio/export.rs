//! Optional offline renders for editing a tour capture. No audio device.
use super::*;
use std::ffi::CString;
use std::path::PathBuf;

fn save(dir: &Path, name: &str, samples: &[f32]) {
    let path = dir.join(format!("{}.wav", name.to_ascii_lowercase()));
    let filename = CString::new(path.to_str().unwrap()).unwrap();
    let mut pcm = samples
        .iter()
        .map(|x| (x * 32767.).round() as i16)
        .collect::<Vec<_>>();
    let wave = rl::Wave {
        frameCount: pcm.len() as u32,
        sampleRate: RATE,
        sampleSize: 16,
        channels: 1,
        data: pcm.as_mut_ptr().cast(),
    };
    // ExportWave reads synchronously and does not take ownership of pcm.
    assert!(unsafe { rl::ExportWave(wave, filename.as_ptr()) });
    assert!(path.metadata().unwrap().len() >= 44 + pcm.len() as u64 * 2);
}

fn overlay(out: &mut [f32], at: f32, clip: &Clip, pitch: f32) {
    let start = (at * RATE as f32).round() as usize;
    let step = pitch * clip.rate as f32 / RATE as f32;
    for (i, sample) in out[start..].iter_mut().enumerate() {
        let pos = i as f32 * step;
        let j = pos as usize;
        let Some([a, b]) = clip.samples.get(j..j + 2) else {
            break;
        };
        *sample += a + (b - a) * pos.fract();
    }
}

// The runtime encodes pitch in the sample rate. Render everything at
// 44.1 kHz for editing, including the separately exported one-shots.
pub(super) fn render(clip: &Clip) -> Vec<f32> {
    let frames = (clip.samples.len() as f32 * RATE as f32 / clip.rate as f32).round();
    let mut take = vec![0.; frames as usize];
    overlay(&mut take, 0., clip, 1.);
    take
}

#[test]
#[ignore = "Set MUSEUM_AUDIO_WAV_DIR to an absolute scratch directory for demo audio"]
fn wav() {
    let dir =
        PathBuf::from(std::env::var_os("MUSEUM_AUDIO_WAV_DIR").expect("MUSEUM_AUDIO_WAV_DIR"));
    assert!(dir.is_absolute());
    std::fs::create_dir_all(&dir).unwrap();
    let bank = Bank::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio"));
    for (cue, voices) in CUES.into_iter().zip(&bank.effects) {
        match voices {
            Voices::Shared(clip) => save(&dir, &format!("{cue:?}"), &render(clip)),
            Voices::PerShell(clips) => {
                for (shell, clip) in SHELLS.into_iter().zip(clips) {
                    save(&dir, &format!("{shell:?}-{cue:?}"), &render(clip));
                }
            }
        }
    }
    for shell in SHELLS {
        let cue = |id: Cue| bank.effects[id as usize].get(shell);
        let mut take = vec![0.; (RATE * 12 / 10) as usize];
        overlay(&mut take, 0., cue(Cue::Unbox), 1.);
        overlay(&mut take, 0.302, cue(Cue::Lift), 1.);
        overlay(&mut take, 0.560 + 0.640 * 0.57, cue(Cue::Snap), 1.);
        overlay(&mut take, 0.560 + 0.640 * 0.66, cue(Cue::Bloom), 1.);
        save(&dir, &format!("{shell:?}-closed"), &take);
        save(
            &dir,
            &format!("{shell:?}-open"),
            &take[(0.302 * RATE as f32).round() as usize..],
        );

        // Align this mono layer at zero with the unmodified stereo loop,
        // then apply the same music gain and fades to both tracks.
        let mut stem = vec![0.; 48 * RATE as usize];
        for &(at, _) in score::CHANGES {
            let (_, pitch) = score::due(at, None).unwrap();
            overlay(&mut stem, at, &bank.phrases[shell as usize], pitch);
        }
        save(&dir, &format!("{shell:?}-stem"), &stem);
    }
}
