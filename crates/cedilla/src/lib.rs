//! # Cedilla
//!
//! Restores the Turkish letters `ç ğ ı İ ö ş ü` in text that lost them, for
//! example OCR output (`"Kirsehir"` → `"Kırşehir"`) or text typed on a
//! keyboard without Turkish characters.
//!
//! The model is a variable-order context model. Text is decoded left to
//! right: for each ambiguous letter the restorer looks up the longest known
//! context (up to eight restored characters on the left, seven folded
//! characters on the right, and the last vowel of the word for vowel
//! harmony) and falls back to shorter contexts. Lookups are binary searches
//! over a sorted table that is read in place; there is no network access, no
//! allocation per lookup and no unsafe code.
//!
//! ```
//! use cedilla::{Letters, Restorer};
//!
//! let restorer = Restorer::turkish();
//! assert_eq!(restorer.restore("Kirsehir'de yasiyor", Letters::OCR), "Kırşehir'de yaşıyor");
//! ```

#![forbid(unsafe_code)]

pub mod alphabet;
pub mod model;
mod restore;

pub use alphabet::{fold, Letters, Target};
pub use model::{Model, ModelError};
pub use restore::Restorer;

/// Library version, as declared in `Cargo.toml`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
