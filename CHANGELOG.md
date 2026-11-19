# Changelog

## 0.1.0 – 2026-11-19

First release.

- Rust core library with left-to-right restoration of `ç ğ ı İ ö ş ü` using a pruned variable-order context model with vowel-harmony features.
- Turkish model `tr-v1` (253 KB, 31,689 contexts) trained on Tatoeba.
- `cedilla-train` command-line tool to train, evaluate and benchmark models.
- C ABI with caller-owned buffers.
- Swift package with a prebuilt XCFramework for iOS, the iOS Simulator and macOS.
