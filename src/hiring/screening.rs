use super::*;
use crate::storage::{Checks, Entry, Profile};

pub(super) enum Action {
    None,
    Resume(Option<(usize, usize)>),
    Back,
    Saved,
}
struct Hit {
    field: usize,
    row: usize,
    text: String,
    source: Option<(usize, usize)>,
}
pub(super) struct Screening {
    initial: Vec<u8>,
    discard: bool,
    paginated: bool,
    key: Key,
    title: String,
    items: Vec<(String, Vec<Hit>)>,
    checks: Checks,
    stale: bool,
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn evidence(profile: &Profile, term: &str) -> Vec<Hit> {
    let queries = match term.trim().strip_prefix("Any:") {
        Some(choices) => choices
            .split('|')
            .take(9)
            .map(normalized)
            .collect::<Vec<_>>(),
        None => vec![normalized(term)],
    };
    if queries.len() > 8 || queries.iter().any(String::is_empty) {
        return vec![];
    }
    // Whole phrases only. Keep punctuation in C++, C# and .NET meaningful.
    let word = |c: char| c.is_alphanumeric() || "+#_".contains(c);
    let mut hits = vec![];
    for (index, (section, value)) in ["Experience", "Education", "Skills", "Languages", "Training"]
        .iter()
        .zip(&profile.values[4..])
        .enumerate()
    {
        for (row, line) in value.lines().enumerate() {
            let lower = normalized(line);
            if queries.iter().any(|query| {
                lower.match_indices(query).any(|(i, _)| {
                    !lower[..i].chars().next_back().is_some_and(word)
                        && !lower[i + query.len()..].chars().next().is_some_and(word)
                })
            }) {
                hits.push(Hit {
                    field: index + 4,
                    row,
                    text: format!("{section}   ·   {line}"),
                    source: None,
                });
                if hits.len() == 3 {
                    return hits;
                }
            }
        }
    }
    hits
}
impl Screening {
    pub(super) fn current(&self, key: Key, job: Key, person: Key) -> bool {
        self.key == key
            && job.revision == self.checks.job_revision
            && person.revision == self.checks.profile_revision
    }
    pub(super) fn new(
        key: Key,
        job: &Job,
        person: &Entry,
        saved: Option<Checks>,
        pages: &[parser::PageData],
    ) -> Self {
        // A correction or reorder breaks positional correspondence for the entire field.
        let fields = parser::fields::suggest(pages);
        let traceable: Vec<_> = fields
            .iter()
            .zip(&person.profile.values)
            .map(|(field, value)| {
                (field.value.trim() == value && field.sources.len() == value.lines().count())
                    .then_some(&field.sources)
            })
            .collect();
        let items: Vec<_> = job
            .details
            .requirements
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|term| {
                let mut hits = evidence(&person.profile, term);
                for hit in &mut hits {
                    hit.source = traceable[hit.field]
                        .and_then(|lines| lines.get(hit.row))
                        .copied();
                }
                (term.to_owned(), hits)
            })
            .collect();
        let stale = saved.as_ref().is_some_and(|c| {
            c.job_revision != job.key.revision
                || c.profile_revision != person.key.revision
                || c.results.len() != items.len()
                || c.results.iter().any(|s| *s > 2)
        });
        let checks = saved.filter(|_| !stale).unwrap_or_else(|| Checks {
            job_revision: job.key.revision,
            profile_revision: person.key.revision,
            results: vec![0; items.len()],
        });
        Self {
            initial: checks.results.clone(),
            discard: false,
            paginated: pages.len() > 1 || person.profile.ext == "pdf",
            key,
            title: job.details.title.clone(),
            items,
            checks,
            stale,
        }
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        dir: &mut Directory,
        key: Key,
        closed: bool,
    ) -> Result<Action, &'static str> {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        strong(&p, x + 24., y + 32., "Qualification review", 20., INK);
        cell(&p, x + 24., y + 65., w - 370., &self.title, false);
        if button(
            ui,
            area(r.right() - 310., y + 23., 142., 40.),
            "Open résumé",
            false,
        ) {
            return Ok(Action::Resume(None));
        }
        if button(
            ui,
            area(r.right() - 156., y + 23., 132., 40.),
            if self.discard {
                "Discard draft"
            } else {
                "Back"
            },
            false,
        ) {
            if self.initial == self.checks.results || self.discard {
                return Ok(Action::Back);
            }
            self.discard = true;
        }
        let mut action = Action::None;
        let (message, tone) = if self.discard {
            (
                "Unsaved choices. Save the review or choose Discard draft to leave.",
                GOLD,
            )
        } else if self.stale {
            (
                "Profile or job changed. Review the current evidence again.",
                GOLD,
            )
        } else {
            (
                "Check each phrase in context. Missing text can reflect different wording or an unreadable scan.",
                TEAL,
            )
        };
        fill(&p, area(x + 24., y + 90., w - 48., 45.), 9, tone.1);
        label(&p, x + 38., y + 112., message, 13.5, tone.0);
        if self.items.is_empty() {
            mid(
                &p,
                r.center().x,
                y + 286.,
                "Edit this job and add one requirement per line to start a review.",
                15.,
                DIM,
            )
        } else {
            let mut body = pane(ui, area(x + 24., y + 148., w - 48., 332.));
            ScrollArea::vertical()
                .id_salt(("checks", key.id))
                .show(&mut body, |ui| {
                    for (i, (term, hits)) in self.items.iter().enumerate() {
                        ui.push_id(i, |ui| {
                            ui.add_space(6.);
                            ui.label(RichText::new(term).font(font(16., "medium")).color(INK));
                            if hits.is_empty() {
                                ui.label(
                                    RichText::new(
                                        "No exact phrase found. Check equivalent experience.",
                                    )
                                    .font(font(14., "regular"))
                                    .color(DIM),
                                );
                            }
                            for hit in hits {
                                if let Some((page, line)) = hit.source {
                                    let link = if self.paginated {
                                        format!("Page {} · line {}", page + 1, line + 1)
                                    } else {
                                        format!("Source line {}", line + 1)
                                    };
                                    if ui
                                        .link(
                                            RichText::new(link)
                                                .font(font(13., "medium"))
                                                .color(TEAL.0),
                                        )
                                        .clicked()
                                    {
                                        action = Action::Resume(hit.source);
                                    }
                                } else {
                                    ui.label(
                                        RichText::new(format!(
                                            "Profile only · line {}",
                                            hit.row + 1
                                        ))
                                        .font(font(13., "medium"))
                                        .color(DIM),
                                    );
                                }
                                ui.label(
                                    RichText::new(&hit.text)
                                        .font(font(14., "regular"))
                                        .color(BODY),
                                );
                            }
                            ui.add_space(3.);
                            ui.add_enabled_ui(!closed, |ui| {
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().interact_size.y = 28.;
                                    for (state, title) in
                                        ["Unreviewed", "Evidence verified", "Follow up"]
                                            .iter()
                                            .enumerate()
                                    {
                                        ui.selectable_value(
                                            &mut self.checks.results[i],
                                            state as u8,
                                            RichText::new(*title).font(font(13.5, "medium")),
                                        );
                                    }
                                });
                            });
                            ui.add_space(6.);
                            ui.separator();
                        });
                    }
                });
            rule(&p, x + 24., y + 489., w - 48.);
            let n = self.checks.results.iter().filter(|s| **s != 0).count();
            label(
                &p,
                x + 24.,
                y + 526.,
                &format!(
                    "{n} of {} reviewed   ·   Stage stays unchanged",
                    self.items.len()
                ),
                14.,
                DIM,
            );
            if !closed
                && button(
                    ui,
                    area(r.right() - 182., y + 505., 158., 40.),
                    "Save review",
                    true,
                )
            {
                dir.store()?.save_checks(key, &self.checks)?;
                return Ok(Action::Saved);
            }
        }
        Ok(action)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trace_only_unchanged_sections_and_invalidate_stale_review() {
        let mut dir = Directory::default();
        let db = dir.store().unwrap();
        let text = "Ana Ruiz\nSkills\nPayroll\nBookkeeping";
        let source = parser::Source::from_saved("txt".into(), text.as_bytes().to_vec()).unwrap();
        let pages = vec![parser::PageData {
            lines: text.lines().map(String::from).collect(),
            ..Default::default()
        }];
        let mut profile = Profile::from_fields(&parser::fields::suggest(&pages), &source);
        let key = db.save(None, &profile, &source, &pages, &mut None).unwrap();
        let job = db
            .save_job(
                None,
                &Opening {
                    title: "Finance".into(),
                    requirements: "Any: Ledger | Bookkeeping\nAudit".into(),
                    ..Default::default()
                },
                false,
            )
            .unwrap();
        let id = db.apply(job, key.id).unwrap();
        let a = db.applications().unwrap()[0].key;
        let job = db.jobs().unwrap().remove(0);
        let mut review = Screening::new(
            a,
            &job,
            &db.list().unwrap()[0],
            None,
            &db.evidence(key).unwrap(),
        );
        assert_eq!(review.items[0].1[0].source, Some((0, 3)));
        assert!(review.items[1].1.is_empty());
        assert_eq!(review.checks.results, [0, 0]);
        review.checks.results[0] = 1;
        let saved = review.checks.clone();
        let mut hiring = Hiring {
            selected: Some(id),
            screening: Some(review),
            ..Default::default()
        };
        hiring.refresh(&mut dir);
        assert_eq!(hiring.screening.as_ref().unwrap().checks.results, [1, 0]);
        profile.values[6] = "Bookkeeping\nPayroll".into();
        let db = dir.store().unwrap();
        let updated = db
            .save(Some(key), &profile, &source, &pages, &mut None)
            .unwrap();
        assert!(db.evidence(key).is_err());
        let review = Screening::new(
            a,
            &job,
            &db.list().unwrap()[0],
            Some(saved),
            &db.evidence(updated).unwrap(),
        );
        assert!(review.stale);
        assert_eq!(review.items[0].1[0].source, None);
        assert_eq!(review.checks.results, [0, 0]);
        assert_eq!(db.applications().unwrap()[0].stage, 0);
        hiring.refresh(&mut dir);
        assert!(hiring.screening.is_none() && hiring.error.is_some());
    }
    #[test]
    fn alternatives_remain_one_human_check_and_do_not_search_identity() {
        let mut p = Profile {
            values: Default::default(),
            ext: "pdf".into(),
        };
        p.values[0] = "Rosa Santos".into();
        p.values[3] = "Cebu City".into();
        p.values[4] = "Accounting and bookkeeping\nJavaScript".into();
        let hits = evidence(&p, "Any: Bookkeeping | Accounting");
        assert_eq!(hits.len(), 1);
        assert!(hits[0].text.contains("Accounting and bookkeeping"));
        assert!(evidence(&p, "Any: Cebu | Santos | Java").is_empty());
        assert!(evidence(&p, "Any: | Accounting").is_empty());
        assert!(evidence(&p, "Bookkeeping | Accounting").is_empty());
        let store = storage::Store::open(std::path::Path::new(":memory:")).unwrap();
        for (line, ok) in [
            ("Any: | SQL", false),
            ("Any: One", false),
            ("Any: Rust | C++", true),
        ] {
            let job = Opening {
                title: "Assistant".into(),
                requirements: line.into(),
                ..Default::default()
            };
            assert_eq!(store.save_job(None, &job, false).is_ok(), ok);
        }
    }
    #[test]
    fn whole_phrases_ignore_personal_fields_and_format() {
        let mut p = Profile {
            values: Default::default(),
            ext: "pdf".into(),
        };
        p.values[0] = "Excel Cruz".into();
        p.values[1] = "excel@example.org".into();
        p.values[3] = "Excel City".into();
        p.values[6] = "Excelled in C++\nAccounts   Payable\nJavascript".into();
        for term in ["Excel", "C", "Java", "PDF", "Cruz"] {
            assert!(evidence(&p, term).is_empty())
        }
        for term in ["C++", "accounts payable"] {
            assert_eq!(evidence(&p, term).len(), 1)
        }
        p.ext = "png".into();
        assert_eq!(evidence(&p, "C++").len(), 1)
    }
}
