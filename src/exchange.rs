use super::{
    hiring::input,
    resume::{button, pane},
    storage::{Key, Store},
    *,
};
use crate::directory::cell;
use std::io::{Cursor, Write};

mod comply;
pub use comply::OfferExport;
pub(crate) use comply::fixed_disk;

fn save(ext: &str, name: &str, bytes: &[u8]) -> Result<Option<std::path::PathBuf>, &'static str> {
    let Some(path) = rfd::FileDialog::new()
        .set_title("Save an unencrypted local copy")
        .add_filter(ext, &[ext])
        .set_file_name(name)
        .save_file()
    else {
        return Ok(None);
    };
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ext))
    {
        return Err("Use the displayed file extension.");
    }
    let mut f = std::fs::File::create_new(&path)
        .map_err(|_| "Choose a new filename in a writable folder.")?;
    f.write_all(bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| "Could not finish saving. Avoid using the incomplete copy.")?;
    Ok(Some(path))
}
fn staff_csv(code: &str, name: &str, dept: &str, title: &str) -> Result<Vec<u8>, &'static str> {
    // WorkforcePH normalizes employee codes before checking length and duplicates.
    let code = code.trim().to_uppercase();
    let mut row = vec![];
    for (value, max) in [(code.as_str(), 30), (name, 120), (dept, 80), (title, 100)] {
        let s = value.trim();
        if s.is_empty()
            || s.chars().count() > max
            || s.contains(char::is_control)
            || s.starts_with(['+', '-', '=', '@', '\u{feff}', '＋', '－', '＝', '＠'])
        {
            return Err(
                "Check all fields. Avoid empty values, formula prefixes and overly long text.",
            );
        }
        row.push(format!("\"{}\"", s.replace('"', "\"\"")));
    }
    Ok(format!(
        "employee_code,full_name,department,job_title\r\n{}\r\n",
        row.join(",")
    )
    .into_bytes())
}

#[derive(Default)]
pub struct Transfer {
    pub application: Option<Key>,
    code: String,
    department: String,
    note: Option<&'static str>,
    preview: Option<Vec<u8>>,
}
impl Transfer {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        db: &Store,
        name: &str,
        title: &str,
        keys: [Key; 3],
    ) -> bool {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        strong(&p, x + 24., y + 35., "Prepare for WorkforcePH HR", 20., INK);
        label(
            &p,
            x + 24.,
            y + 73.,
            "Only the four fields below go into the unencrypted CSV. Store the file in a private folder.",
            14.,
            BODY,
        );
        let mut body = pane(ui, area(x + 24., y + 105., w - 48., 263.));
        body.push_id(("hire", keys[0].id), |ui| {
            ui.spacing_mut().item_spacing.y = 8.;
            ui.label(
                RichText::new(format!("Full name    ·    {name}"))
                    .font(font(15., "medium"))
                    .color(INK),
            );
            ui.label(
                RichText::new(format!("Job title    ·    {title}"))
                    .font(font(15., "medium"))
                    .color(INK),
            );
            input(
                ui,
                "Employee code · up to 30 characters",
                &mut self.code,
                false,
            );
            input(ui, "Department", &mut self.department, false);
        });
        let current = staff_csv(&self.code, name, &self.department, title);
        if self.preview.as_ref() != current.as_ref().ok() {
            self.preview = None;
        }
        if self.preview.is_some() {
            cell(
                &p,
                x + 24.,
                y + 332.,
                w - 48.,
                &format!(
                    "Employee code   ·   {}     /     Department   ·   {}",
                    self.code.trim().to_uppercase(),
                    self.department.trim()
                ),
                true,
            );
            label(
                &p,
                x + 24.,
                y + 363.,
                "Check all four values before saving. WorkforcePH uses uppercase employee codes.",
                14.,
                DIM,
            );
        }
        if button(
            ui,
            area(x + 24., y + 390., 154., 40.),
            if self.preview.is_some() {
                "Save HR CSV"
            } else {
                "Review CSV"
            },
            true,
        ) {
            if self.preview.is_none() {
                match current {
                    Ok(bytes) => {
                        self.preview = Some(bytes);
                        self.note = None;
                    }
                    Err(e) => self.note = Some(e),
                }
                return false;
            }
            let result = db
                .verify_hire(keys)
                .and_then(|_| staff_csv(&self.code, name, &self.department, title))
                .and_then(|bytes| save("csv", "new-employee.csv", &bytes));
            self.note = match result {
                Ok(Some(_)) => {
                    self.preview = None;
                    Some("Saved. In WorkforcePH HR, open Employee import and choose CSV / Excel.")
                }
                Ok(None) => None,
                Err(e) => Some(e),
            }
        }
        if button(ui, area(x + 192., y + 390., 100., 40.), "Back", false) {
            return true;
        }
        if let Some(s) = self.note {
            label(&p, x + 24., y + 468., s, 14., BODY)
        }
        label(
            &p,
            x + 24.,
            y + 521.,
            "HR or an administrator reviews the file in WorkforcePH. Existing employee codes cannot be reused.",
            14.,
            DIM,
        );
        false
    }
}

