pub mod fields;
pub mod history;
mod layout;
mod native;
mod photo;
mod word;
mod worker;
use serde::{Deserialize, Serialize};
use std::path::Path;
pub use worker::{Source, run_worker};

const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_PAGES: usize = 8;
const MAX_TEXT: usize = 160_000;
const LIMIT: &str = "Document exceeds the review limits. Try a shorter or smaller copy.";
const INVALID: &str = "This file could not be read. Check its format or export an unlocked copy.";
const EMPTY: &str = "No readable text found. Try a clearer scan or a searchable export.";
const OCR: &str = "Windows OCR could not read this image. Check the installed OCR languages or try a searchable PDF.";
const FORMATS: &str = "Choose a PDF, DOCX, UTF-8 TXT, PNG or JPEG file.";
pub const EXTENSIONS: [&str; 6] = ["pdf", "docx", "txt", "png", "jpg", "jpeg"];
type ReadResult<T> = Result<T, &'static str>;

#[derive(Default, Serialize, Deserialize)]
pub struct PageData {
    pub lines: Vec<String>,
    pub ocr: bool,
    /// Two OCR readings disagreed about at least one email on this page.
    #[serde(default)]
    pub uncertain_email: bool,
    pub width: u32,
    pub height: u32,
    #[serde(skip)]
    pub rgba: Vec<u8>,
}
pub fn extension(path: &Path) -> ReadResult<String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    EXTENSIONS
        .contains(&ext.as_str())
        .then_some(ext)
        .ok_or(FORMATS)
}
fn extract(ext: &str, bytes: &[u8], force_ocr: bool) -> ReadResult<Vec<PageData>> {
    if bytes.len() > MAX_BYTES {
        return Err(LIMIT);
    }
    let mut pages = match ext {
        "txt" => {
            let s = std::str::from_utf8(bytes).map_err(|_| INVALID)?;
            if s.contains('\0') {
                return Err(INVALID);
            }
            if s.len() > MAX_TEXT {
                return Err(LIMIT);
            }
            vec![PageData {
                lines: s.lines().map(String::from).collect(),
                ..Default::default()
            }]
        }
        "docx" if bytes.starts_with(b"PK") => vec![PageData {
            lines: word::read(bytes)?,
            ..Default::default()
        }],
        "pdf" if bytes.starts_with(b"%PDF-") => native::pdf(bytes, force_ocr)?,
        "jpg" | "jpeg" if bytes.starts_with(&[255, 216, 255]) => vec![native::image(bytes)?],
        "png" if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => vec![native::image(bytes)?],
        _ => return Err(INVALID),
    };
    let mut size = 0;
    let mut count = 0;
    for page in &mut pages {
        for line in &mut page.lines {
            *line = line
                .trim_start_matches('\u{feff}')
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            size += line.len();
            if size > MAX_TEXT || line.len() > 8192 {
                return Err(LIMIT);
            }
        }
        page.lines.retain(|s| !s.is_empty());
        count += page.lines.len();
    }
    if count > 4000 {
        return Err(LIMIT);
    }
    if pages
        .iter()
        .all(|p| p.lines.iter().all(|s| !s.contains(char::is_alphanumeric)))
    {
        return Err(EMPTY);
    }
    Ok(pages)
}

#[cfg(test)]
mod tests;
