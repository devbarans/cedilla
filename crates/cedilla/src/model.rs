//! The `.cdl` model format.
//!
//! ```text
//! offset  size  field
//! 0       4     magic "CDL1"
//! 4       2     format version (1), little endian
//! 6       2     number of window shapes (12)
//! 8       4     number of entries
//! 12      4     reserved (0)
//! 16      8*n   entries, little-endian u64, sorted by key
//! ```
//!
//! Each entry is a 62-bit context key with the decision in bit 63. Entries
//! are grouped by (target, shape); a segment table built at load time keeps
//! every lookup a binary search over one small group. The bytes are read in
//! place, so a model compiled into the binary costs no load time and no heap.

use std::borrow::Cow;
use std::fmt;

use crate::alphabet::{segment_of, KEY_MASK, LABEL_BIT, SHAPES};

pub const MAGIC: [u8; 4] = *b"CDL1";
pub const FORMAT_VERSION: u16 = 1;
pub const HEADER_LEN: usize = 16;

const SEGMENTS: usize = 6 * SHAPES.len();

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelError {
    TooShort,
    BadMagic,
    UnsupportedVersion(u16),
    ShapeMismatch(u16),
    LengthMismatch { expected: usize, actual: usize },
    Unsorted,
}

impl fmt::Display for ModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelError::TooShort => write!(f, "model data is shorter than its header"),
            ModelError::BadMagic => write!(f, "not a Cedilla model"),
            ModelError::UnsupportedVersion(v) => write!(f, "unsupported model format version {v}"),
            ModelError::ShapeMismatch(n) => write!(f, "model uses {n} window shapes, library expects {}", SHAPES.len()),
            ModelError::LengthMismatch { expected, actual } => {
                write!(f, "model data has {actual} bytes, header declares {expected}")
            }
            ModelError::Unsorted => write!(f, "model entries are not sorted"),
        }
    }
}

impl std::error::Error for ModelError {}

/// An immutable, thread-safe restoration model.
pub struct Model {
    bytes: Cow<'static, [u8]>,
    len: usize,
    /// `[start, end)` entry range for each (target, shape) pair.
    segments: [(u32, u32); SEGMENTS],
}

impl fmt::Debug for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Model").field("entries", &self.len).finish()
    }
}

impl Model {
    /// Uses bytes that live for the whole program, such as `include_bytes!`.
    pub fn from_static(bytes: &'static [u8]) -> Result<Model, ModelError> {
        Self::parse(Cow::Borrowed(bytes))
    }

    /// Takes ownership of model bytes read at run time.
    pub fn from_vec(bytes: Vec<u8>) -> Result<Model, ModelError> {
        Self::parse(Cow::Owned(bytes))
    }

    fn parse(bytes: Cow<'static, [u8]>) -> Result<Model, ModelError> {
        if bytes.len() < HEADER_LEN {
            return Err(ModelError::TooShort);
        }
        if bytes[0..4] != MAGIC {
            return Err(ModelError::BadMagic);
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != FORMAT_VERSION {
            return Err(ModelError::UnsupportedVersion(version));
        }
        let shapes = u16::from_le_bytes([bytes[6], bytes[7]]);
        if shapes as usize != SHAPES.len() {
            return Err(ModelError::ShapeMismatch(shapes));
        }
        let len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
        let expected = HEADER_LEN + len * 8;
        if bytes.len() != expected {
            return Err(ModelError::LengthMismatch { expected, actual: bytes.len() });
        }

        let mut model = Model { bytes, len, segments: [(0, 0); SEGMENTS] };
        let mut previous = 0u64;
        let mut current = usize::MAX;
        for i in 0..len {
            let key = model.entry(i) & KEY_MASK;
            if i > 0 && key <= previous {
                return Err(ModelError::Unsorted);
            }
            previous = key;
            let (target, shape) = segment_of(key);
            let segment = target as usize * SHAPES.len() + shape as usize;
            if segment >= SEGMENTS {
                return Err(ModelError::Unsorted);
            }
            if segment != current {
                model.segments[segment].0 = i as u32;
                current = segment;
            }
            model.segments[segment].1 = (i + 1) as u32;
        }
        Ok(model)
    }

    #[inline(always)]
    fn entry(&self, index: usize) -> u64 {
        let start = HEADER_LEN + index * 8;
        let mut raw = [0u8; 8];
        raw.copy_from_slice(&self.bytes[start..start + 8]);
        u64::from_le_bytes(raw)
    }

    /// Number of stored contexts.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Size of the model data in bytes.
    pub fn byte_len(&self) -> usize {
        self.bytes.len()
    }

    /// The stored decision for a key, if the model has that context.
    #[inline]
    pub fn lookup(&self, key: u64) -> Option<bool> {
        let (target, shape) = segment_of(key);
        let (mut low, mut high) = self.segments[target as usize * SHAPES.len() + shape as usize];
        while low < high {
            let mid = low + (high - low) / 2;
            let entry = self.entry(mid as usize);
            let stored = entry & KEY_MASK;
            if stored == key {
                return Some(entry & LABEL_BIT != 0);
            }
            if stored < key {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        None
    }

    /// Serializes entries (key with decision bit) into the `.cdl` format.
    /// Entries are sorted here, so callers may pass them in any order.
    pub fn write(entries: &mut [u64]) -> Vec<u8> {
        entries.sort_unstable_by_key(|entry| entry & KEY_MASK);
        let mut out = Vec::with_capacity(HEADER_LEN + entries.len() * 8);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&(SHAPES.len() as u16).to_le_bytes());
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        for entry in entries.iter() {
            out.extend_from_slice(&entry.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alphabet::{encode, Target, Window};

    #[test]
    fn round_trip() {
        let window = Window { left: [3, 0, 0, 0, 0, 0, 0, 0], right: [9, 0, 0, 0, 0, 0, 0], harmony: 1 };
        let a = encode(Target::S, 2, &window);
        let b = encode(Target::G, 0, &window);
        let mut entries = vec![a | LABEL_BIT, b];
        let bytes = Model::write(&mut entries);
        let model = Model::from_vec(bytes).unwrap();
        assert_eq!(model.len(), 2);
        assert_eq!(model.lookup(a), Some(true));
        assert_eq!(model.lookup(b), Some(false));
        assert_eq!(model.lookup(encode(Target::S, 3, &window)), None);
    }

    #[test]
    fn rejects_bad_data() {
        assert_eq!(Model::from_vec(vec![0; 4]).unwrap_err(), ModelError::TooShort);
        assert_eq!(Model::from_vec(vec![0; 16]).unwrap_err(), ModelError::BadMagic);
        let mut bytes = Model::write(&mut []);
        bytes.push(0);
        assert!(matches!(Model::from_vec(bytes).unwrap_err(), ModelError::LengthMismatch { .. }));
    }
}
