# Offline résumé reader

## What the preview reads

The desktop app passes one document to the companion Rust reader over an anonymous pipe. The reader returns page text and preview pixels. The app groups suggestions into name, email, phone, location, work experience, education, skills and tools, languages, and training and certifications. Each suggestion refers to page and line positions in the extracted text. Editing a value keeps its original evidence available.

PDF text is assembled from glyph positions. Repeated gaps suggest a column boundary. Date ranges help distinguish right-aligned dates from a second column. The reader renders pages through Windows and invokes Windows OCR on pages with little or unusable text. The manual OCR retry reads the same in-memory PDF again. PNG and JPEG always use Windows OCR. DOCX reads paragraphs in the main document, headers and footers, including text runs in tables. It does not follow external relationships or render the Word layout. TXT must be UTF-8.

Field detection uses common English and Filipino section headings, contact patterns including Philippine phone formats, and conservative name and location heuristics. Work and education entries remain grouped in source order. The reader does not independently verify employers, assign tenure or turn a formatting problem into a hiring decision.

## Feasibility check on Windows x64

The controlled test used the same fictional qualifications in eight encodings. The expected fields were name, email, phone, location, work experience, education, skills and languages. Each field counted once and required an exact string match after the reader's whitespace normalization. A misplaced date or an extra line fails the whole work-history field. The absent certification section was excluded from the denominator.

| Input | Exact fields | Observation |
| --- | ---: | --- |
| UTF-8 text | 8/8 | Plain text baseline |
| DOCX | 8/8 | Header and two table cells |
| Single-column PDF | 8/8 | Selectable text |
| Two-column PDF | 8/8 | Selectable text |
| Colored two-column PDF | 8/8 | Text operators written in reverse order |
| Image-only PDF | 7/8 | Phone missing |
| PNG | 7/8 | Phone missing |
| JPEG | 7/8 | Phone missing |

Windows OCR read a group of three zeros as letters. The reader left the phone blank. The image variants came from the same clean rendering. A camera photo, skew, faint text, ornamental fonts, or a different OCR language may give different results. The fixtures informed parser development. These results show feasibility for that example. They do not establish an accuracy rate across applicants, fairness across designs, or reliable support for every layout.

## Repeat the checks

Build both executables first. The OCR comparison writes fictional examples under the ignored `work/feasibility/` folder. It requires a compatible Windows OCR language.

```powershell
cargo build --release --locked --offline
cargo test --release --locked --offline
cargo test --release --locked --offline --lib desktop_reader_roundtrip -- --ignored
cargo test --release --locked --offline --lib feasibility -- --ignored --nocapture
```

The optional `aggregate_pdf_smoke` test reads PDFs from a locally selected directory set in `TUGMAPH_TEST_DIR`. It prints counts only. Use only authorized documents. A populated field can be wrong. Never report these counts as accuracy.

## Additional Philippine mobile checks

Six separately written fictional profiles use left or right contact blocks and local, country-code, spaced and hyphenated mobile formats. Each PDF was rendered into three image-based formats. Two profiles used full resolution, two used 1,150 pixels of height and two used 825 pixels with reduced contrast. The six expected numbers are literal labels independent of the extraction code. Comparison ignores punctuation and accepts the corresponding local or +63 prefix. An omission means no suggested value. A different nonempty number counts as incorrect.

| Input | Exact digits | Omitted | Incorrect |
| --- | ---: | ---: | ---: |
| Selectable PDF | 6 | 0 | 0 |
| Image-only PDF | 5 | 1 | 0 |
| PNG | 5 | 1 | 0 |
| JPEG | 5 | 1 | 0 |

Windows OCR read three consecutive zeros as letters in the same profile in each image format. The suggestion stayed empty with a source link for review. These are repeated representations of six constructed examples. Recognition varies with language, font and scan quality. Test names, locations, education and skills in the selectable variants using `varied_text_profiles`. Run the scan comparison after building both binaries.

```powershell
cargo test --release --locked --offline --lib mobile_scans -- --ignored --nocapture
```

Only complete supported Philippine phone patterns count in the form. One digit, embedded letters or conflicting numbers require correction or omission. The reader preserves uncertain source lines and does not substitute digits for letters. Saving an OCR review or a flagged phone requires a second confirmation tied to the reviewed values. Syntax checks cannot establish who owns a number or whether it works.

## Matched layout benchmark

Run `cargo test --release --locked --offline --lib matched_profiles -- --ignored --nocapture` on Windows with English OCR. The test writes aggregate counts to `work/benchmark/scores.csv`. Fields 0–8 follow the profile order listed above. It does not read an applicant folder.

The 100 synthetic profiles combine ten job types, five experience periods, English and Filipino headings, short and compound names, regional locations and one or two positions. Each profile appears in a plain text file, a single-column PDF, two colorful PDFs with the sidebar on opposite sides and one compressed JPEG of a sidebar layout. JPEGs alternate sides and use two output heights. There are 500 representations of 100 profiles. The positioned PDFs simulate design-editor output. They are not actual exports from a particular design tool.

