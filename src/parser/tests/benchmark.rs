//! Matched fictional profiles, with labels specified before rendering.
//! The same nine fields are compared for every representation of each person.
use super::*;

const ROLES: [(&str, &str, &str, &str); 10] = [
    ("Payroll Clerk", "Payroll", "BS Accountancy", "Tax Basics"),
    (
        "Web Developer",
        "Rust",
        "BS Computer Science",
        "Web Security",
    ),
    ("Nurse", "Patient care", "BS Nursing", "First Aid"),
    (
        "Barista",
        "Coffee brewing",
        "Hospitality Management",
        "Food Safety",
    ),
    (
        "HR Assistant",
        "Recruitment",
        "BS Psychology",
        "Interview Skills",
    ),
    (
        "Welder",
        "Welding",
        "Industrial Technology",
        "Workshop Safety",
    ),
    (
        "Graphic Artist",
        "Illustration",
        "Fine Arts",
        "Visual Design",
    ),
    (
        "Service Crew",
        "Food service",
        "Senior High School",
        "Food Handling",
    ),
    (
        "Sales Associate",
        "Customer care",
        "BS Marketing",
        "Retail Sales",
    ),
    (
        "Data Analyst",
        "Data analysis",
        "BS Statistics",
        "Data Privacy",
    ),
];

fn profile(i: usize) -> [String; 9] {
    let given = [
        "Maria Fe",
        "Juan Miguel",
        "Kristine",
        "Lea",
        "Jose Luis",
        "Rey",
        "Liza Mae",
        "Nina",
        "Ana",
        "Gio",
    ][i / 10];
    let family = [
        "Dela Cruz",
        "De Leon",
        "Santos",
        "Lim",
        "Reyes Jr.",
        "Sy",
        "Garcia",
        "Bautista",
        "Ramos",
        "San Jose",
    ][i % 10];
    let (role, skill, degree, course) = ROLES[(i / 10 + i) % 10];
    let city = [
        "Bacolod City",
        "Iloilo City",
        "Bago City",
        "Silay, Negros Occidental",
        "Cebu City",
        "Dumaguete City",
        "Kalibo, Aklan",
        "Tacloban City",
        "Davao City",
        "Makati City",
    ][(i + 3 * (i / 10)) % 10];
    let years = [
        "2025 - Present",
        "2023 - 2024",
        "2016 - 2025",
        "Jan 2021 - Jun 2024",
        "2019 - Present",
    ][i / 20];
    let languages = ["Hiligaynon", "English", "Filipino", "Cebuano"][(i / 10 + i) % 4];
    let work = if i.is_multiple_of(5) {
        format!("{role}\nSample Cooperative\n{years}\nTrainee\nDemo Workshop\n2014 - 2015")
    } else {
        format!("{role}\nSample Cooperative\n{years}")
    };
    [
        format!("{given} {family}"),
        format!("profile{i:02}@example.org"),
        format!("0917 45{i:02} 127"),
        city.into(),
        work,
        degree.into(),
        skill.into(),
        languages.into(),
        if i.is_multiple_of(4) {
            String::new()
        } else {
            course.into()
        },
    ]
}

fn sections(i: usize, f: &[String; 9]) -> (Vec<String>, Vec<String>) {
    let headings = match i % 4 {
        0 => ["Experience", "Education", "Skills", "Languages", "Training"],
        1 => [
            "Karanasan sa trabaho",
            "Edukasyon",
            "Mga Kasanayan",
            "Wika",
            "Mga Pagsasanay",
        ],
        2 => [
            "Employment History",
            "Academic Background",
            "Core Skills",
            "Languages Spoken",
            "Certifications",
        ],
        _ => [
            "Professional Experience",
            "Educational Attainment",
            "Technical Skills",
            "Languages",
            "Certificates",
        ],
    };
    let mut side = vec!["Contact".into(), f[1].clone(), f[2].clone(), f[3].clone()];
    let mut main = vec![];
    for (k, heading) in headings.iter().enumerate() {
        if f[k + 4].is_empty() {
            continue;
        }
        let dest = if k == 2 || k == 3 {
            &mut side
        } else {
            &mut main
        };
        dest.push(heading.to_string());
        dest.extend(f[k + 4].lines().map(String::from));
    }
    (side, main)
}

