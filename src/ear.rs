//! Tells speech from silence by loudness alone, adapting to the room. This is
//! much quicker than waiting for the recogniser to stop finding new words.
use crate::mic::RATE;
use std::collections::VecDeque;

/// Seconds per measurement.
const BLOCK: f32 = 0.02;
/// Anything softer than this counts as complete silence.
const SILENT: f32 = -75.0;
/// With less than this between background and speech, loudness says nothing.
const CLEAR: f32 = 12.0;
/// How far above the background speech begins, as a part of that difference.
const LOUD: f32 = 0.35;
/// With less than this between them, other people or machines are heard as well.
/// Then speech begins higher, and the mean loudness tells when it is over: so much
/// softer than just before. Each block counts for a fifth in that mean.
const NOISY: f32 = 38.0;
const NOISY_LOUD: f32 = 0.5;
const DOWN: f32 = 8.0;
const MEAN: f32 = 0.2;
/// Decibels per second by which the loudness of old speech fades.
const FADE: f32 = 3.0;
/// The background is the softest moment among this many blocks, or 2 seconds.
const MEMORY: usize = 100;
/// Anything this much louder than the background may be the beginning of speech.
const STIR: f32 = 6.0;
/// Microphones that remove noise deliver complete silence. After this many
/// blocks of it, or half a second, it is the background, not a late start.
const HUSH: u32 = 25;
/// So many blocks, or 0.3 seconds, tell a voice from a knock: a voice fills most
/// of them.
const FILLED: usize = 15;
/// A voice has a pitch, which a noise has not. It is looked for in every fourth
/// sample: between 80 and 400 Hz, a wave takes so many of them.
const EVERY: usize = 4;
const WAVES: std::ops::RangeInclusive<usize> = 10..=50;
/// So many of these samples are compared with those one wave earlier.
const LOOK: usize = 128;
/// How much alike the two are in a voice, from 0 to 1.
const SUNG: f32 = 0.6;
/// A sound was in it for so many blocks before anybody noticed that it began.
const BEFORE: usize = 30;

#[derive(Default)]
pub struct Ear {
    sum: f32,
    count: usize,
    /// Loudness of the last blocks, in decibels.
    recent: VecDeque<f32>,
    /// Loudness of the background and of speech.
    low: f32,
    high: f32,
    loud_blocks: u32,
    /// Seconds since the last loud moment.
    quiet: f32,
    /// The mean loudness of the last tenth of a second, as energy. The loudest it
    /// was lately, and the seconds since it was nearly as loud.
    slow: f32,
    top: f32,
    rest: f32,
    /// Blocks of silence before the first sound.
    hush: u32,
    /// Blocks in a row that stand out from the background, and seconds since.
    stirs: u32,
    calm: f32,
    /// The longest such row since it was calm.
    longest: u32,
    /// In a room that is never calm, how loud it usually is there. And the
    /// seconds since anything stood out from its softest moments.
    usual: Option<f32>,
    still: f32,
    /// Loudness of the last block, from 0 for the background to 1 for a voice.
    level: f32,
    pitch: Pitch,
    /// Which of the last blocks had the pitch of a voice, and how many in all.
    sung: VecDeque<bool>,
    voiced: u32,
}

/// Listens for the pitch of a voice.
#[derive(Default)]
struct Pitch {
    /// The last samples, only every fourth, without the rumble below a voice.
    last: VecDeque<f32>,
    sum: f32,
    count: usize,
    low: f32,
}

impl Pitch {
    fn hear(&mut self, sample: f32) {
        self.sum += sample;
        self.count += 1;
        if self.count == EVERY {
            let now = self.sum / EVERY as f32;
            // What is slower than 80 Hz follows `low`, and is taken out.
            self.low += (now - self.low) * 0.12;
            self.last.push_back(now - self.low);
            if self.last.len() > LOOK + WAVES.end() + 1 {
                self.last.pop_front();
            }
            (self.sum, self.count) = (0.0, 0);
        }
    }

