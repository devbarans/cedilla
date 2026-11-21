//! Accuracy and speed measurement on held-out text.

use std::time::Instant;

use cedilla::alphabet::classify;
use cedilla::{Letters, Restorer};

/// Removes the selected diacritics the way OCR or an ASCII keyboard would.
/// `İ` becomes `I`, matching what Vision returns for it.
pub fn degrade(text: &str, letters: Letters) -> String {
    text.chars()
        .map(|ch| {
            let info = classify(ch);
            match info.target {
                Some(target) if letters.contains(target) => match ch {
                    'ç' => 'c',
                    'Ç' => 'C',
                    'ğ' => 'g',
                    'Ğ' => 'G',
                    'ı' => 'i',
                    'İ' => 'I',
                    'ö' => 'o',
                    'Ö' => 'O',
                    'ş' => 's',
                    'Ş' => 'S',
                    'ü' => 'u',
                    'Ü' => 'U',
                    _ => ch,
                },
                _ => ch,
            }
        })
        .collect()
}

fn is_ambiguous(ch: char, letters: Letters) -> bool {
    matches!(ch, 'c' | 'C' | 'g' | 'G' | 'i' | 'I' | 'o' | 'O' | 's' | 'S' | 'u' | 'U')
        && classify(ch).target.is_some_and(|target| letters.contains(target))
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Score {
    pub positions: u64,
    pub correct: u64,
    pub baseline_correct: u64,
    pub words: u64,
    pub words_correct: u64,
    pub baseline_words_correct: u64,
    pub chars: u64,
    pub seconds: f64,
}

impl Score {
    pub fn accuracy(&self) -> f64 {
        ratio(self.correct, self.positions)
    }
    pub fn baseline(&self) -> f64 {
        ratio(self.baseline_correct, self.positions)
    }
    pub fn word_accuracy(&self) -> f64 {
        ratio(self.words_correct, self.words)
    }
    pub fn baseline_word_accuracy(&self) -> f64 {
        ratio(self.baseline_words_correct, self.words)
    }
    pub fn chars_per_second(&self) -> f64 {
        if self.seconds > 0.0 {
            self.chars as f64 / self.seconds
        } else {
            0.0
        }
    }
}

fn ratio(a: u64, b: u64) -> f64 {
    if b == 0 {
        0.0
    } else {
        a as f64 / b as f64
    }
}

/// Scores restoration of `letters` on sentences that contain correct Turkish.
pub fn evaluate(restorer: &Restorer, sentences: &[String], letters: Letters) -> (Score, Vec<(String, String)>) {
    let mut score = Score::default();
    let mut mistakes = Vec::new();
    for truth in sentences {
        let input = degrade(truth, letters);
        let started = Instant::now();
        let output = restorer.restore(&input, letters);
        score.seconds += started.elapsed().as_secs_f64();
        score.chars += input.chars().count() as u64;

        let truth_words: Vec<&str> = truth.split_whitespace().collect();
        let input_words: Vec<&str> = input.split_whitespace().collect();
        let output_words: Vec<&str> = output.split_whitespace().collect();
        if truth_words.len() != output_words.len() || truth_words.len() != input_words.len() {
            continue;
        }
        for ((t, i), o) in truth_words.iter().zip(&input_words).zip(&output_words) {
            let mut counted = false;
            let mut word_ok = true;
            let mut baseline_ok = true;
            for ((tc, ic), oc) in t.chars().zip(i.chars()).zip(o.chars()) {
                if !is_ambiguous(ic, letters) {
                    continue;
                }
                counted = true;
                score.positions += 1;
                if oc == tc {
                    score.correct += 1;
                } else {
                    word_ok = false;
                }
                if ic == tc {
                    score.baseline_correct += 1;
                } else {
                    baseline_ok = false;
                }
            }
            if counted {
                score.words += 1;
                score.words_correct += word_ok as u64;
                score.baseline_words_correct += baseline_ok as u64;
                if !word_ok && mistakes.len() < 40 {
                    mistakes.push((t.to_string(), o.to_string()));
                }
            }
        }
    }
    (score, mistakes)
}
