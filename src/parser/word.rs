use super::{INVALID, LIMIT, ReadResult};
use quick_xml::{Reader, events::Event};
use std::io::{Cursor, Read};

// Extract text runs only. Neither embedded programs nor external relationships
// are followed. Preserve paragraph boundaries across cells and text boxes.
pub(super) fn read(data: &[u8]) -> ReadResult<Vec<String>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(data)).map_err(|_| INVALID)?;
    if zip.len() > 512 {
        return Err(LIMIT);
    }
    let mut parts = Vec::new();
    for entry in zip.file_names() {
        let name = entry.map_err(|_| INVALID)?;
        if name == "word/document.xml"
            || (name.ends_with(".xml")
                && (name.starts_with("word/header") || name.starts_with("word/footer")))
        {
            parts.push(name.into_owned());
        }
    }
    if !parts.iter().any(|s| s == "word/document.xml") {
        return Err(INVALID);
    }
    parts.sort_by_key(|s| {
        if s.starts_with("word/header") {
            0
        } else if s.starts_with("word/footer") {
            2
        } else {
            1
        }
    });
    let mut remaining = 4 * 1024 * 1024;
    let mut lines = Vec::new();
    for name in parts {
        let file = zip.by_name(&name).map_err(|_| INVALID)?;
        if file.size() > remaining {
            return Err(LIMIT);
        }
        let mut xml = String::new();
        file.take(remaining + 1)
            .read_to_string(&mut xml)
            .map_err(|_| INVALID)?;
        remaining = remaining.checked_sub(xml.len() as u64).ok_or(LIMIT)?;
        paragraphs(&xml, &mut lines)?;
    }
    Ok(lines)
}
fn paragraphs(xml: &str, lines: &mut Vec<String>) -> ReadResult<()> {
    let mut reader = Reader::from_str(xml);
    let mut buf = String::new();
    let mut text = false;
    let mut depth = 0usize;
    let mut skip = 0;
    loop {
        match reader.read_event().map_err(|_| INVALID)? {
            Event::Start(e) => {
                depth += 1;
                if depth > 100 {
                    return Err(LIMIT);
                }
                if skip != 0 {
                    continue;
                }
                match e.local_name().as_ref() {
                    "t" => text = true,
                    "fallback" | "Fallback" | "del" | "moveFrom" => skip = depth,
                    "p" if !buf.is_empty() => lines.push(std::mem::take(&mut buf)),
                    _ => {}
                }
            }
            Event::End(e) => {
                if skip == depth {
                    skip = 0
                }
                depth = depth.checked_sub(1).ok_or(INVALID)?;
                if skip != 0 {
                    continue;
                }
                match e.local_name().as_ref() {
                    "t" => text = false,
                    "p" if !buf.is_empty() => lines.push(std::mem::take(&mut buf)),
                    _ => {}
                }
            }
            Event::Empty(e) if skip == 0 => match e.local_name().as_ref() {
                "tab" => buf.push(' '),
                "br" | "cr" => lines.push(std::mem::take(&mut buf)),
                _ => {}
            },
            Event::Text(s) if text => buf.push_str(&s),
            Event::CData(s) if text => buf.push_str(&s),
            Event::GeneralRef(s) if text => {
                if let Some(ch) = s.resolve_char_ref().map_err(|_| INVALID)? {
                    buf.push(ch)
                } else {
                    buf.push_str(match &*s {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => return Err(INVALID),
                    })
                }
            }
            Event::DocType(_) => return Err(INVALID),
            Event::Eof => break,
            _ => {}
        }
        if lines.len() > 4000 {
            return Err(LIMIT);
        }
    }
    if depth != 0 {
        return Err(INVALID);
    }
    Ok(())
}
