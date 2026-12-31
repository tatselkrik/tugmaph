use super::{
    directory::{Directory, cell},
    hiring::STAGES,
    resume::{button, pane},
    storage::{Application, Job, Record},
    *,
};
use std::{
    collections::{BTreeMap, HashSet},
    io::Write,
};

#[derive(Default)]
struct Counts {
    stages: [usize; 7],
    completed: usize,
    accepted: usize,
}
impl Counts {
    fn total(&self) -> usize {
        self.stages.iter().sum()
    }
}
#[derive(Default)]
struct Snapshot {
    by_job: BTreeMap<i64, Counts>,
    total: Counts,
    people: usize,
}
fn summarize(
    apps: &[Application],
    records: &[Record],
    from: &str,
    filter: Option<i64>,
) -> Snapshot {
    let mut report = Snapshot::default();
    let mut people = HashSet::new();
    let mut selected = BTreeMap::new();
    for a in apps
        .iter()
        .filter(|a| a.applied.as_str() >= from && filter.is_none_or(|id| a.job == id))
    {
        people.insert(a.person);
        selected.insert(a.key.id, a.job);
        report.by_job.entry(a.job).or_default().stages[a.stage] += 1;
        report.total.stages[a.stage] += 1;
    }
    report.people = people.len();
    for r in records {
        if let Some(job) = selected.get(&r.application) {
            let row = report.by_job.get_mut(job).unwrap();
            if r.offer && r.data.state == 2 {
                row.accepted += 1;
                report.total.accepted += 1;
            }
            if !r.offer && r.data.state == 1 {
                row.completed += 1;
                report.total.completed += 1;
            }
        }
    }
    report
}
#[derive(Default)]
pub struct Reports {
    jobs: Vec<Job>,
    filter: Option<i64>,
    days: i64,
    from: String,
    report: Snapshot,
    error: Option<&'static str>,
    note: Option<&'static str>,
}
impl Reports {
    pub fn refresh(&mut self, dir: &mut Directory) {
        self.note = None;
        self.error = None;
        self.report = Snapshot::default();
        let outcome = dir.store().and_then(|db| {
            self.jobs = db.jobs()?;
            self.from = if self.days == 0 {
                String::new()
            } else {
                db.cutoff(self.days)?
            };
            self.report = summarize(&db.applications()?, &db.records()?, &self.from, self.filter);
            Ok(())
        });
        self.error = outcome.err();
    }
    fn csv(&self) -> String {
        let mut data = String::from(
            "Applied since (PHT),Job ID,Applications,Applied,Screening,Interview,Offer,Hired,Declined,Withdrawn,Completed interviews,Accepted offers\r\n",
        );
        for (id, c) in &self.report.by_job {
            let stages = c.stages.map(|n| n.to_string()).join(",");
            data.push_str(&format!(
                "{},{id},{},{stages},{},{}\r\n",
                if self.from.is_empty() {
                    "All time"
                } else {
                    &self.from
                },
                c.total(),
                c.completed,
                c.accepted
            ));
        }
        data
    }
    pub fn export(&mut self) {
        if self.error.is_some() || self.report.by_job.is_empty() {
            self.note = Some("No applications to export.");
            return;
        }
        let Some(path) = rfd::FileDialog::new()
            .set_title("Save aggregate hiring counts")
            .add_filter("CSV", &["csv"])
            .set_file_name("hiring-report.csv")
            .save_file()
        else {
            return;
        };
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("csv"))
        {
            self.note = Some("Choose a .csv filename.");
            return;
        }
        if !tugmaph::local::allowed(&path) {
            self.note = Some("Choose a folder on a local fixed drive.");
            return;
        }
        self.note = Some(
            match std::fs::File::create_new(path).and_then(|mut f| {
                f.write_all(self.csv().as_bytes())?;
                f.sync_all()
            }) {
                Ok(()) => "Report saved. The CSV contains counts and job IDs only.",
                Err(_) => "Could not save. Choose a new filename in a writable folder.",
            },
        );
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect, dir: &mut Directory) {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let p = ui.painter().clone();
        let prior = (self.filter, self.days);
        let mut top = pane(ui, area(x, y, (w - 435.).min(340.), 48.));
        top.spacing_mut().interact_size.y = 36.;
        let title = self
            .jobs
            .iter()
            .find(|j| Some(j.key.id) == self.filter)
            .map_or("All openings", |j| j.details.title.as_str());
        ComboBox::from_id_salt("report-job")
            .width(top.available_width() - 4.)
            .truncate()
            .selected_text(title)
            .show_ui(&mut top, |ui| {
                ui.selectable_value(&mut self.filter, None, "All openings");
                for job in &self.jobs {
                    ui.selectable_value(
                        &mut self.filter,
                        Some(job.key.id),
                        format!("#{}   {}", job.key.id, job.details.title),
                    );
                }
            });
        for (i, (n, title)) in [(0, "All time"), (30, "30 days"), (90, "90 days")]
            .iter()
            .enumerate()
        {
            if button(
                ui,
                area(r.right() - 420. + i as f32 * 106., y, 96., 36.),
                title,
                *n == self.days,
            ) {
                self.days = *n
            }
        }
        if button(ui, area(r.right() - 98., y, 98., 36.), "Refresh", false)
            || prior != (self.filter, self.days)
        {
            self.refresh(dir)
        }
        if let Some(e) = self.error {
            label(&p, x, y + 105., e, 14., ROSE.0);
            return;
        }
        let total = &self.report.total;
        let col = (w - 42.) / 4.;
        for (i, (name, count, tone)) in [
            ("Applicants", self.report.people, TEAL),
            ("Applications", total.total(), BLUE),
            ("Interviews held", total.completed, PURPLE),
            ("Offers accepted", total.accepted, GOLD),
        ]
        .iter()
        .enumerate()
        {
            let x = x + i as f32 * (col + 14.);
            panel(&p, area(x, y + 55., col, 98.));
            dot(&p, x + 21., y + 81., 4., tone.2);
            strong(&p, x + 34., y + 80., name, 14., BODY);
            strong(&p, x + 17., y + 120., &count.to_string(), 27., INK);
        }
        let space = (w * 0.43).min(440.);
        panel(&p, area(x, y + 170., space, 369.));
        strong(&p, x + 20., y + 202., "Current stages", 17., INK);
        for (i, (title, t)) in STAGES.iter().enumerate() {
            let cy = y + 248. + 41. * i as f32;
            let count = total.stages[i];
            let width = space - 164.;
            label(&p, x + 20., cy, title, 14., BODY);
            fill(&p, area(x + 115., cy - 5., width, 10.), 5, BG);
            if count > 0 {
                fill(
                    &p,
                    area(
                        x + 115.,
                        cy - 5.,
                        width * count as f32 / total.total() as f32,
                        10.,
                    ),
                    5,
                    t.2,
                )
            }
            right(&p, x + space - 18., cy, &count.to_string(), 14., INK);
        }
        let left = x + space + 18.;
        let width = w - space - 18.;
        panel(&p, area(left, y + 170., width, 369.));
        strong(&p, left + 20., y + 202., "By opening", 17., INK);
        right(&p, r.right() - 108., y + 202., "Total", 13., DIM);
        right(&p, r.right() - 25., y + 202., "Hired", 13., DIM);
        let mut body = pane(ui, area(left + 19., y + 227., width - 31., 294.));
        if self.report.by_job.is_empty() {
            label(
                &p,
                left + 20.,
                y + 271.,
                "No matching applications.",
                14.,
                DIM,
            );
        }
        ScrollArea::vertical()
            .id_salt("openings-report")
            .show(&mut body, |ui| {
                for (id, counts) in &self.report.by_job {
                    let Some(job) = self.jobs.iter().find(|j| j.key.id == *id) else {
                        continue;
                    };
                    let (b, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 58.), Sense::hover());
                    let cy = b.center().y;
                    let p = ui.painter();
                    cell(
                        p,
                        left + 20.,
                        cy - 9.,
                        width - 180.,
                        &job.details.title,
                        true,
                    );
                    cell(
                        p,
                        left + 20.,
                        cy + 11.,
                        width - 180.,
                        &format!("Job #{id}"),
                        false,
                    );
                    right(
                        p,
                        r.right() - 108.,
                        cy,
                        &counts.total().to_string(),
                        15.,
                        INK,
                    );
                    right(
                        p,
                        r.right() - 25.,
                        cy,
                        &counts.stages[4].to_string(),
                        15.,
                        GREEN,
                    );
                    rule(p, left + 20., b.bottom(), width - 42.);
                }
            });
        fill(&p, area(x, y + 555., w, 72.), 10, TEAL.1);
        strong(
            &p,
            x + 20.,
            y + 577.,
            self.note.unwrap_or(
                "Counts exclude archived profiles. One applicant can have several applications.",
            ),
            14.,
            GREEN,
        );
        label(
            &p,
            x + 20.,
            y + 603.,
            if dir.practice {
                "Practice totals are temporary. Export is off."
            } else {
                "Periods use the application date in Philippine time. CSV exports contain job IDs and counts."
            },
            13.,
            BODY,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use storage::{Details, Key};
    #[test]
    fn cohort_and_csv() {
        let apps = [
            (1, 1, 0, "2026-01-01"),
            (2, 2, 4, "2026-01-12"),
            (3, 2, 2, "2026-01-14"),
        ]
        .map(|(id, job, stage, date)| Application {
            key: Key { id, revision: 1 },
            person: 1,
            job,
            stage,
            applied: date.into(),
        });
        let records = [(1, true, 2), (2, true, 2), (2, false, 1), (3, false, 2)].map(
            |(application, offer, state)| Record {
                application,
                offer,
                data: Details {
                    state,
                    notes: "PRIVATE".into(),
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        let report = summarize(&apps, &records, "2026-01-12", Some(2));
        assert_eq!(
            (
                report.people,
                report.total.total(),
                report.total.completed,
                report.total.accepted
            ),
            (1, 2, 1, 1)
        );
        let view = Reports {
            report,
            from: "2026-01-12".into(),
            ..Default::default()
        };
        assert_eq!(
            view.csv().lines().nth(1),
            Some("2026-01-12,2,2,0,0,1,0,1,0,0,1,1")
        );
        assert!(!view.csv().contains("PRIVATE"));
        assert_eq!(summarize(&apps, &records, "", None).total.total(), 3);
    }
}
