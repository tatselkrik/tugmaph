use super::{
    resume::{button, pane},
    storage::{Entry, Key, Store},
    *,
};

mod discovery;
#[cfg(test)]
mod tests;
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
enum List {
    #[default]
    Active,
    Pool,
    Archived,
}
impl List {
    fn includes(self, row: &Entry) -> bool {
        match self {
            Self::Active => !row.archived,
            Self::Pool => !row.archived && row.pooled,
            Self::Archived => row.archived,
        }
    }
}
#[derive(Default)]
pub struct Directory {
    db: Option<Store>,
    pub practice: bool,
    pub rows: Vec<Entry>,
    search: discovery::Search,
    list: List,
    selected: Vec<Key>,
    comparing: bool,
    remove: Option<Key>,
    pub error: Option<&'static str>,
    note: Option<&'static str>,
    loaded: bool,
    stamp: Option<(i64, i64, String)>,
    counts: [usize; 3],
    results: discovery::Results,
}
impl Directory {
    pub fn connection(&self) -> Result<&Store, &'static str> {
        self.db
            .as_ref()
            .ok_or("Open the applicant directory and refresh.")
    }
    pub fn store(&mut self) -> Result<&mut Store, &'static str> {
        if self.db.is_none() {
            self.db = Some(if self.practice || cfg!(any(test, feature = "preview")) {
                Store::open(std::path::Path::new(":memory:"))?
            } else {
                Store::local()?
            });
        }
        Ok(self.db.as_mut().unwrap())
    }
    pub fn refresh(&mut self) {
        self.loaded = true;
        self.remove = None;
        self.note = None;
        self.error = None;
        let stamp = self.store().and_then(|s| s.directory_stamp());
        if stamp.as_ref().is_ok_and(|s| self.stamp.as_ref() == Some(s)) {
            return;
        }
        self.results = Default::default();
        self.stamp = None;
        match stamp.and_then(|version| Ok((version, self.connection()?.list()?))) {
            Ok((version, rows)) => {
                self.rows = rows;
                self.stamp = Some(version);
            }
            Err(e) => {
                self.error = Some(e);
                self.rows.clear();
            }
        }
        self.counts = [List::Active, List::Pool, List::Archived]
            .map(|list| self.rows.iter().filter(|a| list.includes(a)).count());
        self.selected
            .retain(|key| self.rows.iter().any(|a| !a.archived && a.key == *key));
        self.comparing &= self.selected.len() >= 2;
    }
    pub fn saved(&mut self) {
        self.list = List::Active;
        self.search = Default::default();
        self.comparing = false;
        self.refresh();
        self.note = Some("Applicant saved");
    }
    fn change(&mut self, key: Key, remove: bool) {
        let archived = self.list != List::Archived;
        let result = self.store().and_then(|db| {
            if remove {
                db.remove(key)
            } else {
                db.archive(key, archived)
            }
        });
        self.refresh();
        match result {
            Ok(()) => {
                self.note = Some(if remove {
                    "Profile deleted"
                } else if archived {
                    "Profile archived · Removed from active lists"
                } else {
                    "Profile restored"
                })
            }
            Err(e) => self.error = Some(e),
        }
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect, review: &resume::Review) -> Option<Key> {
        if !self.loaded {
            self.refresh()
        }
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        if let Some(k) = self.remove {
            panel(&p, area(x, y, w, 212.));
            strong(&p, x + 24., y + 34., "Delete archived applicant?", 20., INK);
            if let Some(row) = self.rows.iter().find(|row| row.key == k) {
                cell(&p, x + 24., y + 70., w - 48., &row.profile.values[0], true);
            }
            label(
                &p,
                x + 24.,
                y + 106.,
                "Deletes this profile, résumé and hiring history. Originals and existing backups stay unchanged.",
                14.,
                BODY,
            );
            if button(
                ui,
                area(x + 24., y + 145., 132., 40.),
                "Keep archived",
                true,
            ) {
                self.remove = None;
            }
            if button(
                ui,
                area(x + 170., y + 145., 148., 40.),
                "Delete permanently",
                false,
            ) {
                self.change(k, true);
            }
            return None;
        }
        if self.comparing {
            return self.comparison(ui, r, review.busy());
        }
        panel(&p, area(x, y, w, 634.));
        let mut tx = x + 16.;
        for (list, title, width) in [
            (List::Active, "Active", 94.),
            (List::Pool, "Talent pool", 128.),
            (List::Archived, "Archived", 116.),
        ] {
            let n = self.counts[list as usize];
            let b = area(tx, y + 17., width, 36.);
            let resp = shell::link(ui, b, ("list", title), title);
            if resp.clicked() {
                self.list = list;
                self.note = None;
            }
            let selected = list == self.list;
            if selected || resp.hovered() {
                fill(&p, b, 9, if selected { TEAL.1 } else { BG });
            }
            mid(
                &p,
                b.center().x,
                b.center().y,
                &format!("{title}   {n}"),
                14.,
                if selected { GREEN } else { DIM },
            );
            tx += width + 4.;
        }
        let n = self.selected.len();
        if n > 0
            && button(
                ui,
                area(r.right() - 300., y + 18., 60., 34.),
                "Clear",
                false,
            )
        {
            self.selected.clear();
            self.note = None;
        }
        let b = area(r.right() - 232., y + 18., 116., 34.);
        if n >= 2 {
            if button(ui, b, &format!("Compare · {n}"), true) {
                self.refresh();
                if self.selected.len() == n {
                    self.comparing = true;
                } else {
                    self.note = Some("Selection changed · Check the remaining applicants.");
                }
                return None;
            }
        } else {
            fill(&p, b, 8, BG);
            mid(
                &p,
                b.center().x,
                b.center().y,
                &format!("Compare · {n}"),
                13.,
                DIM,
            );
            ui.interact(b, ui.scope_id().with("comparison-help"), Sense::hover())
                .on_hover_text("Select two or three active applicants to compare.");
        }
        if button(
            ui,
            area(r.right() - 106., y + 18., 84., 34.),
            "Refresh",
            false,
        ) {
            self.refresh()
        }
        let archived = self.list == List::Archived;
        let mut extra = self.search.show(ui, area(x + 22., y + 68., w - 44., 42.));
        if archived {
            self.search
                .retention(ui, area(x + 22., y + 122. + extra, w - 44., 36.));
            extra += 46.;
        }
        let filtered = self.search.active() > 0
            || !self.search.query.trim().is_empty()
            || (archived && self.search.days > 0);
        let rows = self.results.get(&self.search, &self.rows, self.list);
        let header = y + extra;
        let a = x + 22.;
        let city = x + w * 0.39;
        let format = x + w * 0.61;
        let actions = r.right() - 194.;
        let wide = w >= 960.;
        let action_start = if archived { actions } else { actions - 82. };
        fill(&p, area(x + 1., header + 128., w - 2., 40.), 0, BG);
        strong(
            &p,
            a + if archived { 0. } else { 34. },
            header + 148.,
            "Applicant",
            13.,
            DIM,
        );
        strong(&p, city, header + 148., "Location", 13., DIM);
        if wide {
            strong(&p, format, header + 148., "Résumé", 13., DIM);
        }
        strong(&p, action_start + 12., header + 148., "Actions", 13., DIM);
        let message_y = y + extra * 0.5;
        if let Some(message) = self.error {
            mid(&p, r.center().x, message_y + 285., message, 14., ROSE.0);
            return None;
        }
        if rows.is_empty() {
            let cx = r.center().x;
            dot(&p, cx, message_y + 298., 35., TEAL.1);
            icon(&p, Icon::People, cx, message_y + 298., 32., GREEN);
            let (headline, details) = if filtered {
                (
                    "No matching applicants",
                    "Try a shorter search or switch lists.",
                )
            } else if archived {
                (
                    "No archived profiles",
                    "Archived applicants can be restored here.",
                )
            } else if self.list == List::Pool {
                (
                    "Your talent pool is empty",
                    "Choose + Pool on an active applicant to keep them here for later openings.",
                )
            } else {
                (
                    "Your directory is ready",
                    "Import a résumé, review the details and choose Save applicant.",
                )
            };
            mid(&p, cx, message_y + 371., headline, 21., INK);
            mid(&p, cx, message_y + 409., details, 15., DIM);
            if filtered
                && button(
                    ui,
                    area(cx - 66., message_y + 450., 132., 38.),
                    "Clear search",
                    false,
                )
            {
                self.search.clear()
            }
            return None;
        }
        let mut open = None;
        let mut change = None;
        let mut pool = None;
        let mut child = pane(ui, area(x + 1., header + 168., w - 2., 409. - extra));
        child.spacing_mut().item_spacing.y = 0.;
        ScrollArea::vertical()
            .id_salt(("directory", self.list))
            .show_rows(&mut child, 81., rows.len(), |ui, range| {
                for i in range {
                    let row = &self.rows[rows[i]];
                    let (b, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 81.), Sense::hover());
                    let p = ui.painter();
                    let v = &row.profile.values;
                    let cy = b.center().y;
                    let initials = discovery::initials(&v[0]);
                    if !archived {
                        let checked = self.selected.contains(&row.key);
                        let rect = area(a - 5., cy - 17., 30., 34.);
                        let resp = shell::link(
                            ui,
                            rect,
                            ("compare", row.key.id),
                            if checked {
                                "Deselect applicant"
                            } else {
                                "Select for comparison"
                            },
                        );
                        let selectable = checked || self.selected.len() < 3;
                        let box_rect = Rect::from_center_size(rect.center(), vec2(19., 19.));
                        p.rect(
                            box_rect,
                            5,
                            if checked { GREEN } else { PAPER },
                            Stroke::new(
                                1.4,
                                if checked || resp.hovered() {
                                    GREEN
                                } else if selectable {
                                    DIM
                                } else {
                                    EDGE
                                },
                            ),
                            StrokeKind::Inside,
                        );
                        if checked {
                            let c = rect.center();
                            p.add(epaint::Shape::line(
                                vec![c + vec2(-5., 0.), c + vec2(-1., 4.), c + vec2(5., -4.)],
                                Stroke::new(2., PAPER),
                            ));
                        }
                        if resp.clicked() && selectable {
                            self.note = None;
                            if checked {
                                self.selected.retain(|k| k != &row.key);
                            } else {
                                self.selected.push(row.key);
                            }
                        }
                        resp.on_hover_text(if !selectable {
                            "Compare up to three applicants."
                        } else if checked {
                            "Remove from comparison"
                        } else {
                            "Select for comparison"
                        });
                        let b = area(action_start, cy - 17., 76., 34.);
                        let caption = if row.pooled { "In pool" } else { "+ Pool" };
                        let pool_btn = shell::link(ui, b, ("pool", row.key.id), caption);
                        if pool_btn.hovered() || row.pooled {
                            fill(p, b, 8, if row.pooled { BLUE.1 } else { BG });
                        }
                        mid(
                            p,
                            b.center().x,
                            cy,
                            caption,
                            13.5,
                            if row.pooled { BLUE.0 } else { GREEN },
                        );
                        if pool_btn.clicked() {
                            pool = Some((row.key, !row.pooled));
                        }
                        pool_btn.on_hover_text(if row.pooled {
                            "Remove from talent pool. Keep this profile active."
                        } else {
                            "Add to talent pool for future openings."
                        });
                    }
                    let a = a + if archived { 0. } else { 34. };
                    avatar(
                        p,
                        a + 17.,
                        cy,
                        &initials,
                        [TEAL, BLUE, PURPLE, GOLD][row.key.id as usize % 4],
                    );
                    cell(p, a + 46., cy - 11., city - a - 62., &v[0], true);
                    let detail = if !v[1].is_empty() {
                        &v[1]
                    } else if !v[2].is_empty() {
                        &v[2]
                    } else {
                        "No contact details"
                    };
                    cell(p, a + 46., cy + 11., city - a - 62., detail, false);
                    let width = if wide { format } else { action_start } - city - 12.;
                    cell(
                        p,
                        city,
                        cy - 11.,
                        width,
                        if v[3].is_empty() { "—" } else { &v[3] },
                        true,
                    );
                    cell(
                        p,
                        city,
                        cy + 11.,
                        width,
                        &format!(
                            "{} {}",
                            if archived { "Archived" } else { "Updated" },
                            row.updated
                        ),
                        false,
                    );
                    if wide {
                        icon(p, Icon::File, format + 8., cy, 17., GREEN);
                        strong(
                            p,
                            format + 24.,
                            cy,
                            &row.profile.ext.to_ascii_uppercase(),
                            13.,
                            BODY,
                        );
                    }
                    rule(p, x + 22., b.bottom() - 1., w - 44.);
                    for (j, text) in if archived {
                        ["Restore", "Delete"]
                    } else {
                        ["Open", "Archive"]
                    }
                    .iter()
                    .enumerate()
                    {
                        let rect = area(actions + j as f32 * 83., cy - 17., 78., 34.);
                        let resp = shell::link(ui, rect, (row.key.id, text), text);
                        let tone = if *text == "Delete" { ROSE } else { TEAL };
                        if resp.hovered() || j == 0 {
                            fill(p, rect, 8, tone.1)
                        }
                        mid(p, rect.center().x, cy, text, 13.5, tone.0);
                        if resp.clicked() && !review.busy() {
                            match *text {
                                "Open" => open = Some(row.key),
                                _ if review.current_id() == Some(row.key.id) => {
                                    self.note = Some("Close review first")
                                }
                                "Delete" => self.remove = Some(row.key),
                                _ => change = Some(row.key),
                            }
                        }
                    }
                }
            });
        rule(&p, a, y + 578., w - 44.);
        icon(&p, Icon::Monitor, a + 10., y + 605., 18., DIM);
        label(
            &p,
            a + 30.,
            y + 605.,
            self.note.unwrap_or(if self.practice {
                "Temporary records · discarded when practice ends"
            } else if archived {
                "Archive age uses Philippine dates. Nothing is deleted automatically."
            } else if self.selected.len() == 3 {
                "Three selected · Deselect a profile to choose another."
            } else {
                "Select two or three applicants to compare."
            }),
            13.,
            DIM,
        );
        right(
            &p,
            r.right() - 24.,
            y + 605.,
            &format!("{} matching", rows.len()),
            13.,
            DIM,
        );
        if let Some((key, member)) = pool {
            let result = self.store().and_then(|s| s.set_pool(key, member));
            self.refresh();
            match result {
                Ok(()) => {
                    self.note = Some(if member {
                        "Added to talent pool"
                    } else {
                        "Removed from pool · Profile remains active"
                    })
                }
                Err(e) => self.error = Some(e),
            }
        }
        if let Some(k) = change {
            self.change(k, false)
        }
        open
    }
}
pub fn cell(p: &Painter, x: f32, y: f32, width: f32, s: &str, bold: bool) {
    let clipped = p.with_clip_rect(
        p.clip_rect()
            .intersect(area(x, y - 11., width.max(1.), 22.)),
    );
    if bold {
        strong(&clipped, x, y, s, 14.5, INK)
    } else {
        label(&clipped, x, y, s, 13., DIM)
    }
}

#[cfg(all(test, feature = "preview"))]
impl Directory {
    pub fn preview_directory(&mut self, mode: &str) {
        self.refresh();
        let keys: Vec<_> = self
            .rows
            .iter()
            .filter(|a| a.profile.values[6].contains("Scheduling"))
            .map(|a| a.key)
            .collect();
        assert_eq!(keys.len(), 3);
        for &key in &keys {
            self.store().unwrap().set_pool(key, true).unwrap();
        }
        self.refresh();
        self.selected = keys;
        if mode.ends_with("archive") {
            for &key in &self.selected {
                self.connection().unwrap().archive(key, true).unwrap();
            }
            self.list = List::Archived;
            self.refresh();
        }
        if mode.ends_with("compare") {
            self.comparing = true;
        }
        if mode.ends_with("filters") {
            self.list = List::Pool;
            self.search.expanded = true;
            self.search.fields[0] = "Scheduling".into();
            self.search.fields[2] = "Bacolod".into();
        }
    }
}
