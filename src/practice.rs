//! A temporary hiring rehearsal. The saved workspace is parked intact.
use super::*;
use crate::storage::{Details, Key, MODES, Opening, Profile, Record};
use parser::{PageData, Source};

fn seed(dir: &mut directory::Directory) -> Result<(), &'static str> {
    let db = dir.store()?;
    let mut jobs = Vec::new();
    for (i, (title, city, mode, _, _)) in samples::JOBS.iter().enumerate() {
        jobs.push(
            db.save_job(
                None,
                &Opening {
                    title: title.to_string(),
                    location: city.to_string(),
                    mode: MODES.iter().position(|s| s == mode).unwrap_or(0),
                    requirements: [
                        "Any: Figma | Illustration\nBrand identity",
                        "Customer support\nCommunication",
                        "Any: Reporting | Payroll\nScheduling",
                        "Editing\nResearch",
                    ][i]
                        .into(),
                },
                false,
            )?,
        );
    }
    for (i, p) in samples::PEOPLE.iter().enumerate() {
        let skills = [
            "Figma\nBrand identity",
            "Communication\nCustomer support",
            "Scheduling\nReporting",
            "Research\nEditing",
        ][p.job];
        let text = format!(
            "{}\npractice{i}@example.org\n{}\nSkills\n{skills}",
            p.name,
            samples::JOBS[p.job].1
        );
        let pages = [PageData {
            lines: text.lines().map(String::from).collect(),
            ..Default::default()
        }];
        let source = Source::from_saved("txt".into(), text.into_bytes())
            .map_err(|_| "Could not load the practice résumé.")?;
        let profile = Profile::from_fields(&parser::fields::suggest(&pages), &source);
        let person = db.save(None, &profile, &source, &pages, false)?;
        let id = db.apply(jobs[p.job], person.id)?;
        let stage = [0, 1, 0, 1, 2, 0, 1, 3, 0, 4][i];
        if stage != 0 {
            db.move_stage(Key { id, revision: 1 }, stage)?;
        }
        if stage == 2 {
            db.save_record(&Record {
                application: id,
                data: Details {
                    date: db.cutoff(1)?,
                    time: "13:30".into(),
                    ..Default::default()
                },
                ..Default::default()
            })?;
        }
    }
    Ok(())
}
impl TugmaPh {
    pub(super) fn enter_practice(&mut self) -> Result<(), &'static str> {
        if self.directory.practice
            || self.review.busy()
            || self.review.edited()
            || PAGES.iter().any(|p| self.editing(*p))
        {
            return Err("Finish or close your open drafts and résumé tasks first.");
        }
        if self.updates.checking() {
            return Err("Wait for the current update check to finish before starting practice.");
        }
        let mut trial = Self {
            collapsed: self.collapsed,
            ..Default::default()
        };
        trial.directory.practice = true;
        seed(&mut trial.directory)?;
        let saved = std::mem::replace(self, trial);
        self.previous = Some(Box::new(saved));
        Ok(())
    }
    fn end_practice(&mut self) {
        if let Some(saved) = self.previous.take() {
            *self = *saved;
        }
    }
    pub(super) fn practice_dialog(&mut self, ctx: &Context) {
        if !self.practice_prompt {
            return;
        }
        let active = self.directory.practice;
        let mut accept = false;
        let mut close = false;
        let modal=Modal::new(Id::unique("practice-dialog")).show(ctx, |ui|{
            ui.set_width(390.);
            ui.spacing_mut().item_spacing.y=12.;
            ui.heading(if active {"End practice?"}else{"Try a practice workspace?"});
            if active {
                ui.label("All practice records and changes will be discarded. Your saved workspace will reopen.");
            }else{
                ui.label("Explore four openings and ten fictional applicants. Use fictional files only. Exports, backups and update checks are unavailable during practice.");
                ui.label("Changes disappear when you end practice or close TugmaPH. Your saved workspace stays separate.");
            }
            if let Some(message)=self.practice_error{ui.colored_label(GOLD.0,message);}
            ui.horizontal(|ui|{
                close=ui.add_sized([110.,36.],Button::new("Cancel")).clicked();
                let title=if active {"End practice"}else{"Start practice"};
                accept=ui.add_sized([156.,36.],Button::new(RichText::new(title).color(PAPER)).fill(GREEN)).clicked();
            });
        });
        if close || modal.should_close() || accept {
            self.practice_prompt = false;
            self.practice_error = None;
        }
        if accept {
            if active {
                self.end_practice();
            } else if let Err(e) = self.enter_practice() {
                self.practice_error = Some(e);
                self.practice_prompt = true;
            }
            ctx.request_repaint();
        }
    }
    pub(super) fn practice_settings(&mut self, ui: &mut Ui, r: Rect) {
        let (x, y) = (r.left(), r.top());
        panel(ui.painter(), area(x, y, r.width(), 365.));
        strong(
            ui.painter(),
            x + 24.,
            y + 34.,
            "Practice workspace",
            19.,
            INK,
        );
        label(
            ui.painter(),
            x + 24.,
            y + 76.,
            "Only fictional data belongs here. Changes last until practice ends or you close the app.",
            14.,
            BODY,
        );
        label(
            ui.painter(),
            x + 24.,
            y + 100.,
            "Backups, external exports and update checks are off. Original files stay unchanged.",
            14.,
            DIM,
        );
        for (i, (page, hint)) in [
            (
                Applicants,
                "Open a profile and check its text against the résumé.",
            ),
            (Pipeline, "Review qualifications before changing a stage."),
            (Reports, "Compare results across the four job openings."),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 130. + i as f32 * 74.;
            rule(ui.painter(), x + 24., top, r.width() - 48.);
            label(ui.painter(), x + 24., top + 37., hint, 14., BODY);
            if resume::button(
                ui,
                area(r.right() - 188., top + 18., 164., 38.),
                page.title(),
                false,
            ) {
                self.page = page;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_and_resettable_with_no_live_data_access() {
        let mut app = TugmaPh::default();
        app.directory
            .store()
            .unwrap()
            .save_job(
                None,
                &Opening {
                    title: "Saved fixture".into(),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        app.enter_practice().unwrap();
        assert!(app.enter_practice().is_err());
        let db = app.directory.store().unwrap();
        assert_eq!(db.jobs().unwrap().len(), 4);
        assert_eq!(db.applications().unwrap().len(), 10);
        assert_eq!(db.records().unwrap().len(), 1);
        let key = db.list().unwrap()[0].key;
        db.archive(key, true).unwrap();
        assert_eq!(db.applications().unwrap().len(), 9);
        app.end_practice();
        let saved = app.directory.store().unwrap();
        assert_eq!(saved.jobs().unwrap()[0].details.title, "Saved fixture");
        assert!(saved.list().unwrap().is_empty());
        app.enter_practice().unwrap();
        assert_eq!(
            app.directory.store().unwrap().applications().unwrap().len(),
            10
        );
    }
    #[test]
    fn practice_buttons_round_trip_at_both_widths() {
        for size in [vec2(820., 540.), vec2(1280., 840.)] {
            let ctx = Context::default();
            fonts(&ctx);
            let mut app = TugmaPh {
                page: Settings,
                ..Default::default()
            };
            let press = |app: &mut TugmaPh, name: &str| {
                let frame = |app: &mut TugmaPh| {
                    ctx.run_ui(
                        RawInput {
                            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                            ..Default::default()
                        },
                        |ui| app.draw(ui),
                    )
                };
                let _ = frame(app);
                let output = frame(app);
                let center = output
                    .shapes
                    .iter()
                    .rev()
                    .find_map(|s| {
                        if let epaint::Shape::Text(t) = &s.shape
                            && t.galley.text() == name
                        {
                            Some(t.visual_bounding_rect().center())
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| panic!("missing {name}"));
                crate::ui_tests::click(&ctx, app, size, center);
            };
            press(&mut app, "Practice workspace");
            assert!(app.practice_prompt);
            press(&mut app, "Start practice");
            assert!(app.directory.practice);
            assert_eq!(app.page, Overview);
            press(&mut app, "End practice");
            press(&mut app, "Cancel");
            assert!(app.directory.practice && !app.practice_prompt);
            press(&mut app, "End practice");
            press(&mut app, "End practice");
            assert_eq!(app.page, Settings);
            assert!(!app.directory.practice);
            assert!(app.directory.store().unwrap().list().unwrap().is_empty());
        }
    }
    #[test]
    fn keeps_unsaved_work() {
        let mut app = TugmaPh::default();
        app.hiring.start(Jobs);
        assert!(app.enter_practice().is_err());
        assert!(app.editing(Jobs) && app.previous.is_none());
    }
}
