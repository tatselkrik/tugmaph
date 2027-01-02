use super::{
    directory::Directory,
    parser::{
        PageData, Source,
        fields::{self, Field},
    },
    storage::{DUPLICATE, DuplicateReview, Key, Profile, Saved},
    *,
};
use std::{
    sync::Arc,
    thread::{self, JoinHandle},
};
mod checks;
mod queue;

#[derive(Clone, Copy)]
enum Action {
    Batch(bool),
    ReviewItem(usize),
    SkipItem(usize),
    EndBatch,
    Open(Key, Option<(usize, usize)>),
    Pick,
    Clear,
    Retry,
    Sample,
}

struct Document {
    saved: Option<(Key, Profile)>,
    text_only: bool,
    source: Arc<Source>,
    pages: Vec<PageData>,
    fields: Vec<Field>,
    page: usize,
    text: bool,
    zoom: bool,
    highlight: Vec<(usize, usize)>,
    jump: bool,
    history: bool,
    checks: Vec<usize>,
    texture: Option<(usize, TextureHandle)>,
}
impl Document {
    fn new(source: Arc<Source>, pages: Vec<PageData>) -> Self {
        let fields = fields::suggest(&pages);
        Self {
            saved: None,
            text_only: false,
            source,
            pages,
            fields,
            page: 0,
            text: false,
            zoom: false,
            highlight: vec![],
            jump: false,
            history: false,
            checks: vec![],
            texture: None,
        }
    }
    fn edited(&self) -> bool {
        if let Some((_, saved)) = &self.saved {
            return self
                .fields
                .iter()
                .zip(&saved.values)
                .any(|(f, v)| &f.value != v);
        }
        self.fields.iter().any(|f| f.value != f.original)
    }
    fn reopen(key: Key, mut saved: Saved) -> Self {
        let visual = matches!(saved.source.ext.as_str(), "pdf" | "png" | "jpg" | "jpeg");
        let mut text_only = false;
        if visual {
            match saved.source.import(false) {
                Ok(pages) if pages.len() == saved.pages.len() => {
                    for (page, render) in saved.pages.iter_mut().zip(pages) {
                        page.width = render.width;
                        page.height = render.height;
                        page.rgba = render.rgba;
                    }
                }
                _ => text_only = true,
            }
        }
        let mut doc = Self::new(Arc::new(saved.source), saved.pages);
        for (f, v) in doc.fields.iter_mut().zip(&saved.profile.values) {
            f.value.clone_from(v)
        }
        doc.saved = Some((key, saved.profile));
        doc.text_only = text_only;
        doc
    }
}
#[derive(Default)]
pub struct Review {
    queue: Option<queue::Queue>,
    duplicate: Option<DuplicateReview>,
    confirm_contact: Option<Profile>,
    doc: Option<Document>,
    error: Option<String>,
    pending: Option<Action>,
    confirm: Option<Action>,
    reading: Option<JoinHandle<Result<Document, String>>>,
    generation: u64,
}
impl Review {
    pub fn current_id(&self) -> Option<i64> {
        self.doc.as_ref()?.saved.as_ref().map(|(key, _)| key.id)
    }
    pub fn badge(&self) -> &'static str {
        if self.confirm.is_some() {
            "Unsaved changes"
        } else if self.queued() {
            "Local batch"
        } else if self.busy() {
            "Reading locally"
        } else if self.doc.as_ref().is_some_and(|d| d.saved.is_some()) {
            "Saved applicant"
        } else if self.doc.as_ref().is_some_and(|d| d.source.example) {
            "Fictional sample"
        } else {
            "Local review"
        }
    }
    pub fn busy(&self) -> bool {
        self.queued() || self.reading.is_some() || self.confirm.is_some() || self.pending.is_some()
    }
    pub fn request_import(&mut self) {
        self.request(Action::Pick)
    }
    pub fn open(&mut self, key: Key) {
        self.open_at(key, None)
    }
    pub fn open_at(&mut self, key: Key, position: Option<(usize, usize)>) {
        self.request(Action::Open(key, position))
    }
    pub fn edited(&self) -> bool {
        self.waiting() || self.doc.as_ref().is_some_and(Document::edited)
    }
    fn request(&mut self, a: Action) {
        if self.doc.as_ref().is_some_and(Document::edited) {
            self.confirm = Some(a)
        } else {
            self.pending = Some(a)
        }
    }
    fn clear(&mut self, ctx: &Context) {
        if let Some(doc) = self.doc.take() {
            for field in doc.fields {
                let id = Id::unique((self.generation, field.label));
                ctx.data_mut(|data| data.remove::<eframe::egui::text_edit::TextEditState>(id));
                ctx.memory_mut(|m| m.surrender_focus(id));
            }
        }
        self.generation += 1;
        self.error = None;
        self.duplicate = None;
        self.confirm_contact = None;
    }
    #[cfg(feature = "preview")]
    pub fn preview(&mut self, dir: &mut Directory, page: Page) {
        // Screenshot builds use an isolated in-memory directory and fictional inputs.
        for person in samples::PEOPLE[1..].iter().rev() {
            let details = match person.name {
                "Andrea Tan" => {
                    "Skills\nScheduling\nExcel\nPayroll support\nExperience\nOffice Assistant • 2023–2026\nCoordinated interviews and prepared monthly payroll reports.\nEducation\nBS Business Administration\nTraining\nExcel for reporting\nLanguages\nEnglish, Hiligaynon"
                }
                "Nina Cruz" => {
                    "Skills\nRecords management\nScheduling\nGoogle Sheets\nExperience\nRecords Clerk • 2022–2025\nMaintained personnel files and training calendars.\nEducation\nBS Office Administration\nTraining\nRecords management\nLanguages\nEnglish, Filipino"
                }
                "Rina Santos" => {
                    "Skills\nScheduling\nInventory control\nExcel\nExperience\nAdmin Associate • 2021–2026\nManaged purchase orders and shift schedules.\nEducation\nBS Management\nTraining\nInventory basics\nLanguages\nEnglish, Hiligaynon"
                }
                _ => "Skills\nCustomer support",
            };
            let text = format!(
                "{}\n{}@example.org\n{}\n{details}",
                person.name,
                person
                    .name
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .to_lowercase(),
                samples::JOBS[person.job].1
            );
            let source = Source::from_saved("txt".into(), text.as_bytes().to_vec()).unwrap();
            let pages = vec![PageData {
                lines: text.lines().map(String::from).collect(),
                ..Default::default()
            }];
            let profile = Profile::from_fields(&fields::suggest(&pages), &source);
            dir.store()
                .unwrap()
                .save(None, &profile, &source, &pages, &mut None)
                .unwrap();
        }
        let source = Source::from_saved("pdf".into(), Source::example().bytes().to_vec()).unwrap();
        let pages = source.import(false).unwrap();
        let profile = Profile::from_fields(&fields::suggest(&pages), &source);
        let db = dir.store().unwrap();
        let key = db.save(None, &profile, &source, &pages, &mut None).unwrap();
        if page == Parser {
            let mut doc = Document::reopen(key, db.load(key).unwrap());
            assert!(!doc.text_only);
            doc.text = true;
            doc.highlight = doc.fields[4].sources.clone();
            self.doc = Some(doc);
        }
    }
    #[cfg(all(test, feature = "preview"))]
    pub fn preview_duplicate(&mut self, ctx: &Context, dir: &mut Directory) {
        self.doc.as_mut().unwrap().saved = None;
        assert_eq!(self.save(ctx, dir), Err(DUPLICATE));
    }
    pub fn poll(&mut self, ctx: &Context, dir: &mut Directory) {
        if self.reading.as_ref().is_some_and(|job| job.is_finished()) {
            match self
                .reading
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| Err("Could not finish reading the document.".into()))
            {
                Ok(doc) => {
                    self.clear(ctx);
                    self.doc = Some(doc)
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(action) = self.pending.take() {
            self.error = None;
            let next = match action {
                Action::Batch(folder) => {
                    match queue::Queue::pick(folder) {
                        Ok(Some(queue)) => self.queue = Some(queue),
                        Ok(None) => {}
                        Err(e) => self.error = Some(e),
                    }
                    None
                }
                Action::ReviewItem(index) => {
                    self.start_item(index);
                    None
                }
                Action::EndBatch | Action::SkipItem(_) => {
                    self.leave_item(ctx, action);
                    None
                }
                Action::Open(key, position) => {
                    match dir.store().and_then(|s| s.load(key)) {
                        Ok(saved) => {
                            self.reading = Some(thread::spawn(move || {
                                let mut doc = Document::reopen(key, saved);
                                if let Some((page, line)) = position
                                    && doc.pages.get(page).is_some_and(|p| line < p.lines.len())
                                {
                                    doc.page = page;
                                    doc.text = true;
                                    doc.jump = true;
                                    doc.highlight = vec![(page, line)];
                                }
                                Ok(doc)
                            }))
                        }
                        Err(e) => self.error = Some(e.into()),
                    }
                    None
                }
                Action::Pick => {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("Open a résumé on this computer")
                        .add_filter("Résumé", &parser::EXTENSIONS)
                        .pick_file()
                    else {
                        return;
                    };
                    Some((Some(path), None))
                }
                Action::Clear => {
                    self.leave_item(ctx, action);
                    None
                }
                Action::Retry => self.doc.as_ref().map(|d| (None, Some(d.source.clone()))),
                Action::Sample => Some((None, Some(Arc::new(Source::example())))),
            };
            if let Some((file, known)) = next {
                self.reading = Some(thread::spawn(move || {
                    let source = match file {
                        Some(path) => Arc::new(Source::open(&path)?),
                        None => known.ok_or("No document selected.")?,
                    };
                    let pages = source.import(matches!(action, Action::Retry))?;
                    Ok(Document::new(source, pages))
                }))
            }
        }
        if self.reading.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
    fn save(&mut self, ctx: &Context, dir: &mut Directory) -> Result<(), &'static str> {
        let doc = self.doc.as_ref().ok_or("Open a résumé first.")?;
        let profile = Profile::from_fields(&doc.fields, &doc.source);
        profile.validate()?;
        if (doc.fields[1..=2].iter().any(|f| f.ambiguous) || doc.pages.iter().any(|p| p.ocr))
            && self.confirm_contact.as_ref() != Some(&profile)
        {
            self.confirm_contact = Some(profile);
            return Err(
                "Verify contacts against the original. Leave uncertain fields blank, then confirm.",
            );
        }
        let key = doc.saved.as_ref().map(|v| v.0);
        dir.store()?
            .save(key, &profile, &doc.source, &doc.pages, &mut self.duplicate)?;
        self.clear(ctx);
        if let Some(q) = &mut self.queue {
            q.advance(true);
        }
        dir.saved();
        Ok(())
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect, dir: &mut Directory) -> bool {
        let clicked = self.content(ui, r, dir.practice);
        let save = if let (Some(review), Some(doc)) = (&self.duplicate, &self.doc) {
            match checks::duplicate_dialog(ui.ctx(), review, doc) {
                Some(true) => true,
                Some(false) => {
                    self.duplicate = None;
                    false
                }
                None => false,
            }
        } else {
            clicked
        };
        if save {
            match self.save(ui.ctx(), dir) {
                Ok(()) => return !self.queued(),
                Err(DUPLICATE) => self.error = None,
                Err(e) => {
                    self.duplicate = None;
                    self.error = Some(e.into());
                }
            }
        }
        false
    }
    fn content(&mut self, ui: &mut Ui, r: Rect, practice: bool) -> bool {
        let p = ui.painter().clone();
        let (x, y, w) = (r.left(), r.top(), r.width());
        if let Some(action) = self.confirm {
            panel(&p, area(x, y, w, 178.));
            strong(&p, x + 26., y + 38., "Discard your edits?", 20., INK);
            label(
                &p,
                x + 26.,
                y + 74.,
                "Unsaved edits will be lost. Your original file and any saved profile stay unchanged.",
                15.,
                DIM,
            );
            if button(
                ui,
                area(x + 26., y + 108., 136., 40.),
                "Keep reviewing",
                false,
            ) {
                self.confirm = None
            }
            if button(
                ui,
                area(x + 176., y + 108., 154., 40.),
                "Discard edits",
                true,
            ) {
                self.confirm = None;
                self.pending = Some(action)
            }
            return false;
        }
        if self.reading.is_some() {
            panel(&p, area(x, y, w, 230.));
            ui.place(
                area(r.center().x - 15., y + 55., 30., 30.),
                Spinner::new().color(GREEN),
            );
            mid(
                &p,
                r.center().x,
                y + 118.,
                "Reading on this computer…",
                19.,
                INK,
            );
            mid(
                &p,
                r.center().x,
                y + 153.,
                "Scanned pages can take longer.",
                14.,
                DIM,
            );
            return false;
        }
        let mut top = y;
        if let Some(message) = &self.error {
            fill(&p, area(x, y, w, 68.), 10, GOLD.1);
            let galley = p.layout(message.clone(), font(14., "medium"), GOLD.0, w - 134.);
            p.galley(
                pos2(x + 17., y + 34. - galley.size().y / 2.),
                galley,
                GOLD.0,
            );
            if button(
                ui,
                area(r.right() - 98., y + 15., 81., 36.),
                "Dismiss",
                false,
            ) {
                self.error = None;
                self.duplicate = None;
                self.confirm_contact = None;
            }
            top += 78.;
        }
        if self.queue_panel(ui, area(x, top, w, r.height() - (top - y))) {
            return false;
        }
        if self.doc.is_none() {
            let cx = r.center().x;
            panel(&p, area(x, top, w, 366.));
            dot(&p, cx, top + 76., 36., TEAL.1);
            icon(&p, Icon::Scan, cx, top + 76., 36., GREEN);
            mid(&p, cx, top + 150., "Read a résumé offline", 24., INK);
            mid(
                &p,
                cx,
                top + 191.,
                "PDF, DOCX, TXT, PNG or JPEG    ·    Up to 16 MB and 8 PDF pages",
                15.,
                DIM,
            );
            if button(
                ui,
                area(cx - 305., top + 231., 145., 43.),
                "Choose a file",
                true,
            ) {
                self.request_import()
            }
            if button(
                ui,
                area(cx - 150., top + 231., 145., 43.),
                "Choose files",
                false,
            ) {
                self.request(Action::Batch(false));
            }
            if button(
                ui,
                area(cx + 5., top + 231., 145., 43.),
                "Choose folder",
                false,
            ) {
                self.request(Action::Batch(true));
            }
            if button(
                ui,
                area(cx + 160., top + 231., 145., 43.),
                "Try a sample",
                false,
            ) {
                self.request(Action::Sample)
            }
            mid(
                &p,
                cx,
                top + 316.,
                "Scans and photos use Windows OCR. Review all suggestions before use.",
                14.,
                DIM,
            );
            fill(&p, area(x, top + 385., w, 65.), 11, TEAL.1);
            icon(&p, Icon::Monitor, x + 30., top + 418., 21., GREEN);
            strong(&p, x + 55., top + 417., "Local only", 15., GREEN);
            label(
                &p,
                x + 162.,
                top + 417.,
                if practice {
                    "Use fictional files only. Practice changes are temporary."
                } else {
                    "Save a copy only when ready. Your original file stays unchanged."
                },
                14.,
                BODY,
            );
            return false;
        }
        let doc = self.doc.as_mut().unwrap();
        let height = 562. - (top - y);
        let col = (w - 18.) * 0.5;
        let left = area(x, top, col, height);
        let right = area(x + col + 18., top, col, height);
        panel(&p, left);
        panel(&p, right);
        show_source(ui, left, doc, self.generation);
        show_form(ui, right, doc, self.generation);
        let footer = area(x, y + 578., w, 58.);
        let is_ocr = doc.pages.iter().any(|p| p.ocr);
        let blank = doc.pages.iter().any(|p| p.lines.is_empty());
        let uncertain = doc.fields[1..=2].iter().any(|f| f.ambiguous);
        let t = if is_ocr || blank || doc.text_only || uncertain {
            GOLD
        } else {
            TEAL
        };
        fill(&p, footer, 11, t.1);
        icon(&p, Icon::Monitor, x + 24., footer.center().y, 18., t.0);
        let status = if doc.text_only {
            "Preview unavailable. Showing saved text."
        } else if doc.fields.iter().any(Field::invalid) {
            "Check the highlighted contact details."
        } else if blank {
            "A page has no text. Check the original."
        } else if uncertain {
            "Check contacts in the original."
        } else if is_ocr {
            "OCR used. Verify names, dates and numbers."
        } else {
            "Review suggestions against the source."
        };
        strong(&p, x + 43., footer.center().y - 10., status, 14., t.0);
        label(
            &p,
            x + 43.,
            footer.center().y + 10.,
            if doc.source.example {
                "Sample only. Import a file to save."
            } else if practice {
                "Practice changes are temporary."
            } else if doc.saved.is_some() {
                "Changes update this local profile."
            } else {
                "Saving keeps a local résumé copy."
            },
            13.,
            BODY,
        );
        let retry =
            doc.saved.is_none() && doc.source.ext == "pdf" && !doc.pages.iter().all(|p| p.ocr);
        let sample = doc.source.example;
        let profile = Profile::from_fields(&doc.fields, &doc.source);
        let save_label = if self.confirm_contact.as_ref() == Some(&profile) {
            "Confirm save"
        } else if doc.saved.is_some() {
            "Save changes"
        } else {
            "Save applicant"
        };
        let offset = if sample { 0. } else { 136. };
        if !sample
            && button(
                ui,
                area(r.right() - 139., footer.top() + 11., 126., 36.),
                save_label,
                true,
            )
        {
            return true;
        }
        if retry
            && button(
                ui,
                area(r.right() - 221. - offset, footer.top() + 11., 116., 36.),
                "Retry with OCR",
                false,
            )
        {
            self.request(Action::Retry)
        }
        if button(
            ui,
            area(r.right() - 94. - offset, footer.top() + 11., 81., 36.),
            if self.queue.is_some() {
                "Queue"
            } else {
                "Clear"
            },
            false,
        ) {
            self.request(Action::Clear)
        }
        false
    }
}

pub(super) fn button(ui: &Ui, b: Rect, name: &str, primary: bool) -> bool {
    let resp = shell::link(ui, b, ("review", name), name);
    let p = ui.painter();
    let bg = match (primary, resp.hovered()) {
        (true, true) => PINE,
        (true, false) => GREEN,
        (false, true) => TEAL.1,
        _ => PAPER,
    };
    p.rect(
        b,
        8,
        bg,
        Stroke::new(1., if primary { GREEN } else { EDGE }),
        StrokeKind::Inside,
    );
    mid(
        p,
        b.center().x,
        b.center().y - 0.5,
        name,
        if b.height() > 38. { 14.5 } else { 13. },
        if primary { PAPER } else { GREEN },
    );
    resp.clicked()
}
pub(super) fn pane(ui: &mut Ui, b: Rect) -> Ui {
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(b)
            .layout(Layout::top_down(Align::Min)),
    );
    child.set_clip_rect(b.intersect(ui.clip_rect()));
    child
}
fn show_source(ui: &mut Ui, r: Rect, doc: &mut Document, generation: u64) {
    let p = ui.painter().clone();
    let (x, y, w) = (r.left(), r.top(), r.width());
    let page = &doc.pages[doc.page];
    let visual = page.width != 0;
    icon(&p, Icon::File, x + 26., y + 28., 18., GREEN);
    strong(
        &p,
        x + 43.,
        y + 27.,
        if doc.text || !visual {
            "Source text"
        } else {
            "Original résumé"
        },
        16.,
        INK,
    );
    if visual
        && button(
            ui,
            area(r.right() - 102., y + 12., 87., 32.),
            if doc.text { "Original" } else { "Read text" },
            false,
        )
    {
        doc.text = !doc.text;
        doc.jump = doc.text;
    }
    let body = area(x + 1., y + 56., w - 2., r.height() - 106.);
    fill(&p, body, 0, BG);
    let mut child = pane(ui, body.shrink(8.));
    if doc.text || !visual {
        ScrollArea::vertical()
            .id_salt(("source", generation, doc.page))
            .show(&mut child, |ui| {
                if page.lines.is_empty() {
                    ui.label("No text on this page.");
                }
                for (i, line) in page.lines.iter().enumerate() {
                    let active = doc.highlight.contains(&(doc.page, i));
                    let row = ui.horizontal_top(|ui| {
                        ui.label(
                            RichText::new((i + 1).to_string())
                                .font(font(12., "regular"))
                                .color(DIM),
                        );
                        ui.add(
                            Label::new(
                                RichText::new(line)
                                    .font(font(14., "regular"))
                                    .color(INK)
                                    .background_color(if active {
                                        c(0xffe39a)
                                    } else {
                                        Color32::TRANSPARENT
                                    }),
                            )
                            .wrap(),
                        )
                    });
                    if active && doc.jump {
                        row.response.scroll_to_me(Some(Align::Center));
                        doc.jump = false
                    }
                }
            });
    } else {
        if doc.texture.as_ref().is_none_or(|(i, _)| *i != doc.page) {
            let image = ColorImage::from_rgba_unmultiplied(
                [page.width as usize, page.height as usize],
                &page.rgba,
            );
            doc.texture = Some((
                doc.page,
                ui.ctx()
                    .load_texture("review page", image, TextureOptions::LINEAR),
            ));
        }
        let tex = &doc.texture.as_ref().unwrap().1;
        let size = tex.size_vec2();
        let fit = (child.available_width() / size.x).min(child.available_height() / size.y);
        let scale = if doc.zoom {
            (child.available_width() / size.x) * 1.75
        } else {
            fit
        };
        let display = size * scale;
        let avail = child.available_size();
        ScrollArea::both()
            .id_salt(("paper", generation, doc.page, doc.zoom))
            .show(&mut child, |ui| {
                let (rect, _) = ui.allocate_exact_size(display.max(avail), Sense::hover());
                ui.painter().image(
                    tex.id(),
                    Rect::from_center_size(rect.center(), display),
                    area(0., 0., 1., 1.),
                    PAPER,
                );
            });
    }
    let cy = r.bottom() - 25.;
    if visual
        && !doc.text
        && button(
            ui,
            area(x + 12., cy - 15., 75., 30.),
            if doc.zoom { "Fit page" } else { "Zoom in" },
            false,
        )
    {
        doc.zoom = !doc.zoom
    } else if !visual || doc.text {
        strong(
            &p,
            x + 16.,
            cy,
            if page.ocr { "OCR" } else { "Text" },
            13.,
            DIM,
        );
    }
    let cx = r.right() - 106.;
    mid(
        &p,
        cx,
        cy,
        &format!("{} of {}", doc.page + 1, doc.pages.len()),
        13.,
        DIM,
    );
    if doc.page > 0 && button(ui, area(cx - 87., cy - 15., 52., 30.), "Prev", false) {
        doc.page -= 1
    }
    if doc.page + 1 < doc.pages.len()
        && button(ui, area(cx + 36., cy - 15., 54., 30.), "Next", false)
    {
        doc.page += 1
    }
}
fn show_history(ui: &mut Ui, doc: &Document) -> Option<Vec<(usize, usize)>> {
    let mut target = None;
    ui.set_max_width(ui.available_width() - 12.);
    ui.add_space(8.);
    ui.label(RichText::new("Check each date against the source. Separate entries with a blank line in the profile.").color(DIM));
    for (index, field) in doc.fields[4..=5].iter().enumerate() {
        ui.add_space(9.);
        ui.label(
            RichText::new(field.label)
                .font(font(16., "medium"))
                .color(INK),
        );
        let entries = parser::history::entries(&field.value);
        if entries.is_empty() {
            ui.label("No entries yet");
        }
        for entry in entries {
            Frame::new()
                .fill(BG)
                .inner_margin(12)
                .corner_radius(9)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if let Some(period) = entry.period {
                        ui.label(RichText::new(period).font(font(13., "medium")).color(GREEN));
                    }
                    ui.label(
                        RichText::new(entry.heading)
                            .font(font(15., "medium"))
                            .color(INK),
                    );
                    for detail in entry.details {
                        ui.label(RichText::new(detail).font(font(14., "regular")).color(BODY));
                    }
                    // Corrections may change the number or order of rows.
                    let exact = field.value == field.original
                        && field.sources.len() == field.value.lines().count();
                    let lines = if exact {
                        &field.sources[entry.lines.clone()]
                    } else {
                        &field.sources
                    };
                    if !lines.is_empty() {
                        let caption = if exact {
                            "Show source"
                        } else {
                            "Original section"
                        };
                        if ui
                            .push_id((index, entry.lines.start), |ui| ui.link(caption))
                            .inner
                            .clicked()
                        {
                            target = Some(lines.to_vec());
                        }
                    }
                });
        }
    }
    target
}