// A banner, accent shapes and individually positioned text runs simulate a
// design-editor export. Reverse draw order to avoid relying on stream order.
fn render(i: usize, f: &[String; 9], sidebar: Option<bool>) -> Vec<u8> {
    let (side, main) = sections(i, f);
    let mut out = String::new();
    let mut lines = vec![];
    if let Some(right) = sidebar {
        let (sx, mx) = if right { (380, 28) } else { (20, 283) };
        let bg = sx - 20;
        out.push_str(&format!("0.91 0.96 1 rg {bg} 0 252 792 re f 0.18 0.1 0.36 rg 0 672 612 120 re f 1 0.6 0.3 rg 488 672 124 120 re f\n"));
        lines.push(format!("1 1 1 rg BT /F1 27 Tf 28 716 Td ({}) Tj ET", f[0]));
        for (x, rows) in [(sx, &side), (mx, &main)] {
            for (j, line) in rows.iter().enumerate() {
                let y = 624 - j * 43;
                let ink = if j == 0 {
                    "0.2 0.21 0.65"
                } else {
                    "0.08 0.12 0.20"
                };
                lines.push(format!("{ink} rg BT /F1 14 Tf {x} {y} Td ({line}) Tj ET"));
            }
        }
        lines.reverse();
    } else {
        for (j, line) in std::iter::once(&f[0]).chain(&side).chain(&main).enumerate() {
            lines.push(format!(
                "BT /F1 15 Tf 40 {} Td ({line}) Tj ET",
                748 - j * 31
            ));
        }
    }
    out.push_str(&lines.join("\n"));
    document(vec![Stream::new(dictionary! {}, out.into_bytes())], None)
}

#[derive(Default, Clone, Copy)]
struct Counts {
    exact: usize,
    omitted: usize,
    different: usize,
    absent: usize,
    extra: usize,
}
#[derive(Default)]
struct Score {
    fields: [Counts; 9],
    profiles: usize,
    complete: usize,
}
impl Score {
    fn compare(&mut self, label: &str, i: usize, expected: &[String; 9], pages: &[PageData]) {
        let fields = suggest(pages);
        self.profiles += 1;
        let mut matched = true;
        for (k, (want, got)) in expected.iter().zip(&fields).enumerate() {
            let c = &mut self.fields[k];
            let same = if k == 2 {
                let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
                digits(want) == digits(&got.value)
            } else {
                want == &got.value
            };
            if same {
                if want.is_empty() {
                    c.absent += 1
                } else {
                    c.exact += 1
                }
            } else {
                matched = false;
                if want.is_empty() {
                    c.extra += 1
                } else if got.value.is_empty() {
                    c.omitted += 1
                } else {
                    c.different += 1
                }
                if c.omitted + c.different + c.extra <= 2 {
                    println!(
                        "Mismatch {label} #{i} {} {:?} vs {:?}",
                        got.label, want, got.value
                    )
                }
            }
        }
        self.complete += usize::from(matched);
    }
}

