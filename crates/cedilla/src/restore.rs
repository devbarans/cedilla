//! Restoration of Turkish letters.

use crate::alphabet::{classify, encode, vowel_class, Collapsed, Letters, Target, Window, BOUNDARY, SHAPES};
use crate::model::Model;

/// Restores Turkish letters using a context model. Immutable and `Sync`:
/// one instance can serve every thread.
#[derive(Debug)]
pub struct Restorer {
    model: Model,
}

impl Restorer {
    pub fn new(model: Model) -> Restorer {
        Restorer { model }
    }

    /// The bundled Turkish model, parsed on first use.
    #[cfg(feature = "embedded-model")]
    pub fn turkish() -> &'static Restorer {
        use std::sync::OnceLock;
        static TURKISH: OnceLock<Restorer> = OnceLock::new();
        TURKISH.get_or_init(|| {
            let bytes: &'static [u8] = include_bytes!("../../../models/tr-v1.cdl");
            Restorer::new(Model::from_static(bytes).expect("bundled model is valid"))
        })
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    /// Returns `text` with the selected letters restored.
    ///
    /// Characters that already carry a diacritic are kept as they are, so the
    /// function is safe to run on text that is partly correct. Chunks that
    /// look like URLs, e-mail addresses, codes or non-Turkish words (letters
    /// q, w, x) are left untouched.
    pub fn restore(&self, text: &str, letters: Letters) -> String {
        let mut out = String::with_capacity(text.len() + text.len() / 8);
        self.restore_into(text, letters, &mut out);
        out
    }

    /// Like [`restore`](Self::restore) but appends to an existing buffer.
    pub fn restore_into(&self, text: &str, letters: Letters, out: &mut String) {
        if letters == Letters::NONE || !text.chars().any(|ch| is_undecided(ch, letters)) {
            out.push_str(text);
            return;
        }
        let chars: Vec<char> = text.chars().collect();
        let mut collapsed = Collapsed::new(&chars);
        let skip = skip_mask(&chars);
        // Decoding runs left to right: every decision is written back into
        // the exact sequence, so later positions see restored letters and the
        // current word's last vowel (for vowel harmony).
        let mut harmony = 0u8;
        for (i, &ch) in chars.iter().enumerate() {
            let info = collapsed.infos[i];
            let index = collapsed.index_of[i] as usize;
            let mut restored = ch;
            let mut exact = info.exact;
            if let Some(target) = info.target {
                if !skip[i] && letters.contains(target) && is_undecided(ch, letters) {
                    let window = Window::around(&collapsed.exact, &collapsed.folded, index, harmony);
                    let alt = self.predict(target, &window);
                    restored = render(target, ch, info.upper, alt);
                    exact = target.exact_code(alt);
                    collapsed.exact[index] = exact;
                }
            }
            if info.folded == BOUNDARY {
                harmony = 0;
            } else {
                let vowel = vowel_class(exact);
                if vowel != 0 {
                    harmony = vowel;
                }
            }
            out.push(restored);
        }
    }

    /// True when the model chooses the diacritic form for this context.
    #[inline]
    pub fn predict(&self, target: Target, window: &Window) -> bool {
        for shape in (0..SHAPES.len()).rev() {
            if let Some(decision) = self.model.lookup(encode(target, shape, window)) {
                return decision;
            }
        }
        false
    }
}

/// Base-form characters whose diacritic form is unknown. A capital `I` is
/// included because OCR writes it for both `I` and `İ`.
#[inline]
fn is_undecided(ch: char, letters: Letters) -> bool {
    let target = match ch {
        'c' | 'C' => Target::C,
        'g' | 'G' => Target::G,
        'i' | 'I' => Target::I,
        'o' | 'O' => Target::O,
        's' | 'S' => Target::S,
        'u' | 'U' => Target::U,
        _ => return false,
    };
    letters.contains(target)
}

#[inline]
fn render(target: Target, ch: char, upper: bool, alt: bool) -> char {
    match target {
        // Lower `i` becomes `ı` for the dotless form; capital `I` becomes
        // `İ` for the dotted form.
        Target::I => match (ch, alt) {
            ('i', true) => 'ı',
            ('I', false) => 'İ',
            _ => ch,
        },
        _ if !alt => ch,
        Target::C if upper => 'Ç',
        Target::C => 'ç',
        Target::G if upper => 'Ğ',
        Target::G => 'ğ',
        Target::O if upper => 'Ö',
        Target::O => 'ö',
        Target::S if upper => 'Ş',
        Target::S => 'ş',
        Target::U if upper => 'Ü',
        Target::U => 'ü',
    }
}

/// Marks characters inside whitespace-separated chunks that should not be
/// changed: URLs, e-mail addresses, identifiers mixing letters and digits,
/// and words with letters that do not exist in Turkish.
fn skip_mask(chars: &[char]) -> Vec<bool> {
    let mut mask = vec![false; chars.len()];
    let mut start = 0;
    while start < chars.len() {
        if chars[start].is_whitespace() {
            start += 1;
            continue;
        }
        let mut end = start;
        while end < chars.len() && !chars[end].is_whitespace() {
            end += 1;
        }
        if should_skip(&chars[start..end]) {
            mask[start..end].iter_mut().for_each(|m| *m = true);
        }
        start = end;
    }
    mask
}

fn should_skip(chunk: &[char]) -> bool {
    let mut has_letter = false;
    let mut has_digit = false;
    for (i, &ch) in chunk.iter().enumerate() {
        match ch {
            'q' | 'w' | 'x' | 'Q' | 'W' | 'X' | '@' | '/' | '\\' | '_' | '#' => return true,
            ':' if chunk.get(i + 1) == Some(&'/') => return true,
            '0'..='9' => has_digit = true,
            _ if classify(ch).folded != 0 && ch.is_alphabetic() => has_letter = true,
            _ => {}
        }
    }
    has_letter && has_digit
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alphabet::LABEL_BIT;

    /// A tiny model: "s" before "e" is "ş"; capital I followed by "s" is "İ".
    fn toy() -> Restorer {
        // Shape 3 is (1 left, 1 right, harmony): boundary before, "e" (code 5)
        // after, no vowel yet in the word.
        let s = encode(Target::S, 3, &Window { left: [0; 8], right: [5, 0, 0, 0, 0, 0, 0], harmony: 0 });
        let prior_i = encode(Target::I, 0, &Window::default());
        let mut entries = vec![s | LABEL_BIT, prior_i];
        Restorer::new(Model::from_vec(Model::write(&mut entries)).unwrap())
    }

    #[test]
    fn keeps_existing_diacritics() {
        let restorer = toy();
        assert_eq!(restorer.restore("şeker ığdır", Letters::OCR), "şeker ığdır");
    }

    #[test]
    fn skips_urls_codes_and_foreign_words() {
        let restorer = toy();
        for text in ["https://se.example", "se@mail", "TR12SE34", "Wise"] {
            assert_eq!(restorer.restore(text, Letters::ALL), text);
        }
    }

    #[test]
    fn capital_i_defaults_to_dotted_without_evidence() {
        let restorer = toy();
        assert_eq!(restorer.restore("I", Letters::OCR), "İ");
        assert_eq!(restorer.restore("i", Letters::OCR), "i");
    }

    #[test]
    fn respects_selected_letters() {
        let restorer = toy();
        assert_eq!(restorer.restore(" se", Letters::NONE), " se");
        assert_eq!(restorer.restore(" se", Letters(Target::G.bit())), " se");
    }
}
