use super::*;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Opening {
    pub title: String,
    pub location: String,
    pub mode: usize,
    pub requirements: String,
}
pub const MODES: [&str; 3] = ["On-site", "Hybrid", "Remote"];
pub struct Job {
    pub key: Key,
    pub details: Opening,
    pub closed: bool,
}
pub struct Application {
    pub key: Key,
    pub job: i64,
    pub person: i64,
    pub stage: usize,
    pub applied: String,
}
const CHANGED: &str = "This record changed. Reopen the page and try again.";
#[derive(Default, Deserialize, Serialize, Clone)]
pub struct Checks {
    pub job_revision: i64,
    pub profile_revision: i64,
    pub results: Vec<u8>,
}
impl Store {
    pub fn verify_hire(&self, [a, j, p]: [Key; 3]) -> Result<()> {
        self.0.query_row("SELECT 1 FROM applications a JOIN jobs j ON j.id=a.job JOIN applicants p ON p.id=a.applicant
            WHERE a.id=? AND a.revision=? AND a.stage=4 AND j.id=? AND j.revision=? AND p.id=? AND p.revision=? AND p.archived=0",
            params![a.id,a.revision,j.id,j.revision,p.id,p.revision],|_|Ok(())).map_err(|_|CHANGED)
    }
    pub fn cutoff(&self, days: i64) -> Result<String> {
        self.0
            .query_row(
                "SELECT date('now','+8 hours', ?)",
                [format!("-{} days", days - 1)],
                |r| r.get(0),
            )
            .map_err(|_| DB)
    }
    pub fn checks(&self, id: i64) -> Result<Option<Checks>> {
        let data: Option<Vec<u8>> = self
            .0
            .query_row("SELECT review FROM applications WHERE id=?", [id], |r| {
                r.get(0)
            })
            .map_err(|_| DB)?;
        data.map(|bytes| serde_json::from_slice(&protect(&bytes, false)?).map_err(|_| DB))
            .transpose()
    }
    pub fn save_checks(&self, k: Key, checks: &Checks) -> Result<()> {
        if checks.results.iter().any(|s| *s > 2) {
            return Err(DB);
        }
        let blob:Vec<u8> = self.0.query_row("SELECT j.details FROM applications a JOIN jobs j ON j.id=a.job WHERE a.id=? AND j.revision=?", params![k.id,checks.job_revision],|r|r.get(0)).map_err(|_|CHANGED)?;
        let job: Opening = serde_json::from_slice(&protect(&blob, false)?).map_err(|_| DB)?;
        if checks.results.is_empty()
            || checks.results.len()
                != job
                    .requirements
                    .lines()
                    .filter(|s| !s.trim().is_empty())
                    .count()
        {
            return Err(CHANGED);
        }
        let data = protect(&serde_json::to_vec(checks).map_err(|_| DB)?, true)?;
        let changed = self
            .0
            .execute(
                "UPDATE applications SET review=?,revision=revision+1 WHERE id=? AND revision=?
            AND job IN (SELECT id FROM jobs WHERE revision=? AND closed=0)
            AND applicant IN (SELECT id FROM applicants WHERE revision=? AND archived=0)",
                params![
                    data,
                    k.id,
                    k.revision,
                    checks.job_revision,
                    checks.profile_revision
                ],
            )
            .map_err(|_| DB)?;
        if changed != 1 {
            return Err(CHANGED);
        }
        Ok(())
    }
    pub fn jobs(&self) -> Result<Vec<Job>> {
        let mut stmt = self
            .0
            .prepare("SELECT id,revision,details,closed FROM jobs ORDER BY closed,id DESC")
            .map_err(|_| DB)?;
        let mut rows = stmt.query([]).map_err(|_| DB)?;
        let mut jobs = vec![];
        while let Some(row) = rows.next().map_err(|_| DB)? {
            let blob: Vec<u8> = row.get(2).map_err(|_| DB)?;
            let details: Opening =
                serde_json::from_slice(&protect(&blob, false)?).map_err(|_| DB)?;
            if details.mode >= MODES.len() {
                return Err(DB);
            }
            jobs.push(Job {
                key: Key {
                    id: row.get(0).map_err(|_| DB)?,
                    revision: row.get(1).map_err(|_| DB)?,
                },
                details,
                closed: row.get(3).map_err(|_| DB)?,
            });
        }
        Ok(jobs)
    }
    pub fn save_job(&self, key: Option<Key>, job: &Opening, closed: bool) -> Result<i64> {
        if job.title.trim().is_empty()
            || job.mode >= MODES.len()
            || job.title.len() > 320
            || job.location.len() > 320
            || job.requirements.len() > 16000
            || job
                .requirements
                .lines()
                .filter(|line| !line.trim().is_empty())
                .count()
                > 60
        {
            return Err("Enter a title and check the length of the job details.");
        }
        for line in job.requirements.lines() {
            if let Some(choices) = line.trim().strip_prefix("Any:") {
                let mut parts = choices.split('|');
                if !(2..=8).contains(&parts.clone().count()) || parts.any(|p| p.trim().is_empty()) {
                    return Err("After Any: enter 2 to 8 phrases separated by |.");
                }
            }
        }
        let data = protect(&serde_json::to_vec(job).map_err(|_| DB)?, true)?;
        if let Some(k) = key {
            let changed=self.0.execute("UPDATE jobs SET details=?,closed=?,revision=revision+1 WHERE id=? AND revision=?",params![data,closed,k.id,k.revision]).map_err(|_|DB)?;
            if changed != 1 {
                return Err(CHANGED);
            }
            Ok(k.id)
        } else {
            self.0
                .execute(
                    "INSERT INTO jobs(details,closed) VALUES (?,?)",
                    params![data, closed],
                )
                .map_err(|_| DB)?;
            Ok(self.0.last_insert_rowid())
        }
    }
    pub fn applications(&self) -> Result<Vec<Application>> {
        let mut stmt=self.0.prepare("SELECT a.id,a.revision,a.job,a.applicant,a.stage,date(a.applied,'unixepoch','+8 hours')
            FROM applications a JOIN applicants p ON p.id=a.applicant WHERE p.archived=0 ORDER BY a.id DESC").map_err(|_|DB)?;
        stmt.query_map([], |r| {
            Ok(Application {
                key: Key {
                    id: r.get(0)?,
                    revision: r.get(1)?,
                },
                job: r.get(2)?,
                person: r.get(3)?,
                stage: r.get::<_, u8>(4)? as usize,
                applied: r.get(5)?,
            })
        })
        .map_err(|_| DB)?
        .collect::<rusqlite::Result<Vec<_>>>()
        .map_err(|_| DB)
    }
    pub fn apply(&mut self, job: i64, person: i64) -> Result<i64> {
        let tx = self.0.transaction().map_err(|_| DB)?;
        let changed=tx.execute("INSERT INTO applications(job,applicant)
            SELECT j.id,p.id FROM jobs j,applicants p WHERE j.id=? AND p.id=? AND j.closed=0 AND p.archived=0
            ON CONFLICT(job,applicant) DO NOTHING",params![job,person]).map_err(|_|DB)?;
        if changed != 1 {
            return Err("Choose an active applicant and open job without an existing application.");
        }
        let id = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO transitions(application,stage) VALUES (?,0)",
            [id],
        )
        .map_err(|_| DB)?;
        tx.commit().map_err(|_| DB)?;
        Ok(id)
    }
    pub fn move_stage(&mut self, k: Key, stage: usize) -> Result<()> {
        if stage > 6 {
            return Err("Choose a hiring stage.");
        }
        let tx = self.0.transaction().map_err(|_| DB)?;
        let changed=tx.execute("UPDATE applications SET stage=?1,revision=revision+1
            WHERE id=?2 AND revision=?3 AND stage<>?1 AND applicant IN (SELECT id FROM applicants WHERE archived=0)
            AND job IN (SELECT id FROM jobs WHERE closed=0)",params![stage as i64,k.id,k.revision]).map_err(|_|DB)?;
        if changed != 1 {
            return Err("The application changed or its job is closed. Refresh the pipeline.");
        }
        tx.execute(
            "INSERT INTO transitions(application,stage) VALUES (?,?)",
            params![k.id, stage as i64],
        )
        .map_err(|_| DB)?;
        tx.commit().map_err(|_| DB)?;
        Ok(())
    }
    pub fn history(&self, id: i64) -> Result<Vec<(String, usize)>> {
        let mut stmt=self.0.prepare("SELECT strftime('%Y-%m-%d  %H:%M',changed,'unixepoch','+8 hours'),stage FROM transitions WHERE application=? ORDER BY id DESC").map_err(|_|DB)?;
        stmt.query_map([id], |r| Ok((r.get(0)?, r.get::<_, u8>(1)? as usize)))
            .map_err(|_| DB)?
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|_| DB)
    }
}
