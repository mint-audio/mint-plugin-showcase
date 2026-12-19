//! Four recordings that nobody ever recorded: they are worked out, sample by sample, and are the same every time.

use crate::painter::canvas::Dice;
use std::f32::consts::TAU;

pub const RATE: usize = 44_100;

pub struct Sound {
    pub id: &'static str,
    pub name: &'static str,
    pub seconds: usize,
    /// Four lines, and the second each begins at.
    pub words: [(u32, &'static str); 4],
}

pub const ALL: [Sound; 4] = [
    Sound {
        id: "rain",
        name: "Rain on Leaves",
        seconds: 90,
        words: [(6, "Grey sky, come down easy"), (26, "Drum on every leaf"), (48, "What was dust this morning"), (70, "Is a river underneath")],
    },
    Sound {
        id: "crickets",
        name: "Night Crickets",
        seconds: 100,
        words: [(8, "The gate is shut, the lamp is out"), (30, "The grass has things to say"), (54, "One small voice and then a crowd"), (78, "Till the dark wears away")],
    },
    Sound {
        id: "chimes",
        name: "Wind Chimes",
        seconds: 110,
        words: [(10, "Somebody hung the wind up here"), (36, "So we could hear it play"), (62, "It knows five notes and no more"), (88, "And gives them all away")],
    },
    Sound {
        id: "birds",
        name: "Morning Birds",
        seconds: 80,
        words: [(5, "First one wakes the second"), (24, "Second wakes the tree"), (44, "Light comes down the branches"), (64, "And the last to wake is me")],
    },
];

pub fn find(id: &str) -> Option<&'static Sound> {
    ALL.iter().find(|sound| sound.id == id)
}

impl Sound {
    /// Of the whole file.
    pub fn bytes(&self) -> usize {
        44 + self.seconds * RATE * 4
    }

    pub fn lrc(&self) -> String {
        self.words.iter().map(|(at, line)| format!("[{:02}:{:02}.00]{line}\n", at / 60, at % 60)).collect()
    }

    pub fn plain(&self) -> String {
        self.words.map(|(_, line)| line).join("\n")
    }
}

/// Left and right.
struct Tape(Vec<[f32; 2]>);

impl Tape {
    /// Puts a short sound somewhere between left (0) and right (1).
    fn add(&mut self, at: f32, seconds: f32, side: f32, mut sample: impl FnMut(f32) -> f32) {
        let (from, count) = ((at.max(0.0) * RATE as f32) as usize, (seconds * RATE as f32) as usize);
        let (left, right) = ((1.0 - side).sqrt(), side.sqrt());
        for (number, place) in self.0.iter_mut().skip(from).take(count).enumerate() {
            let value = sample(number as f32 / RATE as f32);
            place[0] += value * left;
            place[1] += value * right;
        }
    }

