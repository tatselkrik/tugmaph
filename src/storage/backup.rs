//! A protected snapshot contains values in a fixed order, never SQL or database pages.

use super::*;
use rusqlite::{TransactionBehavior, params_from_iter, types::ValueRef};
use std::{
    fs::File,
    io::{Read, Seek, Write},
    os::windows::fs::OpenOptionsExt,
};

const LEGACY: &[u8] = b"TugmaPH\0backup\x01";
const MAGIC: &[u8] = b"TugmaPH\0backup\x02";
const MAX: usize = 128 * 1024 * 1024;
const INVALID: &str = "This backup is incomplete, damaged or incompatible.";
const BIG: &str = "Backup exceeds 128 MiB. Keep a closed copy of the database instead.";
const USED: &str = "Restore needs a new workspace. Your saved records have been kept.";
const FILE: &str = "Choose a readable .tugmabak file from this computer.";
// Table, ordered columns, number of leading integers. Remaining columns
// are Windows-protected blobs, with NULL allowed only for an absent review.
const TABLES: [(&str, &str, usize); 5] = [
    (
        "applicants",
        "id,revision,archived,updated,pooled,profile,evidence,document",
        5,
    ),
    ("jobs", "id,revision,closed,created,details", 4),
    (
        "applications",
        "id,job,applicant,stage,revision,applied,review",
        6,
    ),
    ("transitions", "id,application,stage,changed", 4),
    ("records", "id,revision,application,offer,details", 4),
];

pub struct Backup {
    snapshot: Vec<u8>,
    pub counts: [usize; 5],
}

fn take<'a>(input: &mut &'a [u8], len: usize) -> Result<&'a [u8]> {
    input.split_off(..len).ok_or(INVALID)
}
fn number(input: &mut &[u8]) -> Result<i64> {
    Ok(i64::from_le_bytes(
        take(input, 8)?.try_into().map_err(|_| INVALID)?,
    ))
}