A complete profile requires an exact match across all nine fields, including the 25 profiles without training. Only phone punctuation is ignored. The baseline used the previous reader on these same examples. This is a development regression set, not an independent validation sample.

| Representation | Complete before | Complete after |
| --- | ---: | ---: |
| UTF-8 text | 45 | 100 |
| Plain PDF | 45 | 100 |
| Left sidebar PDF | 45 | 100 |
| Right sidebar PDF | 45 | 100 |
| JPEG with Windows OCR | 39 | 84 |

| JPEG field | Exact | Omitted | Different | Correctly absent |
| --- | ---: | ---: | ---: | ---: |
| Name | 98 | 2 | 0 | 0 |
| Email | 93 | 7 | 0 | 0 |
| Phone | 100 | 0 | 0 | 0 |
| Location | 93 | 2 | 5 | 0 |
| Work experience | 100 | 0 | 0 | 0 |
| Education | 100 | 0 | 0 | 0 |
| Skills | 100 | 0 | 0 | 0 |
| Languages | 100 | 0 | 0 | 0 |
| Training | 75 | 0 | 0 | 25 |

The baseline produced four wrong JPEG email suggestions. A second OCR pass at a different scale now checks pages containing an @ sign. If the email sets disagree, the app retains the original evidence and withholds the suggestion. Both readings can make the same mistake. Five location suggestions still differed from their labels. The OCR test flags incorrect contact suggestions and fewer than 75 complete JPEG profiles for investigation. This local threshold is not a production guarantee. Results may vary with recognition language and Windows version.

## Complex layouts and photographed pages

The 0.6.0 reader looks for a row of two or three independent section headings with clear space between columns. It keeps any preceding banner first, then reads each column from top to bottom. When the geometry is unclear, the original single-gutter heuristic still applies. For Word tables, a rectangular grid with section headings in the first row is read by column. Ordinary label/value rows and merged cells retain document order. Nested tables are processed inside their parent cell. Word text boxes follow XML order, which may differ from their visual placement.

Skill suggestions omit decorative runs of stars, dots and bars. The original extracted line remains available for review. A graphic alone provides no skill name or proficiency level.

For faint images the reader estimates the paper tone near each pixel. It checks for a consistent tilt up to five degrees in either direction using horizontal text edges. Corrections run on a temporary grayscale image within the reader. The preview still uses the original pixels. A second scale cross-checks OCR email suggestions. The reader does not substitute digits for letters.

| Fictional comparison on Windows | 0.5.0 | 0.6.0 |
| --- | ---: | ---: |
| Three-column PDFs with all nine fields correct | 0/100 | 100/100 |
| Six panel orders with aligned and staggered headings, all fields and sources correct | 0/12 | 12/12 |
| Fields correct in a three-column Word table with a nested table and text box | 3/9 | 9/9 |
| Exact fields on four simulated photos, in test order | 0, 0, 5, 7 of 8 | 7 of 8 on each |

The additional 100 PDFs reuse the matched profiles above with varied column positions, panel order, text placement and content stream order. The 12 permutations use one separate fictional profile. The photo test uses one rendered page with a lighting gradient, four contrast settings and tilts of 0°, +3°, −4° and +2°. On each corrected image the reader withheld the phone because OCR confused zeros and letters. These controlled examples do not measure accuracy on independent applications, real phone photographs or every layout.

Run the regular tests, then use the following commands with Windows OCR installed.

```powershell
cargo test --release --locked --offline --lib three_column_profiles -- --ignored --nocapture
cargo test --release --locked --offline --lib photo_variants -- --ignored --nocapture
```

## Operational limits

- Maximum input size of 16 MiB, eight PDF pages, 40 million decoded source pixels per image, 4,000 output lines, 8,192 bytes per line and 160,000 bytes of normalized text. DOCX allows up to 512 entries and 4 MiB of selected XML.
- A Windows job limits the reader to one process and 640 MiB of process memory. The host ends the reader after 60 seconds. The limits contain crashes and excessive work. The reader still runs under the user's account and has no separately audited security sandbox.
- A review stays in memory until the user saves a local copy. See [local storage](BUILD.md#local-storage) for the account boundary. No cloud endpoint or résumé export. The app does not control Windows file history, paging, crash reporting or files synchronized by other applications.
- Additional fictional checks cover Filipino headings, accented names, labeled referee contacts, a Word text box with fallback content, and a two-column PDF followed by a scanned training page. The mixed PDF check requires Windows OCR and runs with `cargo test --release --locked --lib mixed_layout_scanned_attachment -- --ignored`.
- Broader independent testing on real-world layouts and review of untrusted-file handling remain necessary before relying on the reader in production. The preview has no guarantee of complete or accurate extraction.
