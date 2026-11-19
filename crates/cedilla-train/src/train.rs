//! Model training.
//!
//! Window shapes are processed from the most general to the most specific.
//! For each context the majority decision is compared with what the already
//! kept, more general contexts would predict. Only contexts that change the
//! prediction are stored, so the model holds exceptions to shorter rules
//! rather than every n-gram seen. Inference picks the most specific stored
//! context, which reproduces the unpruned decision for every context that
//! met the count threshold.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::time::Instant;

use cedilla::alphabet::{encode, Target, Window, LABEL_BIT, SHAPES};

use crate::corpus::Sample;

/// Multiplicative hasher for integer keys; much faster than SipHash and
/// adequate because keys are not attacker controlled.
#[derive(Default)]
pub struct FastHasher(u64);

impl Hasher for FastHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0.rotate_left(5) ^ byte as u64).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
        }
    }

    #[inline]
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(5) ^ value).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }

    #[inline]
    fn finish(&self) -> u64 {
        self.0 ^ (self.0 >> 29)
    }
}

pub type FastMap<K, V> = HashMap<K, V, BuildHasherDefault<FastHasher>>;

pub struct Options {
    /// Minimum number of occurrences before a context may be stored.
    pub min_count: u32,
    /// Minimum share of the majority decision (0.5 to 1.0).
    pub min_confidence: f64,
}

pub struct Report {
    pub positions: u64,
    pub kept_per_shape: Vec<usize>,
}

struct Counter {
    counts: [u32; 2],
    fallback: bool,
}

fn fallback(kept: &FastMap<u64, bool>, target: Target, window: &Window, below: usize) -> bool {
    for shape in (0..below).rev() {
        if let Some(&decision) = kept.get(&encode(target, shape, window)) {
            return decision;
        }
    }
    false
}

/// Returns model entries (key with decision bit).
pub fn train(samples: &[Sample], options: &Options) -> (Vec<u64>, Report) {
    let positions: u64 = samples.iter().map(|s| s.targets.len() as u64).sum();
    let mut kept: FastMap<u64, bool> = FastMap::default();
    let mut kept_per_shape = Vec::with_capacity(SHAPES.len());

    for (shape, spec) in SHAPES.iter().enumerate() {
        let started = Instant::now();
        let mut counts: FastMap<u64, Counter> = FastMap::default();
        for sample in samples {
            for &(index, target, alt, harmony) in &sample.targets {
                let window = Window::around(&sample.exact, &sample.folded, index as usize, harmony);
                let key = encode(target, shape, &window);
                let counter = counts.entry(key).or_insert_with(|| Counter {
                    counts: [0, 0],
                    fallback: fallback(&kept, target, &window, shape),
                });
                counter.counts[alt as usize] += 1;
            }
        }

        let before = kept.len();
        for (key, counter) in counts {
            let [base, alt] = counter.counts;
            let total = base + alt;
            let decision = alt > base;
            if shape == 0 {
                kept.insert(key, decision);
                continue;
            }
            let share = base.max(alt) as f64 / total as f64;
            if total >= options.min_count && share >= options.min_confidence && decision != counter.fallback {
                kept.insert(key, decision);
            }
        }
        kept_per_shape.push(kept.len() - before);
        eprintln!(
            "  shape {:>2} ({},{}{}): kept {:>8} contexts ({:.1}s)",
            shape,
            spec.left,
            spec.right,
            if spec.harmony { ",h" } else { "" },
            kept.len() - before,
            started.elapsed().as_secs_f64()
        );
    }

    let entries = kept
        .into_iter()
        .map(|(key, decision)| if decision { key | LABEL_BIT } else { key })
        .collect();
    (entries, Report { positions, kept_per_shape })
}
