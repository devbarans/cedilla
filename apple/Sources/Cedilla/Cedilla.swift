import CedillaCore

/// Restores Turkish letters (`ç ğ ı İ ö ş ü`) in text that lost them.
///
/// Everything runs on the device with a 250 KB model compiled into the
/// library. All functions are thread-safe and allocation-light: a typical
/// 3,000-character page takes well under a millisecond.
///
/// ```swift
/// Cedilla.restore("Kirsehir'de yasiyor", letters: .ocr)  // "Kırşehir'de yaşıyor"
/// Cedilla.fold("KIRŞEHİR")                              // "kirsehir"
/// ```
public enum Cedilla {
    /// Letters to restore.
    public struct Letters: OptionSet, Sendable, Hashable {
        public let rawValue: UInt32

        public init(rawValue: UInt32) {
            self.rawValue = rawValue
        }

        /// `c` → `ç`
        public static let c = Letters(rawValue: 1 << 0)
        /// `g` → `ğ`
        public static let g = Letters(rawValue: 1 << 1)
        /// `i` → `ı` and `I` → `İ`
        public static let i = Letters(rawValue: 1 << 2)
        /// `o` → `ö`
        public static let o = Letters(rawValue: 1 << 3)
        /// `s` → `ş`
        public static let s = Letters(rawValue: 1 << 4)
        /// `u` → `ü`
        public static let u = Letters(rawValue: 1 << 5)

        /// The letters Apple's Vision OCR never produces. Vision usually keeps
        /// `ç`, `ö` and `ü` but can drop them; use `.all` to cover that too.
        public static let ocr: Letters = [.g, .i, .s]
        /// All six letters, for text typed without Turkish characters.
        public static let all: Letters = [.c, .g, .i, .o, .s, .u]
    }

    /// Returns `text` with the selected Turkish letters restored.
    ///
    /// Letters that already carry a diacritic are kept. URLs, e-mail
    /// addresses, identifiers that mix letters and digits, and words with
    /// `q`, `w` or `x` are left unchanged.
    public static func restore(_ text: String, letters: Letters = .all) -> String {
        guard !text.isEmpty, !letters.isEmpty else { return text }
        return call(text, capacity: cedilla_restore_capacity) { input, length, output, capacity in
            cedilla_restore(input, length, letters.rawValue, output, capacity)
        }
    }

    /// Lower-cases and removes Turkish diacritics, for search keys:
    /// `"KIRŞEHİR"` and `"Kirsehir"` both fold to `"kirsehir"`.
    public static func fold(_ text: String) -> String {
        guard !text.isEmpty else { return text }
        return call(text, capacity: { $0 + 16 }) { input, length, output, capacity in
            cedilla_fold(input, length, output, capacity)
        }
    }

    /// Version of the native library.
    public static var version: String {
        String(cString: cedilla_version())
    }

    private typealias Function = (UnsafePointer<UInt8>?, Int, UnsafeMutablePointer<UInt8>?, Int) -> Int

    private static func call(_ text: String, capacity: (Int) -> Int, _ function: Function) -> String {
        var input = text
        return input.withUTF8 { source in
            var size = capacity(source.count)
            while true {
                var written = 0
                let result = String(unsafeUninitializedCapacity: size) { buffer in
                    written = function(source.baseAddress, source.count, buffer.baseAddress, buffer.count)
                    return written <= buffer.count ? written : 0
                }
                if written <= size {
                    return result
                }
                size = written
            }
        }
    }
}
