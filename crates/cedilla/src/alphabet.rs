//! Character classes, context windows and keys.
//!
//! Two alphabets are used:
//!
//! - The *exact* alphabet (6 bits) keeps Turkish letters apart (`s` and `ş`
//!   differ). It describes text to the left of a position, which has already
//!   been restored when decoding left to right.
//! - The *folded* alphabet (5 bits) merges letters with their diacritic forms
//!   (`s` and `ş` are the same). It describes text to the right, which is
//!   still undecided.
//!
//! Each window also carries the last vowel of the current word. Turkish
//! suffixes follow vowel harmony, so that vowel decides most `ı`/`i` and
//! `u`/`ü` choices even when it lies outside the character window.

/// Word boundary: spaces, punctuation and any character outside the alphabet.
pub const BOUNDARY: u8 = 0;
/// Any decimal digit.
pub const DIGIT: u8 = 27;
/// Apostrophes, which in Turkish separate a proper noun from its suffixes.
pub const APOSTROPHE: u8 = 28;

const EXACT_C: u8 = 29;
const EXACT_G: u8 = 30;
const EXACT_DOTLESS_I: u8 = 31;
const EXACT_O: u8 = 32;
const EXACT_S: u8 = 33;
const EXACT_U: u8 = 34;

/// Letters whose diacritic form can be restored.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Target {
    /// `c` / `ç`
    C = 0,
    /// `g` / `ğ`
    G = 1,
    /// `i` / `ı` (and `İ` / `I` in upper case)
    I = 2,
    /// `o` / `ö`
    O = 3,
    /// `s` / `ş`
    S = 4,
    /// `u` / `ü`
    U = 5,
}

impl Target {
    pub const ALL: [Target; 6] = [Target::C, Target::G, Target::I, Target::O, Target::S, Target::U];

    /// Bit used by [`Letters`].
    #[inline]
    pub fn bit(self) -> u32 {
        1 << (self as u32)
    }

    /// Exact code of the base (`false`) or diacritic (`true`) form.
    #[inline]
    pub fn exact_code(self, alt: bool) -> u8 {
        match (self, alt) {
            (Target::C, false) => 3,
            (Target::G, false) => 7,
            (Target::I, false) => 9,
            (Target::O, false) => 15,
            (Target::S, false) => 19,
            (Target::U, false) => 21,
            (Target::C, true) => EXACT_C,
            (Target::G, true) => EXACT_G,
            (Target::I, true) => EXACT_DOTLESS_I,
            (Target::O, true) => EXACT_O,
            (Target::S, true) => EXACT_S,
            (Target::U, true) => EXACT_U,
        }
    }
}

/// A set of letters to restore.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Letters(pub u32);

impl Letters {
    pub const NONE: Letters = Letters(0);
    /// All six letters: use for text typed without Turkish characters.
    pub const ALL: Letters = Letters(0b11_1111);
    /// `ğ`, `ı`/`İ` and `ş`: the letters Apple's Vision OCR never produces.
    /// Vision usually keeps `ç`, `ö` and `ü` but can drop them; use
    /// [`Letters::ALL`] to cover that as well.
    pub const OCR: Letters = Letters(0b01_0110);

    #[inline]
    pub fn contains(self, target: Target) -> bool {
        self.0 & target.bit() != 0
    }

    #[inline]
    pub fn with(self, target: Target) -> Letters {
        Letters(self.0 | target.bit())
    }
}

/// How one character takes part in restoration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CharInfo {
    /// Folded 5-bit code.
    pub folded: u8,
    /// Exact 6-bit code.
    pub exact: u8,
    /// The restorable letter this character is a form of, if any.
    pub target: Option<Target>,
    /// True for the diacritic form (`ç ğ ı ö ş ü`, and dotless capital `I`).
    pub alt: bool,
    pub upper: bool,
}

const fn other(code: u8) -> CharInfo {
    CharInfo { folded: code, exact: code, target: None, alt: false, upper: false }
}

#[inline]
fn letter(ascii_lower: u8, alt: bool, upper: bool) -> CharInfo {
    let folded = ascii_lower - b'a' + 1;
    let target = match ascii_lower {
        b'c' => Some(Target::C),
        b'g' => Some(Target::G),
        b'i' => Some(Target::I),
        b'o' => Some(Target::O),
        b's' => Some(Target::S),
        b'u' => Some(Target::U),
        _ => None,
    };
    let exact = match target {
        Some(target) => target.exact_code(alt),
        None => folded,
    };
    CharInfo { folded, exact, target, alt, upper }
}

