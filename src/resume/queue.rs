use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

const LIMIT: usize = 200;
const TOO_MANY: &str = "Choose up to 200 résumés at a time. No files were added.";
const CHANGED: &str =
    "This file has changed or is no longer available. Skip it and choose it again.";
const EMPTY: &str = "Choose supported files on a local fixed drive outside synced folders.";

struct Item {
    path: PathBuf,
    size: u64,
    modified: SystemTime,
}
impl Item {
    fn inspect(path: PathBuf) -> Option<Self> {
        if parser::extension(&path).is_err()
            || path.file_name()?.to_string_lossy().starts_with("~$")
        {
            return None;
        }
        if !tugmaph::local::allowed(&path) {
            return None;
        }
        let meta = path.symlink_metadata().ok()?;
        if !meta.is_file() {
            return None;
        }
        Some(Self {
            path,
            size: meta.len(),
            modified: meta.modified().ok()?,
        })
    }
    fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
    fn open(&self) -> Result<Source, String> {
        let same = || {
            Self::inspect(self.path.clone())
                .is_some_and(|v| v.size == self.size && v.modified == self.modified)
        };
        if !same() {
            return Err(CHANGED.into());
        }
        let source = Source::open(&self.path)?;
        if !same() {
            return Err(CHANGED.into());
        }
        Ok(source)
    }
}

#[derive(Default)]
pub(super) struct Queue {
    items: Vec<Arc<Item>>,
    saved: usize,
    skipped: usize,
    ignored: usize,
    pub(super) active: bool,
    ending: bool,
}

impl Queue {
    pub(super) fn pick(folder: bool) -> Result<Option<Self>, String> {
        if folder {
            let Some(path) = rfd::FileDialog::new()
                .set_title("Choose a résumé folder · no subfolders")
                .pick_folder()
            else {
                return Ok(None);
            };
            Self::folder(&path).map(Some)
        } else {
            let Some(paths) = rfd::FileDialog::new()
                .set_title("Choose up to 200 résumés")
                .add_filter("Résumé", &parser::EXTENSIONS)
                .pick_files()
            else {
                return Ok(None);
            };
            Self::collect(paths.into_iter().map(Some)).map(Some)
        }
    }
    fn folder(path: &Path) -> Result<Self, String> {
        if !tugmaph::local::allowed(path) || !path.is_dir() {
            return Err(EMPTY.into());
        }
        let rows = fs::read_dir(path).map_err(|_| "Could not open this folder.")?;
        Self::collect(rows.map(|r| r.ok().map(|e| e.path())))
    }
    fn collect(paths: impl Iterator<Item = Option<PathBuf>>) -> Result<Self, String> {
        let mut q = Self::default();
        for (i, path) in paths.enumerate() {
            if i >= 5000 {
                return Err("Choose a smaller folder with at most 5,000 entries.".into());
            }
            if let Some(item) = path.and_then(Item::inspect) {
                if q.items.len() >= LIMIT {
                    return Err(TOO_MANY.into());
                }
                q.items.push(Arc::new(item));
            } else {
                q.ignored += 1;
            }
        }
        if q.items.is_empty() {
            return Err(EMPTY.into());
        }
        q.items.sort_by(|a, b| a.path.cmp(&b.path));
        q.items.dedup_by(|a, b| a.path == b.path);
        Ok(q)
    }
    pub(super) fn advance(&mut self, saved: bool) {
        if self.active {
            self.items.remove(0);
            self.saved += usize::from(saved);
            self.skipped += usize::from(!saved);
            self.active = false;
        }
    }
    fn list(&mut self, ui: &mut Ui, r: Rect) -> Option<Action> {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        let mut action = None;
        panel(&p, area(x, y, w, 562.));
        let complete = self.items.is_empty();
        strong(
            &p,
            x + 24.,
            y + 34.,
            if complete {
                "Review complete"
            } else {
                "Review queue"
            },
            20.,
            INK,
        );
        let summary = format!(
            "{} waiting    ·    {} saved    ·    {} skipped    ·    {} excluded",
            self.items.len(),
            self.saved,
            self.skipped,
            self.ignored
        );
        label(&p, x + 24., y + 73., &summary, 14., BODY);
        if self.ending {
            strong(&p, x + 24., y + 140., "End this batch?", 18., INK);
            label(
                &p,
                x + 24.,
                y + 174.,
                "Waiting files will leave the queue. Saved applicants and original files stay unchanged.",
                14.,
                BODY,
            );
            if button(
                ui,
                area(x + 24., y + 209., 135., 40.),
                "Keep reviewing",
                false,
            ) {
                self.ending = false;
            }
            if button(ui, area(x + 171., y + 209., 125., 40.), "End batch", true) {
                return Some(Action::EndBatch);
            }
            return None;
        }
        if button(
            ui,
            area(r.right() - 148., y + 20., 124., 38.),
            if complete { "Done" } else { "End batch" },
            complete,
        ) {
            if complete {
                return Some(Action::EndBatch);
            }
            self.ending = true;
            return None;
        }
        if complete {
            mid(&p, r.center().x, y + 232., "All files reviewed", 21., INK);
            mid(
                &p,
                r.center().x,
                y + 272.,
                "Open Applicants to find the profiles you saved.",
                14.,
                DIM,
            );
            return None;
        }
        let mut child = pane(ui, area(x + 22., y + 105., w - 44., 388.));
        ScrollArea::vertical()
            .id_salt("batch-list")
            .show(&mut child, |ui| {
                for (i, item) in self.items.iter().enumerate() {
                    let (row, _) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 12., 60.), Sense::hover());
                    let p = ui.painter();
                    let cy = row.center().y;
                    rule(p, row.left(), row.bottom(), row.width());
                    tile(p, row.left() + 21., cy, Icon::File, TEAL);
                    let clip = p.with_clip_rect(
                        row.intersect(p.clip_rect())
                            .shrink2(vec2(0., 1.))
                            .intersect(area(row.left(), row.top(), row.width() - 242., 60.)),
                    );
                    strong(&clip, row.left() + 52., cy, &item.name(), 14., INK);
                    right(
                        p,
                        row.right() - 196.,
                        cy,
                        &format!("{:.1} MB", item.size as f64 / 1048576.),
                        13.,
                        DIM,
                    );
                    ui.push_id(("batch-row", i), |ui| {
                        if button(
                            ui,
                            area(row.right() - 178., cy - 17., 92., 34.),
                            "Review",
                            true,
                        ) {
                            action = Some(Action::ReviewItem(i))
                        }
                        if button(
                            ui,
                            area(row.right() - 80., cy - 17., 76., 34.),
                            "Skip",
                            false,
                        ) {
                            action = Some(Action::SkipItem(i))
                        }
                    });
                }
            });
        label(
            &p,
            x + 24.,
            y + 528.,
            "Files stay on this computer. Only profiles you save are kept. Closing clears the queue.",
            14.,
            DIM,
        );
        action
    }
}