    /// How regular the sound of the last moments is, from 0 to 1.
    fn regular(&mut self) -> f32 {
        let all = &*self.last.make_contiguous();
        if all.len() <= LOOK + WAVES.end() {
            return 0.0;
        }
        let now = &all[all.len() - LOOK..];
        let alike = |lag: usize| {
            let then = &all[all.len() - LOOK - lag..all.len() - lag];
            let (mut both, mut a, mut b) = (0.0f32, 1e-12f32, 1e-12f32);
            for (x, y) in now.iter().zip(then) {
                (both, a, b) = (both + x * y, a + x * x, b + y * y);
            }
            both / (a * b).sqrt()
        };
        // Any slow sound is like itself a moment ago. A pitch comes back after that.
        let (mut most, mut before, mut fell) = (0.0f32, alike(WAVES.start() - 1), false);
        for lag in WAVES {
            let one = alike(lag);
            fell |= one < before;
            if fell {
                most = most.max(one);
            }
            before = one;
        }
        most
    }
}

impl Ear {
    /// Mono sound, as it comes from the microphone.
    pub fn hear(&mut self, samples: &[f32]) {
        let block = (RATE as f32 * BLOCK) as usize;
        for s in samples {
            self.sum += s * s;
            self.count += 1;
            self.pitch.hear(*s);
            if self.count == block {
                self.measure(10.0 * (self.sum / block as f32 + 1e-10).log10());
                (self.sum, self.count) = (0.0, 0);
            }
        }
    }

    fn measure(&mut self, level: f32) {
        let level = level.max(SILENT);
        if self.recent.is_empty() {
            // A microphone that was just opened may deliver nothing at first.
            if level == SILENT {
                self.hush += 1;
                self.level = 0.0;
                return;
            }
            self.high = level;
            self.top = level;
            if self.hush >= HUSH {
                self.recent.push_back(SILENT);
            }
        }
        self.recent.push_back(level);
        if self.recent.len() > MEMORY {
            self.recent.pop_front();
        }
        self.low = self.recent.iter().copied().fold(level, f32::min);
        self.high = (self.high - FADE * BLOCK).max(level);
        self.quiet += BLOCK;
        self.slow += (10f32.powf(level / 10.0) - self.slow) * MEAN;
        let slow = self.now();
        self.top = (self.top - FADE * BLOCK).max(slow);
        self.rest = if slow > self.top - DOWN { 0.0 } else { self.rest + BLOCK };
        self.calm += BLOCK;
        let mut loud = level > self.low + STIR;
        self.still = if loud { 0.0 } else { self.still + BLOCK };
        if self.still > 1.0 {
            self.usual = None; // the noise is over
        }
        if let Some(usual) = self.usual {
            let now = middle(self.recent.iter().rev().take(FILLED));
            loud = now > usual + STIR;
            if !loud {
                self.usual = Some(usual + (now - usual) * BLOCK / 2.0); // it may change slowly
            }
        }
        self.stirs = if loud { self.stirs + 1 } else { 0 };
        let sings = loud && self.pitch.regular() > SUNG;
        self.voiced += u32::from(sings);
        self.sung.push_back(sings);
        if self.sung.len() > BEFORE {
            self.sung.pop_front();
        }
        self.longest = if self.calm > 1.0 { self.stirs } else { self.longest.max(self.stirs) };
        if self.stirs >= 2 {
            self.calm = 0.0;
        }
        self.level = ((level - self.low - STIR) / (self.high - self.low - STIR).max(25.0)).clamp(0.0, 1.0);
        if self.usual.is_some() && !self.stirred() {
            self.level = 0.0;
        }
        // Where it is quiet, the end of a word may be very soft.
        let range = self.high - self.low;
        let part = if range < NOISY { NOISY_LOUD } else { LOUD };
        if level > self.low + part * range {
            self.loud_blocks += 1;
            // A single loud block is a click or a tap, not a voice.
            if self.loud_blocks >= 2 {
                self.quiet = 0.0;
            }
        } else {
            self.loud_blocks = 0;
        }
    }

    /// Nothing of what has been heard for a long time was a voice, so that is what
    /// this room sounds like: a fan that rattles, or somebody who hammers. From
    /// now on, only what is louder for longer than a knock stands out.
    pub fn settle(&mut self) {
        self.usual = Some(middle(self.recent.iter()));
        (self.stirs, self.calm) = (0, self.calm.max(0.3));
    }

    /// True if something has just been louder than the background. It may be a
    /// voice, or only a noise.
    pub fn stirred(&self) -> bool {
        !self.recent.is_empty() && self.calm < 0.3
    }

    /// Seconds since there was any sound that may have been a voice.
    pub fn calm(&self) -> f32 {
        self.calm
    }

