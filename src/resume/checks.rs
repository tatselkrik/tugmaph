use super::*;

pub(super) struct Evidence {
    pub label: &'static str,
    pub detail: &'static str,
    pub tone: Tone,
    pub check: bool,
}

pub(super) fn evidence(f: &Field, pages: &[PageData]) -> Evidence {
    let (label, detail, tone, check) =
        if f.label == "Full name" && !f.value.contains(char::is_alphabetic) {
            (
                "Required",
                "Enter the name as it appears on the résumé.",
                ROSE,
                true,
            )
        } else if f.invalid() {
            (
                "Invalid",
                "Correct the contact detail or leave it blank.",
                ROSE,
                true,
            )
        } else if f.value != f.original {
            (
                "Edited",
                "This differs from the original suggestion.",
                BLUE,
                false,
            )
        } else if f.ambiguous {
            (
                "Unclear",
                "Check unclear or competing readings against the original.",
                GOLD,
                true,
            )
        } else if !f.filled() {
            (
                "Missing",
                "No suggestion found. This field is optional.",
                Tone(DIM, BG, DIM),
                false,
            )
        } else if f.sources.iter().any(|(p, _)| pages[*p].ocr) {
            (
                "Check scan",
                "Compare the scanned text with the original image.",
                GOLD,
                true,
            )
        } else if f.inferred {
            (
                "Inferred",
                "Inferred from an unlabeled line. Check the source.",
                GOLD,
                true,
            )
        } else {
            (
                "Text",
                "Taken from document text. Check the source for accuracy.",
                TEAL,
                false,
            )
        };
    Evidence {
        label,
        detail,
        tone,
        check,
    }
}