fn validate(table: &str, row: &[ValueRef<'_>]) -> Result<()> {
    let data = |index: usize| protect(row[index].as_blob().map_err(|_| INVALID)?, false);
    match table {
        "applicants" => {
            let p: Profile = serde_json::from_slice(&data(5)?).map_err(|_| INVALID)?;
            let pages: Vec<PageData> = serde_json::from_slice(&data(6)?).map_err(|_| INVALID)?;
            if pages.is_empty() || pages.len() > 8 {
                return Err(INVALID);
            }
            Source::from_saved(p.ext, data(7)?).map_err(|_| INVALID)?;
        }
        "jobs" => {
            let job: Opening = serde_json::from_slice(&data(4)?).map_err(|_| INVALID)?;
            if job.mode >= MODES.len() {
                return Err(INVALID);
            }
        }
        "applications" if row[6] != ValueRef::Null => {
            let review: Checks = serde_json::from_slice(&data(6)?).map_err(|_| INVALID)?;
            if review.results.iter().any(|&s| s > 2) {
                return Err(INVALID);
            }
        }
        "records" => {
            let details: Details = serde_json::from_slice(&data(4)?).map_err(|_| INVALID)?;
            let states = if row[3] == ValueRef::Integer(1) {
                OFFER_STATES.len()
            } else {
                MEETING_STATES.len()
            };
            if details.state >= states || details.channel >= CHANNELS.len() {
                return Err(INVALID);
            }
        }
        _ => {}
    }
    Ok(())
}
impl Store {
    fn snapshot(&mut self) -> Result<Vec<u8>> {
        let tx = self.0.transaction().map_err(|_| DB)?;
        let mut out = MAGIC.to_vec();
        if tx
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .map_err(|_| DB)?
            != 5
        {
            return Err(INVALID);
        }
        for (name, cols, _) in TABLES {
            let mut stmt = tx
                .prepare(&format!("SELECT {cols} FROM {name} ORDER BY id"))
                .map_err(|_| DB)?;
            let count = stmt.column_count();
            let mut rows = stmt.query([]).map_err(|_| DB)?;
            while let Some(row) = rows.next().map_err(|_| DB)? {
                if out.len() + 8 * count > MAX {
                    return Err(BIG);
                }
                for i in 0..count {
                    match row.get_ref(i).map_err(|_| DB)? {
                        ValueRef::Integer(n) => out.extend(n.to_le_bytes()),
                        ValueRef::Blob(b) => {
                            if out.len() + 8 * count + b.len() > MAX {
                                return Err(BIG);
                            }
                            out.extend((b.len() as i64).to_le_bytes());
                            out.extend(b);
                        }
                        ValueRef::Null => out.extend(0i64.to_le_bytes()),
                        _ => return Err(INVALID),
                    }
                }
            }
            // ID zero terminates a table. SQLite AUTOINCREMENT assigns positive IDs.
            out.extend(0i64.to_le_bytes());
        }
        tx.commit().map_err(|_| DB)?;
        Ok(out)
    }
    pub fn backup(&mut self, path: &Path) -> Result<[usize; 5]> {
        check_path(path)?;
        let snapshot = self.snapshot()?;
        let encrypted = protect(&snapshot, true)?;
        drop(snapshot);
        if encrypted.len() + 8 + MAGIC.len() > MAX {
            return Err(BIG);
        }
        let counts = Backup::verify(&encrypted)?.counts;
        publish(path, |file| {
            let len = (encrypted.len() as i64).to_le_bytes();
            let parts: [&[u8]; 3] = [MAGIC, &len, &encrypted];
            for part in parts {
                file.write_all(part)?;
            }
            file.sync_all()?;
            file.rewind()?;
            let mut buffer = [0u8; 16384];
            for part in parts {
                for chunk in part.chunks(buffer.len()) {
                    let bytes = &mut buffer[..chunk.len()];
                    file.read_exact(bytes)?;
                    if bytes != chunk {
                        return Err(std::io::Error::other("Backup read-back failed"));
                    }
                }
            }
            Ok(())
        })?;
        Ok(counts)
    }
    pub fn unused(&self) -> Result<bool> {
        unused(&self.0)
    }
    pub fn restore(&mut self, backup: &Backup) -> Result<()> {
        self.import(&backup.snapshot).map(|_| ())
    }
    fn import(&mut self, snapshot: &[u8]) -> Result<[usize; 5]> {
        let legacy = snapshot.starts_with(LEGACY);
        let mut input = snapshot
            .strip_prefix(if legacy { LEGACY } else { MAGIC })
            .ok_or(INVALID)?;
        let tx = self
            .0
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DB)?;
        if !unused(&tx)? {
            return Err(USED);
        }
        let mut counts = [0; 5];
        for (idx, (name, cols, ints)) in TABLES.into_iter().enumerate() {
            let count = cols.split(',').count();
            let markers = vec!["?"; count].join(",");
            let mut insert = tx
                .prepare(&format!("INSERT INTO {name} ({cols}) VALUES ({markers})"))
                .map_err(|_| DB)?;
            loop {
                let id = number(&mut input)?;
                if id == 0 {
                    break;
                }
                if id < 0 {
                    return Err(INVALID);
                }
                let mut values = vec![ValueRef::Integer(id)];
                for column in 1..ints {
                    // Pre-pool snapshots have four integer columns per applicant.
                    let value = if legacy && name == "applicants" && column == 4 {
                        0
                    } else {
                        number(&mut input)?
                    };
                    values.push(ValueRef::Integer(value));
                }
                for _ in ints..count {
                    let len = usize::try_from(number(&mut input)?).map_err(|_| INVALID)?;
                    values.push(if len == 0 {
                        ValueRef::Null
                    } else {
                        ValueRef::Blob(take(&mut input, len)?)
                    });
                }
                validate(name, &values)?;
                insert
                    .execute(params_from_iter(
                        values
                            .into_iter()
                            .map(rusqlite::types::ToSqlOutput::Borrowed),
                    ))
                    .map_err(|_| INVALID)?;
                counts[idx] += 1;
            }
        }
        if !input.is_empty() {
            return Err(INVALID);
        }
        if counts.iter().sum::<usize>() == 0 {
            return Err("There are no saved records to recover.");
        }
        tx.commit().map_err(|_| DB)?;
        Ok(counts)
    }
}
// Publish only a complete, flushed snapshot. The destination is never opened
// for writing. A terminated process can leave an encrypted .partial file.
fn publish(path: &Path, write: impl FnOnce(&mut File) -> std::io::Result<()>) -> Result<()> {
    use windows::{
        Win32::Storage::FileSystem::{MOVEFILE_WRITE_THROUGH, MoveFileExW},
        core::HSTRING,
    };
    const ERR: &str = "Backup not saved. Choose a new name and check folder access and disk space.";
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| ERR)?
        .as_nanos();
    let temp = path.with_file_name(format!(".tugmaph-{}-{nonce}.partial", std::process::id()));
    if !tugmaph::local::allowed(&temp) {
        return Err(ERR);
    }
    let mut file = File::options()
        .read(true)
        .write(true)
        .share_mode(0)
        .create_new(true)
        .open(&temp)
        .map_err(|_| ERR)?;
    let result = write(&mut file);
    drop(file);
    let from = HSTRING::from(temp.as_os_str());
    let to = HSTRING::from(path.as_os_str());
    // SAFETY: both UTF-16 paths live through this call. Same directory,
    // no copy fallback and no MOVEFILE_REPLACE_EXISTING flag.
    if result.is_err() || unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }.is_err() {
        let _ = std::fs::remove_file(&temp);
        return Err(ERR);
    }
    Ok(())
}

