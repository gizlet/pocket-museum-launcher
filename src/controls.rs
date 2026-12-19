use Button::*;
use gizlet_device_input::{BUTTONS, Button, Frame};

#[derive(Default)]
pub struct Pad {
    down: [bool; BUTTONS],
    held: [f32; 4],
    repeat: [f32; 4],
}
#[derive(Default, Debug)]
pub struct Press {
    pub action: Option<Button>,
    pub orbit: (f32, f32),
}

fn analog(v: f32) -> f32 {
    ((v.abs() - 0.15) / 0.85).clamp(0., 1.).powf(1.6) * v.signum()
}
impl Pad {
    pub fn read(&mut self, frame: &Frame, dt: f32, inspect: bool) -> Press {
        let mut press = Press::default();
        let mut down = frame.mapped.buttons;
        let (x, y) = frame.mapped.sticks[0];
        for (i, v) in [-y, y, -x, x].into_iter().enumerate() {
            down[i] |= v > if self.down[i] { 0.36 } else { 0.58 };
        }
        // An analog diagonal changes only one selection. Commands take
        // precedence over the repeat timer on the same frame.
        for b in [
            B, Start, A, Select, X, Y, L1, R1, L2, R2, Left, Right, Up, Down,
        ] {
            let i = b as usize;
            let mut hit = (down[i] && !self.down[i]) || frame.presses[i];
            if i < 4 {
                if !down[i] || hit {
                    self.held[i] = 0.;
                    self.repeat[i] = 0.295;
                } else {
                    self.held[i] += dt;
                    self.repeat[i] -= dt;
                    if self.repeat[i] <= 0. {
                        hit = true;
                        self.repeat[i] = (0.133 - self.held[i] * 0.058).max(0.065);
                    }
                }
                if inspect {
                    continue;
                }
            }
            if hit && press.action.is_none() {
                press.action = Some(b)
            }
        }
        if inspect {
            let (rx, ry) = frame.mapped.sticks[1];
            let axis = |pos: Button, neg: Button, v: f32| {
                let digital = |b: Button| (down[b as usize] || frame.presses[b as usize]) as i32;
                (analog(v) + (digital(pos) - digital(neg)) as f32 * 0.76).clamp(-1., 1.)
            };
            press.orbit = (axis(Right, Left, rx), axis(Down, Up, ry));
        }
        self.down = down;
        press
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_repeat_reverse_and_release() {
        let mut k = Pad::default();
        let mut f = Frame::default();
        f.mapped.buttons[Right as usize] = true;
        let presses: Vec<_> = (0..120)
            .filter(|_| k.read(&f, 1. / 60., false).action == Some(Right))
            .collect();
        assert!(presses.len() >= 15 && presses.len() <= 26);
        f.mapped.buttons[Right as usize] = false;
        f.mapped.buttons[Left as usize] = true;
        assert_eq!(k.read(&f, 0.01, false).action, Some(Left));
        assert_eq!(k.read(&Frame::default(), 0.1, false).action, None);
        f = Frame::default();
        f.presses[A as usize] = true;
        assert_eq!(k.read(&f, 0.01, false).action, Some(A));
    }
    #[test]
    fn stick_hysteresis_and_no_scroll_in_inspection() {
        let mut k = Pad::default();
        let mut f = Frame::default();
        for (x, expected) in [
            (0.58, None),
            (0.66, Some(Right)),
            (0.45, None),
            (0.65, None),
            (0.1, None),
            (0.8, Some(Right)),
        ] {
            f.mapped.sticks[0].0 = x;
            assert_eq!(k.read(&f, 0.016, false).action, expected)
        }
        f.mapped.sticks[1].0 = 0.9;
        let p = k.read(&f, 0.1, true);
        assert!(p.action.is_none() && p.orbit.0 > 0.5);
    }
}