#[test]
#[ignore = "100 fictional profiles in multiple layouts, including Windows OCR"]
fn matched_profiles() {
    let mut scores: [Score; 5] = Default::default();
    let names = ["txt", "plain", "left", "right", "jpeg"];
    let mut seen = std::collections::HashSet::new();
    for i in 0usize..100 {
        let f = profile(i);
        assert!(seen.insert(f[0].clone()));
        let (side, main) = sections(i, &f);
        let txt = std::iter::once(f[0].clone())
            .chain(side)
            .chain(main)
            .collect::<Vec<_>>()
            .join("\n");
        scores[0].compare(
            "txt",
            i,
            &f,
            &extract("txt", txt.as_bytes(), false).unwrap(),
        );
        for (k, layout) in [None, Some(false), Some(true)].into_iter().enumerate() {
            let mut pages = extract("pdf", &render(i, &f, layout), false).unwrap();
            scores[k + 1].compare(names[k + 1], i, &f, &pages);
            if layout == Some(i.is_multiple_of(2)) {
                let p = pages.remove(0);
                let image = image::RgbaImage::from_raw(p.width, p.height, p.rgba).unwrap();
                let height = if (i / 2).is_multiple_of(2) { 1420 } else { 980 };
                let rgb = image::imageops::resize(
                    &image,
                    height * 612 / 792,
                    height,
                    image::imageops::FilterType::Triangle,
                );
                let mut jpg = vec![];
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 82)
                    .encode_image(&image::DynamicImage::ImageRgba8(rgb).to_rgb8())
                    .unwrap();
                let scan = extract("jpg", &jpg, false).unwrap();
                assert!(scan[0].ocr);
                scores[4].compare("jpeg", i, &f, &scan);
            }
        }
    }
    let mut report =
        String::from("layout,field,exact,omitted,different,correctly_absent,unexpected\n");
    for (name, s) in names.iter().zip(&scores) {
        println!("{name} complete {}/{}", s.complete, s.profiles);
        for (k, c) in s.fields.iter().enumerate() {
            assert_eq!(c.exact + c.omitted + c.different + c.absent + c.extra, 100);
            report.push_str(&format!(
                "{name},{k},{},{},{},{},{}\n",
                c.exact, c.omitted, c.different, c.absent, c.extra
            ));
        }
    }
    std::fs::create_dir_all("work/benchmark").unwrap();
    std::fs::write("work/benchmark/scores.csv", report).unwrap();
    for score in &scores[..4] {
        assert_eq!(
            score.complete, 100,
            "Selectable fields changed. Inspect scores.csv."
        );
    }
    // Never accept a gain in completed forms that introduces a wrong contact.
    for k in [1, 2] {
        assert_eq!(scores[4].fields[k].different, 0, "Review OCR contacts.");
    }
    assert!(
        scores[4].complete >= 75,
        "Inspect OCR results and installed recognition language."
    );
}

// Reuse the frozen labels but change panel widths, order, baseline alignment,
// language and section lengths. No external document directory is consulted.
#[test]
#[ignore = "100 additional three-column PDFs rendered by Windows"]
fn three_column_profiles() {
    let mut total = Score::default();
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 2, 0],
        [1, 0, 2],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for i in 0..100 {
        let f = profile(i);
        let (mut contact, mut history) = sections(i, &f);
        let mut skills = contact.split_off(4);
        if !f[8].is_empty() {
            skills.extend(history.split_off(history.len() - 2));
        }
        let panels = [contact, history, skills];
        let mut stream = String::from(
            "0.92 0.97 0.98 rg 0 0 612 792 re f 0.08 0.24 0.20 rg 0 676 612 116 re f\n",
        );
        let mut chunks = vec![format!("1 1 1 rg BT /F1 23 Tf 208 724 Td ({}) Tj ET", f[0])];
        for (col, &k) in orders[i % 6].iter().enumerate() {
            let x = [20, 210 + i % 20, 415 + i % 14][col];
            for (j, line) in panels[k].iter().enumerate() {
                let y = 622 - j * 42 - col * (i % 7);
                chunks.push(format!(
                    "0.12 0.18 0.28 rg BT /F1 12 Tf {x} {y} Td ({line}) Tj ET"
                ));
            }
        }
        if i % 3 != 0 {
            chunks.reverse();
        }
        stream.push_str(&chunks.join("\n"));
        let input = document(vec![Stream::new(dictionary! {}, stream.into_bytes())], None);
        let pages = extract("pdf", &input, false).unwrap();
        total.compare("three-column", i, &f, &pages);
    }
    println!(
        "Three columns complete {}/{}",
        total.complete, total.profiles
    );
    assert_eq!(total.complete, 100);
}