    /// Noise between two pitches that swells and falls, as wind and rain do.
    fn noise(&mut self, dice: &mut Dice, low: f32, high: f32, loud: f32, swell: f32) {
        let part = |pitch: f32| 1.0 - (-TAU * pitch / RATE as f32).exp();
        let (below, above) = (part(low), part(high));
        let mut kept = [[0.0_f32; 2]; 2];
        for (number, place) in self.0.iter_mut().enumerate() {
            let time = number as f32 / RATE as f32;
            let wave = 1.0 - swell * (0.5 + 0.3 * (time * 0.41).sin() + 0.2 * (time * 0.97 + 1.0).sin());
            for side in 0..2 {
                let raw = dice.part() * 2.0 - 1.0;
                kept[side][0] += above * (raw - kept[side][0]);
                kept[side][1] += below * (kept[side][0] - kept[side][1]);
                place[side] += (kept[side][0] - kept[side][1]) * loud * wave;
            }
        }
    }
}

fn rain(tape: &mut Tape, dice: &mut Dice, long: f32) {
    tape.noise(dice, 900.0, 5200.0, 0.20, 0.35);
    tape.noise(dice, 90.0, 420.0, 0.30, 0.5);
    for _ in 0..(long * 34.0) as usize {
        let (at, side, near) = (dice.part() * long, dice.between(0.08, 0.92), dice.part().powi(4));
        let (pitch, fall) = (dice.between(700.0, 2900.0) * (1.0 - near * 0.5), dice.between(50.0, 170.0));
        tape.add(at, 0.09, side, |time| (TAU * (pitch + 900.0 * time) * time).sin() * (-time * fall).exp() * (0.05 + near * 0.55));
    }
}

fn crickets(tape: &mut Tape, dice: &mut Dice, long: f32) {
    tape.noise(dice, 120.0, 520.0, 0.16, 0.7);
    for (pitch, every, pulses, side, loud, start) in [(4350.0, 0.78, 4, 0.3, 0.16, 0.6), (4780.0, 1.04, 3, 0.78, 0.10, 5.0), (3980.0, 0.63, 3, 0.55, 0.05, 11.0), (4520.0, 1.42, 5, 0.12, 0.07, 21.0)] {
        let mut at = start;
        while at < long {
            // Now and then one of them rests.
            if dice.part() < 0.035 {
                at += dice.between(2.5, 6.0);
            }
            for pulse in 0..pulses {
                let tune = pitch * dice.between(0.997, 1.003);
                tape.add(at + pulse as f32 * 0.034, 0.024, side, |time| {
                    let shape = (time / 0.024 * std::f32::consts::PI).sin().powi(2);
                    ((TAU * tune * time).sin() + 0.22 * (TAU * tune * 2.0 * time).sin()) * shape * loud
                });
            }
            at += every * dice.between(0.95, 1.06);
        }
    }
}

fn chimes(tape: &mut Tape, dice: &mut Dice, long: f32) {
    tape.noise(dice, 160.0, 900.0, 0.16, 0.85);
    let notes = [587.33, 659.25, 739.99, 880.0, 987.77, 1174.66];
    let mut at = 1.2;
    while at < long - 6.0 {
        // A gust touches a few of them, one after the other.
        for _ in 0..1 + (dice.part() * 5.0) as usize {
            let number = (dice.part() * 6.0) as usize % 6;
            let (pitch, loud) = (notes[number] * dice.between(0.999, 1.001), dice.between(0.05, 0.19));
            tape.add(at, 6.0, 0.2 + number as f32 * 0.12, |time| {
                let part = |times: f32, loud: f32, long: f32| (TAU * pitch * times * time).sin() * loud * (-time / long).exp();
                (part(1.0, 1.0, 1.5) + part(1.002, 0.35, 1.9) + part(2.756, 0.42, 0.6) + part(5.404, 0.16, 0.2)) * loud * (time * 600.0).min(1.0)
            });
            at += dice.between(0.1, 0.62);
        }
        at += dice.between(0.5, 3.4);
    }
}

fn birds(tape: &mut Tape, dice: &mut Dice, long: f32) {
    tape.noise(dice, 300.0, 2200.0, 0.035, 0.6);
    // Pitch, how much it sweeps, how it trembles, syllables, seconds for each, place, loudness.
    let singers = [(3100.0, 900.0, 28.0, 5, 0.12, 0.25, 0.17), (4300.0, -1300.0, 0.0, 3, 0.16, 0.75, 0.13), (2350.0, 350.0, 11.0, 2, 0.34, 0.5, 0.11), (5200.0, 600.0, 45.0, 9, 0.06, 0.9, 0.06)];
    for (pitch, sweep, tremble, syllables, each, side, loud) in singers {
        let mut at = dice.between(0.6, 5.0);
        while at < long - 3.0 {
            for number in 0..syllables {
                let tune = pitch * (1.0 + 0.06 * (number as f32 * 2.4).sin()) * dice.between(0.985, 1.015);
                let mut turn = 0.0_f32;
                tape.add(at, each, side, |time| {
                    let part = time / each;
                    let now = tune + sweep * (part - 0.5) + if tremble > 0.0 { (TAU * tremble * time).sin() * 160.0 } else { 0.0 };
                    turn += TAU * now / RATE as f32;
                    (turn.sin() + 0.1 * (turn * 2.0).sin()) * (part * std::f32::consts::PI).sin().powf(1.4) * loud
                });
                at += each * dice.between(1.15, 1.5);
            }
            at += dice.between(1.6, 6.5);
        }
    }
}

/// The whole file: 16 bits, two channels, 44.1 kHz.
pub fn wav(id: &str) -> Option<Vec<u8>> {
    let sound = find(id)?;
    let long = sound.seconds as f32;
    let mut tape = Tape(vec![[0.0; 2]; sound.seconds * RATE]);
    let mut dice = Dice::new(crate::garden::number(id));
    let make = match id {
        "rain" => rain,
        "crickets" => crickets,
        "chimes" => chimes,
        _ => birds,
    };
    make(&mut tape, &mut dice, long);

    let loudest = tape.0.iter().flatten().fold(0.0_f32, |most, value| most.max(value.abs())).max(1e-6);
    // Singing sounds louder than rain with the same peaks.
    let most = if id == "birds" { 0.42 } else { 0.72 };
    let count = tape.0.len();
    let mut file = Vec::with_capacity(sound.bytes());
    let data = (count * 4) as u32;
    file.extend(b"RIFF");
    file.extend((36 + data).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16_u32.to_le_bytes());
    file.extend(1_u16.to_le_bytes());
    file.extend(2_u16.to_le_bytes());
    file.extend((RATE as u32).to_le_bytes());
    file.extend((RATE as u32 * 4).to_le_bytes());
    file.extend(4_u16.to_le_bytes());
    file.extend(16_u16.to_le_bytes());
    file.extend(b"data");
    file.extend(data.to_le_bytes());
    for (number, place) in tape.0.into_iter().enumerate() {
        // It comes and goes softly, so that it can be played again and again.
        let edge = number.min(count - 1 - number) as f32 / RATE as f32 / 2.5;
        let loud = edge.min(1.0) * most / loudest;
        for value in place {
            file.extend(((value * loud * 32_767.0) as i16).to_le_bytes());
        }
    }
    Some(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sounds_are_whole_files_and_not_silent() {
        for sound in &ALL {
            let file = wav(sound.id).unwrap();
            assert_eq!(file.len(), sound.bytes(), "{}", sound.id);
            assert_eq!((&file[..4], &file[8..16], &file[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
            assert_eq!(u32::from_le_bytes(file[40..44].try_into().unwrap()) as usize, sound.seconds * RATE * 4);
            let samples: Vec<f64> = file[44..].as_chunks::<2>().0.iter().map(|two| f64::from(i16::from_le_bytes(*two))).collect();
            // Every ten seconds of it, not just somewhere.
            for part in samples.chunks(RATE * 20) {
                let loud = (part.iter().map(|value| value * value).sum::<f64>() / part.len() as f64).sqrt();
                assert!(loud > 60.0, "{} is silent: {loud}", sound.id);
            }
            assert!(samples.iter().all(|value| value.abs() < 32_000.0));
            assert!((75..=120).contains(&sound.seconds));
            assert!(sound.words.windows(2).all(|two| two[0].0 < two[1].0) && (sound.words[3].0 as usize) < sound.seconds);
        }
        assert!(wav("nothing").is_none());
    }
}