    /// Seconds of the longest sound in one piece since it was calm.
    pub fn longest(&self) -> f32 {
        self.longest as f32 * BLOCK
    }

    /// True if something else is heard all the time, such as a television.
    pub fn is_noisy(&self) -> bool {
        self.high - self.low < NOISY
    }

    /// How loud the last tenth of a second was, in decibels.
    pub fn now(&self) -> f32 {
        10.0 * (self.slow + 1e-10).log10()
    }

    /// How loud the loudest moments were lately, in decibels.
    pub fn high(&self) -> f32 {
        self.high
    }

    /// Seconds in which there was the pitch of a voice, since the beginning.
    pub fn voiced(&self) -> f32 {
        self.voiced as f32 * BLOCK
    }

    /// The same for the last moments, before it was noticed that somebody speaks.
    pub fn voiced_lately(&self) -> f32 {
        self.sung.iter().filter(|s| **s).count() as f32 * BLOCK
    }

    /// How loud it is now, from 0 to 1, for the eye.
    pub fn level(&self) -> f32 {
        self.level
    }

    /// Seconds of silence so far, or None if the room is too noisy to tell or
    /// nobody has spoken yet.
    pub fn quiet(&self) -> Option<f32> {
        (self.high - self.low >= CLEAR).then_some(if self.is_noisy() { self.quiet.max(self.rest) } else { self.quiet })
    }
}

