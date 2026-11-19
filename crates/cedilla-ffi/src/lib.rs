//! C ABI for Cedilla.
//!
//! All functions take UTF-8 input as a pointer and length and write UTF-8
//! output into a caller-owned buffer, so no memory crosses the boundary and
//! nothing has to be freed. Each call returns the number of bytes the result
//! needs; when that is larger than `capacity`, nothing is written and the
//! caller retries with a larger buffer. [`cedilla_restore_capacity`] gives a
//! size that is always enough for restoration.

use std::ffi::c_char;
use std::slice;

use cedilla::{fold, Letters, Restorer};

/// Writes `result` into the caller's buffer if it fits.
///
/// # Safety
/// `output` must be valid for `capacity` bytes when non-null.
unsafe fn emit(result: &str, output: *mut u8, capacity: usize) -> usize {
    let bytes = result.as_bytes();
    if !output.is_null() && bytes.len() <= capacity {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), output, bytes.len());
    }
    bytes.len()
}

/// # Safety
/// `input` must be valid for `length` bytes when non-null.
unsafe fn input_str<'a>(input: *const u8, length: usize) -> std::borrow::Cow<'a, str> {
    if input.is_null() || length == 0 {
        return std::borrow::Cow::Borrowed("");
    }
    String::from_utf8_lossy(slice::from_raw_parts(input, length))
}

/// Upper bound of the output size of `cedilla_restore` for `length` input
/// bytes. Every restored letter grows from one to two bytes.
#[no_mangle]
pub extern "C" fn cedilla_restore_capacity(length: usize) -> usize {
    length.saturating_mul(2)
}

/// Restores Turkish letters with the bundled model.
///
/// `letters` is a bit set: 1 = ç, 2 = ğ, 4 = ı/İ, 8 = ö, 16 = ş, 32 = ü.
/// Use 22 for Vision OCR output and 63 for ASCII text.
///
/// # Safety
/// `input` must be valid for `length` bytes, `output` for `capacity` bytes.
#[no_mangle]
pub unsafe extern "C" fn cedilla_restore(
    input: *const u8,
    length: usize,
    letters: u32,
    output: *mut u8,
    capacity: usize,
) -> usize {
    let text = input_str(input, length);
    let restored = Restorer::turkish().restore(&text, Letters(letters & Letters::ALL.0));
    emit(&restored, output, capacity)
}

/// Lower-cases and removes Turkish diacritics, for search keys.
///
/// # Safety
/// `input` must be valid for `length` bytes, `output` for `capacity` bytes.
#[no_mangle]
pub unsafe extern "C" fn cedilla_fold(input: *const u8, length: usize, output: *mut u8, capacity: usize) -> usize {
    let text = input_str(input, length);
    emit(&fold(&text), output, capacity)
}

/// Library version as a NUL-terminated string with static lifetime.
#[no_mangle]
pub extern "C" fn cedilla_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr() as *const c_char
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_round_trip() {
        let input = "Kirsehir'de yasiyor";
        let mut buffer = vec![0u8; cedilla_restore_capacity(input.len())];
        let written = unsafe { cedilla_restore(input.as_ptr(), input.len(), 22, buffer.as_mut_ptr(), buffer.len()) };
        assert_eq!(std::str::from_utf8(&buffer[..written]).unwrap(), "Kırşehir'de yaşıyor");
    }

    #[test]
    fn reports_required_size_without_writing() {
        let input = "yasiyor";
        let mut small = [0u8; 2];
        let needed = unsafe { cedilla_restore(input.as_ptr(), input.len(), 63, small.as_mut_ptr(), small.len()) };
        assert!(needed > small.len());
        assert_eq!(small, [0, 0]);
    }

    #[test]
    fn null_and_empty_input() {
        let written = unsafe { cedilla_restore(std::ptr::null(), 0, 63, std::ptr::null_mut(), 0) };
        assert_eq!(written, 0);
    }

    #[test]
    fn fold_and_version() {
        let input = "KIRŞEHİR";
        let mut buffer = vec![0u8; 32];
        let written = unsafe { cedilla_fold(input.as_ptr(), input.len(), buffer.as_mut_ptr(), buffer.len()) };
        assert_eq!(&buffer[..written], b"kirsehir");
        let version = unsafe { std::ffi::CStr::from_ptr(cedilla_version()) };
        assert_eq!(version.to_str().unwrap(), env!("CARGO_PKG_VERSION"));
    }
}
