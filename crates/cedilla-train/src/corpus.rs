//! Corpus loading and the deterministic train/test split.

use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::path::Path;

use cedilla::alphabet::{vowel_class, Collapsed, Target, BOUNDARY};

/// Every n-th line is held out for evaluation and never used for training.
pub const HOLDOUT_EVERY: usize = 20;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Split {
    Train,
    Test,
    All,
}

/// Reads sentences from a plain-text file (one per line) or a TSV file,
/// taking the given 1-based column.
pub fn read_lines(path: &Path, column: Option<usize>, split: Split) -> io::Result<Vec<String>> {
    let reader = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut lines = Vec::new();
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let held_out = index % HOLDOUT_EVERY == 0;
        match split {
            Split::Train if held_out => continue,
            Split::Test if !held_out => continue,
            _ => {}
        }
        let text = match column {
            Some(column) => match line.split('\t').nth(column - 1) {
                Some(text) => text.to_owned(),
                None => continue,
            },
            None => line,
        };
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            lines.push(trimmed.to_owned());
        }
    }
    Ok(lines)
}

/// One sentence prepared for counting: exact and folded codes, and the
/// labelled targets with the vowel-harmony class seen before each of them.
pub struct Sample {
    pub exact: Vec<u8>,
    pub folded: Vec<u8>,
    /// (code index, target, diacritic form, harmony class)
    pub targets: Vec<(u32, Target, bool, u8)>,
}

impl Sample {
    pub fn new(text: &str) -> Sample {
        let chars: Vec<char> = text.chars().collect();
        let collapsed = Collapsed::new(&chars);
        let mut targets = Vec::new();
        let mut harmony = 0u8;
        for (info, &index) in collapsed.infos.iter().zip(collapsed.index_of.iter()) {
            if let Some(target) = info.target {
                targets.push((index, target, info.alt, harmony));
            }
            if info.folded == BOUNDARY {
                harmony = 0;
            } else {
                let vowel = vowel_class(info.exact);
                if vowel != 0 {
                    harmony = vowel;
                }
            }
        }
        Sample { exact: collapsed.exact, folded: collapsed.folded, targets }
    }
}