fn middle<'a>(levels: impl Iterator<Item = &'a f32>) -> f32 {
    let mut all: Vec<f32> = levels.copied().collect();
    all.sort_by(f32::total_cmp);
    all.get(all.len() / 2).copied().unwrap_or(SILENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Noise with a given loudness, always the same.
    fn noise(seconds: f32, db: f32) -> Vec<f32> {
        let gain = 10f32.powf(db / 20.0) * 3f32.sqrt();
        let mut x = 12345u32;
        (0..(seconds * RATE as f32) as usize)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (x as f32 / u32::MAX as f32 * 2.0 - 1.0) * gain
            })
            .collect()
    }

    #[test]
    fn notices_when_speech_ends_in_different_rooms() {
        for (room, voice) in [(-90.0, -30.0), (-55.0, -25.0), (-40.0, -20.0), (-60.0, -42.0)] {
            let mut ear = Ear::default();
            ear.hear(&noise(1.0, room));
            assert_eq!(ear.quiet(), None, "nobody has spoken yet: {room}");
            for _ in 0..5 {
                ear.hear(&noise(0.35, voice));
                // Without any background yet, there is nothing to compare with.
                assert!(ear.quiet().is_none_or(|q| q < 0.05), "{room} {voice}: {:?}", ear.quiet());
                ear.hear(&noise(0.15, room));
            }
            ear.hear(&noise(0.65, room));
            assert!(ear.quiet().is_some_and(|q| (0.7..0.9).contains(&q)), "{room} {voice}: {:?}", ear.quiet());
        }
    }

    #[test]
    fn a_silent_start_and_new_noise_do_not_confuse_it() {
        let mut ear = Ear::default();
        ear.hear(&vec![0.0; 6_000]);
        assert!(!ear.stirred() && ear.quiet().is_none());
        for room in [-40.0, -30.0] {
            for _ in 0..4 {
                ear.hear(&noise(0.4, room));
                ear.hear(&noise(0.3, -10.0));
            }
            ear.hear(&noise(0.5, room));
            assert!(ear.quiet().is_some_and(|q| (0.4..0.6).contains(&q)), "{room}: {:?}", ear.quiet());
        }
    }

    #[test]
    fn wakes_up_for_a_voice_and_calms_down_again() {
        // A room with its noise, and a microphone that removes it.
        for room in [-50.0, -90.0] {
            let mut ear = Ear::default();
            for _ in 0..200 {
                ear.hear(&noise(0.1, room));
                assert!(!ear.stirred() || ear.recent.len() < 20, "{room}: {:?}", ear.recent.back());
            }
            assert!(ear.level() < 0.05);
            ear.hear(&noise(0.1, -35.0));
            assert!(ear.stirred() && ear.level() > 0.3, "{room}: {}", ear.level());
            ear.hear(&noise(0.5, room));
            assert!(!ear.stirred() && (0.4..0.6).contains(&ear.calm()), "{room}: {}", ear.calm());
            // The very first word already has a background to stand out from.
            assert!(ear.quiet().is_some_and(|q| (0.4..0.6).contains(&q)), "{room}: {:?}", ear.quiet());
        }
        // The noise of a mouse click is too short.
        let mut ear = Ear::default();
        ear.hear(&noise(1.0, -55.0));
        ear.hear(&noise(0.5, -55.0));
        ear.hear(&noise(0.02, -20.0));
        assert!(!ear.stirred());
    }

    /// A vowel: a tone that glides a little, with all its overtones.
    fn vowel(seconds: f32, tone: f32, db: f32) -> Vec<f32> {
        let gain = 10f32.powf(db / 20.0);
        let mut at = 0.0;
        (0..(seconds * RATE as f32) as usize)
            .map(|i| {
                at += tone * (1.0 + 0.1 * i as f32 / RATE as f32) / RATE as f32;
                (1..12).map(|k| (std::f32::consts::TAU * at * k as f32).sin() / k as f32).sum::<f32>() * gain
            })
            .collect()
    }

    #[test]
    fn tells_a_voice_from_a_noise() {
        for tone in [95.0, 130.0, 220.0, 330.0] {
            let mut ear = Ear::default();
            ear.hear(&noise(1.0, -60.0));
            ear.hear(&vowel(0.3, tone, -30.0));
            assert!((0.12..0.4).contains(&ear.voiced()), "{tone}: {}", ear.voiced());
            assert_eq!(ear.voiced(), ear.voiced_lately());
            ear.hear(&noise(1.0, -60.0));
            assert_eq!(ear.voiced_lately(), 0.0, "it was before");
        }
        let mut ear = Ear::default();
        for _ in 0..60 {
            // A breath, a knock and a scrape.
            for (long, db) in [(0.3, -40.0), (0.2, -60.0), (0.02, -15.0), (0.4, -60.0), (0.08, -30.0), (0.3, -60.0)] {
                ear.hear(&noise(long, db));
            }
        }
        assert!(ear.voiced() < 0.06, "{}", ear.voiced());
    }

    #[test]
    fn gets_used_to_a_room_that_is_never_calm() {
        // A knock three times a second, louder than the voice.
        let knocks = |ear: &mut Ear, seconds: f32, voice: f32| {
            let mut longest = 0.0f32;
            for _ in 0..(seconds * 3.0) as usize {
                for (long, db) in [(0.02, -14.0), (0.02, -20.0), (0.02, -28.0), (0.27, -38.0)] {
                    ear.hear(&noise(long, f32::max(db, voice)));
                    longest = longest.max(ear.calm());
                }
            }
            longest
        };
        let mut ear = Ear::default();
        ear.hear(&noise(1.0, -40.0));
        knocks(&mut ear, 1.0, -90.0);
        assert!(knocks(&mut ear, 20.0, -90.0) < 0.35 && ear.stirred(), "without getting used to it, it never rests");
        ear.settle();
        assert!(!ear.stirred());
        knocks(&mut ear, 30.0, -90.0);
        assert!(ear.calm() > 29.0 && ear.level() == 0.0, "{}", ear.calm());
        // A short word, no louder than the knocks.
        knocks(&mut ear, 0.7, -20.0);
        assert!(ear.stirred() && ear.longest() >= 0.12, "{}", ear.longest());
        knocks(&mut ear, 2.0, -90.0);
        assert!(!ear.stirred() && ear.calm() > 1.0);
        // The knocking ends, and then the softest voice counts again.
        ear.hear(&noise(2.0, -50.0));
        ear.hear(&noise(0.1, -40.0));
        assert!(ear.stirred());
    }

    #[test]
    fn a_click_is_not_speech_and_loud_rooms_are_unclear() {
        let mut ear = Ear::default();
        ear.hear(&noise(0.5, -55.0));
        ear.hear(&noise(0.5, -25.0));
        ear.hear(&noise(0.5, -55.0));
        ear.hear(&noise(0.02, -20.0));
        ear.hear(&noise(0.3, -55.0));
        assert!(ear.quiet().is_some_and(|q| q > 0.7), "{:?}", ear.quiet());

        let mut ear = Ear::default();
        ear.hear(&noise(1.0, -30.0));
        ear.hear(&noise(1.0, -24.0));
        assert_eq!(ear.quiet(), None);
    }
}
