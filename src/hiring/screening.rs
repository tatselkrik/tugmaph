use super::*;
use crate::storage::{Checks, Entry, Profile};

pub(super) enum Action {
    None,
    Resume,
    Back,
    Saved,
}
pub(super) struct Screening {
    key: Key,
    title: String,
    items: Vec<(String, Vec<String>)>,
    checks: Checks,
    stale: bool,
}

fn normalized(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}
fn evidence(profile: &Profile, term: &str) -> Vec<String> {
    let query = normalized(term);
    if query.is_empty() {
        return vec![];
    }
    // Whole phrases only. Keep punctuation in C++, C# and .NET meaningful.
    let word = |c: char| c.is_alphanumeric() || "+#_".contains(c);
    let mut hits = vec![];
    for (section, value) in ["Experience", "Education", "Skills", "Languages", "Training"]
        .iter()
        .zip(&profile.values[4..])
    {
        for line in value.lines() {
            let lower = normalized(line);
            if lower.match_indices(&query).any(|(i, _)| {
                !lower[..i].chars().next_back().is_some_and(word)
                    && !lower[i + query.len()..].chars().next().is_some_and(word)
            }) {
                hits.push(format!("{section}   ·   {line}"));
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
    pub(super) fn new(key: Key, job: &Job, person: &Entry, saved: Option<Checks>) -> Self {
        let items: Vec<_> = job
            .details
            .requirements
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|term| (term.to_owned(), evidence(&person.profile, term)))
            .collect();
        let stale = saved.as_ref().is_some_and(|c| {
            c.job_revision != job.key.revision
                || c.profile_revision != person.key.revision
                || c.results.len() != items.len()
        });
        let checks = saved.filter(|_| !stale).unwrap_or_else(|| Checks {
            job_revision: job.key.revision,
            profile_revision: person.key.revision,
            results: vec![0; items.len()],
        });
        Self {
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
            return Ok(Action::Resume);
        }
        if button(
            ui,
            area(r.right() - 156., y + 23., 132., 40.),
            "Back",
            false,
        ) {
            return Ok(Action::Back);
        }
        let (message, tone) = if self.stale {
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
                            for text in hits {
                                ui.label(
                                    RichText::new(text).font(font(14., "regular")).color(BODY),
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
        Ok(Action::None)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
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