fn show_form(ui: &mut Ui, r: Rect, doc: &mut Document, generation: u64) {
    let p = ui.painter().clone();
    let (x, y) = (r.left(), r.top());
    icon(&p, Icon::Scan, x + 26., y + 28., 19., GREEN);
    strong(
        &p,
        x + 43.,
        y + 27.,
        if doc.history {
            "Work and education"
        } else if !doc.checks.is_empty() {
            "To check"
        } else if r.width() < 405. {
            "Profile"
        } else if doc.saved.is_some() {
            "Applicant profile"
        } else {
            "Profile suggestions"
        },
        16.,
        INK,
    );
    let filtered = !doc.checks.is_empty();
    if !doc.history {
        let flagged: Vec<_> = doc
            .fields
            .iter()
            .enumerate()
            .filter_map(|(i, f)| checks::evidence(f, &doc.pages).check.then_some(i))
            .collect();
        let caption = if filtered {
            "All fields".into()
        } else {
            format!("Check {}", flagged.len())
        };
        if filtered || !flagged.is_empty() {
            if button(
                ui,
                area(r.right() - 188., y + 12., 82., 32.),
                &caption,
                false,
            ) {
                // Freeze the selection while typing so an edit never hides the focused field.
                doc.checks = if filtered { Vec::new() } else { flagged };
            }
        } else if r.width() >= 409. {
            let n = doc.fields.iter().filter(|f| f.filled()).count();
            pill(
                &p,
                r.right() - 200.,
                y + 28.,
                &format!("{n} of 9 filled"),
                TEAL,
            );
        }
    }
    if button(
        ui,
        area(r.right() - 96., y + 12., 80., 32.),
        if doc.history { "Profile" } else { "History" },
        false,
    ) {
        doc.history = !doc.history;
    }
    rule(&p, x + 1., y + 56., r.width() - 2.);
    let mut child = pane(
        ui,
        area(x + 17., y + 61., r.width() - 27., r.height() - 75.),
    );
    let mut target = None;
    ScrollArea::vertical()
        .id_salt(("fields", generation, doc.history, &doc.checks))
        .show(&mut child, |ui| {
            ui.spacing_mut().item_spacing.y = 6.;
            if doc.history {
                target = show_history(ui, doc);
                return;
            }
            for (index, f) in doc.fields.iter_mut().enumerate() {
                if !doc.checks.is_empty() && !doc.checks.contains(&index) {
                    continue;
                }
                ui.add_space(5.);
                let (row, _) =
                    ui.allocate_exact_size(vec2(ui.available_width() - 10., 22.), Sense::hover());
                let cy = row.center().y;
                let field_name = if row.width() < 365. && f.label == "Training and certifications" {
                    "Training & certs"
                } else {
                    f.label
                };
                strong(ui.painter(), row.left(), cy, field_name, 14., INK);
                let invalid = f.invalid();
                let info = checks::evidence(f, &doc.pages);
                if !f.sources.is_empty() {
                    let text = if f.ambiguous { "Sources" } else { "Source" };
                    let link_area = area(row.right() - 60., row.top(), 60., 22.);
                    let resp = shell::link(ui, link_area, ("field", f.label), text);
                    if resp.hovered() {
                        fill(ui.painter(), link_area, 5, TEAL.1)
                    }
                    mid(ui.painter(), link_area.center().x, cy, text, 12.5, GREEN);
                    if resp.clicked() {
                        target = Some(f.sources.clone());
                    }
                }
                let width = ui
                    .painter()
                    .layout_no_wrap(info.label.to_owned(), font(12., "medium"), info.tone.0)
                    .size()
                    .x
                    + 18.;
                let badge = area(
                    row.right() - if f.sources.is_empty() { 1. } else { 66. } - width,
                    row.top(),
                    width,
                    22.,
                );
                fill(ui.painter(), badge, 6, info.tone.1);
                mid(
                    ui.painter(),
                    badge.center().x,
                    cy,
                    info.label,
                    12.,
                    info.tone.0,
                );
                ui.interact(
                    badge,
                    ui.scope_id().with(("evidence", index)),
                    Sense::hover(),
                )
                .on_hover_text(info.detail);
                if !doc.checks.is_empty() {
                    ui.label(
                        RichText::new(info.detail)
                            .font(font(13., "regular"))
                            .color(BODY),
                    );
                }
                let edit = if f.multiple {
                    TextEdit::multiline(&mut f.value).desired_rows(2)
                } else {
                    TextEdit::singleline(&mut f.value)
                };
                let frame = Frame::new()
                    .inner_margin(Margin::symmetric(10, 8))
                    .corner_radius(7)
                    .fill(BG)
                    .stroke(Stroke::new(1., if invalid { ROSE.0 } else { EDGE }));
                let resp = ui.add(
                    edit.id(Id::unique((generation, f.label)))
                        .font(font(14.5, "regular"))
                        .char_limit(if f.multiple { 160000 } else { 512 })
                        .text_color(BODY)
                        .frame(frame)
                        .desired_width(ui.available_width() - 34.)
                        .hint_text("Enter after checking the source"),
                );
                if resp.has_focus() {
                    ui.painter().rect_stroke(
                        resp.rect,
                        7,
                        Stroke::new(1.5, GREEN),
                        StrokeKind::Inside,
                    );
                }
            }
        });
    if let Some(lines) = target {
        doc.page = lines[0].0;
        doc.highlight = lines;
        doc.jump = true;
        doc.text = true;
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_switch_retains_review_and_edited_text() {
        for (w, x) in [(1280., 1194.), (860., 786.)] {
            let ctx = Context::default();
            fonts(&ctx);
            let mut app = TugmaPh {
                page: Parser,
                ..Default::default()
            };
            let lines = [
                "Juan Reyes",
                "Work experience",
                "Designer",
                "2022 - 2024",
                "Education",
                "BA Art",
            ]
            .map(str::to_owned)
            .to_vec();
            let mut doc = Document::new(
                Arc::new(Source::example()),
                vec![PageData {
                    lines,
                    ..Default::default()
                }],
            );
            doc.fields[4].value.push_str("\n\nTrainee");
            app.review.doc = Some(doc);
            for expected in [true, false] {
                ui_tests::click(&ctx, &mut app, vec2(w, 840.), pos2(x, 194.));
                let doc = app.review.doc.as_ref().unwrap();
                assert_eq!(doc.history, expected, "width {w}");
                assert_eq!(doc.fields[4].value, "Designer\n2022 - 2024\n\nTrainee");
                assert!(doc.edited());
            }
        }
    }

    #[test]
    fn open_evidence_highlights_only_the_requested_line() {
        let mut dir = Directory::default();
        let text = "Ana Ruiz\nSkills\nPayroll\nBookkeeping";
        let source = Source::from_saved("txt".into(), text.as_bytes().to_vec()).unwrap();
        let pages = vec![PageData {
            lines: text.lines().map(String::from).collect(),
            ..Default::default()
        }];
        let profile = Profile::from_fields(&fields::suggest(&pages), &source);
        let key = dir
            .store()
            .unwrap()
            .save(None, &profile, &source, &pages, &mut None)
            .unwrap();
        let ctx = Context::default();
        let mut review = Review::default();
        for (line, expected) in [(3, vec![(0, 3)]), (4, vec![])] {
            review.open_at(key, Some((0, line)));
            for _ in 0..200 {
                review.poll(&ctx, &mut dir);
                if !review.busy() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let doc = review.doc.as_ref().unwrap();
            assert_eq!(doc.highlight, expected);
            if line == 3 {
                assert!(doc.text && doc.jump);
            }
        }
    }
    #[test]
    fn paste_validate_save_and_reopen() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = TugmaPh {
            page: Parser,
            ..Default::default()
        };
        let text = "Tina Garcia\nCebu City";
        let source = Source::from_saved("txt".into(), text.as_bytes().to_vec()).unwrap();
        app.review.doc = Some(Document::new(
            Arc::new(source),
            vec![PageData {
                lines: text.lines().map(String::from).collect(),
                ..Default::default()
            }],
        ));
        let size = vec2(1280., 840.);
        let click = |app: &mut TugmaPh, x, y| crate::ui_tests::click(&ctx, app, size, pos2(x, y));
        click(&mut app, 885., 428.);
        let paste = |app: &mut TugmaPh, s: &str| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events: vec![Event::Paste(s.into())],
                ..Default::default()
            };
            let _ = ctx.run_ui(input, |ui| app.draw(ui));
        };
        paste(&mut app, "0");
        assert!(app.review.doc.as_ref().unwrap().fields[2].invalid());
        paste(&mut app, "917-123-4567");
        assert!(app.review.doc.as_ref().unwrap().fields[2].filled());
        click(&mut app, 1180., 775.);
        assert_eq!(app.page, Applicants, "{:?}", app.review.error);
        click(&mut app, 1090., 374.);
        assert_eq!(app.page, Parser);
        for _ in 0..100 {
            app.review.poll(&ctx, &mut app.directory);
            if !app.review.busy() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10))
        }
        let doc = app.review.doc.as_mut().unwrap();
        assert_eq!(doc.fields[2].value, "0917-123-4567");
        assert!(!doc.edited());
        doc.fields[3].value = "Iloilo City".into();
        assert!(doc.edited());
        click(&mut app, 1180., 775.);
        let rows = app.directory.store().unwrap().list().unwrap();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].matches("iloilo"));
    }

    #[test]
    fn ocr_requires_confirmation_bound_to_reviewed_values() {
        let ctx = Context::default();
        let mut app = TugmaPh::default();
        let source = Source::from_saved("txt".into(), b"Fictional Person".to_vec()).unwrap();
        app.review.doc = Some(Document::new(
            Arc::new(source),
            vec![PageData {
                lines: vec!["Fictional Person".into(), "Mobile: 0918 OOO 5432".into()],
                ocr: true,
                ..Default::default()
            }],
        ));
        assert!(app.review.save(&ctx, &mut app.directory).is_err());
        app.review.doc.as_mut().unwrap().fields[2].value = "09181234567".into();
        assert!(app.review.save(&ctx, &mut app.directory).is_err());
        assert!(app.directory.store().unwrap().list().unwrap().is_empty());
        app.review.save(&ctx, &mut app.directory).unwrap();
        assert_eq!(app.directory.store().unwrap().list().unwrap().len(), 1);
    }

    #[test]
    fn review_links_edits_and_discard() {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = TugmaPh {
            page: Parser,
            ..Default::default()
        };
        let page = PageData {
            lines: vec!["Ana Santos".into(), "Skills".into(), "Drawing".into()],
            ..Default::default()
        };
        app.review.doc = Some(Document::new(Arc::new(Source::example()), vec![page]));
        let size = vec2(1280., 840.);
        crate::ui_tests::click(&ctx, &mut app, size, pos2(1190., 245.));
        assert_eq!(app.review.doc.as_ref().unwrap().highlight, [(0, 0)]);
        crate::ui_tests::click(&ctx, &mut app, size, pos2(953., 278.));
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events: vec![Event::Text(" edit".into())],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| app.draw(ui));
        assert!(app.review.doc.as_ref().unwrap().edited());
        crate::ui_tests::click(&ctx, &mut app, size, pos2(1190., 775.));
        assert!(app.review.confirm.is_some());
        crate::ui_tests::click(&ctx, &mut app, size, pos2(341., 295.));
        assert!(app.review.confirm.is_none());
        assert!(app.review.doc.as_ref().unwrap().edited());
        app.review.request(Action::Clear);
        crate::ui_tests::click(&ctx, &mut app, size, pos2(485., 295.));
        app.review.poll(&ctx, &mut app.directory);
        assert!(app.review.doc.is_none());
    }
}
