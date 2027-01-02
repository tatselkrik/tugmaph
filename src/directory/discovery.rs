use super::*;

const FIELDS: [(&str, usize); 6] = [
    ("Skills and tools", 6),
    ("Work experience", 4),
    ("Location", 3),
    ("Education", 5),
    ("Languages", 7),
    ("Training and certifications", 8),
];

#[derive(Default)]
pub(super) struct Results {
    last: Option<(Search, List)>,
    indices: Vec<usize>,
}
impl Results {
    pub fn get(&mut self, search: &Search, rows: &[Entry], list: List) -> &[usize] {
        if !self
            .last
            .as_ref()
            .is_some_and(|(s, l)| s == search && *l == list)
        {
            self.indices = search.results(rows, list);
            self.last = Some((search.clone(), list));
        }
        &self.indices
    }
}

#[derive(Default, Clone, PartialEq)]
pub(super) struct Search {
    pub query: String,
    pub fields: [String; 6],
    pub expanded: bool,
    pub days: i64,
}

impl Search {
    pub fn active(&self) -> usize {
        self.fields.iter().filter(|s| !s.trim().is_empty()).count()
    }
    pub fn clear(&mut self) {
        self.days = 0;
        self.query.clear();
        self.fields.fill(String::new());
    }
    pub fn results(&self, rows: &[Entry], list: List) -> Vec<usize> {
        let q = self.query.trim().to_lowercase();
        let phone = parser::fields::phone_key(&q);
        let filters: Vec<_> = self
            .fields
            .iter()
            .zip(FIELDS)
            .filter(|(value, _)| !value.trim().is_empty())
            .map(|(value, (_, index))| (index, value.to_lowercase()))
            .collect();
        rows.iter()
            .enumerate()
            .filter(|(_, row)| {
                list.includes(row)
                    && (list != List::Archived || row.archive_days >= self.days)
                    && (q.is_empty() || row.matches_search(&q, phone.as_deref()))
                    && filters.iter().all(|(i, query)| {
                        let field = row.profile.values[*i].to_lowercase();
                        query.split_whitespace().all(|term| field.contains(term))
                    })
            })
            .map(|(i, _)| i)
            .collect()
    }
    pub fn retention(&mut self, ui: &mut Ui, r: Rect) {
        strong(
            ui.painter(),
            r.left(),
            r.center().y,
            "Time in archive",
            14.,
            BODY,
        );
        for (i, (days, title)) in [
            (0, "Any time"),
            (90, "90+ days"),
            (180, "180+ days"),
            (365, "365+ days"),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                area(r.left() + 133. + i as f32 * 114., r.top(), 105., 34.),
                title,
                self.days == days,
            ) {
                self.days = days;
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect) -> f32 {
        let p = ui.painter().clone();
        let n = self.active();
        let clear = n > 0 || !self.query.is_empty();
        let width = r.width() - if clear { 188. } else { 112. };
        input(
            ui,
            area(r.left(), r.top(), width, 42.),
            &mut self.query,
            "Search name, contact or profile text    Ctrl+F",
            0,
        );
        let caption = match (self.expanded, n) {
            (true, _) => "Hide filters".into(),
            (_, 0) => "Filters".into(),
            _ => format!("Filters · {n}"),
        };
        if button(
            ui,
            area(r.left() + width + 10., r.top(), 102., 42.),
            &caption,
            self.expanded || n > 0,
        ) {
            self.expanded = !self.expanded;
        }
        if clear && button(ui, area(r.right() - 66., r.top(), 66., 42.), "Reset", false) {
            self.clear();
        }
        if !self.expanded {
            return 0.;
        }
        let w = (r.width() - 32.) / 3.;
        for (i, ((title, _), field)) in FIELDS.iter().zip(&mut self.fields).enumerate() {
            let x = r.left() + (i % 3) as f32 * (w + 16.);
            let y = r.bottom() + 20. + (i / 3) as f32 * 68.;
            strong(&p, x, y, title, 13., BODY);
            input(ui, area(x, y + 14., w, 36.), field, "Any", i + 1);
        }
        144.
    }
}

fn input(ui: &mut Ui, r: Rect, value: &mut String, hint: &str, id: usize) {
    let resp = ui.place(
        r,
        TextEdit::singleline(value)
            .id_salt(("directory-query", id))
            .hint_text(hint)
            .font(font(14., "regular"))
            .text_color(INK)
            .char_limit(160)
            .frame(
                Frame::new()
                    .inner_margin(Margin::symmetric(12, if id == 0 { 10 } else { 7 }))
                    .corner_radius(8)
                    .fill(BG)
                    .stroke(Stroke::new(1., EDGE)),
            )
            .desired_width(r.width() - 26.),
    );
    if id == 0 && ui.input_mut(|i| i.consume_key(Modifiers::CTRL, eframe::egui::Key::F)) {
        resp.request_focus();
    }
    if resp.has_focus() {
        ui.painter()
            .rect_stroke(resp.rect, 8, Stroke::new(1.5, GREEN), StrokeKind::Inside);
    }
}

pub(super) fn initials(name: &str) -> String {
    name.split_whitespace()
        .take(2)
        .filter_map(|s| s.chars().next())
        .collect()
}

impl Directory {
    pub(super) fn comparison(&mut self, ui: &mut Ui, r: Rect, busy: bool) -> Option<Key> {
        let p = ui.painter().clone();
        let (x, y, w) = (r.left() + 22., r.top(), r.width() - 44.);
        let profiles: Vec<_> = self
            .selected
            .iter()
            .filter_map(|key| self.rows.iter().find(|a| a.key == *key && !a.archived))
            .collect();
        if profiles.len() < 2 {
            self.comparing = false;
            return None;
        }
        panel(&p, area(r.left(), y, r.width(), 634.));
        strong(&p, x, y + 33., "Compare applicants", 21., INK);
        label(
            &p,
            x,
            y + 60.,
            "Saved profile details in selection order",
            14.,
            DIM,
        );
        if button(
            ui,
            area(r.right() - 168., y + 24., 146., 38.),
            "Back to list",
            false,
        ) {
            self.comparing = false;
        }
        let width = w / profiles.len() as f32;
        let mut open = None;
        for (i, row) in profiles.iter().enumerate() {
            let left = x + width * i as f32;
            let name = &row.profile.values[0];
            let tone = [TEAL, BLUE, PURPLE, GOLD][row.key.id as usize % 4];
            let card = area(left + 2., y + 87., width - 8., 92.);
            fill(&p, card, 11, BG);
            avatar(&p, left + 30., y + 114., &initials(name), tone);
            cell(&p, left + 56., y + 114., width - 114., name, true);
            right(
                &p,
                card.right() - 12.,
                y + 114.,
                &format!("#{}", row.key.id),
                12.,
                DIM,
            );
            let resp = shell::link(
                ui,
                area(left + 12., y + 136., 104., 34.),
                ("source", row.key.id),
                "Open résumé",
            );
            if resp.hovered() {
                fill(&p, resp.rect, 7, TEAL.1);
            }
            mid(
                &p,
                resp.rect.center().x,
                resp.rect.center().y,
                "Open résumé",
                13.,
                GREEN,
            );
            if resp.clicked() && !busy {
                open = Some(row.key);
            }
            if row.pooled {
                right(&p, card.right() - 12., y + 153., "In pool", 13., GREEN);
            }
            ui.interact(
                area(left + 52., y + 94., width - 66., 38.),
                ui.scope_id().with(("full-name", i)),
                Sense::hover(),
            )
            .on_hover_text(name);
        }
        let mut child = pane(ui, area(x, y + 190., w, 386.));
        ScrollArea::vertical()
            .id_salt((
                "comparison",
                self.selected.iter().map(|k| k.id).collect::<Vec<_>>(),
            ))
            .show(&mut child, |ui| {
                for (title, index) in [
                    FIELDS[0], FIELDS[1], FIELDS[3], FIELDS[5], FIELDS[4], FIELDS[2],
                ] {
                    let (head, _) = ui.allocate_exact_size(vec2(w - 10., 32.), Sense::hover());
                    fill(ui.painter(), head, 6, TEAL.1);
                    strong(ui.painter(), x + 12., head.center().y, title, 13.5, GREEN);
                    let cells: Vec<_> = profiles
                        .iter()
                        .map(|a| {
                            let raw = a.profile.values[index].trim();
                            let (text, color) = if raw.is_empty() {
                                ("Not recorded".to_owned(), DIM)
                            } else if let Some((end, _)) = raw.char_indices().nth(700) {
                                (format!("{}…  Open résumé for more", &raw[..end]), BODY)
                            } else {
                                (raw.to_owned(), BODY)
                            };
                            ui.painter()
                                .layout(text, font(14.5, "regular"), color, width - 34.)
                        })
                        .collect();
                    let h = cells.iter().map(|g| g.size().y).fold(0., f32::max);
                    let (row, _) = ui.allocate_exact_size(vec2(w - 10., h + 20.), Sense::hover());
                    for (i, g) in cells.into_iter().enumerate() {
                        let left = x + width * i as f32;
                        if i > 0 {
                            line(
                                ui.painter(),
                                pos2(left, row.top() + 6.),
                                pos2(left, row.bottom() - 6.),
                                EDGE,
                            );
                        }
                        ui.painter()
                            .galley(pos2(left + 12., row.top() + 8.), g, BODY);
                    }
                }
            });
        rule(&p, x, y + 578., w);
        icon(&p, Icon::File, x + 10., y + 605., 18., GREEN);
        label(
            &p,
            x + 30.,
            y + 605.,
            if busy {
                "Finish the current résumé task to open a profile."
            } else {
                "Check the original résumés before making a decision."
            },
            14.,
            DIM,
        );
        open
    }
}
