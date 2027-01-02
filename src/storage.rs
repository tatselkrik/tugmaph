use crate::parser::{
    PageData, Source,
    fields::{Field, phone_key, valid_email},
};
use rusqlite::{Connection, params};
mod backup;
mod duplicates;
pub use backup::Backup;
pub use duplicates::DuplicateReview;
mod hiring;
mod records;
pub use hiring::*;
pub use records::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use windows::Win32::{
    Foundation::{HLOCAL, LocalFree},
    Security::Cryptography::*,
};

const DB: &str = "Could not access local applicants. Check disk space and permissions, then retry.";
const LOCKED: &str =
    "Could not unlock applicant data. Use the original Windows account and computer.";
const CONFLICT: &str = "This profile changed in another window. Refresh Applicants and reopen it.";
type Result<T> = std::result::Result<T, &'static str>;

fn protect(input: &[u8], seal: bool) -> Result<Vec<u8>> {
    let data = CRYPT_INTEGER_BLOB {
        cbData: input.len().try_into().map_err(|_| DB)?,
        pbData: input.as_ptr().cast_mut(),
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // SAFETY: DPAPI borrows the immutable input for this call. Copy the
    // returned allocation before freeing it with its matching Windows API.
    unsafe {
        if seal {
            CryptProtectData(
                &data,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .map_err(|_| DB)?;
        } else {
            CryptUnprotectData(
                &data,
                None,
                None,
                None,
                None,
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
            .map_err(|_| LOCKED)?;
        }
        if out.pbData.is_null() {
            return Err(DB);
        }
        let bytes = std::slice::from_raw_parts_mut(out.pbData, out.cbData as usize);
        let result = bytes.to_vec();
        bytes.fill(0);
        let _ = LocalFree(Some(HLOCAL(out.pbData.cast())));
        Ok(result)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Key {
    pub id: i64,
    pub revision: i64,
}
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct Profile {
    pub values: [String; 9],
    pub ext: String,
}
impl Profile {
    pub fn from_fields(fields: &[Field], source: &Source) -> Self {
        Self {
            values: std::array::from_fn(|i| fields[i].value.trim().to_owned()),
            ext: source.ext.clone(),
        }
    }
    pub fn validate(&self) -> Result<()> {
        let [name, email, phone, ..] = &self.values;
        if name.trim().is_empty() || !name.contains(char::is_alphabetic) {
            return Err("Enter the applicant’s name before saving.");
        }
        if !email.is_empty() && !valid_email(email) {
            return Err("Check the email address or leave it blank.");
        }
        if !phone.is_empty() && phone_key(phone).is_none() {
            return Err(
                "Enter a complete Philippine mobile or landline number, or leave it blank.",
            );
        }
        if self.values.iter().map(String::len).sum::<usize>() > 200_000
            || self.values[..4]
                .iter()
                .any(|s| s.len() > 512 || s.contains(char::is_control))
        {
            return Err("Shorten the profile or remove line breaks in contact details.");
        }
        Ok(())
    }
}
pub struct Entry {
    pub key: Key,
    pub profile: Profile,
    pub archived: bool,
    pub pooled: bool,
    pub updated: String,
    pub archive_days: i64,
    search: String,
    phone: Option<String>,
}
impl Entry {
    pub fn matches(&self, query: &str) -> bool {
        self.matches_search(query, phone_key(query).as_deref())
    }
    pub fn matches_search(&self, query: &str, phone: Option<&str>) -> bool {
        phone.is_some() && phone == self.phone.as_deref()
            || query
                .split_whitespace()
                .all(|word| self.search.contains(word))
    }
}
pub struct Saved {
    pub profile: Profile,
    pub source: Source,
    pub pages: Vec<PageData>,
}
pub struct Store(Connection);
impl Store {
    pub fn local() -> Result<Self> {
        let dir =
            std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(DB)?).join("TugmaPH");
        let path = dir.join("applicants.sqlite3");
        if !tugmaph::local::allowed(&path) {
            return Err("TugmaPH needs a private folder on a local fixed drive for saved records.");
        }
        std::fs::create_dir_all(&dir).map_err(|_| DB)?;
        Self::open(&path)
    }
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path).map_err(|_| DB)?;
        db.busy_timeout(std::time::Duration::from_millis(800))
            .map_err(|_| DB)?;
        db.execute_batch(
            "PRAGMA secure_delete=ON; PRAGMA trusted_schema=OFF; PRAGMA foreign_keys=ON;",
        )
        .map_err(|_| DB)?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| DB)?;
        let version = tx
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .map_err(|_| DB)?;
        let scripts = [
            include_str!("storage/schema.sql"),
            include_str!("storage/hiring.sql"),
            include_str!("storage/checks.sql"),
            include_str!("storage/meetings.sql"),
            include_str!("storage/pool.sql"),
        ];
        if !(0..=scripts.len() as i64).contains(&version) {
            return Err("This database needs a newer version of TugmaPH.");
        }
        for script in &scripts[version as usize..] {
            tx.execute_batch(script).map_err(|_| DB)?;
        }
        tx.commit().map_err(|_| DB)?;
        Ok(Self(db))
    }
    // data_version changes for other connections, total_changes for our own.
    // Refresh the archive age when the date rolls over in the Philippines.
    pub fn directory_stamp(&self) -> Result<(i64, i64, String)> {
        self.0.query_row("SELECT data_version,total_changes(),date('now','+8 hours') FROM pragma_data_version",[],|row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(|_|DB)
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut stmt=self.0.prepare("SELECT id,revision,archived,date(updated,'unixepoch','+8 hours'),profile,pooled,
            CASE WHEN archived THEN max(0,cast(julianday(date('now','+8 hours'))-julianday(date(updated,'unixepoch','+8 hours')) AS integer)) ELSE 0 END
            FROM applicants ORDER BY updated DESC,id DESC").map_err(|_|DB)?;
        let mut rows = stmt.query([]).map_err(|_| DB)?;
        let mut entries = vec![];
        while let Some(row) = rows.next().map_err(|_| DB)? {
            let blob: Vec<u8> = row.get(4).map_err(|_| DB)?;
            let profile: Profile =
                serde_json::from_slice(&protect(&blob, false)?).map_err(|_| DB)?;
            let phone = phone_key(&profile.values[2]);
            let search = format!(
                "{}\n{}",
                profile.values.join("\n").to_lowercase(),
                phone.as_deref().unwrap_or_default()
            );
            entries.push(Entry {
                key: Key {
                    id: row.get(0).map_err(|_| DB)?,
                    revision: row.get(1).map_err(|_| DB)?,
                },
                archived: row.get(2).map_err(|_| DB)?,
                updated: row.get(3).map_err(|_| DB)?,
                pooled: row.get(5).map_err(|_| DB)?,
                archive_days: row.get(6).map_err(|_| DB)?,
                profile,
                phone,
                search,
            });
        }
        Ok(entries)
    }
    pub fn evidence(&self, key: Key) -> Result<Vec<PageData>> {
        let text: Vec<u8> = self
            .0
            .query_row(
                "SELECT evidence FROM applicants WHERE id=? AND revision=? AND archived=0",
                params![key.id, key.revision],
                |r| r.get(0),
            )
            .map_err(|_| CONFLICT)?;
        serde_json::from_slice(&protect(&text, false)?).map_err(|_| DB)
    }
    pub fn load(&self, key: Key) -> Result<Saved> {
        let (profile,text,bytes):(Vec<u8>,Vec<u8>,Vec<u8>)=self.0.query_row("SELECT profile,evidence,document FROM applicants WHERE id=? AND revision=? AND archived=0",params![key.id,key.revision],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(|_|CONFLICT)?;
        let profile: Profile =
            serde_json::from_slice(&protect(&profile, false)?).map_err(|_| DB)?;
        let mut pages: Vec<PageData> =
            serde_json::from_slice(&protect(&text, false)?).map_err(|_| DB)?;
        if pages.is_empty() {
            return Err(DB);
        }
        // Evidence retains reviewed lines and page order. Pixels are recreated on demand.
        for page in &mut pages {
            page.width = 0;
            page.height = 0;
        }
        let source =
            Source::from_saved(profile.ext.clone(), protect(&bytes, false)?).map_err(|_| DB)?;
        Ok(Saved {
            profile,
            source,
            pages,
        })
    }
    pub fn save(
        &mut self,
        key: Option<Key>,
        profile: &Profile,
        source: &Source,
        pages: &[PageData],
        pending: &mut Option<DuplicateReview>,
    ) -> Result<Key> {
        profile.validate()?;
        if source.example || source.ext != profile.ext || pages.is_empty() {
            return Err("Choose an applicant’s résumé to save a profile.");
        }
        let tx = self
            .0
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|_| DB)?;
        duplicates::check(&tx, key, profile, pending)?;
        let data = protect(&serde_json::to_vec(profile).map_err(|_| DB)?, true)?;
        let saved = if let Some(k) = key {
            let n=tx.execute("UPDATE applicants SET profile=?,revision=revision+1,updated=unixepoch() WHERE id=? AND revision=? AND archived=0",params![data,k.id,k.revision]).map_err(|_|DB)?;
            if n != 1 {
                return Err(CONFLICT);
            }
            Key {
                id: k.id,
                revision: k.revision + 1,
            }
        } else {
            let text = protect(&serde_json::to_vec(pages).map_err(|_| DB)?, true)?;
            let doc = protect(source.bytes(), true)?;
            tx.execute(
                "INSERT INTO applicants(profile,evidence,document) VALUES (?,?,?)",
                params![data, text, doc],
            )
            .map_err(|_| DB)?;
            Key {
                id: tx.last_insert_rowid(),
                revision: 1,
            }
        };
        tx.commit().map_err(|_| DB)?;
        Ok(saved)
    }
    // Membership is independent of the reviewed résumé and hiring history.
    pub fn set_pool(&self, key: Key, member: bool) -> Result<()> {
        let n = self.0.execute(
            "UPDATE applicants SET pooled=?1 WHERE id=?2 AND revision=?3 AND archived=0 AND pooled<>?1",
            params![member, key.id, key.revision],
        ).map_err(|_| DB)?;
        if n == 1 {
            Ok(())
        } else {
            Err("This applicant changed. Refresh and check the talent pool.")
        }
    }
    pub fn archive(&self, k: Key, archived: bool) -> Result<()> {
        let n=self.0.execute("UPDATE applicants SET archived=?1,pooled=0,revision=revision+1,updated=unixepoch() WHERE id=?2 AND revision=?3 AND archived<>?1",params![archived,k.id,k.revision]).map_err(|_|DB)?;
        if n == 1 { Ok(()) } else { Err(CONFLICT) }
    }
    pub fn remove(&self, k: Key) -> Result<()> {
        let n = self
            .0
            .execute(
                "DELETE FROM applicants WHERE id=? AND revision=? AND archived=1",
                params![k.id, k.revision],
            )
            .map_err(|_| DB)?;
        if n == 1 { Ok(()) } else { Err(CONFLICT) }
    }
}
pub const DUPLICATE: &str =
    "A saved profile has matching details. Check Applicants before saving separately.";
#[cfg(test)]
mod tests;
