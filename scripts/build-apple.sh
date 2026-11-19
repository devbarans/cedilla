#!/usr/bin/env bash
# Builds apple/CedillaCore.xcframework from the Rust C ABI.
#
# Slices:
#   ios-arm64                   iPhone and iPad
#   ios-arm64_x86_64-simulator  Simulator on Apple silicon and Intel Macs
#   macos-arm64_x86_64          macOS, used by `swift test`
#
# Requirements: rustup, Xcode command line tools.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/apple/CedillaCore.xcframework"
BUILD="$ROOT/build/apple"
HEADERS="$ROOT/crates/cedilla-ffi/include"
LIB="libcedilla_ffi.a"

export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-15.0}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-12.0}"

TARGETS=(
  aarch64-apple-ios
  aarch64-apple-ios-sim
  x86_64-apple-ios
  aarch64-apple-darwin
  x86_64-apple-darwin
)

rustup target add "${TARGETS[@]}" >/dev/null

for target in "${TARGETS[@]}"; do
  echo "==> cargo build --target $target"
  cargo build --manifest-path "$ROOT/Cargo.toml" -p cedilla-ffi --release --target "$target"
done

rm -rf "$BUILD" "$OUT"
mkdir -p "$BUILD/ios" "$BUILD/simulator" "$BUILD/macos"

cp "$ROOT/target/aarch64-apple-ios/release/$LIB" "$BUILD/ios/$LIB"
lipo -create \
  "$ROOT/target/aarch64-apple-ios-sim/release/$LIB" \
  "$ROOT/target/x86_64-apple-ios/release/$LIB" \
  -output "$BUILD/simulator/$LIB"
lipo -create \
  "$ROOT/target/aarch64-apple-darwin/release/$LIB" \
  "$ROOT/target/x86_64-apple-darwin/release/$LIB" \
  -output "$BUILD/macos/$LIB"

# Remove local symbols and debug info; the linker of the host app still
# dead-strips anything it does not reference.
for slice in ios simulator macos; do
  strip -S -x "$BUILD/$slice/$LIB" 2>/dev/null || true
done

xcodebuild -create-xcframework \
  -library "$BUILD/ios/$LIB" -headers "$HEADERS" \
  -library "$BUILD/simulator/$LIB" -headers "$HEADERS" \
  -library "$BUILD/macos/$LIB" -headers "$HEADERS" \
  -output "$OUT" >/dev/null

echo "==> $OUT"
du -sh "$OUT"/*/ | sed "s|$OUT/||"