fn unused(db: &Connection) -> Result<bool> {
    db.query_row("SELECT NOT EXISTS(SELECT 1 FROM sqlite_sequence) AND NOT EXISTS(SELECT 1 FROM applicants) AND NOT EXISTS(SELECT 1 FROM jobs)",[],|r|r.get(0)).map_err(|_|DB)
}
fn check_path(path: &Path) -> Result<()> {
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("tugmabak"))
        || !tugmaph::local::allowed(path)
    {
        return Err(FILE);
    }
    Ok(())
}
impl Backup {
    fn verify(encrypted: &[u8]) -> Result<Self> {
        let snapshot = protect(encrypted, false)
            .map_err(|_| "Cannot unlock backup. Use the original Windows account and computer.")?;
        let counts = Store::open(Path::new(":memory:"))?.import(&snapshot)?;
        Ok(Self { snapshot, counts })
    }
    pub fn read(path: &Path) -> Result<Self> {
        check_path(path)?;
        let f = File::open(path).map_err(|_| FILE)?;
        if !f.metadata().map_err(|_| FILE)?.is_file() {
            return Err(FILE);
        }
        let mut bytes = vec![];
        f.take(MAX as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| FILE)?;
        if bytes.len() > MAX {
            return Err(BIG);
        }
        let magic = if bytes.starts_with(LEGACY) {
            LEGACY
        } else {
            MAGIC
        };
        let mut body = bytes.strip_prefix(magic).ok_or(INVALID)?;
        if number(&mut body)? != body.len() as i64 || body.is_empty() {
            return Err(INVALID);
        }
        let verified = Self::verify(body)?;
        if !verified.snapshot.starts_with(magic) {
            return Err(INVALID);
        }
        Ok(verified)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protected_legacy_backup_defaults_to_an_empty_pool() {
        let (source, pages, profile) = super::super::tests::fixture();
        let mut snapshot = LEGACY.to_vec();
        for value in [1i64, 1, 0, 123456] {
            snapshot.extend(value.to_le_bytes());
        }
        for value in [
            serde_json::to_vec(&profile).unwrap(),
            serde_json::to_vec(&pages).unwrap(),
            source.bytes().to_vec(),
        ] {
            let blob = protect(&value, true).unwrap();
            snapshot.extend((blob.len() as i64).to_le_bytes());
            snapshot.extend(blob);
        }
        snapshot.extend([0; 40]);
        let payload = protect(&snapshot, true).unwrap();
        let mut bytes = LEGACY.to_vec();
        bytes.extend((payload.len() as i64).to_le_bytes());
        bytes.extend(payload);
        let dir = std::env::temp_dir().join(format!(
            "tugmaph-legacy-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("legacy.tugmabak");
        std::fs::write(&path, &bytes).unwrap();
        let backup = Backup::read(&path).unwrap();
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        db.restore(&backup).unwrap();
        let row = &db.list().unwrap()[0];
        assert!(!row.pooled);
        assert_eq!(db.load(row.key).unwrap().profile, profile);
        bytes[..MAGIC.len()].copy_from_slice(MAGIC);
        std::fs::write(&path, bytes).unwrap();
        assert!(Backup::read(&path).is_err());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn incomplete_and_competing_backup_writes_never_replace_a_file() {
        let dir = std::env::temp_dir().join(format!(
            "tugmaph-publish-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("New copy.tugmabak");
        assert!(
            publish(&path, |file| {
                file.write_all(b"incomplete")?;
                assert!(!path.exists());
                Err(std::io::Error::other("simulated write interruption"))
            })
            .is_err()
        );
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(
            publish(&path, |file| {
                std::fs::write(&path, b"first copy")?;
                file.write_all(b"late copy")
            })
            .is_err()
        );
        assert_eq!(std::fs::read(&path).unwrap(), b"first copy");
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn late_failure_rolls_back_and_new_data_blocks_restore() {
        let mut src = Store::open(Path::new(":memory:")).unwrap();
        let job = Opening {
            title: "Fictional role".into(),
            ..Default::default()
        };
        src.save_job(None, &job, false).unwrap();
        let mut snapshot = src.snapshot().unwrap();
        let mut db = Store::open(Path::new(":memory:")).unwrap();
        snapshot.push(0);
        assert!(db.import(&snapshot).is_err());
        assert!(db.unused().unwrap());
        snapshot.pop();
        let backup = Backup::verify(&protect(&snapshot, true).unwrap()).unwrap();
        db.save_job(None, &job, false).unwrap();
        assert_eq!(db.restore(&backup), Err(USED));
        assert_eq!(db.jobs().unwrap().len(), 1);
    }
}
