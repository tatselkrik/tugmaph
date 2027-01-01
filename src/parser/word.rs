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
// Record ranges, not copies of the text. Nested tables finish first, so an
// outer cell still refers to exactly the same span after its contents move.
#[derive(Default)]
struct Table {
    rows: Vec<Vec<usize>>,
    irregular: bool,
}
impl Table {
    fn arrange(mut self, lines: &mut [String]) {
        if self.irregular || self.rows.len() < 2 {
            return;
        }
        let cols = self.rows[0].len();
        if !(2..=3).contains(&cols) || self.rows.iter().any(|row| row.len() != cols) {
            return;
        }
        let start = self.rows[0][0];
        for row in (0..self.rows.len()).rev() {
            let end = self.rows.get(row + 1).map_or(lines.len(), |next| next[0]);
            self.rows[row].push(end);
        }
        if !self.rows[0]
            .windows(2)
            .all(|cell| cell[0] < cell[1] && super::fields::panel_title(lines[cell[0]].trim()))
        {
            return;
        }
        let mut ordered = Vec::with_capacity(lines.len() - start);
        for i in 0..cols {
            for row in &self.rows {
                ordered.extend(lines[row[i]..row[i + 1]].iter_mut().map(std::mem::take));
            }
        }
        lines[start..].swap_with_slice(&mut ordered);
    }
}
fn paragraphs(xml: &str, lines: &mut Vec<String>) -> ReadResult<()> {
    let mut reader = Reader::from_str(xml);
    let mut buf = String::new();
    let mut text = false;
    let mut depth = 0usize;
    let mut skip = 0;
    let mut tables = Vec::<Table>::new();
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
                    "gridSpan" | "vMerge" | "hMerge" => {
                        if let Some(table) = tables.last_mut() {
                            table.irregular = true;
                        }
                    }
                    "tbl" => tables.push(Table::default()),
                    "tr" => {
                        if let Some(table) = tables.last_mut() {
                            if table.rows.len() >= 4000 {
                                return Err(LIMIT);
                            }
                            table.rows.push(Vec::new());
                        }
                    }
                    "tc" => {
                        if let Some(row) = tables.last_mut().and_then(|t| t.rows.last_mut())
                            && row.len() < 4
                        {
                            row.push(lines.len());
                        }
                    }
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
                    "tbl" => tables.pop().ok_or(INVALID)?.arrange(lines),
                    "t" => text = false,
                    "p" if !buf.is_empty() => lines.push(std::mem::take(&mut buf)),
                    _ => {}
                }
            }
            Event::Empty(e) if skip == 0 => match e.local_name().as_ref() {
                "gridSpan" | "vMerge" | "hMerge" | "tc" | "tr" => {
                    if let Some(table) = tables.last_mut() {
                        table.irregular = true;
                    }
                }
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
