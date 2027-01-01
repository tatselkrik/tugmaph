use super::*;
use fields::suggest;
use pdf_extract::{Document, Object, Stream, dictionary};
use std::io::{Cursor, Write};
mod benchmark;
mod contacts;

// One fictional profile, identical content across different presentation styles.
const ROWS: [&str; 18] = [
    "Mika Reyes",
    "mika@example.org",
    "+63 917 000 0000",
    "Bacolod City",
    "Skills",
    "Brand identity",
    "Figma",
    "Languages",
    "English",
    "Experience",
    "Graphic Designer",
    "Luntian Design Co.",
    "2023 - Present",
    "Junior Designer",
    "Papel Studio",
    "2021 - 2023",
    "Education",
    "BA Multimedia Arts",
];
const EXPECTED: [&str; 8] = [
    "Mika Reyes",
    "mika@example.org",
    "+63 917 000 0000",
    "Bacolod City",
    "Graphic Designer\nLuntian Design Co.\n2023 - Present\nJunior Designer\nPapel Studio\n2021 - 2023",
    "BA Multimedia Arts",
    "Brand identity\nFigma",
    "English",
];
fn reader_binary() -> std::path::PathBuf {
    std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("tugmaph-reader.exe")
}
fn score(pages: &[PageData]) -> usize {
    let fields = suggest(pages);
    EXPECTED
        .iter()
        .zip(fields)
        .filter(|(a, b)| **a == b.value)
        .count()
}
fn document(streams: Vec<Stream>, image: Option<Stream>) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let root = doc.new_object_id();
    let font =
        doc.add_object(dictionary! {"Type"=>"Font","Subtype"=>"Type1","BaseFont"=>"Helvetica"});
    let mut resources = dictionary! {"Font"=>dictionary!{"F1"=>font}};
    if let Some(image) = image {
        let img = doc.add_object(image);
        resources.set("XObject", dictionary! {"Im1"=>img});
    }
    let mut kids = vec![];
    for stream in streams {
        let id = doc.add_object(stream);
        let page = doc.add_object(dictionary! {"Type"=>"Page","Parent"=>root,"Contents"=>id});
        kids.push(Object::Reference(page));
    }
    let pages = dictionary! {"Type"=>"Pages","Count"=>kids.len() as i64,"Kids"=>kids,"Resources"=>resources,
    "MediaBox"=>vec![0.into(),0.into(),612.into(),792.into()]};
    doc.objects.insert(root, pages.into());
    let catalog = doc.add_object(dictionary! {"Type"=>"Catalog","Pages"=>root});
    doc.trailer.set("Root", catalog);
    let mut out = vec![];
    doc.save_to(&mut out).unwrap();
    out
}
fn pdf(columns: bool, color: bool, reverse: bool) -> Vec<u8> {
    let mut stream = if color {
        "0.94 0.90 1 rg 0 0 229 792 re f 0.18 0.1 0.36 rg 0 672 612 120 re f 1 0.5 0.3 rg 480 672 132 120 re f\n".to_owned()
    } else {
        String::new()
    };
    let mut chunks = vec![];
    for (i, line) in ROWS.iter().enumerate() {
        let x = if columns && i >= 9 { 264 } else { 32 };
        let y = if i == 0 {
            722
        } else if columns {
            620 - ((if i >= 9 { i - 9 } else { i - 1 }) * 49)
        } else {
            644 - i * 34
        };
        let size = if i == 0 { 30 } else { 15 };
        let ink = if i == 0 && color {
            "1 1 1"
        } else if color && [4, 7, 9, 16].contains(&i) {
            "0.4 0.15 0.65"
        } else {
            "0.07 0.11 0.20"
        };
        chunks.push(format!(
            "{ink} rg BT /F1 {size} Tf {x} {y} Td ({line}) Tj ET\n"
        ));
    }
    if reverse {
        chunks.reverse()
    }
    stream.push_str(&chunks.concat());
    document(vec![Stream::new(dictionary! {}, stream.into_bytes())], None)
}
fn docx() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let opt = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    zip.start_file("[Content_Types].xml", opt).unwrap();
    write!(zip,r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/></Types>"#).unwrap();
    for (part, kind, target) in [
        ("_rels/.rels", "officeDocument", "word/document.xml"),
        ("word/_rels/document.xml.rels", "header", "header1.xml"),
    ] {
        zip.start_file(part, opt).unwrap();
        write!(zip,r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/{kind}" Target="{target}"/></Relationships>"#).unwrap();
    }
    zip.start_file("word/header1.xml", opt).unwrap();
    write!(
        zip,
        r#"<w:hdr xmlns:w="{W}"><w:p><w:r><w:t>{}</w:t></w:r></w:p></w:hdr>"#,
        ROWS[0]
    )
    .unwrap();
    zip.start_file("word/document.xml", opt).unwrap();
    write!(zip,r#"<w:document xmlns:w="{W}" xmlns:r="{REL}"><w:body><w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="3900"/><w:gridCol w:w="5100"/></w:tblGrid><w:tr>"#).unwrap();
    for column in [&ROWS[1..9], &ROWS[9..]] {
        write!(zip, "<w:tc>").unwrap();
        for line in column {
            write!(zip, "<w:p><w:r><w:t>{line}</w:t></w:r></w:p>").unwrap();
        }
        write!(zip, "</w:tc>").unwrap();
    }
    write!(zip,r#"</w:tr></w:tbl><w:p/><w:sectPr><w:headerReference w:type="default" r:id="rId1"/></w:sectPr></w:body></w:document>"#).unwrap();
    zip.finish().unwrap().into_inner()
}
fn raster(p: &PageData) -> (Vec<u8>, Vec<u8>, Vec<u8>) {
    let mut png = vec![];
    let mut enc = png::Encoder::new(&mut png, p.width, p.height);
    enc.set_color(png::ColorType::Rgba);
    enc.write_header()
        .unwrap()
        .write_image_data(&p.rgba)
        .unwrap();
    let rgb: Vec<u8> = p
        .rgba
        .chunks_exact(4)
        .flat_map(|p| p[..3].iter().copied())
        .collect();
    let mut jpeg = vec![];
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, 86)
        .encode(&rgb, p.width, p.height, image::ExtendedColorType::Rgb8)
        .unwrap();
    let mut img = Stream::new(
        dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>p.width as i64,"Height"=>p.height as i64,"BitsPerComponent"=>8,"ColorSpace"=>"DeviceRGB"},
        rgb,
    );
    img.compress().unwrap();
    let scan = document(
        vec![Stream::new(
            dictionary! {},
            b"q 612 0 0 792 0 0 cm /Im1 Do Q".to_vec(),
        )],
        Some(img),
    );
    (png, scan, jpeg)
}
#[test]
fn equivalent_layouts() {
    for (kind, data) in [
        ("txt", ROWS.join("\n").into_bytes()),
        ("docx", docx()),
        ("pdf", pdf(false, false, false)),
        ("pdf", pdf(true, false, false)),
        ("pdf", pdf(true, true, true)),
    ] {
        let pages = extract(kind, &data, false).unwrap();
        assert!(!pages[0].ocr);
        assert_eq!(score(&pages), 8, "{kind} {:?}", pages[0].lines);
        assert!(suggest(&pages)[8].value.is_empty());
    }
}

#[test]
fn pages_keep_sources_and_spaced_headings() {
    let stream = |text: &str| Stream::new(dictionary! {}, text.as_bytes().to_vec());
    let data = document(
        vec![
            stream(
                "BT /F1 15 Tf 32 710 Td (Ana Cruz) Tj 0 -30 Td (RELEV A NT EXPERIENCE) Tj 0 -30 Td (Sales Assistant) Tj ET",
            ),
            stream(
                "BT /F1 15 Tf 32 710 Td (2022 - Present) Tj 0 -30 Td (Education) Tj 0 -30 Td (BA Communication) Tj ET",
            ),
        ],
        None,
    );
    let pages = extract("pdf", &data, false).unwrap();
    let fields = suggest(&pages);
    assert_eq!(fields[4].sources, [(0, 2), (1, 0)]);
    assert_eq!(fields[5].value, "BA Communication");
    assert!(fields[1].value.is_empty());
}

#[test]
#[ignore = "Build tugmaph-reader.exe in release mode first"]
fn desktop_reader_roundtrip() {
    let binary = reader_binary();
    let source =
        Source::open(&std::env::current_dir().unwrap().join("assets/example.pdf")).unwrap();
    let pages = source.import_with(&binary, false).unwrap();
    assert_eq!(score(&pages), 8);
    assert_eq!(
        pages[0].rgba.len(),
        (pages[0].width * pages[0].height * 4) as usize
    );
    assert!(Source::open(Path::new("Cargo.toml")).is_err());
    let mut broken = Source::example();
    broken.ext = "docx".into();
    assert!(broken.import_with(&binary, false).is_err());
    assert_eq!(score(&source.import_with(&binary, false).unwrap()), 8);
}
#[test]
fn rejects_unreadable_or_large_inputs() {
    for (kind, data) in [
        ("txt", &b" \n"[..]),
        ("txt", b"\0file"),
        ("pdf", b"not pdf"),
        ("pdf", b"%PDF-1.7 junk"),
        ("docx", b"PKjunk"),
        ("jpg", b"hello"),
        ("exe", b"data"),
    ] {
        assert!(extract(kind, data, false).is_err())
    }
    assert!(extract("txt", &vec![65; MAX_TEXT + 1], false).is_err());
    let oversized = document(
        (0..9)
            .map(|_| Stream::new(dictionary! {}, vec![]))
            .collect(),
        None,
    );
    assert!(extract("pdf", &oversized, false).is_err());
}
#[test]
fn no_person_from_skill_or_former_workplace() {
    let input = "Skills: Team Leadership\nWork Experience\nIloilo City\n2019 – 2022\nEducation: IT\nCertifications: First Aid";
    let fields = suggest(&extract("txt", input.as_bytes(), false).unwrap());
    assert!(fields[0].value.is_empty());
    assert!(fields[3].value.is_empty());
    assert_eq!(fields[6].value, "Team Leadership");
    assert_eq!(fields[8].value, "First Aid");
}
#[test]
fn references_and_ambiguous_contacts() {
    let data = "Pangalan: Ana Cruz\nKasanayan: C++\nKaranasan sa trabaho\nQA Engineer\n2019 - 2021\nEmail: first@example.org\nother@example.org\nReferences\nTest Person\n09170000000";
    let fields = suggest(&extract("txt", data.as_bytes(), false).unwrap());
    assert_eq!(fields[0].value, "Ana Cruz");
    assert!(fields[1].ambiguous);
    assert!(fields[2].value.is_empty());
    assert_eq!(fields[4].value, "QA Engineer\n2019 - 2021");
    assert_eq!(fields[6].value, "C++");
}
#[test]
fn labeled_referees_never_replace_applicant_contacts() {
    for label in ["Mga Sanggunian", "Character References", "Referees"] {
        let text = format!(
            "Pangalan: Lea Peña\nTirahan: Bago City\nMga Wika: Hiligaynon, Filipino\n{label}\nName: Rio Tan\nContact Details\nPhone: 09170000000\nEmail: referee@example.org\nAddress: Manila\nEdukasyon: BS Agriculture"
        );
        let f = suggest(&extract("txt", text.as_bytes(), false).unwrap());
        assert_eq!(f[0].value, "Lea Peña");
        assert!(f[1].sources.is_empty() && f[2].sources.is_empty());
        assert_eq!(f[3].value, "Bago City");
        assert_eq!(f[5].value, "BS Agriculture");
        assert_eq!(f[7].value, "Hiligaynon, Filipino");
    }
}

#[test]
fn word_textbox_with_fallback_and_deleted_contacts() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    zip.write_all(br#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006">
    <w:body><w:p><w:r><w:t>Ina Yu</w:t></w:r></w:p>
    <mc:AlternateContent><mc:Choice Requires="w"><w:txbxContent>
    <w:p><w:r><w:t>ina@</w:t><w:t>example.org</w:t></w:r></w:p></w:txbxContent></mc:Choice>
    <mc:Fallback><w:p><w:r><w:t>old@example.org</w:t></w:r></w:p></mc:Fallback></mc:AlternateContent>
    <w:p><w:del><w:r><w:t>deleted@example.org</w:t></w:r></w:del></w:p>
    <w:p><w:r><w:t>Skills: Research &amp; development</w:t></w:r></w:p></w:body></w:document>"#).unwrap();
    let f = suggest(&extract("docx", &zip.finish().unwrap().into_inner(), false).unwrap());
    assert_eq!(f[0].value, "Ina Yu");
    assert_eq!(f[1].value, "ina@example.org");
    assert_eq!(f[6].value, "Research & development");
}

#[test]
#[ignore = "Requires Windows OCR for an image-only second page"]
fn mixed_layout_scanned_attachment() {
    let attachment = document(vec![Stream::new(dictionary! {}, b"BT /F1 22 Tf 60 700 Td (Training) Tj 0 -50 Td (Food Safety) Tj 0 -50 Td (Kitchen Operations) Tj ET".to_vec())], None);
    let page = extract("pdf", &attachment, false).unwrap().remove(0);
    let rgb = page
        .rgba
        .chunks_exact(4)
        .flat_map(|p| p[..3].iter().copied())
        .collect();
    let image = Stream::new(
        dictionary! {"Type"=>"XObject","Subtype"=>"Image","Width"=>page.width as i64,"Height"=>page.height as i64,"BitsPerComponent"=>8,"ColorSpace"=>"DeviceRGB"},
        rgb,
    );
    let first = b"BT /F1 19 Tf 35 734 Td (Alma Lee) Tj ET BT /F1 15 Tf 35 639 Td (Skills) Tj 0 -35 Td (Baking) Tj ET BT /F1 15 Tf 330 639 Td (Education) Tj 0 -35 Td (BS Hospitality) Tj ET";
    let bytes = document(
        vec![
            Stream::new(dictionary! {}, first.to_vec()),
            Stream::new(dictionary! {}, b"q 612 0 0 792 0 0 cm /Im1 Do Q".to_vec()),
        ],
        Some(image),
    );
    let pages = extract("pdf", &bytes, false).unwrap();
    assert!(!pages[0].ocr && pages[1].ocr);
    let f = suggest(&pages);
    assert_eq!(f[5].value, "BS Hospitality");
    assert_eq!(f[6].value, "Baking");
    assert_eq!(f[8].value, "Food Safety\nKitchen Operations");
    assert_eq!(f[8].sources, [(1, 1), (1, 2)]);
}
#[test]
#[ignore = "Requires Windows OCR and writes only fictional fixtures to ignored work/"]
fn feasibility() {
    std::fs::create_dir_all("work/feasibility").unwrap();
    let colorful = pdf(true, true, true);
    let pages = extract("pdf", &colorful, false).unwrap();
    let (image, scan, jpeg) = raster(&pages[0]);
    let binary = reader_binary();
    for (name, bytes) in [
        ("basic.pdf", pdf(false, false, false)),
        ("columns.pdf", pdf(true, false, false)),
        ("color.pdf", colorful),
        ("scan.pdf", scan),
        ("photo.png", image),
        ("photo.jpg", jpeg),
        ("table.docx", docx()),
        ("plain.txt", ROWS.join("\n").into_bytes()),
    ] {
        let file = format!("work/feasibility/{name}");
        std::fs::write(&file, &bytes).unwrap();
        let source = Source::open(&std::env::current_dir().unwrap().join(&file)).unwrap();
        let pages = source.import_with(&binary, false).unwrap();
        println!("{name}: {}/8 exact, OCR={}", score(&pages), pages[0].ocr);
        if pages[0].ocr {
            println!("Fictional OCR: {:?}", pages[0].lines);
            assert!(score(&pages) >= 5);
        } else {
            assert_eq!(score(&pages), 8);
        }
    }
}
#[test]
#[ignore = "Set TUGMAPH_TEST_DIR to a local folder. Prints totals only."]
fn aggregate_pdf_smoke() {
    let dir = std::env::var_os("TUGMAPH_TEST_DIR").unwrap();
    let mut totals = [0usize; 9];
    let mut seen = 0;
    let mut read = 0;
    let mut ocr = 0;
    for f in std::fs::read_dir(dir).unwrap().flatten() {
        if extension(&f.path()).as_deref() != Ok("pdf") {
            continue;
        }
        seen += 1;
        let Ok(source) = Source::open(&f.path()) else {
            continue;
        };
        let binary = reader_binary();
        let Ok(pages) = source.import_with(&binary, false) else {
            continue;
        };
        read += 1;
        if pages.iter().any(|p| p.ocr) {
            ocr += 1;
        }
        for (i, f) in suggest(&pages).iter().enumerate() {
            totals[i] += usize::from(!f.value.is_empty())
        }
    }
    println!("PDFs {seen}, readable {read}, OCR {ocr}, populated counts {totals:?}");
}
mod designs;
