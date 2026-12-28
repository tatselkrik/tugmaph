use super::{
    directory::{Directory, cell},
    hiring::{Hiring, input},
    resume::{button, pane},
    storage::{CHANNELS, Record},
    *,
};

#[derive(Default)]
pub struct Schedule {
    pub offers: bool,
    past: bool,
    rows: Vec<Record>,
    draft: Option<Record>,
    exported: Option<exchange::OfferExport>,
    error: Option<&'static str>,
    generation: u64,
}
fn person(h: &Hiring, dir: &Directory, id: i64) -> Option<(String, String)> {
    let a = h.apps.iter().find(|a| a.key.id == id)?;
    let name = dir
        .rows
        .iter()
        .find(|e| e.key.id == a.person)?
        .profile
        .values[0]
        .clone();
    let title = h
        .jobs
        .iter()
        .find(|j| j.key.id == a.job)?
        .details
        .title
        .clone();
    Some((name, title))
}
impl Schedule {
    pub fn editing(&self) -> bool {
        self.draft.is_some()
    }
    pub fn start(&mut self) {
        if self.draft.is_none() {
            self.generation += 1;
            self.draft = Some(Record {
                offer: self.offers,
                ..Default::default()
            });
            self.error = None;
        }
    }
    pub fn refresh(&mut self, dir: &Directory) {
        self.rows.clear();
        self.error = None;
        match dir.connection().and_then(|s| s.records()) {
            Ok(rows) => self.rows = rows,
            Err(e) => self.error = Some(e),
        }
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect, dir: &mut Directory, h: &Hiring) {
        if let Some(exported) = self.exported.as_mut()
            && exported.show(ui.ctx())
        {
            self.exported = None;
        }
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        if let Some(msg) = h.error.or(self.error) {
            fill(&p, area(x, y + 585., w, 46.), 8, GOLD.1);
            label(&p, x + 20., y + 607., msg, 14., GOLD.0);
        }
        panel(&p, area(x, y, w, 570.));
        if let Some(rec) = &mut self.draft {
            strong(
                &p,
                x + 24.,
                y + 32.,
                if rec.offer {
                    "Offer details"
                } else {
                    "Interview details"
                },
                19.,
                INK,
            );
            right(
                &p,
                r.right() - 24.,
                y + 32.,
                "Local record only   ·   No messages sent",
                13.,
                DIM,
            );
            let mut body = pane(ui, area(x + 24., y + 68., w - 48., 415.));
            body.spacing_mut().item_spacing = vec2(10., 7.);
            let states = rec.states();
            body.push_id(("appointment", self.generation), |ui| {
                ui.spacing_mut().interact_size.y = 30.;
                if rec.key.is_none() {
                    let current = person(h, dir, rec.application)
                        .map_or("Choose applicant and job".into(), |(n, t)| {
                            format!("{n}    ·    {t}    #{}", rec.application)
                        });
                    ComboBox::from_id_salt("application")
                        .selected_text(current)
                        .width(ui.available_width() - 4.)
                        .truncate()
                        .show_ui(ui, |ui| {
                            let mut found = false;
                            for a in h.apps.iter().filter(|a| {
                                a.stage < 5 && h.jobs.iter().any(|j| j.key.id == a.job && !j.closed)
                            }) {
                                if let Some((n, t)) = person(h, dir, a.key.id) {
                                    found = true;
                                    ui.selectable_value(
                                        &mut rec.application,
                                        a.key.id,
                                        format!("{n}    ·    {t}    #{}", a.key.id),
                                    );
                                }
                            }
                            if !found {
                                ui.label("Add an applicant to an open job in Pipeline first.");
                            }
                        });
                } else if let Some((name, job)) = person(h, dir, rec.application) {
                    ui.add(
                        Label::new(
                            RichText::new(format!("{name}    ·    {job}"))
                                .font(font(16., "medium"))
                                .color(INK),
                        )
                        .truncate(),
                    );
                }
                let d = &mut rec.data;
                ui.columns(2, |cols| {
                    input(
                        &mut cols[0],
                        if rec.offer {
                            "Offer date · YYYY-MM-DD"
                        } else {
                            "Date · YYYY-MM-DD"
                        },
                        &mut d.date,
                        false,
                    );
                    if rec.offer {
                        input(
                            &mut cols[1],
                            "Position or reference",
                            &mut d.location,
                            false,
                        );
                    } else {
                        input(&mut cols[1], "Philippine time · HH:MM", &mut d.time, false);
                    }
                });
                if !rec.offer {
                    ui.horizontal(|ui| {
                        for (i, label) in CHANNELS.iter().enumerate() {
                            ui.selectable_value(&mut d.channel, i, *label);
                        }
                    });
                    input(ui, "Venue or meeting details", &mut d.location, false);
                }
                ui.horizontal(|ui| {
                    for (i, label) in states.iter().enumerate() {
                        ui.selectable_value(&mut d.state, i, *label);
                    }
                });
                if rec.offer {
                    input(
                        ui,
                        "Offer wording · only this field goes into the unencrypted ComplyPH DOCX",
                        &mut d.terms,
                        true,
                    );
                    input(
                        ui,
                        "Private decision notes · excluded from DOCX",
                        &mut d.notes,
                        false,
                    );
                } else {
                    input(ui, "Interview notes and evaluation", &mut d.notes, true);
                }
            });
            if rec.offer
                && !dir.practice
                && button(
                    ui,
                    area(r.right() - 251., y + 507., 227., 40.),
                    "Save DOCX for ComplyPH",
                    false,
                )
            {
                self.error = match exchange::export_terms(&rec.data.terms) {
                    Ok(export) => {
                        self.exported = export;
                        ui.ctx().request_repaint();
                        None
                    }
                    Err(e) => Some(e),
                }
            }
            if button(
                ui,
                area(x + 24., y + 507., 164., 40.),
                if rec.offer {
                    "Save offer"
                } else {
                    "Save interview"
                },
                true,
            ) {
                match dir.store().and_then(|db| db.save_record(rec)) {
                    Ok(()) => {
                        self.past = rec.data.state != 0;
                        self.draft = None;
                        self.refresh(dir);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            if button(ui, area(x + 202., y + 507., 112., 40.), "Cancel", false) {
                self.draft = None;
                self.error = None;
            }
            return;
        }
        for (i, name) in ["Scheduled", "Past & cancelled", "Offers"]
            .iter()
            .enumerate()
        {
            let chosen = if self.offers {
                i == 2
            } else {
                i == usize::from(self.past)
            };
            if button(
                ui,
                area(x + 20. + i as f32 * 147., y + 20., 135., 36.),
                name,
                chosen,
            ) {
                self.offers = i == 2;
                self.past = i == 1;
            }
        }
        if button(
            ui,
            area(r.right() - 122., y + 20., 100., 36.),
            "Refresh",
            false,
        ) {
            self.refresh(dir)
        }
        let mut child = pane(ui, area(x + 18., y + 79., w - 36., 430.));
        let mut visible = 0;
        ScrollArea::vertical()
            .id_salt(("appointments", self.offers, self.past))
            .show(&mut child, |ui| {
                for rec in self.rows.iter().filter(|item| {
                    item.offer == self.offers
                        && (self.offers || (item.data.state != 0) == self.past)
                }) {
                    let Some((name, job)) = person(h, dir, rec.application) else {
                        continue;
                    };
                    visible += 1;
                    let (rect, _) = ui
                        .allocate_exact_size(vec2(ui.available_width() - 6., 76.), Sense::hover());
                    let cy = rect.center().y;
                    let p = ui.painter();
                    let d = &rec.data;
                    let resp = shell::link(
                        ui,
                        rect,
                        ("appointment", rec.key.unwrap().id),
                        "Open record",
                    );
                    if resp.hovered() {
                        fill(p, rect, 8, BG)
                    }
                    icon(
                        p,
                        if rec.offer {
                            Icon::Mail
                        } else {
                            Icon::Calendar
                        },
                        x + 41.,
                        cy,
                        20.,
                        GREEN,
                    );
                    strong(p, x + 64., cy - 9., &d.date, 14., INK);
                    label(
                        p,
                        x + 64.,
                        cy + 12.,
                        if rec.offer { "Offer" } else { &d.time },
                        13.,
                        DIM,
                    );
                    cell(p, x + 186., cy - 10., w - 440., &name, true);
                    cell(p, x + 186., cy + 12., w - 440., &job, false);
                    if !rec.offer {
                        label(p, r.right() - 241., cy, CHANNELS[d.channel], 13., DIM)
                    }
                    pill(
                        p,
                        r.right() - 147.,
                        cy,
                        rec.states()[d.state],
                        if d.state == 0 {
                            BLUE
                        } else if (rec.offer && d.state >= 3) || (!rec.offer && d.state == 2) {
                            GOLD
                        } else {
                            TEAL
                        },
                    );
                    icon(p, Icon::Chevron, r.right() - 44., cy, 15., DIM);
                    rule(p, rect.left(), rect.bottom(), rect.width());
                    if resp.clicked() {
                        self.generation += 1;
                        self.draft = Some(rec.clone());
                    }
                }
            });
        if visible == 0 {
            let c = r.center().x;
            dot(&p, c, y + 213., 32., TEAL.1);
            icon(
                &p,
                if self.offers {
                    Icon::Mail
                } else {
                    Icon::Calendar
                },
                c,
                y + 213.,
                31.,
                GREEN,
            );
            mid(
                &p,
                c,
                y + 285.,
                if self.offers {
                    "No offers recorded"
                } else {
                    "No interviews here"
                },
                21.,
                INK,
            );
            mid(
                &p,
                c,
                y + 325.,
                "Start with a saved applicant linked to an open job in Pipeline.",
                15.,
                DIM,
            );
        }
        rule(&p, x + 24., y + 515., w - 48.);
        label(
            &p,
            x + 24.,
            y + 542.,
            "Philippine time   ·   Records stay on this computer. Update stages separately in Pipeline.",
            13.,
            DIM,
        );
    }
    #[cfg(feature = "preview")]
    pub fn preview(&mut self, dir: &mut Directory) {
        let db = dir.store().unwrap();
        for (i, a) in db.applications().unwrap().iter().take(3).enumerate() {
            let rec = Record {
                application: a.key.id,
                data: storage::Details {
                    date: "2027-01-06".into(),
                    time: ["09:30", "13:00", "15:30"][i].into(),
                    channel: i,
                    ..Default::default()
                },
                ..Default::default()
            };
            db.save_record(&rec).unwrap()
        }
    }
}
