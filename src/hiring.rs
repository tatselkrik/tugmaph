use super::{
    directory::{Directory, cell},
    resume::{button, pane},
    storage::{Application, Job, Key, MODES, Opening},
    *,
};
mod screening;
type ResumeTarget = (Key, Option<(usize, usize)>);

pub const STAGES: [(&str, Tone); 7] = [
    ("Applied", BLUE),
    ("Screening", PURPLE),
    ("Interview", GOLD),
    ("Offer", ROSE),
    ("Hired", TEAL),
    ("Declined", ROSE),
    ("Withdrawn", GOLD),
];

#[derive(Default)]
struct Editor {
    key: Option<Key>,
    job: Opening,
    closed: bool,
}
#[derive(Default)]
pub struct Hiring {
    transfer: exchange::Transfer,
    screening: Option<screening::Screening>,
    pub jobs: Vec<Job>,
    pub apps: Vec<Application>,
    pub error: Option<&'static str>,
    editor: Option<Editor>,
    adding: bool,
    filter: Option<i64>,
    candidate: Option<i64>,
    selected: Option<i64>,
    stage: usize,
    history: Vec<(String, usize)>,
    past: bool,
    closed: bool,
    query: String,
}
impl Hiring {
    pub fn editing(&self, page: Page) -> bool {
        match page {
            Jobs => self.editor.is_some(),
            Pipeline => {
                self.adding || self.screening.is_some() || self.transfer.application.is_some()
            }
            _ => false,
        }
    }
    pub fn start(&mut self, page: Page) {
        if self.editing(page) {
            return;
        }
        self.error = None;
        if page == Jobs {
            self.editor.get_or_insert_with(Editor::default);
        } else {
            self.selected = None;
            self.adding = true;
            self.candidate = None;
            self.query.clear();
            if !self
                .jobs
                .iter()
                .any(|j| Some(j.key.id) == self.filter && !j.closed)
            {
                self.filter = None
            }
        }
    }
    pub fn refresh(&mut self, dir: &mut Directory) {
        dir.refresh();
        self.error = dir.error;
        self.jobs.clear();
        self.apps.clear();
        if self.error.is_some() {
            return;
        }
        match dir
            .store()
            .and_then(|db| Ok((db.jobs()?, db.applications()?)))
        {
            Ok((jobs, apps)) => {
                self.jobs = jobs;
                self.apps = apps;
            }
            Err(e) => self.error = Some(e),
        }
        if let Some(id) = self.selected {
            let pending = self.screening.take();
            self.select(id, dir);
            if let Some(review) = pending {
                if let Some(app) = self.apps.iter().find(|a| a.key.id == id)
                    && let Some(person) = dir.rows.iter().find(|p| p.key.id == app.person)
                    && let Some(job) = self.jobs.iter().find(|j| j.key.id == app.job)
                    && review.current(app.key, job.key, person.key)
                {
                    self.screening = Some(review);
                } else {
                    self.error.get_or_insert(
                        "Record changed. Reopen the review to check the latest evidence.",
                    );
                }
            }
            if let Some(key) = self.transfer.application
                && !self.apps.iter().any(|a| a.key == key && a.stage == 4)
            {
                self.transfer = Default::default();
            }
        }
    }
    fn select(&mut self, id: i64, dir: &mut Directory) {
        self.screening = None;
        self.selected = None;
        self.history.clear();
        if let Some(a) = self.apps.iter().find(|a| a.key.id == id) {
            self.stage = a.stage;
            match dir.store().and_then(|db| db.history(id)) {
                Ok(items) => {
                    self.history = items;
                    self.selected = Some(id)
                }
                Err(e) => self.error = Some(e),
            }
        }
    }
    fn warning(&self, ui: &Ui, r: Rect) {
        if let Some(e) = self.error {
            fill(
                ui.painter(),
                area(r.left(), r.top() + 586., r.width(), 48.),
                9,
                GOLD.1,
            );
            label(ui.painter(), r.left() + 18., r.top() + 610., e, 14., GOLD.0)
        }
    }
    pub fn openings(&mut self, ui: &mut Ui, r: Rect, dir: &mut Directory) -> bool {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        self.warning(ui, r);
        let pipeline_busy = self.editing(Pipeline);
        if let Some(draft) = &mut self.editor {
            panel(&p, area(x, y, w, 565.));
            strong(
                &p,
                x + 24.,
                y + 34.,
                if draft.key.is_some() {
                    "Edit opening"
                } else {
                    "Create an opening"
                },
                20.,
                INK,
            );
            let mut child = pane(ui, area(x + 24., y + 68., w - 48., 406.));
            child.spacing_mut().item_spacing = vec2(10., 8.);
            input(&mut child, "Job title", &mut draft.job.title, false);
            input(&mut child, "Location", &mut draft.job.location, false);
            child.horizontal(|ui| {
                for (i, mode) in MODES.iter().enumerate() {
                    ui.selectable_value(&mut draft.job.mode, i, *mode);
                }
                if draft.key.is_some() {
                    ui.checkbox(&mut draft.closed, "Closed to applications");
                }
            });
            input(
                &mut child,
                "One requirement per line · alternatives like Any: Bookkeeping | Accounting",
                &mut draft.job.requirements,
                true,
            );
            if button(ui, area(x + 24., y + 501., 142., 40.), "Save opening", true) {
                draft.job.title = draft.job.title.trim().into();
                draft.job.location = draft.job.location.trim().into();
                match dir
                    .store()
                    .and_then(|db| db.save_job(draft.key, &draft.job, draft.closed))
                {
                    Ok(_) => {
                        self.closed = draft.closed;
                        self.editor = None;
                        self.refresh(dir)
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            if button(ui, area(x + 178., y + 501., 100., 40.), "Cancel", false) {
                self.editor = None;
                self.error = None;
            }
            return false;
        }
        if button(ui, area(x, y, 100., 36.), "Open", !self.closed) {
            self.closed = false
        }
        if button(ui, area(x + 112., y, 100., 36.), "Closed", self.closed) {
            self.closed = true
        }
        if button(ui, area(r.right() - 100., y, 100., 36.), "Refresh", false) {
            self.refresh(dir)
        }
        let jobs: Vec<_> = self
            .jobs
            .iter()
            .filter(|j| j.closed == self.closed)
            .collect();
        if jobs.is_empty() {
            empty(
                &p,
                area(x, y + 54., w, 420.),
                if self.closed {
                    "No closed jobs"
                } else {
                    "No open jobs"
                },
                "Choose New opening to enter a role and its requirements.",
            );
        }
        let mut show = false;
        let mut body = pane(ui, area(x, y + 54., w, 520.));
        ScrollArea::vertical()
            .id_salt(("job-list", self.closed))
            .show(&mut body, |ui| {
                let width = (ui.available_width() - 28.) / 2.;
                for pair in jobs.chunks(2) {
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 232.), Sense::hover());
                    for (i, j) in pair.iter().enumerate() {
                        let (x, y) = (row.left() + i as f32 * (width + 16.), row.top());
                        let p = ui.painter();
                        let a = &j.details;
                        panel(p, area(x, y, width, 216.));
                        tile(
                            p,
                            x + 38.,
                            y + 38.,
                            Icon::Bag,
                            [BLUE, PURPLE, TEAL, GOLD][j.key.id as usize % 4],
                        );
                        pill(
                            p,
                            x + width - 98.,
                            y + 38.,
                            if j.closed { "Closed" } else { "Open" },
                            if j.closed { GOLD } else { TEAL },
                        );
                        let clipped = p.with_clip_rect(p.clip_rect().intersect(area(
                            x + 20.,
                            y + 60.,
                            width - 40.,
                            83.,
                        )));
                        strong(&clipped, x + 21., y + 83., &a.title, 20., INK);
                        icon(p, Icon::Pin, x + 29., y + 119., 16., DIM);
                        label(
                            &clipped,
                            x + 45.,
                            y + 119.,
                            &format!(
                                "{}   ·   {}",
                                if a.location.is_empty() {
                                    "Any location"
                                } else {
                                    &a.location
                                },
                                MODES[a.mode]
                            ),
                            14.,
                            DIM,
                        );
                        rule(p, x + 20., y + 144., width - 40.);
                        let n = self.apps.iter().filter(|ap| ap.job == j.key.id).count();
                        let b = area(x + 18., y + 161., 150., 36.);
                        let link = shell::link(ui, b, ("pipeline", j.key.id), "View pipeline");
                        if link.hovered() {
                            fill(p, b, 8, TEAL.1)
                        }
                        strong(
                            p,
                            x + 24.,
                            y + 179.,
                            &format!("Pipeline   ·   {n}"),
                            14.,
                            GREEN,
                        );
                        icon(p, Icon::Arrow, x + 148., y + 179., 15., GREEN);
                        if link.clicked() {
                            if pipeline_busy {
                                self.error =
                                    Some("Finish the open form in Pipeline before switching jobs.");
                                continue;
                            }
                            self.filter = Some(j.key.id);
                            self.selected = None;
                            self.adding = false;
                            self.past = false;
                            show = true;
                        }
                        let edit = area(x + width - 90., y + 161., 70., 36.);
                        fill(p, edit, 8, BG);
                        mid(p, edit.center().x, edit.center().y, "Edit", 14., GREEN);
                        if shell::link(ui, edit, ("edit", j.key.id), "Edit job").clicked() {
                            self.editor = Some(Editor {
                                key: Some(j.key),
                                job: a.clone(),
                                closed: j.closed,
                            });
                        }
                    }
                }
            });
        show
    }
    pub fn pipeline(&mut self, ui: &mut Ui, r: Rect, dir: &mut Directory) -> Option<ResumeTarget> {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        self.warning(ui, r);
        if let Some(id) = self.selected {
            return self.detail(ui, r, dir, id);
        }
        let mut top = pane(ui, area(x, y, w, 55.));
        top.spacing_mut().interact_size.y = 36.;
        let selected = self.jobs.iter().find(|j| Some(j.key.id) == self.filter);
        let prior_filter = self.filter;
        ComboBox::from_id_salt("job-filter")
            .width((w - 370.).min(345.))
            .truncate()
            .selected_text(
                selected
                    .map(|j| j.details.title.as_str())
                    .unwrap_or(if self.adding {
                        "Choose an opening"
                    } else {
                        "All openings"
                    }),
            )
            .show_ui(&mut top, |ui| {
                if !self.adding {
                    ui.selectable_value(&mut self.filter, None, "All openings");
                }
                for j in self.jobs.iter().filter(|j| !self.adding || !j.closed) {
                    ui.selectable_value(
                        &mut self.filter,
                        Some(j.key.id),
                        format!(
                            "#{}  {}  ·  {}",
                            j.key.id,
                            j.details.title,
                            if j.closed {
                                "Closed"
                            } else {
                                &j.details.location
                            }
                        ),
                    );
                }
            });
        if prior_filter != self.filter {
            self.candidate = None;
        }
        if self.adding {
            panel(&p, area(x, y + 54., w, 510.));
            strong(&p, x + 22., y + 88., "Add a saved applicant", 18., INK);
            let mut body = pane(ui, area(x + 22., y + 125., w - 44., 322.));
            input(&mut body, "Search active profiles", &mut self.query, false);
            let q = self.query.trim().to_lowercase();
            if let Some(id) = self.candidate
                && !dir
                    .rows
                    .iter()
                    .any(|e| e.key.id == id && !e.archived && e.matches(&q))
            {
                self.candidate = None;
            }
            ScrollArea::vertical()
                .id_salt("choose-person")
                .show(&mut body, |ui| {
                    for row in dir.rows.iter().filter(|e| !e.archived && e.matches(&q)) {
                        let v = &row.profile.values;
                        let active = self
                            .apps
                            .iter()
                            .any(|a| a.person == row.key.id && Some(a.job) == self.filter);
                        let label = format!(
                            "{}    ·    {}    ·    #{}  {}",
                            v[0],
                            v[1],
                            row.key.id,
                            if active { "Already added" } else { "" }
                        );
                        ui.add_enabled_ui(!active, |ui| {
                            ui.selectable_value(
                                &mut self.candidate,
                                Some(row.key.id),
                                RichText::new(label).font(font(14.5, "regular")),
                            );
                        });
                    }
                });
            if self.jobs.iter().all(|j| j.closed) || dir.rows.iter().all(|e| e.archived) {
                label(
                    &p,
                    x + 24.,
                    y + 462.,
                    "Create an open job and save an active applicant first.",
                    14.,
                    GOLD.0,
                );
            }
            if button(
                ui,
                area(x + 22., y + 503., 145., 40.),
                "Add to pipeline",
                true,
            ) {
                match (self.filter, self.candidate) {
                    (Some(job), Some(person)) => {
                        match dir.store().and_then(|db| db.apply(job, person)) {
                            Ok(_) => {
                                self.adding = false;
                                self.past = false;
                                self.refresh(dir)
                            }
                            Err(e) => self.error = Some(e),
                        }
                    }
                    _ => self.error = Some("Select a job and an applicant."),
                }
            }
            if button(ui, area(x + 179., y + 503., 108., 40.), "Cancel", false) {
                self.adding = false;
                self.error = None
            }
            return None;
        }
        if button(
            ui,
            area(r.right() - 350., y, 90., 36.),
            "Current",
            !self.past,
        ) {
            self.past = false;
        }
        if button(
            ui,
            area(r.right() - 249., y, 137., 36.),
            "Other outcomes",
            self.past,
        ) {
            self.past = true;
        }
        if button(ui, area(r.right() - 100., y, 100., 36.), "Refresh", false) {
            self.refresh(dir)
        }
        let mut selection = None;
        let stages = if self.past { 5..7 } else { 0..5 };
        let width = (w + 12.) / stages.len() as f32 - 12.;
        for (col, stage) in stages.enumerate() {
            let x = x + col as f32 * (width + 12.);
            let (title, tone) = STAGES[stage];
            let group: Vec<_> = self
                .apps
                .iter()
                .filter(|a| a.stage == stage && self.filter.is_none_or(|f| a.job == f))
                .collect();
            fill(&p, area(x, y + 55., width, 43.), 9, tone.1);
            dot(&p, x + 16., y + 76., 4., tone.2);
            strong(&p, x + 28., y + 76., title, 14., tone.0);
            right(
                &p,
                x + width - 14.,
                y + 76.,
                &group.len().to_string(),
                14.,
                tone.0,
            );
            let mut body = pane(ui, area(x, y + 110., width, 462.));
            ScrollArea::vertical()
                .id_salt(("stage", stage, self.filter))
                .show(&mut body, |ui| {
                    ui.spacing_mut().item_spacing.y = 12.;
                    for a in group {
                        let Some(person) = dir.rows.iter().find(|p| p.key.id == a.person) else {
                            continue;
                        };
                        let Some(job) = self.jobs.iter().find(|j| j.key.id == a.job) else {
                            continue;
                        };
                        let name = &person.profile.values[0];
                        let (rect, _) = ui.allocate_exact_size(
                            vec2(ui.available_width() - 3., 139.),
                            Sense::hover(),
                        );
                        let p = ui.painter();
                        let cy = rect.top();
                        panel(p, rect);
                        let initials: String = name
                            .split_whitespace()
                            .take(2)
                            .filter_map(|s| s.chars().next())
                            .collect();
                        avatar(p, x + 32., cy + 30., &initials, tone);
                        icon(p, Icon::Chevron, rect.right() - 20., cy + 30., 16., DIM);
                        cell(p, x + 14., cy + 66., rect.width() - 26., name, true);
                        cell(
                            p,
                            x + 14.,
                            cy + 88.,
                            rect.width() - 26.,
                            &job.details.title,
                            false,
                        );
                        cell(
                            p,
                            x + 14.,
                            cy + 116.,
                            rect.width() - 26.,
                            if job.closed { "Job closed" } else { &a.applied },
                            false,
                        );
                        let resp = shell::link(ui, rect, ("record", a.key.id), name);
                        if resp.hovered() {
                            p.rect_stroke(rect, 14, Stroke::new(1.5, GREEN), StrokeKind::Inside);
                        }
                        if resp.clicked() {
                            selection = Some(a.key.id);
                        }
                    }
                });
        }
        if !self
            .apps
            .iter()
            .any(|a| (a.stage >= 5) == self.past && self.filter.is_none_or(|f| f == a.job))
        {
            empty(
                &p,
                area(x, y + 120., w, 350.),
                "No applications here",
                if self.past {
                    "Declined and withdrawn applications appear here."
                } else {
                    "Choose Add applicant to link a saved profile to an opening."
                },
            );
        }
        if let Some(id) = selection {
            self.select(id, dir)
        }
        None
    }
    fn detail(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        dir: &mut Directory,
        id: i64,
    ) -> Option<ResumeTarget> {
        let a = self.apps.iter().find(|a| a.key.id == id)?;
        let person = dir.rows.iter().find(|p| p.key.id == a.person)?;
        let job = self.jobs.iter().find(|j| j.key.id == a.job)?;
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        panel(&p, area(x, y, w, 566.));
        if a.stage == 4 && self.transfer.application == Some(a.key) {
            if self.transfer.show(
                ui,
                r,
                dir.connection().ok()?,
                &person.profile.values[0],
                &job.details.title,
                [a.key, job.key, person.key],
            ) {
                self.transfer = Default::default();
            }
            return None;
        }
        if let Some(review) = &mut self.screening {
            let person_key = person.key;
            match review.show(ui, r, dir, a.key, job.closed) {
                Ok(screening::Action::Back) => {
                    self.screening = None;
                    self.error = None;
                }
                Ok(screening::Action::Resume(position)) => return Some((person_key, position)),
                Ok(screening::Action::Saved) => {
                    self.screening = None;
                    self.refresh(dir);
                }
                Ok(screening::Action::None) => {}
                Err(e) => self.error = Some(e),
            }
            return None;
        }
        let name = &person.profile.values[0];
        let clip = p.with_clip_rect(
            p.clip_rect()
                .intersect(area(x + 22., y + 10., w - 340., 86.)),
        );
        strong(&clip, x + 24., y + 35., name, 22., INK);
        label(
            &clip,
            x + 24.,
            y + 68.,
            &format!("{}    ·    Job #{}", job.details.title, job.key.id),
            15.,
            DIM,
        );
        if button(
            ui,
            area(r.right() - 310., y + 23., 142., 40.),
            "Open résumé",
            false,
        ) {
            return Some((person.key, None));
        }
        if button(
            ui,
            area(r.right() - 156., y + 23., 132., 40.),
            "Back to board",
            false,
        ) {
            self.selected = None;
            self.error = None;
            return None;
        }
        rule(&p, x + 24., y + 95., w - 48.);
        if a.stage == 4
            && !dir.practice
            && button(
                ui,
                area(r.right() - 398., y + 108., 160., 38.),
                "WorkforcePH HR",
                false,
            )
        {
            self.transfer = Default::default();
            self.transfer.application = Some(a.key);
        }
        if button(
            ui,
            area(r.right() - 224., y + 108., 200., 38.),
            "Review qualifications",
            true,
        ) {
            match dir
                .connection()
                .and_then(|db| Ok((db.checks(id)?, db.evidence(person.key)?)))
            {
                Ok((saved, pages)) => {
                    self.screening =
                        Some(screening::Screening::new(a.key, job, person, saved, &pages))
                }
                Err(e) => self.error = Some(e),
            }
        }
        strong(&p, x + 24., y + 128., "Application stage", 17., INK);
        let mut child = pane(ui, area(x + 24., y + 156., w - 48., 60.));
        child.spacing_mut().interact_size.y = 34.;
        child.horizontal(|ui| {
            for (i, (name, _)) in STAGES.iter().enumerate() {
                ui.selectable_value(
                    &mut self.stage,
                    i,
                    RichText::new(*name).font(font(14., "medium")),
                );
            }
        });
        let mut update = false;
        if job.closed {
            label(
                &p,
                x + 24.,
                y + 236.,
                "Reopen this job to change the stage.",
                14.,
                GOLD.0,
            );
        } else if a.stage != self.stage {
            update = button(
                ui,
                area(x + 24., y + 215., 166., 40.),
                "Save new stage",
                true,
            );
        } else {
            label(
                &p,
                x + 24.,
                y + 236.,
                "Select a different stage to move this application.",
                14.,
                DIM,
            );
        }
        rule(&p, x + 24., y + 277., w - 48.);
        strong(
            &p,
            x + 24.,
            y + 309.,
            "Stage history  ·  Philippine time",
            17.,
            INK,
        );
        let mut child = pane(ui, area(x + 24., y + 340., w - 48., 199.));
        ScrollArea::vertical()
            .id_salt(("history", id))
            .show(&mut child, |ui| {
                for (time, stage) in &self.history {
                    let (rect, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 37.), Sense::hover());
                    let cy = rect.center().y;
                    let (name, t) = STAGES[*stage];
                    label(ui.painter(), x + 24., cy, time, 14., BODY);
                    pill(ui.painter(), x + 220., cy, name, t);
                }
            });
        if update {
            match dir.store().and_then(|db| db.move_stage(a.key, self.stage)) {
                Ok(()) => {
                    self.past = self.stage >= 5;
                    self.refresh(dir);
                }
                Err(e) => self.error = Some(e),
            }
        }
        None
    }
    #[cfg(feature = "preview")]
    pub fn preview(&mut self, dir: &mut Directory, screening: bool) {
        let db = dir.store().unwrap();
        let people = db.list().unwrap();
        for (idx, (title, city, mode, _, _)) in samples::JOBS.iter().enumerate() {
            let job = Opening {
                title: title.to_string(),
                location: city.to_string(),
                mode: MODES.iter().position(|s| s == mode).unwrap(),
                requirements: if idx == 0 {
                    "Figma\nBrand identity\nIllustration"
                } else {
                    "Customer support\nCommunication"
                }
                .into(),
            };
            let job_id = db.save_job(None, &job, false).unwrap();
            for (i, p) in people
                .iter()
                .enumerate()
                .filter(|(i, _)| samples::PEOPLE[*i].job == idx)
            {
                let id = db.apply(job_id, p.key.id).unwrap();
                if i == 0 && screening {
                    self.selected = Some(id);
                    let jobs = db.jobs().unwrap();
                    self.screening = Some(screening::Screening::new(
                        Key { id, revision: 1 },
                        jobs.iter().find(|j| j.key.id == job_id).unwrap(),
                        p,
                        None,
                        &db.evidence(p.key).unwrap(),
                    ));
                }
                let stage = [0, 1, 0, 1, 2, 0, 1, 3, 0, 4][i];
                if stage > 0 {
                    db.move_stage(Key { id, revision: 1 }, stage).unwrap()
                }
                if stage == 4 && std::env::var("TUGMAPH_FORM").as_deref() == Ok("hire") {
                    self.selected = Some(id);
                    self.transfer.application = Some(Key { id, revision: 2 });
                }
            }
        }
    }
}
fn empty(p: &Painter, r: Rect, title: &str, hint: &str) {
    panel(p, r);
    let c = r.center();
    dot(p, c.x, c.y - 46., 32., TEAL.1);
    icon(p, Icon::Bag, c.x, c.y - 46., 31., GREEN);
    mid(p, c.x, c.y + 20., title, 21., INK);
    mid(p, c.x, c.y + 57., hint, 14.5, DIM);
}
pub(super) fn input(ui: &mut Ui, hint: &str, s: &mut String, large: bool) {
    ui.label(RichText::new(hint).font(font(14., "medium")).color(INK));
    let edit = if large {
        TextEdit::multiline(s).desired_rows(5).char_limit(4000)
    } else {
        TextEdit::singleline(s).char_limit(80)
    };
    let frame = Frame::new()
        .inner_margin(Margin::symmetric(10, 8))
        .corner_radius(7)
        .fill(BG)
        .stroke(Stroke::new(1., EDGE));
    ScrollArea::vertical()
        .id_salt(hint)
        .max_height(if large { 127. } else { 42. })
        .show(ui, |ui| {
            ui.add(
                edit.font(font(14.5, "regular"))
                    .text_color(BODY)
                    .frame(frame)
                    .desired_width(ui.available_width() - 28.),
            );
        });
}