/// Classifies one character with Turkish casing rules
/// (`I` is the capital of `ı`, `İ` the capital of `i`).
#[inline]
pub fn classify(ch: char) -> CharInfo {
    match ch {
        'a'..='z' => letter(ch as u8, false, false),
        'I' => letter(b'i', true, true),
        'A'..='Z' => letter((ch as u8).to_ascii_lowercase(), false, true),
        '0'..='9' => other(DIGIT),
        '\'' | '\u{2019}' | '\u{2018}' | '\u{02BC}' => other(APOSTROPHE),
        'ç' => letter(b'c', true, false),
        'Ç' => letter(b'c', true, true),
        'ğ' => letter(b'g', true, false),
        'Ğ' => letter(b'g', true, true),
        'ı' => letter(b'i', true, false),
        'İ' => letter(b'i', false, true),
        'ö' => letter(b'o', true, false),
        'Ö' => letter(b'o', true, true),
        'ş' => letter(b's', true, false),
        'Ş' => letter(b's', true, true),
        'ü' => letter(b'u', true, false),
        'Ü' => letter(b'u', true, true),
        'â' => letter(b'a', false, false),
        'Â' => letter(b'a', false, true),
        'î' => letter(b'i', false, false),
        'Î' => letter(b'i', false, true),
        'û' => letter(b'u', false, false),
        'Û' => letter(b'u', false, true),
        _ => other(BOUNDARY),
    }
}

/// Vowel class (1..=8) of an exact code, or 0 for non-vowels.
#[inline]
pub fn vowel_class(exact: u8) -> u8 {
    match exact {
        1 => 1,               // a
        5 => 2,               // e
        EXACT_DOTLESS_I => 3, // ı
        9 => 4,               // i
        15 => 5,              // o
        EXACT_O => 6,         // ö
        21 => 7,              // u
        EXACT_U => 8,         // ü
        _ => 0,
    }
}

/// A context window shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    pub left: u8,
    pub right: u8,
    pub harmony: bool,
}

const fn shape(left: u8, right: u8, harmony: bool) -> Shape {
    Shape { left, right, harmony }
}

/// Window shapes from the most general to the most specific. Each shape
/// contains the previous one, so a longer context always includes every
/// shorter one.
pub const SHAPES: [Shape; 16] = [
    shape(0, 0, false),
    shape(0, 0, true),
    shape(1, 0, true),
    shape(1, 1, true),
    shape(2, 1, true),
    shape(2, 2, true),
    shape(3, 2, true),
    shape(3, 3, true),
    shape(4, 3, true),
    shape(4, 4, true),
    shape(5, 4, true),
    shape(5, 5, true),
    shape(6, 5, true),
    shape(7, 6, true),
    shape(8, 6, true),
    shape(8, 7, true),
];

pub const MAX_LEFT: usize = 8;
pub const MAX_RIGHT: usize = 7;

/// Bit 63 of a stored entry carries the decision.
pub const LABEL_BIT: u64 = 1 << 63;
pub const KEY_MASK: u64 = !LABEL_BIT;
const SHAPE_SHIFT: u32 = 55;
const TARGET_SHIFT: u32 = 59;
const CONTEXT_MASK: u64 = (1 << SHAPE_SHIFT) - 1;

/// The neighbourhood of one position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    /// Exact codes, nearest first.
    pub left: [u8; MAX_LEFT],
    /// Folded codes, nearest first.
    pub right: [u8; MAX_RIGHT],
    /// Vowel class of the last vowel in the current word, left of the target.
    pub harmony: u8,
}

impl Window {
    /// Reads the window around `index`. Positions outside the sequences read
    /// as boundaries.
    #[inline]
    pub fn around(exact: &[u8], folded: &[u8], index: usize, harmony: u8) -> Window {
        let mut window = Window { harmony, ..Window::default() };
        let left = MAX_LEFT.min(index);
        for k in 0..left {
            window.left[k] = exact[index - 1 - k];
        }
        let right = MAX_RIGHT.min(folded.len().saturating_sub(index + 1));
        window.right[..right].copy_from_slice(&folded[index + 1..index + 1 + right]);
        window
    }
}

