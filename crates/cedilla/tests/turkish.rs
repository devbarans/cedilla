//! Behaviour of the bundled Turkish model on realistic input.

use cedilla::{fold, Letters, Restorer};

fn ocr(text: &str) -> String {
    Restorer::turkish().restore(text, Letters::OCR)
}

fn ascii(text: &str) -> String {
    Restorer::turkish().restore(text, Letters::ALL)
}

#[test]
fn restores_vision_ocr_output() {
    // Vision keeps ç, ö and ü but returns s, g and i/I for ş, ğ and ı/İ.
    let cases = [
        ("Kirsehir'de yasiyor", "Kırşehir'de yaşıyor"),
        ("Ögrenci belgesi ektedir.", "Öğrenci belgesi ektedir."),
        ("ISTANBUL ÜNIVERSITESI", "İSTANBUL ÜNİVERSİTESİ"),
        ("Isçinin ücreti her ayin son is günü ödenir.", "İşçinin ücreti her ayın son iş günü ödenir."),
        ("Sikâyet ve önerileriniz için bize yazin.", "Şikâyet ve önerileriniz için bize yazın."),
        ("Dogum yeri: Kirsehir", "Doğum yeri: Kırşehir"),
        ("Basvurumun degerlendirilmesini arz ederim.", "Başvurumun değerlendirilmesini arz ederim."),
    ];
    for (input, expected) in cases {
        assert_eq!(ocr(input), expected, "input: {input}");
    }
}

#[test]
fn restores_text_typed_without_turkish_letters() {
    let cases = [
        ("Ogrenci belgesi", "Öğrenci belgesi"),
        ("Musteri hizmetleri", "Müşteri hizmetleri"),
        ("Cocugunuzun asi kartini teslim ediniz.", "Çocuğunuzun aşı kartını teslim ediniz."),
        ("Guvenliginiz icin sifrenizi kimseyle paylasmayiniz.", "Güvenliğiniz için şifrenizi kimseyle paylaşmayınız."),
    ];
    for (input, expected) in cases {
        assert_eq!(ascii(input), expected, "input: {input}");
    }
}

#[test]
fn keeps_letters_that_already_have_diacritics() {
    let text = "çğıöşü ÇĞÖŞÜ İ";
    assert_eq!(ascii(text), text);
}

#[test]
fn leaves_urls_codes_and_numbers_alone() {
    for text in [
        "https://www.turkiye.gov.tr/belge-dogrulama",
        "destek@example.com",
        "TR33 0006 1005 1978 6457 8413 26",
        "Belge no: ABC123DEF",
        "0850 222 00 00",
    ] {
        let restored = ocr(text);
        for (a, b) in text.split_whitespace().zip(restored.split_whitespace()) {
            if a.chars().any(|c| c.is_ascii_digit()) || a.contains('/') || a.contains('@') {
                assert_eq!(a, b, "changed {a}");
            }
        }
    }
}

#[test]
fn output_has_same_number_of_characters() {
    let input = "Sözlesmenin süresi bir yil olup taraflardan biri feshetmedigi takdirde ayni sartlarla uzar.";
    assert_eq!(ocr(input).chars().count(), input.chars().count());
}

#[test]
fn restored_text_folds_back_to_input() {
    let input = "Kiralanan tasinmaz Kirsehir ili, Merkez ilçesi, Cumhuriyet Mahallesi'nde bulunmaktadir.";
    assert_eq!(fold(&ocr(input)), fold(input));
}

#[test]
fn empty_and_untouched_inputs() {
    assert_eq!(ocr(""), "");
    assert_eq!(ocr("   \n\t"), "   \n\t");
    assert_eq!(ocr("12.03.1996"), "12.03.1996");
    assert_eq!(Restorer::turkish().restore("yasiyor", Letters::NONE), "yasiyor");
}

#[test]
fn safe_to_share_between_threads() {
    let handles: Vec<_> = (0..8)
        .map(|_| std::thread::spawn(|| ocr("Kirsehir'de yasiyor")))
        .collect();
    for handle in handles {
        assert_eq!(handle.join().unwrap(), "Kırşehir'de yaşıyor");
    }
}

#[test]
fn bundled_model_is_compact() {
    let model = Restorer::turkish().model();
    assert!(model.byte_len() < 1_000_000, "model is {} bytes", model.byte_len());
    assert!(model.len() > 1_000);
}
