import XCTest
@testable import Cedilla

final class CedillaTests: XCTestCase {
    func testRestoresVisionOCROutput() {
        XCTAssertEqual(Cedilla.restore("Kirsehir'de yasiyor", letters: .ocr), "Kırşehir'de yaşıyor")
        XCTAssertEqual(Cedilla.restore("ISTANBUL ÜNIVERSITESI", letters: .ocr), "İSTANBUL ÜNİVERSİTESİ")
        XCTAssertEqual(
            Cedilla.restore("Basvurumun degerlendirilmesini arz ederim.", letters: .ocr),
            "Başvurumun değerlendirilmesini arz ederim."
        )
    }

    func testRestoresASCIIText() {
        XCTAssertEqual(
            Cedilla.restore("Guvenliginiz icin sifrenizi kimseyle paylasmayiniz."),
            "Güvenliğiniz için şifrenizi kimseyle paylaşmayınız."
        )
    }

    func testKeepsCorrectLettersAndURLs() {
        XCTAssertEqual(Cedilla.restore("çğıöşü"), "çğıöşü")
        let url = "https://www.turkiye.gov.tr/belge-dogrulama"
        XCTAssertEqual(Cedilla.restore(url), url)
    }

    func testEmptyAndNoLetters() {
        XCTAssertEqual(Cedilla.restore(""), "")
        XCTAssertEqual(Cedilla.restore("yasiyor", letters: []), "yasiyor")
    }

    func testFold() {
        XCTAssertEqual(Cedilla.fold("KIRŞEHİR"), "kirsehir")
        XCTAssertEqual(Cedilla.fold("Kirsehir"), "kirsehir")
    }

    func testLongTextNeedsNoRetry() {
        let page = String(repeating: "Kiralanan tasinmaz Kirsehir ilinde bulunmaktadir. ", count: 200)
        let restored = Cedilla.restore(page, letters: .ocr)
        XCTAssertEqual(restored.count, page.count)
        XCTAssertTrue(restored.hasPrefix("Kiralanan taşınmaz Kırşehir ilinde bulunmaktadır."))
    }

    func testConcurrentUse() {
        DispatchQueue.concurrentPerform(iterations: 64) { _ in
            XCTAssertEqual(Cedilla.restore("Dogum yeri: Kirsehir", letters: .ocr), "Doğum yeri: Kırşehir")
        }
    }

    func testVersion() {
        XCTAssertFalse(Cedilla.version.isEmpty)
    }

    func testPagePerformance() {
        let page = String(repeating: "Isçinin ücreti her ayin son is günü ödenir. ", count: 70)
        measure {
            for _ in 0..<100 {
                _ = Cedilla.restore(page, letters: .ocr)
            }
        }
    }
}