#[inline]
fn mix(mut value: u64) -> u64 {
    // SplitMix64 finalizer.
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

/// Builds the 62-bit key `[target:3][shape:4][context hash:55]`.
///
/// Contexts are hashed because the longest shapes need more than 55 bits.
/// With fewer than a million stored contexts per model, the chance that an
/// unseen context collides with a stored one is below one in ten billion.
#[inline]
pub fn encode(target: Target, shape: usize, window: &Window) -> u64 {
    let spec = SHAPES[shape];
    let mut low = 0u64;
    for k in 0..spec.left as usize {
        low |= (window.left[k] as u64) << (6 * k);
    }
    let mut high = if spec.harmony { window.harmony as u64 | 0x10 } else { 0 };
    for k in 0..spec.right as usize {
        high |= (window.right[k] as u64) << (5 + 5 * k);
    }
    let context = if shape == 0 { 0 } else { mix(low ^ mix(high ^ 0x9e37_79b9_7f4a_7c15)) & CONTEXT_MASK };
    context | ((shape as u64) << SHAPE_SHIFT) | ((target as u64) << TARGET_SHIFT)
}

/// Target and shape of a key, used to index model segments.
#[inline]
pub fn segment_of(key: u64) -> (u8, u8) {
    (((key >> TARGET_SHIFT) & 0b111) as u8, ((key >> SHAPE_SHIFT) & 0b1111) as u8)
}

/// Code sequences for a piece of text, with runs of boundaries merged.
/// `index_of[i]` is the code index of the `i`-th character.
pub struct Collapsed {
    pub exact: Vec<u8>,
    pub folded: Vec<u8>,
    pub index_of: Vec<u32>,
    pub infos: Vec<CharInfo>,
}

impl Collapsed {
    pub fn new(chars: &[char]) -> Collapsed {
        let mut exact = Vec::with_capacity(chars.len());
        let mut folded = Vec::with_capacity(chars.len());
        let mut index_of = Vec::with_capacity(chars.len());
        let mut infos = Vec::with_capacity(chars.len());
        for &ch in chars {
            let info = classify(ch);
            if info.folded == BOUNDARY && folded.last() == Some(&BOUNDARY) {
                index_of.push((folded.len() - 1) as u32);
            } else {
                index_of.push(folded.len() as u32);
                folded.push(info.folded);
                exact.push(info.exact);
            }
            infos.push(info);
        }
        Collapsed { exact, folded, index_of, infos }
    }
}

/// Lower-cases and removes Turkish diacritics, for search and comparison:
/// `"KIRŞEHİR"` and `"Kirsehir"` both fold to `"kirsehir"`.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        let info = classify(ch);
        if (1..=26).contains(&info.folded) {
            out.push((b'a' + info.folded - 1) as char);
        } else {
            out.extend(ch.to_lowercase());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_casing() {
        assert_eq!(classify('I').target, Some(Target::I));
        assert!(classify('I').alt, "capital I is dotless");
        assert!(!classify('İ').alt, "capital İ is dotted");
        assert!(classify('ı').alt);
        assert!(!classify('i').alt);
        assert_eq!(classify('Ş').folded, classify('s').folded);
        assert_ne!(classify('ş').exact, classify('s').exact);
        assert_eq!(classify('I').exact, classify('ı').exact);
    }

    #[test]
    fn fold_matches_spellings() {
        assert_eq!(fold("KIRŞEHİR"), "kirsehir");
        assert_eq!(fold("Kirsehir"), "kirsehir");
        assert_eq!(fold("Iğdır'da"), "igdir'da");
    }

    #[test]
    fn boundaries_collapse() {
        let chars: Vec<char> = "a  ,  b".chars().collect();
        let collapsed = Collapsed::new(&chars);
        assert_eq!(collapsed.folded, vec![1, BOUNDARY, 2]);
        assert_eq!(collapsed.exact.len(), collapsed.folded.len());
        assert_eq!(collapsed.index_of[6], 2);
    }

    #[test]
    fn shapes_are_nested() {
        for pair in SHAPES.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            assert!(b.left >= a.left && b.right >= a.right && b.harmony >= a.harmony, "{a:?} -> {b:?}");
            assert!(b != a, "{a:?} repeats");
        }
        assert!(SHAPES.len() <= 16);
        let last = SHAPES[SHAPES.len() - 1];
        assert!(last.left as usize <= MAX_LEFT && last.right as usize <= MAX_RIGHT);
    }

    #[test]
    fn keys_distinguish_shapes_targets_and_harmony() {
        let window = Window { left: [1, 2, 3, 4, 5, 6, 7, 8], right: [7, 8, 9, 10, 11, 12, 13], harmony: 3 };
        let a = encode(Target::S, 3, &window);
        let b = encode(Target::S, 4, &window);
        let c = encode(Target::G, 3, &window);
        let d = encode(Target::S, 3, &Window { harmony: 4, ..window });
        assert_ne!(a, b);
        assert_ne!(a, c);
        assert_ne!(a, d);
        assert_eq!(a & LABEL_BIT, 0);
        assert_eq!(segment_of(a), (Target::S as u8, 3));
        // Characters outside the shape do not change the key.
        let mut far = window;
        far.left[7] = 20;
        assert_eq!(encode(Target::S, 3, &window), encode(Target::S, 3, &far));
    }

    #[test]
    fn vowel_classes() {
        assert_eq!(vowel_class(classify('ı').exact), 3);
        assert_eq!(vowel_class(classify('I').exact), 3);
        assert_eq!(vowel_class(classify('İ').exact), 4);
        assert_eq!(vowel_class(classify('ü').exact), 8);
        assert_eq!(vowel_class(classify('k').exact), 0);
    }
}