fn docx(terms: &str) -> Result<Vec<u8>, &'static str> {
    use zip::{ZipWriter, write::SimpleFileOptions};
    const ERROR: &str = "Could not create the Word document.";
    if terms.trim().is_empty()
        || terms.chars().any(|c| {
            c.is_control() && !matches!(c, '\r' | '\n' | '\t')
                || matches!(c, '\u{fffe}' | '\u{ffff}')
        })
    {
        return Err("Enter the offer wording to review and remove unsupported characters.");
    }
    let mut zip = ZipWriter::new(Cursor::new(Vec::<u8>::new()));
    let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("[Content_Types].xml", opt)
        .map_err(|_| ERROR)?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#).map_err(|_|ERROR)?;
    zip.start_file("_rels/.rels", opt).map_err(|_| ERROR)?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#).map_err(|_|ERROR)?;
    zip.start_file("word/document.xml", opt)
        .map_err(|_| ERROR)?;
    zip.write_all(br#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#).map_err(|_|ERROR)?;
    for line in terms.lines() {
        write!(
            zip,
            r#"<w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            quick_xml::escape::escape(line)
        )
        .map_err(|_| ERROR)?;
    }
    zip.write_all(b"<w:sectPr/></w:body></w:document>")
        .map_err(|_| ERROR)?;
    Ok(zip.finish().map_err(|_| ERROR)?.into_inner())
}
pub fn export_terms(text: &str) -> Result<Option<OfferExport>, &'static str> {
    let bytes = docx(text)?;
    Ok(save("docx", "offer-review.docx", &bytes)?.map(|path| OfferExport::new(path, bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "Writes only fictional exchange files for offline compatibility tests"]
    fn fictional_exchange() {
        std::fs::create_dir_all("work/compat").unwrap();
        std::fs::write(
            "work/compat/person.csv",
            staff_csv("ATS-104", "Dela Cruz, Lucía", "Sales", "HR \"Lead\"").unwrap(),
        )
        .unwrap();
        std::fs::write(
            "work/compat/terms.docx",
            docx("Offer for review\nRole & schedule\n8 < 10\nFictional terms only.").unwrap(),
        )
        .unwrap();
    }
    #[test]
    fn workforce_fields_and_csv_safety() {
        assert!(staff_csv(&"ß".repeat(16), "Lia", "HR", "Assistant").is_err());
        let data = staff_csv("emp-1", "Dela Cruz, Luz", "Sales", "HR \"Lead\"").unwrap();
        assert_eq!(
            String::from_utf8(data).unwrap(),
            "employee_code,full_name,department,job_title\r\n\"EMP-1\",\"Dela Cruz, Luz\",\"Sales\",\"HR \"\"Lead\"\"\"\r\n"
        );
        for bad in ["", " =SUM(A1)", "+1", "@a", "b\nc", &"a".repeat(31)] {
            assert!(staff_csv(bad, "Lia", "HR", "Assistant").is_err());
        }
    }
    #[test]
    fn offer_document_only_contains_explicit_wording() {
        let bytes = docx("Role & schedule\n8 < 10").unwrap();
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).unwrap();
        assert_eq!(zip.len(), 3);
        let mut body = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("word/document.xml").unwrap(), &mut body)
            .unwrap();
        assert!(body.contains("Role &amp; schedule") && body.contains("8 &lt; 10"));
        assert!(docx("").is_err());
    }
}
