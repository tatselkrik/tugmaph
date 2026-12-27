use super::*;

pub const MEETING_STATES: [&str; 3] = ["Scheduled", "Completed", "Cancelled"];
pub const OFFER_STATES: [&str; 5] = ["Draft", "Presented", "Accepted", "Declined", "Withdrawn"];
pub const CHANNELS: [&str; 3] = ["Video call", "In person", "Phone"];

#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Details {
    #[serde(default)]
    pub terms: String,
    pub date: String,
    pub time: String,
    pub channel: usize,
    pub location: String,
    pub notes: String,
    pub state: usize,
}
#[derive(Default, Clone)]
pub struct Record {
    pub key: Option<Key>,
    pub application: i64,
    pub offer: bool,
    pub data: Details,
}
impl Record {
    pub fn states(&self) -> &'static [&'static str] {
        if self.offer {
            &OFFER_STATES
        } else {
            &MEETING_STATES
        }
    }
}
impl Store {
    pub fn records(&self) -> Result<Vec<Record>> {
        let mut stmt=self.0.prepare("SELECT r.id,r.revision,r.application,r.offer,r.details FROM records r
            JOIN applications a ON a.id=r.application JOIN applicants p ON p.id=a.applicant WHERE p.archived=0").map_err(|_|DB)?;
        let mut rows = stmt.query([]).map_err(|_| DB)?;
        let mut result = vec![];
        while let Some(row) = rows.next().map_err(|_| DB)? {
            let blob: Vec<u8> = row.get(4).map_err(|_| DB)?;
            let record = Record {
                key: Some(Key {
                    id: row.get(0).map_err(|_| DB)?,
                    revision: row.get(1).map_err(|_| DB)?,
                }),
                application: row.get(2).map_err(|_| DB)?,
                offer: row.get(3).map_err(|_| DB)?,
                data: serde_json::from_slice(&protect(&blob, false)?).map_err(|_| DB)?,
            };
            if record.data.state >= record.states().len() || record.data.channel >= CHANNELS.len() {
                return Err(DB);
            }
            result.push(record);
        }
        result.sort_by(|a, b| (&a.data.date, &a.data.time).cmp(&(&b.data.date, &b.data.time)));
        Ok(result)
    }
    pub fn save_record(&mut self, r: &Record) -> Result<()> {
        let d = &r.data;
        let date_ok:bool=self.0.query_row("SELECT coalesce((date(?1,'+0 days')=?1 AND ?1 BETWEEN '1900-01-01' AND '9999-12-31'),0)",[&d.date],|r|r.get(0)).map_err(|_|DB)?;
        if !date_ok {
            return Err("Use a valid date in YYYY-MM-DD format.");
        }
        if d.state >= r.states().len()
            || d.channel >= CHANNELS.len()
            || d.notes.len() > 16000
            || d.location.len() > 512
        {
            return Err("Check the record details.");
        }
        if r.offer {
            if d.terms.trim().is_empty() || d.terms.len() > 16000 {
                return Err("Enter the offer terms before saving.");
            }
        } else {
            if d.time.len() != 5
                || !d.time.as_bytes().iter().enumerate().all(|(i, b)| {
                    if i == 2 {
                        *b == b':'
                    } else {
                        b.is_ascii_digit()
                    }
                })
                || &d.time[..2] > "23"
                || &d.time[3..] > "59"
            {
                return Err("Use a valid 24-hour time in HH:MM format.");
            }
            if d.state == 1 && d.notes.trim().is_empty() {
                return Err("Add an evaluation before marking this interview completed.");
            }
        }
        let blob = protect(&serde_json::to_vec(d).map_err(|_| DB)?, true)?;
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| DB)?;
        let (person,closed,stage):(i64,bool,i64)=tx.query_row("SELECT a.applicant,j.closed,a.stage FROM applications a JOIN jobs j ON j.id=a.job JOIN applicants p ON p.id=a.applicant WHERE a.id=? AND p.archived=0",[r.application],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|"Choose an application with an active profile.")?;
        if (closed || stage >= 5) && (r.key.is_none() || (!r.offer && d.state == 0)) {
            return Err("Choose a current application for an open job.");
        }
        if !r.offer && d.state == 0 {
            let mut stmt=tx.prepare("SELECT r.details FROM records r JOIN applications a ON a.id=r.application WHERE a.applicant=? AND r.offer=0 AND r.id<>?").map_err(|_|DB)?;
            let mut rows = stmt
                .query(params![person, r.key.map_or(-1, |k| k.id)])
                .map_err(|_| DB)?;
            while let Some(row) = rows.next().map_err(|_| DB)? {
                let bytes: Vec<u8> = row.get(0).map_err(|_| DB)?;
                let item: Details =
                    serde_json::from_slice(&protect(&bytes, false)?).map_err(|_| DB)?;
                if item.state == 0 && d.date == item.date && d.time == item.time {
                    return Err("This person already has an interview at that time.");
                }
            }
        }
        if let Some(k) = r.key {
            let n=tx.execute("UPDATE records SET details=?,revision=revision+1 WHERE id=? AND revision=? AND application=? AND offer=?",params![blob,k.id,k.revision,r.application,r.offer]).map_err(|_|DB)?;
            if n != 1 {
                return Err("The record changed. Refresh and open it again.");
            }
        } else {
            let n=tx.execute("INSERT INTO records(application,offer,details) VALUES (?,?,?) ON CONFLICT DO NOTHING",params![r.application,r.offer,blob]).map_err(|_|DB)?;
            if n != 1 {
                return Err("An offer exists for this application. Open it to update the terms.");
            }
        }
        tx.commit().map_err(|_| DB)
    }
}
