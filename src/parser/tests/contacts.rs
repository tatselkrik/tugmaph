use super::*;
use fields::{phone_key, valid_email};

#[test]
fn withhold_disputed_emails_and_retain_the_source() {
    let text = vec!["Email: case10@example.org".to_owned()];
    assert!(!fields::email_disagreement(
        &text,
        &["CASE10@example.org".into()]
    ));
    assert!(fields::email_disagreement(
        &text,
        &["case1O@example.org".into()]
    ));
    assert!(fields::email_disagreement(&text, &[]));
    for lines in [
        text,
        vec!["first@example.org".into(), "other@example.org".into()],
        vec!["invalid@@example.org".into()],
    ] {
        let scan = lines[0].starts_with("Email:");
        let f = suggest(&[PageData {
            lines,
            ocr: scan,
            uncertain_email: scan,
            ..Default::default()
        }]);
        assert!(f[1].ambiguous && f[1].value.is_empty());
        assert_eq!(f[1].sources[0], (0, 0));
    }
    let legacy: PageData =
        serde_json::from_str(r#"{"lines":["case10@example.org"],"width":0,"height":0,"ocr":true}"#)
            .unwrap();
    assert!(!legacy.uncertain_email);
}

#[test]
fn regional_locations_and_bilingual_sections() {
    let doc = "Luz dela Cruz\nContact\nLibertad, Antique\nEducational Attainment\nBS Nursing\nPagsasanay\nCommunity Health";
    let f = suggest(&extract("txt", doc.as_bytes(), false).unwrap());
    assert_eq!(f[0].value, "Luz dela Cruz");
    assert_eq!(f[3].value, "Libertad, Antique");
    assert_eq!(f[5].value, "BS Nursing");
    assert_eq!(f[8].value, "Community Health");
}

#[test]
fn phone_validation_and_evidence() {
    for good in [
        "09171234567",
        "0917-123-4567",
        "+63 917 123 4567",
        "63 917 123 4567",
        "+63 (0) 917 123 4567",
        "+ 63 917 12 34 567",
        "0917–123–4567",
    ] {
        assert_eq!(phone_key(good).as_deref(), Some("09171234567"), "{good}");
        let fields = suggest(&extract("txt", format!("Phone: {good}").as_bytes(), false).unwrap());
        assert_eq!(fields[2].value, good);
    }
    for good in ["(02) 8123-4567", "(034) 123-4567", "+63 34 123 4567"] {
        assert!(phone_key(good).is_some())
    }
    for bad in [
        "0",
        "123",
        "0917 OOO 0000",
        "109171234567",
        "091712345678",
        "x09171234567",
        "09171234567a",
        "0917-123-4567 8",
        "0917--1234567",
        "0917 123 456",
    ] {
        let mut fields =
            suggest(&extract("txt", format!("Phone: {bad}").as_bytes(), false).unwrap());
        assert_eq!(fields[2].value, "", "{bad}");
        fields[2].value = bad.into();
        assert!(!fields[2].filled());
        assert!(fields[2].invalid());
    }
    for text in [
        "0917 ooo 0000",
        "09171234567 / 09181234567",
        "09171234567\n+63 918 12O 4321",
    ] {
        let fields = suggest(&extract("txt", text.as_bytes(), false).unwrap());
        assert!(fields[2].ambiguous && fields[2].value.is_empty());
        assert_eq!(fields[2].sources[0], (0, 0));
    }
    assert!(valid_email("test+apply@example.org"));
    for bad in ["a", "foo@example", "a..b@example.org", "test@example.org x"] {
        assert!(!valid_email(bad));
    }
}

// Authored separately from the original résumé fixture. The expected mobile
// digits are literal labels, never obtained from the production normalizer.
const CASES: [(&str, &str, &str, &str); 6] = [
    ("Lia Rivera", "Iloilo City", "09181234567", "09181234567"),
    ("Ben Flores", "Cebu City", "+63 925 143 8267", "09251438267"),
    ("Tala Ramos", "Davao City", "0935-612-4789", "09356124789"),
    ("Nico Lopez", "Manila", "0917 000 2060", "09170002060"),
    (
        "Gia Santos",
        "Quezon City",
        "+63-917-250-8062",
        "09172508062",
    ),
    ("Rafi Tan", "Bacolod City", "0921 780 3645", "09217803645"),
];
fn fixture(i: usize) -> Vec<u8> {
    let (name, city, number, _) = CASES[i];
    let x = if i.is_multiple_of(2) { 42 } else { 342 };
    let size = [17, 14, 13, 12, 16, 15][i];
    let body=format!("0.82 0.96 0.92 rg 0 550 612 242 re f 0.06 0.2 0.27 rg
    BT /F1 26 Tf 42 726 Td ({name}) Tj ET
    BT /F1 {size} Tf {x} 655 Td (Mobile: {number}) Tj 0 -35 Td ({city}) Tj ET
    BT /F1 16 Tf 42 500 Td (Skills) Tj 0 -34 Td (Inventory control) Tj 0 -55 Td (Education) Tj 0 -34 Td (BS Accounting) Tj ET");
    document(vec![Stream::new(dictionary! {}, body.into_bytes())], None)
}
#[test]
fn varied_text_profiles() {
    for (i, (name, city, phone, _)) in CASES.iter().enumerate() {
        let f = suggest(&extract("pdf", &fixture(i), false).unwrap());
        assert_eq!(
            [
                &f[0].value,
                &f[2].value,
                &f[3].value,
                &f[5].value,
                &f[6].value
            ]
            .map(|s| s.as_str()),
            [*name, *phone, *city, "BS Accounting", "Inventory control"]
        );
    }
}
#[test]
#[ignore = "Runs Windows OCR on eighteen fictional scans"]
fn mobile_scans() {
    let mut results = [[0usize; 3]; 3];
    std::fs::create_dir_all("work/feasibility").unwrap();
    for (i, (_, _, _, expected)) in CASES.iter().enumerate() {
        let mut page = extract("pdf", &fixture(i), false).unwrap().remove(0);
        if i >= 2 {
            let height = if i < 4 { 1150 } else { 825 };
            let img = image::RgbaImage::from_raw(page.width, page.height, page.rgba).unwrap();
            let mut scaled = image::imageops::resize(
                &img,
                height * 612 / 792,
                height,
                image::imageops::FilterType::Triangle,
            );
            if i >= 4 {
                for px in scaled.pixels_mut() {
                    for v in &mut px.0[..3] {
                        *v = 90 + *v / 2;
                    }
                }
            }
            page.width = scaled.width();
            page.height = scaled.height();
            page.rgba = scaled.into_raw();
        }
        let (png, pdf, jpg) = raster(&page);
        for (k, (ext, data)) in [("pdf", pdf), ("png", png), ("jpg", jpg)]
            .into_iter()
            .enumerate()
        {
            std::fs::write(format!("work/feasibility/mobile-{i}.{ext}"), &data).unwrap();
            let source = Source::from_saved(ext.into(), data).unwrap();
            let pages = source.import_with(&reader_binary(), false).unwrap();
            assert!(pages[0].ocr);
            let f = &suggest(&pages)[2];
            let digits: String = f.value.chars().filter(char::is_ascii_digit).collect();
            let result = if digits.is_empty() {
                1
            } else if digits == *expected || digits == format!("63{}", &expected[1..]) {
                0
            } else {
                2
            };
            println!("case {i} {ext}: {result} {:?}", pages[0].lines);
            results[k][result] += 1;
        }
    }
    println!("PDF, PNG, JPEG [exact, omitted, wrong] {results:?}");
    assert!(results.iter().all(|r| r[2] == 0 && r[0] > 0));
}
