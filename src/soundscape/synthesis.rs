//! Original procedural sound effects. No recordings, music, speech or external assets.
use super::{Cue, RATE};
use std::f32::consts::TAU;

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2. - 1.
    }
}
fn lp(state: &mut f32, value: f32, hz: f32) -> f32 {
    let a = 1.0 - (-TAU * hz / RATE as f32).exp();
    *state += a * (value - *state);
    *state
}
fn smooth(x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn envelope(t: f32, length: f32, attack: f32, release: f32) -> f32 {
    smooth(t / attack) * smooth((length - t) / release)
}
fn samples(seconds: f32) -> usize {
    (RATE as f32 * seconds).round() as usize
}

// Three independently drifting bands of foam, water wash and gentle gusts.
// Crossfade the extra tail with the first second, so no loop seam clicks.
fn bed(cue: Cue, seed: u32) -> Vec<f32> {
    let length = if cue == Cue::Surf { 31. } else { 23. };
    let n = samples(length);
    let fade = samples(1.0);
    let mut random = Noise(seed);
    let (mut bass, mut body, mut air, mut slow) = (0., 0., 0., 0.);
    let mut out = Vec::with_capacity(n + fade);
    for i in 0..n + fade {
        let t = i as f32 / RATE as f32;
        let w = random.next();
        let low = lp(&mut bass, w, 95.);
        let mid = lp(&mut body, w, 510.);
        let high = lp(&mut air, w, 2700.) - mid;
        let flutter = lp(&mut slow, w, 1.4);
        let phase = TAU * t / length;
        let a = phase.mul_add(4., 0.3).sin() * 0.5 + 0.5;
        let b = phase.mul_add(7., 1.7).sin() * 0.5 + 0.5;
        let c = phase.mul_add(3., 0.9).sin() * 0.5 + 0.5;
        let value = if cue == Cue::Surf {
            let swell = 0.25 + 0.52 * a.powf(2.2) + 0.23 * b.powf(3.);
            let foam = 0.14 + 0.55 * b.powf(4.) + 0.31 * a;
            1.5 * (low * 1.18 + mid * 0.60) * swell + high * foam * 0.47
        } else {
            let gust = 0.20 + 0.54 * c.powf(1.6) + 0.22 * b + flutter.abs() * 0.45;
            (low * 1.15 + mid * 0.50 + high * 0.25) * gust * 1.7
        };
        out.push(value.tanh() * 0.78);
    }
    for i in 0..fade {
        let mix = smooth(i as f32 / fade as f32);
        out[i] = out[n + i] * (1. - mix) + out[i] * mix;
    }
    // Match the exact boundary sample as well as the longer crossfade.
    let edge = out[n - 1];
    let settle = samples(0.008);
    for (i, sample) in out[..settle].iter_mut().enumerate() {
        let a = smooth(i as f32 / settle as f32);
        *sample = edge * (1. - a) + *sample * a;
    }
    out.truncate(n);
    out
}

// Short, non-musical bird-like sweeps, shaped like a call rather than a melody.
fn birds(cue: Cue, variant: usize, seed: u32) -> Vec<f32> {
    let length = if cue == Cue::Gull { 1.7 } else { 1.10 };
    let mut out = vec![0.; samples(length)];
    let mut random = Noise(seed);
    let calls = if cue == Cue::Gull { 2 } else { 3 };
    for call in 0..calls {
        let start = if cue == Cue::Gull {
            call as f32 * 0.66
        } else {
            call as f32 * 0.29
        };
        let duration = if cue == Cue::Gull {
            0.52
        } else {
            0.145 + random.next().abs() * 0.055
        };
        let base = if cue == Cue::Gull {
            980. + variant as f32 * 65.
        } else {
            2360. + variant as f32 * 270.
        };
        let mut phase = 0.;
        let mut breath = 0.;
        for i in 0..samples(duration) {
            let t = i as f32 / RATE as f32;
            let x = t / duration;
            let f = if cue == Cue::Gull {
                base * (0.74 + 0.55 * (x * std::f32::consts::PI).sin() - 0.27 * x)
            } else {
                base * (1.12 - 0.45 * x + 0.12 * (x * TAU).sin())
            };
            phase += TAU * f / RATE as f32;
            let air = lp(&mut breath, random.next(), 3800.);
            let y = if cue == Cue::Gull {
                (phase.sin() * 0.43
                    + (phase * 2.).sin() * 0.23
                    + (phase * 3.).sin() * 0.08
                    + air * 0.19)
                    * (0.84 + 0.16 * (TAU * t * 26.).sin())
            } else {
                0.65 * phase.sin() + 0.18 * (phase * 2.).sin() + air * 0.05
            };
            let j = samples(start) + i;
            if j < out.len() {
                out[j] += y * envelope(t, duration, 0.026, 0.05) * 0.58;
            }
        }
    }
    out
}

// Small animal-like calls. Different timbres and cadence for each species;
// no voice model, words or samples. The pitch changes continuously.
fn animal(cue: Cue, variant: usize, seed: u32) -> Vec<f32> {
    let (length, count, dur, base, wobble) = match cue {
        Cue::Hen => (0.97, 3, 0.14, 390., 0.17),
        Cue::Sheep => (1.12, 1, 0.86, 255., 0.17),
        Cue::Cow => (1.62, 1, 1.38, 91., 0.10),
        Cue::Goat => (1.04, 1, 0.77, 322., 0.23),
        Cue::Pig => (0.91, 3, 0.13, 118., 0.21),
        Cue::Goose => (1.16, 2, 0.34, 313., 0.10),
        _ => unreachable!(),
    };
    let mut out = vec![0.; samples(length)];
    let mut rng = Noise(seed);
    for k in 0..count {
        let offset = k as f32 * (dur + 0.13);
        let freq = base * (1. + variant as f32 * 0.045 + rng.next() * 0.055);
        let mut phase = 0.;
        let (mut nlow, mut nmid) = (0., 0.);
        for i in 0..samples(dur) {
            let t = i as f32 / RATE as f32;
            let x = t / dur;
            phase += TAU
                * freq
                * (1.
                    + wobble
                        * (TAU
                            * t
                            * (if cue == Cue::Sheep || cue == Cue::Goat {
                                7.5
                            } else {
                                3.1
                            }))
                        .sin()
                    + 0.13 * (0.5 - x))
                / RATE as f32;
            let noise = rng.next();
            let breath = lp(&mut nmid, noise, 1800.) - lp(&mut nlow, noise, 170.);
            let vowel = match cue {
                Cue::Cow => {
                    phase.sin() * 0.30
                        + (phase * 2.).sin() * 0.34
                        + (phase * 4.).sin() * 0.21
                        + (phase * 7.).sin() * 0.07
                        + breath * 0.12
                }
                Cue::Pig => phase.sin() * 0.20 + (phase * 3.).sin() * 0.19 + breath * 0.78,
                Cue::Hen => {
                    phase.sin() * 0.28
                        + (phase * 2.).sin() * 0.31
                        + (phase * 4.).sin() * 0.13
                        + breath * 0.34
                }
                Cue::Goose => {
                    phase.sin() * 0.22
                        + (phase * 2.).sin() * 0.31
                        + (phase * 3.).sin() * 0.27
                        + (phase * 5.).sin() * 0.12
                        + breath * 0.19
                }
                _ => {
                    phase.sin() * 0.29
                        + (phase * 2.).sin() * 0.33
                        + (phase * 3.).sin() * 0.18
                        + (phase * 5.).sin() * 0.10
                        + breath * 0.17
                }
            };
            let attack = if cue == Cue::Hen || cue == Cue::Pig {
                0.018
            } else {
                0.08
            };
            let amp = envelope(t, dur, attack, 0.09) * (0.88 + 0.12 * (TAU * t * 8.).sin());
            let j = samples(offset) + i;
            if j < out.len() {
                out[j] += vowel.tanh() * amp * 0.62;
            }
        }
    }
    out
}

fn work(cue: Cue, variant: usize, seed: u32) -> Vec<f32> {
    let length = match cue {
        Cue::Chop => 0.48,
        Cue::Hammer => 0.75,
        Cue::Splash => 0.58,
        _ => unreachable!(),
    };
    let mut rng = Noise(seed);
    let (mut low, mut mid) = (0., 0.);
    (0..samples(length))
        .map(|i| {
            let t = i as f32 / RATE as f32;
            let noise = rng.next();
            let thump = lp(&mut low, noise, 180.);
            let scrape = lp(&mut mid, noise, 3400.) - thump;
            let tone = match cue {
                Cue::Chop => {
                    let f = 83. + variant as f32 * 8.;
                    (thump * 2.15 + scrape * 0.37 + (TAU * f * t).sin() * 0.35) * (-t * 24.).exp()
                        + (TAU * 310. * t).sin() * 0.12 * (-t * 36.).exp()
                }
                Cue::Hammer => {
                    let f = 850. + variant as f32 * 61.;
                    (scrape * 0.58) * (-t * 70.).exp()
                        + ((TAU * f * t).sin() * 0.28
                            + (TAU * f * 1.53 * t).sin() * 0.23
                            + (TAU * f * 2.31 * t).sin() * 0.17)
                            * (-t * 9.).exp()
                }
                Cue::Splash => {
                    let swell = envelope(t, length, 0.07, 0.23);
                    (thump * 0.7 + scrape * 0.8) * swell * (0.7 + 0.3 * (TAU * t * 10.).sin())
                }
                _ => unreachable!(),
            };
            tone.tanh() * envelope(t, length, 0.004, 0.07) * 0.73
        })
        .collect()
}

pub(super) fn clip(cue: Cue, variant: usize) -> Vec<f32> {
    let seed = 0x5d1b_7ab3u32
        ^ ((cue as u32 + 1).wrapping_mul(0x9e37_79b9))
        ^ ((variant as u32 + 1).wrapping_mul(0xa511_e9b3));
    match cue {
        Cue::Surf | Cue::Wind => bed(cue, seed),
        Cue::Bird | Cue::Gull => birds(cue, variant, seed),
        Cue::Hen | Cue::Sheep | Cue::Cow | Cue::Goat | Cue::Pig | Cue::Goose => {
            animal(cue, variant, seed)
        }
        Cue::Chop | Cue::Hammer | Cue::Splash => work(cue, variant, seed),
    }
}