impl Review {
    pub fn return_to_list(&mut self) {
        if self.reading.is_none()
            && self.confirm.is_none()
            && self.pending.is_none()
            && self.queue.as_ref().is_some_and(|q| q.active)
        {
            self.request(Action::Clear);
        }
    }
    pub fn queued(&self) -> bool {
        self.queue.is_some()
    }
    pub fn waiting(&self) -> bool {
        self.queue.as_ref().is_some_and(|q| !q.items.is_empty())
    }
    pub fn batch_title(&self) -> Option<String> {
        let queue = self.queue.as_ref()?;
        Some(if queue.active {
            format!("Reviewing  ·  {}", queue.items[0].name())
        } else {
            "Check the files you want to keep, one at a time.".into()
        })
    }
    pub(super) fn start_item(&mut self, i: usize) {
        let Some(queue) = &mut self.queue else { return };
        if queue.active || i >= queue.items.len() {
            return;
        }
        queue.items[..=i].rotate_right(1);
        queue.active = true;
        let item = queue.items[0].clone();
        self.reading = Some(thread::spawn(move || {
            let source = Arc::new(item.open()?);
            let pages = source.import(false)?;
            Ok(Document::new(source, pages))
        }));
    }
    pub(super) fn leave_item(&mut self, ctx: &Context, action: Action) {
        self.clear(ctx);
        if let Some(q) = &mut self.queue {
            match action {
                Action::EndBatch => self.queue = None,
                Action::SkipItem(i) if !q.active && i < q.items.len() => {
                    q.items.remove(i);
                    q.skipped += 1;
                }
                Action::SkipItem(_) => q.advance(false),
                _ => q.active = false,
            }
        }
    }
    pub(super) fn queue_panel(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let Some(queue) = &mut self.queue else {
            return false;
        };
        if !queue.active {
            if let Some(action) = queue.list(ui, r) {
                self.pending = Some(action);
            }
        } else if self.doc.is_none() {
            panel(ui.painter(), area(r.left(), r.top(), r.width(), 175.));
            strong(
                ui.painter(),
                r.left() + 24.,
                r.top() + 36.,
                "Could not read this file",
                18.,
                INK,
            );
            if button(
                ui,
                area(r.left() + 24., r.top() + 80., 125., 40.),
                "Back to queue",
                false,
            ) {
                self.pending = Some(Action::Clear);
            }
            if button(
                ui,
                area(r.left() + 164., r.top() + 80., 94., 40.),
                "Skip file",
                true,
            ) {
                self.pending = Some(Action::SkipItem(0));
            }
        } else {
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::UNIX_EPOCH;
    #[test]
    fn queue_accepts_the_limit_and_rejects_one_more_without_touching_sources() {
        let root = std::env::temp_dir().join(format!(
            "tugmaph-limit-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let name = |i: usize| root.join(format!("fictional-{i:03}.txt"));
        for i in 0..LIMIT {
            fs::write(name(i), b"Fictional profile").unwrap();
        }
        let mut queue = Queue::folder(&root).unwrap();
        assert_eq!(queue.items.len(), LIMIT);
        fs::write(name(LIMIT), b"Fictional profile").unwrap();
        assert!(matches!(Queue::folder(&root),Err(e) if e==TOO_MANY));
        for i in 0..LIMIT {
            assert_eq!(queue.items[0].path, name(i));
            queue.active = true;
            queue.advance(false);
        }
        assert_eq!(queue.skipped, LIMIT);
        for i in 0..=LIMIT {
            assert_eq!(fs::read(name(i)).unwrap(), b"Fictional profile");
            fs::remove_file(name(i)).unwrap();
        }
        fs::remove_dir(root).unwrap();
    }
    #[test]
    fn headless_batch_review_duplicate_and_skip() {
        let root = std::env::temp_dir().join(format!(
            "tugmaph-batch-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let raw = "Ana Luna\nana@example.org\nBacolod City";
        for file in ["a.txt", "b.TXT", "c.txt", "~$temp.docx", "skip.csv"] {
            fs::write(root.join(file), raw).unwrap();
        }
        fs::create_dir(root.join("nested")).unwrap();
        let q = Queue::folder(&root).unwrap();
        assert_eq!((q.items.len(), q.ignored), (3, 3));
        assert_eq!(q.items[0].name(), "a.txt");
        assert_eq!(q.items[0].open().unwrap().bytes(), raw.as_bytes());
        fs::write(root.join("c.txt"), "Different").unwrap();
        assert!(matches!(q.items[2].open(),Err(e) if e==CHANGED));
        let mut app = TugmaPh {
            page: Parser,
            ..Default::default()
        };
        app.review.queue = Some(q);
        assert!(app.review.edited() && app.review.busy());
        let ctx = Context::default();
        fonts(&ctx);
        // Drive the real Skip control. Standalone test runs beside the built
        // reader exercise the worker as well as the regular in-memory tests.
        ui_tests::click(&ctx, &mut app, vec2(1280., 840.), pos2(1171., 421.));
        assert!(matches!(app.review.pending, Some(Action::SkipItem(2))));
        app.review.poll(&ctx, &mut app.directory);
        for duplicate in [false, true] {
            if std::env::var_os("TUGMAPH_BATCH_INTEGRATION").is_some() {
                ui_tests::click(&ctx, &mut app, vec2(1280., 840.), pos2(1083., 301.));
                assert!(matches!(app.review.pending, Some(Action::ReviewItem(0))));
                app.review.poll(&ctx, &mut app.directory);
                assert!(app.review.reading.is_some());
                while app.review.reading.is_some() {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    app.review.poll(&ctx, &mut app.directory);
                }
                assert!(app.review.doc.is_some(), "{:?}", app.review.error);
                assert_eq!(app.review.doc.as_ref().unwrap().fields[0].value, "Ana Luna");
            } else {
                let q = app.review.queue.as_mut().unwrap();
                q.active = true;
                let source = q.items[0].open().unwrap();
                let page = PageData {
                    lines: raw.lines().map(String::from).collect(),
                    ..Default::default()
                };
                app.review.doc = Some(Document::new(Arc::new(source), vec![page]));
            }
            let result = app.review.save(&ctx, &mut app.directory);
            if duplicate {
                assert_eq!(result, Err(DUPLICATE));
                app.review.doc.as_mut().unwrap().fields[0]
                    .value
                    .push_str(" edit");
                app.review.return_to_list();
                assert!(app.review.confirm.is_some());
                app.review.confirm = None;
                app.review.leave_item(&ctx, Action::SkipItem(0));
            } else {
                result.unwrap();
            }
        }
        let q = app.review.queue.as_ref().unwrap();
        assert_eq!((q.saved, q.skipped, q.items.len()), (1, 2, 0));
        assert_eq!(app.directory.rows.len(), 1);
        assert!(!app.review.edited());
        app.review.leave_item(&ctx, Action::EndBatch);
        assert!(!app.review.busy());
        for name in ["a.txt", "b.TXT"] {
            assert_eq!(fs::read_to_string(root.join(name)).unwrap(), raw);
        }
        for file in ["a.txt", "b.TXT", "c.txt", "~$temp.docx", "skip.csv"] {
            fs::remove_file(root.join(file)).unwrap();
        }
        fs::remove_dir(root.join("nested")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
