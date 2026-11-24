# Cedilla

Fast, on-device restoration of Turkish letters: `ç ğ ı İ ö ş ü`.

Apple's Vision text recognizer had no Turkish model before iOS 26. Its Latin model reads Turkish text well but returns `s`, `g` and `i`/`I` for `ş`, `ğ` and `ı`/`İ`, so a scanned "Kırşehir" comes back as "Kirsehir"; the Turkish model of iOS 26 still drops some of these letters and mixes up `ı` and `i` in capitals. Cedilla puts those letters back. It also restores text typed on keyboards without Turkish characters.

```
Kirsehir'de yasiyor                           →  Kırşehir'de yaşıyor
ISTANBUL ÜNIVERSITESI                         →  İSTANBUL ÜNİVERSİTESİ
Guvenliginiz icin sifrenizi paylasmayiniz.    →  Güvenliğiniz için şifrenizi paylaşmayınız.
```

- **Accurate**: 99.4% of words restored correctly on held-out text and on formal documents.
- **Fast**: about 0.3 ms per 3,000-character page, around 10 million characters per second on one core.
- **Small**: the model is 253 KB and is compiled into the library.
- **Private**: runs entirely on the device. No network, no account, no third-party service.
- **Safe**: the core library is written in Rust with `#![forbid(unsafe_code)]` and has no dependencies.

## Accuracy

Measured with `cedilla-train eval` on text the model never saw during training.

| Test set | Letters | Letter accuracy | Word accuracy | Without Cedilla (words) |
| --- | --- | --- | --- | --- |
| Tatoeba held-out (37,515 sentences) | OCR: ğ ı/İ ş | 99.57% | 99.41% | 56.04% |
| Tatoeba held-out | All six | 99.51% | 99.28% | 52.99% |
| Formal documents (`eval/documents-tr.txt`) | OCR: ğ ı/İ ş | 99.56% | 99.39% | 48.78% |
| Formal documents | All six | 99.69% | 99.47% | 43.09% |

Words are counted only when they contain at least one ambiguous letter. The remaining errors are mostly rare proper nouns ("Iğdır") and loanwords that break vowel harmony ("asgari").

## Performance

Apple M-series Mac, single thread, release build:

| Measure | Result |
| --- | --- |
| Throughput | ~10.6 M chars/s |
| 3,000-character page | 0.28 ms |
| Model load | none (read in place) |
| Heap per call | input-sized buffers only |
| iOS static library slice | 2.4 MB before app linking and dead stripping |

## How it works

1. **Two alphabets.** Text is mapped to 5-bit *folded* codes, where `s` and `ş` are the same letter, and to 6-bit *exact* codes, where they differ.
2. **Left-to-right decoding.** For each ambiguous letter, the context is up to eight already restored characters on the left, up to seven folded characters on the right, and the last vowel of the current word. Each decision is written back before the next letter is decoded, so vowel harmony carries through long suffix chains ("gösterilmiştir", "değerlendirilmesini").
3. **Back-off.** Sixteen window shapes run from general to specific. The restorer uses the most specific context the model knows and falls back to shorter ones.
4. **Pruned model.** Training stores a context only when it changes the decision of the shorter contexts. The model is a list of exceptions to simpler rules: 31,689 contexts instead of millions of n-grams.
5. **Compact lookups.** Each entry is one 64-bit word: target letter, window shape and a 55-bit context hash, with the decision in the top bit. Entries are sorted and grouped, so every lookup is a short binary search.

Letters that already carry a diacritic are kept. URLs, e-mail addresses, identifiers that mix letters and digits, and words with `q`, `w` or `x` are left unchanged.

## Usage

### Swift (iOS 15+, macOS 12+)

Add the package in Xcode (**File → Add Package Dependencies…**) with the URL of this repository, or in `Package.swift`:

```swift
.package(url: "https://github.com/devbarans/cedilla.git", from: "0.1.0")
```

```swift
import Cedilla

// Vision OCR output. Vision always loses ş, ğ and ı/İ and sometimes drops
// ç, ö and ü too, so restoring all six letters is the safer default.
// Letters Vision did return with a diacritic are always kept.
let text = Cedilla.restore(recognizedText, letters: .all)

// Only the three letters Vision never produces.
let minimal = Cedilla.restore(recognizedText, letters: .ocr)

// Text typed without Turkish characters.
let typed = Cedilla.restore("Ogrenci belgesi", letters: .all)   // "Öğrenci belgesi"

// Search keys that match both spellings.
Cedilla.fold("KIRŞEHİR") == Cedilla.fold("Kirsehir")             // true
```

The repository is private, so Xcode needs a GitHub account with access (**Settings → Accounts**).

### Rust

```toml
[dependencies]
cedilla = { git = "https://github.com/devbarans/cedilla.git" }
```

```rust
use cedilla::{Letters, Restorer};

let restorer = Restorer::turkish();
assert_eq!(restorer.restore("Kirsehir'de yasiyor", Letters::OCR), "Kırşehir'de yaşıyor");
```

### C

See [`crates/cedilla-ffi/include/cedilla.h`](crates/cedilla-ffi/include/cedilla.h). Output goes into caller-owned buffers, so nothing has to be freed.

## Repository layout

```
crates/cedilla        Core library: alphabet, model format, restorer
crates/cedilla-train  Command-line trainer, evaluator and benchmark
crates/cedilla-ffi    C ABI and header
apple/                Swift package sources, tests and the prebuilt XCFramework
models/tr-v1.cdl      Bundled Turkish model
eval/                 Evaluation text
scripts/              Build scripts
```

## Development

```bash
cargo test --workspace          # Rust tests
./scripts/build-apple.sh        # rebuild apple/CedillaCore.xcframework
swift test                      # Swift package tests
```

### Training a model

The bundled model was trained on Turkish sentences from [Tatoeba](https://tatoeba.org) (CC BY 2.0 FR). Any UTF-8 corpus with correct Turkish spelling works: plain text with one sentence per line, or TSV with `--column`.

```bash
curl -LO https://downloads.tatoeba.org/exports/per_language/tur/tur_sentences.tsv.bz2
bunzip2 tur_sentences.tsv.bz2

cargo run --release -p cedilla-train -- train --corpus tur_sentences.tsv --column 3 --out models/tr-v1.cdl
cargo run --release -p cedilla-train -- eval  --model models/tr-v1.cdl --corpus tur_sentences.tsv --column 3 --letters ocr
cargo run --release -p cedilla-train -- eval  --model models/tr-v1.cdl --corpus eval/documents-tr.txt --split all --mistakes
cargo run --release -p cedilla-train -- bench --model models/tr-v1.cdl --corpus eval/documents-tr.txt
```

Every 20th line is held out from training and used by `eval`. Training on the full Tatoeba set takes about eight seconds and 450 MB of memory.

## License

Proprietary. Copyright (c) 2026 devbarans. All rights reserved. See [LICENSE](LICENSE).

The bundled model is derived from Tatoeba data under CC BY 2.0 FR. See [NOTICE](NOTICE).
