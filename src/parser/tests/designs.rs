use super::*;

// One profile, three independently headed panels. Keep the labels independent
// of the parser and require that the section text still points into the source.
const PANELS: [&[&str]; 3] = [
    &[
        "Contact",
        "lia@example.org",
        "09181234567",
        "Bago City",
        "Languages",
        "Hiligaynon",
    ],
    &[
        "Work History",
        "Store Clerk",
        "Sample Market",
        "2021 - Present",
        "Education",
        "BS Marketing",
    ],
    &[
        "Skills",
        "Inventory",
        "POS",
        "Training",
        "Food Safety",
        "First Aid",
    ],
];
const VALUES: [&str; 9] = [
    "Lia Rivera",
    "lia@example.org",
    "09181234567",
    "Bago City",
    "Store Clerk\nSample Market\n2021 - Present",
    "BS Marketing",
    "Inventory\nPOS",
    "Hiligaynon",
    "Food Safety\nFirst Aid",
];
fn check(pages: &[PageData]) -> usize {
    let f = suggest(pages);
    let mut hits = 0;
    for (field, want) in f.iter().zip(VALUES) {
        if field.value == want {
            hits += 1;
            assert_eq!(field.sources.len(), want.lines().count());
            for (&(p, i), line) in field.sources.iter().zip(want.lines()) {
                assert!(pages[p].lines[i].contains(line));
            }
        }
    }
    hits
}
fn columns(order: [usize; 3], offset: i32) -> Vec<u8> {
    let mut rows = vec!["1 1 1 rg BT /F1 27 Tf 232 732 Td (Lia Rivera) Tj ET".to_owned()];
    for (j, index) in order.into_iter().enumerate() {
        let x = [22, 224, 425][j];
        for (i, line) in PANELS[index].iter().enumerate() {
            let y = 635 - i as i32 * 49 - j as i32 * offset;
            let size = if i == 0 { 16 } else { 14 };
            rows.push(format!(
                "0.09 0.12 0.24 rg BT /F1 {size} Tf {x} {y} Td ({line}) Tj ET"
            ));
        }
    }
    rows.reverse();
    let content = format!(
        "0.93 0.97 1 rg 0 0 205 792 re f 1 0.94 0.84 rg 400 0 212 792 re f 0.13 0.11 0.4 rg 0 684 612 108 re f 0.2 0.8 0.6 rg 425 567 88 5 re f\n{}",
        rows.join("\n")
    );
    document(
        vec![Stream::new(dictionary! {}, content.into_bytes())],
        None,
    )
}
#[test]
fn three_panel_designs() {
    let mut complete = 0;
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 1, 0],
        [2, 0, 1],
    ] {
        for offset in [0, 8] {
            let pages = extract("pdf", &columns(order, offset), false).unwrap();
            let n = check(&pages);
            if n == 9 {
                complete += 1
            } else {
                println!("{order:?} offset {offset}, {n} fields {:?}", pages[0].lines);
            }
        }
    }
    assert_eq!(complete, 12);
}
fn word_file(content: &str) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.start_file(
        "word/document.xml",
        zip::write::SimpleFileOptions::default(),
    )
    .unwrap();
    write!(zip,r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{content}</w:body></w:document>"#).unwrap();
    zip.finish().unwrap().into_inner()
}
#[test]
fn parallel_word_sections() {
    let mut body = String::from("<w:p><w:r><w:t>Lia Rivera</w:t></w:r></w:p><w:tbl>");
    for row in 0..6 {
        body.push_str("<w:tr>");
        for col in PANELS {
            body.push_str("<w:tc>");
            let inner = format!("<w:p><w:r><w:t>{}</w:t></w:r></w:p>", col[row]);
            if col[row] == "Food Safety" {
                body.push_str(&format!("<w:tbl><w:tr><w:tc>{inner}</w:tc></w:tr></w:tbl>"));
            } else if col[row] == "BS Marketing" {
                body.push_str(&format!(
                    "<w:p><w:r><w:txbxContent>{inner}</w:txbxContent></w:r></w:p>"
                ));
            } else {
                body.push_str(&inner);
            }
            body.push_str("</w:tc>");
        }
        body.push_str("</w:tr>");
    }
    body.push_str("</w:tbl>");
    let pages = extract("docx", &word_file(&body), false).unwrap();
    assert_eq!(check(&pages), 9, "{:?}", pages[0].lines);
}
#[test]
fn philippine_credentials_and_graphic_skills() {
    let text = "Buong Pangalan: Ma. Luz Cañete-Sy\nBrgy. San Roque, San Jose, Nueva Ecija\nKaranasan sa Paggawa\nKawani\n2020 - Kasalukuyan\nNatapos na Pag-aaral\nBS Accountancy\nMga Kasanayan\nC++ ★★★☆☆\n▰▰▰▱\nBookkeeping ●●●○○\nMga Lisensya at Sertipikasyon\nTESDA Bookkeeping NC III\nMga Wika\nFilipino\nMga Sanggunian\nEmail: ref@example.org";
    let pages = extract("txt", text.as_bytes(), false).unwrap();
    let f = suggest(&pages);
    let values: Vec<_> = f.iter().map(|f| f.value.as_str()).collect();
    assert_eq!(
        values,
        [
            "Ma. Luz Cañete-Sy",
            "",
            "",
            "Brgy. San Roque, San Jose, Nueva Ecija",
            "Kawani\n2020 - Kasalukuyan",
            "BS Accountancy",
            "C++\nBookkeeping",
            "Filipino",
            "TESDA Bookkeeping NC III"
        ]
    );
    assert_eq!(f[6].sources, [(0, 8), (0, 10)]);
    assert!(pages[0].lines[8].contains('★'));
}
#[test]
fn right_aligned_dates_keep_their_rows() {
    let mut layout = layout::Layout::new(600.);
    for (i, (job, period)) in [
        ("Clerk", "2022 - Present"),
        ("Assistant", "2019 - 2022"),
        ("Intern", "2018 - 2019"),
    ]
    .into_iter()
    .enumerate()
    {
        layout.add(28., i as f64 * 40., 100., 13., job).unwrap();
        layout.add(420., i as f64 * 40., 110., 13., period).unwrap();
    }
    assert_eq!(
        layout.lines(),
        [
            "Clerk",
            "2022 - Present",
            "Assistant",
            "2019 - 2022",
            "Intern",
            "2018 - 2019"
        ]
    );
}
#[test]
#[ignore = "Uses Windows OCR on fictional documents under uneven light"]
fn photo_variants() {
    let page = extract("pdf", &pdf(false, false, false), false)
        .unwrap()
        .remove(0);
    let (w, h) = (page.width as usize, page.height as usize);
    let mut scores = vec![];
    for (angle, contrast) in [(0., 24.), (3., 30.), (-4., 50.), (2., 140.)] {
        let mut image = PageData {
            width: page.width,
            height: page.height,
            rgba: page.rgba.clone(),
            ..Default::default()
        };
        let (s, c) = f64::to_radians(angle).sin_cos();
        for y in 0..h {
            for x in 0..w {
                let u = x as f64 - w as f64 / 2.;
                let v = y as f64 - h as f64 / 2.;
                let a = (u * c - v * s + w as f64 / 2.).round() as usize;
                let b = (v * c + u * s + h as f64 / 2.).round() as usize;
                let px = if a < w && b < h {
                    page.rgba[4 * (b * w + a)]
                } else {
                    255
                };
                let paper = 170. + 70. * (x + y) as f64 / (w + h) as f64;
                let value = (paper - contrast * f64::from(255 - px) / 255.) as u8;
                image.rgba[4 * (y * w + x)..][..3].fill(value);
            }
        }
        let bytes = raster(&image).0;
        let result = extract("png", &bytes, false);
        let n = result.as_ref().map_or(0, |p| score(p));
        println!(
            "tilt {angle} contrast {contrast}: {n}/8 {:?}",
            result.as_ref().map(|p| &p[0].lines)
        );
        if let Ok(p) = result {
            let f = suggest(&p);
            for i in [1, 2] {
                assert!(f[i].value.is_empty() || f[i].value == EXPECTED[i]);
            }
            assert!(p[0].rgba == image.rgba);
        }
        scores.push(n);
    }
    assert!(scores.iter().all(|&n| n >= 6), "{scores:?}");
}

#[test]
fn ordinary_and_merged_word_rows_keep_their_order() {
    for (first, second, merge) in [
        ("Name", "Lia Rivera", ""),
        ("Skills", "Education", "<w:gridSpan w:val=\"2\"/>"),
    ] {
        let xml = format!(
            "<w:tbl><w:tr><w:tc><w:tcPr>{merge}</w:tcPr><w:p><w:r><w:t>{first}</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>{second}</w:t></w:r></w:p></w:tc></w:tr><w:tr><w:tc><w:p><w:r><w:t>Phone</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>09181234567</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"
        );
        let pages = extract("docx", &word_file(&xml), false).unwrap();
        assert_eq!(pages[0].lines, [first, second, "Phone", "09181234567"]);
    }
}

#[test]
fn blank_and_aligned_pages_skip_preprocessing() {
    let mut pixels = vec![255u8; 320 * 240 * 4];
    assert!(photo::prepare(&pixels, 320, 240).is_none());
    for y in (12..221).step_by(22) {
        for x in 30..290 {
            for offset in 0..5 {
                let pos = 4 * ((y + offset) * 320 + x);
                pixels[pos..pos + 3].fill(0);
            }
        }
    }
    assert!(photo::prepare(&pixels, 320, 240).is_none());
}