pub(super) fn duplicate_dialog(
    ctx: &Context,
    review: &DuplicateReview,
    doc: &Document,
) -> Option<bool> {
    let updating = doc.saved.is_some();
    let mut decision = None;
    let modal = Modal::new(Id::unique("duplicate-review"))
        .frame(Frame::new().fill(PAPER).corner_radius(16).inner_margin(24))
        .show(ctx, |ui| {
            ui.set_width(492.);
            let (header, _) = ui.allocate_exact_size(vec2(492., 45.), Sense::hover());
            let x = header.left();
            let y = header.center().y;
            dot(ui.painter(), x + 20., y, 20., GOLD.1);
            icon(ui.painter(), Icon::People, x + 20., y, 21., GOLD.0);
            strong(ui.painter(), x + 53., y, "Possible duplicate", 22., INK);
            let n = review.matches.len();
            let count = if n == 1 {
                "1 match".into()
            } else {
                format!("{n} matches")
            };
            right(ui.painter(), header.right(), y, &count, 14., GOLD.0);
            ui.add_space(12.);
            ui.add(
                Label::new(
                    RichText::new(format!("Reviewing   ·   {}", doc.fields[0].value.trim()))
                        .font(font(15., "medium"))
                        .color(INK),
                )
                .truncate(),
            );
            ui.add_space(6.);
            ui.label(
                RichText::new(if review.changed {
                    "Details changed since your last check. Review the matches again."
                } else if n == 1 {
                    "This saved profile shares details with this résumé."
                } else {
                    "These saved profiles share details with this résumé."
                })
                .font(font(14., "regular"))
                .color(BODY),
            );
            ui.add_space(10.);
            ScrollArea::vertical()
                .max_height(246.)
                .id_salt("matching-profiles")
                .show(ui, |ui| {
                    for item in &review.matches {
                        Frame::new()
                            .fill(BG)
                            .inner_margin(14)
                            .corner_radius(10)
                            .show(ui, |ui| {
                                ui.set_width(448.);
                                ui.horizontal(|ui| {
                                    let (state, tone) = if item.archived {
                                        ("Archived", GOLD)
                                    } else {
                                        ("Active", TEAL)
                                    };
                                    let (r, _) =
                                        ui.allocate_exact_size(vec2(84., 26.), Sense::hover());
                                    pill(ui.painter(), r.left(), r.center().y, state, tone);
                                    ui.add(
                                        Label::new(
                                            RichText::new(format!(
                                                "#{}   {}",
                                                item.key.id, item.name
                                            ))
                                            .font(font(15., "medium"))
                                            .color(INK),
                                        )
                                        .truncate(),
                                    );
                                });
                                ui.label(
                                    RichText::new(item.reasons.join("   ·   "))
                                        .font(font(14., "regular"))
                                        .color(BODY),
                                );
                            });
                        ui.add_space(4.);
                    }
                });
            ui.add_space(8.);
            let note = if updating {
                "Only the current profile will change. The matches stay separate."
            } else {
                "Saving separately creates a new applicant. Existing profiles stay unchanged."
            };
            ui.label(RichText::new(note).font(font(14., "regular")).color(BODY));
            ui.add_space(14.);
            let (actions, _) = ui.allocate_exact_size(vec2(492., 40.), Sense::hover());
            if button(
                ui,
                area(actions.right() - 310., actions.top(), 144., 40.),
                "Keep reviewing",
                false,
            ) {
                decision = Some(false);
            }
            if button(
                ui,
                area(actions.right() - 154., actions.top(), 154., 40.),
                if updating {
                    "Save changes"
                } else {
                    "Save separately"
                },
                true,
            ) {
                decision = Some(true);
            }
        });
    if modal.should_close() {
        Some(false)
    } else {
        decision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evidence_is_local_to_the_field_and_retains_uncertain_sources() {
        let pages = vec![
            PageData {
                lines: vec![
                    "Name: Ana Ruiz".into(),
                    "Location: Cebu City".into(),
                    "ana@example.org".into(),
                ],
                ..Default::default()
            },
            PageData {
                lines: vec![
                    "other@example.org".into(),
                    "Skills".into(),
                    "Payroll".into(),
                ],
                ocr: true,
                ..Default::default()
            },
        ];
        let mut f = fields::suggest(&pages);
        assert_eq!(evidence(&f[0], &pages).label, "Text");
        assert_eq!(evidence(&f[3], &pages).label, "Text");
        assert_eq!(evidence(&f[1], &pages).label, "Unclear");
        assert_eq!(f[1].sources, [(0, 2), (1, 0)]);
        assert!(f[1].value.is_empty());
        assert_eq!(evidence(&f[2], &pages).label, "Missing");
        assert_eq!(evidence(&f[6], &pages).label, "Check scan");
        f[1].value = "broken".into();
        assert_eq!(evidence(&f[1], &pages).label, "Invalid");
        f[1].value = "ana@example.org".into();
        assert_eq!(evidence(&f[1], &pages).label, "Edited");
        f[0].value.clear();
        assert_eq!(evidence(&f[0], &pages).label, "Required");
    }

    #[test]
    fn review_filter_and_duplicate_choices_are_explicit() {
        for size in [vec2(1280., 840.), vec2(820., 840.)] {
            let ctx = Context::default();
            fonts(&ctx);
            let mut app = TugmaPh {
                page: Parser,
                ..Default::default()
            };
            let text = "Ana Ruiz\nana@example.org\nCebu City";
            let source = Source::from_saved("txt".into(), text.as_bytes().to_vec()).unwrap();
            let pages = vec![PageData {
                lines: text.lines().map(String::from).collect(),
                ..Default::default()
            }];
            let profile = Profile::from_fields(&fields::suggest(&pages), &source);
            app.directory
                .store()
                .unwrap()
                .save(None, &profile, &source, &pages, &mut None)
                .unwrap();
            app.review.doc = Some(Document::new(Arc::new(source), pages));
            let press =
                |app: &mut TugmaPh, name: &str| crate::ui_tests::press(&ctx, app, size, name);
            press(&mut app, "Check 2");
            let doc = app.review.doc.as_mut().unwrap();
            assert_eq!(doc.checks, [0, 3]);
            doc.fields[0].value = "Ana Luna".into();
            press(&mut app, "Source");
            let doc = app.review.doc.as_ref().unwrap();
            assert_eq!(doc.checks, [0, 3]);
            assert_eq!(doc.highlight, [(0, 2)]);
            press(&mut app, "All fields");
            assert!(app.review.doc.as_ref().unwrap().checks.is_empty());
            press(&mut app, "Save applicant");
            assert!(app.review.duplicate.is_some());
            press(&mut app, "Keep reviewing");
            assert!(app.review.duplicate.is_none());
            assert_eq!(app.directory.store().unwrap().list().unwrap().len(), 1);
            press(&mut app, "Save applicant");
            press(&mut app, "Save separately");
            assert_eq!(app.page, Applicants);
            let rows = app.directory.store().unwrap().list().unwrap();
            assert_eq!(rows.len(), 2);
            assert!(rows.iter().any(|entry| entry.profile == profile));
            assert!(
                rows.iter()
                    .any(|entry| entry.profile.values[0] == "Ana Luna")
            );
        }
    }
}
