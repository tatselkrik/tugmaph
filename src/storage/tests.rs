use super::*;
#[test]
fn protected_backup_round_trip_with_archives_history_and_conflicts() {
    let scratch = std::env::temp_dir().join(format!(
        "tugmaph-recovery-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&scratch).unwrap();
    let path = scratch.join("Résumé test.tugmabak");
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    assert!(db.backup(&path).is_err());
    assert!(!path.exists());
    let (source, pages, profile) = fixture();
    let k = db.save(None, &profile, &source, &pages, &mut None).unwrap();
    let job = Opening {
        title: "Finance".into(),
        requirements: "Payroll".into(),
        ..Default::default()
    };
    let j = db.save_job(None, &job, false).unwrap();
    let id = db.apply(j, k.id).unwrap();
    db.save_checks(
        db.applications().unwrap()[0].key,
        &Checks {
            profile_revision: 1,
            job_revision: 1,
            results: vec![2],
        },
    )
    .unwrap();
    db.move_stage(db.applications().unwrap()[0].key, 2).unwrap();
    let mut interview = Record {
        application: id,
        ..Default::default()
    };
    interview.data.date = "2028-01-20".into();
    interview.data.time = "10:00".into();
    db.save_record(&interview).unwrap();
    interview.offer = true;
    interview.data.terms = "Fictional terms".into();
    db.save_record(&interview).unwrap();
    let mut pending = None;
    assert_eq!(
        db.save(None, &profile, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
    let another = db
        .save(None, &profile, &source, &pages, &mut pending)
        .unwrap();
    let other = db.apply(j, another.id).unwrap();
    db.set_pool(another, true).unwrap();
    db.archive(k, true).unwrap();
    assert_eq!(db.backup(&path).unwrap(), [2, 1, 2, 3, 2]);
    let bytes = std::fs::read(&path).unwrap();
    assert!(
        !bytes
            .windows(source.bytes().len())
            .any(|s| s == source.bytes())
    );
    let backup = Backup::read(&path).unwrap();
    assert!(db.backup(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), bytes);
    assert!(db.restore(&backup).is_err());
    let db_path = scratch.join("fictional.sqlite3");
    let mut recovered = Store::open(&db_path).unwrap();
    assert!(recovered.unused().unwrap());
    recovered.restore(&backup).unwrap();
    drop(recovered);
    let recovered = Store::open(&db_path).unwrap();
    assert_eq!(recovered.jobs().unwrap()[0].details, job);
    assert_eq!(recovered.list().unwrap().len(), 2);
    assert!(
        recovered
            .list()
            .unwrap()
            .iter()
            .any(|r| r.key == another && r.pooled)
    );
    assert!(recovered.records().unwrap().is_empty());
    assert!(recovered.checks(other).unwrap().is_none());
    let archived = recovered
        .list()
        .unwrap()
        .into_iter()
        .find(|a| a.archived)
        .unwrap();
    recovered.archive(archived.key, false).unwrap();
    let key = recovered
        .list()
        .unwrap()
        .into_iter()
        .find(|a| a.key.id == k.id)
        .unwrap()
        .key;
    assert_eq!(recovered.load(key).unwrap().source.bytes(), source.bytes());
    assert_eq!(recovered.evidence(key).unwrap()[0].lines, pages[0].lines);
    assert_eq!(recovered.records().unwrap().len(), 2);
    assert_eq!(recovered.history(id).unwrap(), db.history(id).unwrap());
    assert_eq!(recovered.checks(id).unwrap().unwrap().results, [2]);
    drop(recovered);
    let mut changed = bytes.clone();
    *changed.last_mut().unwrap() ^= 1;
    for bad in [&bytes[..5], &bytes[..bytes.len() - 1], changed.as_slice()] {
        std::fs::write(&path, bad).unwrap();
        assert!(Backup::read(&path).is_err());
    }
    std::fs::remove_file(path).unwrap();
    std::fs::remove_file(db_path).unwrap();
    std::fs::remove_dir(scratch).unwrap();
}

#[test]
fn schedule_evaluate_and_record_offer() {
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    let (source, pages, profile) = fixture();
    let key = db.save(None, &profile, &source, &pages, &mut None).unwrap();
    let job = db
        .save_job(
            None,
            &Opening {
                title: "Accounting".into(),
                ..Default::default()
            },
            false,
        )
        .unwrap();
    let id = db.apply(job, key.id).unwrap();
    let mut r = Record {
        application: id,
        ..Default::default()
    };
    r.data.date = "2027-02-29".into();
    r.data.time = "12:15".into();
    assert!(db.save_record(&r).is_err());
    r.data.date = "2028-02-29".into();
    r.data.time = "24:00".into();
    assert!(db.save_record(&r).is_err());
    r.data.time = "13:30".into();
    db.save_record(&r).unwrap();
    assert!(db.save_record(&r).is_err());
    let mut edit = db.records().unwrap().remove(0);
    edit.data.state = 1;
    assert!(db.save_record(&edit).is_err());
    edit.data.notes = "Handled the sample ledger correctly.".into();
    db.save_record(&edit).unwrap();
    assert!(db.save_record(&edit).is_err());
    assert_eq!(db.records().unwrap()[0].data.notes, edit.data.notes);
    r.offer = true;
    assert!(db.save_record(&r).is_err());
    r.data.terms = "Fictional monthly terms".into();
    db.save_record(&r).unwrap();
    assert!(db.save_record(&r).is_err());
    let mut offer = db.records().unwrap().into_iter().find(|r| r.offer).unwrap();
    offer.data.state = 2;
    db.save_record(&offer).unwrap();
    assert_eq!(db.records().unwrap().len(), 2);
    assert_eq!(db.applications().unwrap()[0].stage, 0);
    db.move_stage(db.applications().unwrap()[0].key, 4).unwrap();
    assert_eq!(db.applications().unwrap()[0].stage, 4);
    let saved = db.records().unwrap().into_iter().find(|r| r.offer).unwrap();
    assert_eq!(saved.data.terms, offer.data.terms);
    assert_eq!(saved.data.notes, offer.data.notes);
    db.archive(key, true).unwrap();
    assert!(db.applications().unwrap().is_empty());
    assert!(db.records().unwrap().is_empty());
    db.remove(db.list().unwrap()[0].key).unwrap();
    assert_eq!(
        db.0.query_row("SELECT count(*) FROM records", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        0
    );
}
#[test]
fn review_is_human_recorded_versioned_and_never_moves_stages() {
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    let (source, pages, profile) = fixture();
    let key = db.save(None, &profile, &source, &pages, &mut None).unwrap();
    let opening = Opening {
        title: "Finance".into(),
        requirements: "Payroll\nReporting".into(),
        ..Default::default()
    };
    let job = db.save_job(None, &opening, false).unwrap();
    let id = db.apply(job, key.id).unwrap();
    let a = db.applications().unwrap()[0].key;
    assert!(db.checks(id).unwrap().is_none());
    let review = Checks {
        profile_revision: 1,
        job_revision: 1,
        results: vec![1, 2],
    };
    for results in [vec![], vec![1], vec![1, 1, 1], vec![0, 3]] {
        assert!(
            db.save_checks(
                a,
                &Checks {
                    results,
                    ..review.clone()
                }
            )
            .is_err()
        );
    }
    assert!(db.checks(id).unwrap().is_none());
    db.save_checks(a, &review).unwrap();
    db.set_pool(key, true).unwrap();
    assert_eq!(db.list().unwrap()[0].key, key);
    assert_eq!(db.checks(id).unwrap().unwrap().results, [1, 2]);
    assert!(db.save_checks(a, &review).is_err());
    assert_eq!(db.history(id).unwrap().len(), 1);
    let a = db.applications().unwrap().remove(0);
    assert_eq!(a.stage, 0);
    db.save(Some(key), &profile, &source, &pages, &mut None)
        .unwrap();
    assert!(db.save_checks(a.key, &review).is_err());
}

#[test]
fn migrate_v1_and_manage_applications() {
    let path = std::env::temp_dir().join(format!(
        "tugmaph-v1-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut old = Store(Connection::open(&path).unwrap());
    old.0.execute_batch(include_str!("schema.sql")).unwrap();
    let (source, pages, profile) = fixture();
    let key = old
        .save(None, &profile, &source, &pages, &mut None)
        .unwrap();
    drop(old);
    let mut db = Store::open(&path).unwrap();
    assert_eq!(db.load(key).unwrap().profile, profile);
    assert!(db.save_job(None, &Opening::default(), false).is_err());
    let mut job = Opening {
        title: "Retail assistant".into(),
        location: "Iloilo".into(),
        ..Default::default()
    };
    let first = db.save_job(None, &job, false).unwrap();
    let k = db.jobs().unwrap()[0].key;
    let a = db.apply(first, key.id).unwrap();
    assert!(db.apply(first, key.id).is_err());
    job.title = "Payroll clerk".into();
    let second = db.save_job(None, &job, false).unwrap();
    db.apply(second, key.id).unwrap();
    let app = db
        .applications()
        .unwrap()
        .into_iter()
        .find(|v| v.key.id == a)
        .unwrap();
    db.move_stage(app.key, 1).unwrap();
    assert!(db.move_stage(app.key, 2).is_err());
    assert_eq!(
        db.history(a)
            .unwrap()
            .iter()
            .map(|x| x.1)
            .collect::<Vec<_>>(),
        [1, 0]
    );
    db.save_job(Some(k), &job, true).unwrap();
    assert!(db.save_job(Some(k), &job, false).is_err());
    assert!(db.move_stage(Key { id: a, revision: 2 }, 4).is_err());
    db.archive(key, true).unwrap();
    assert!(db.applications().unwrap().is_empty());
    db.archive(db.list().unwrap()[0].key, false).unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    assert_eq!(db.applications().unwrap().len(), 2);
    assert_eq!(db.history(a).unwrap().len(), 2);
    db.archive(db.list().unwrap()[0].key, true).unwrap();
    db.remove(db.list().unwrap()[0].key).unwrap();
    assert!(db.history(a).unwrap().is_empty());
    assert!(db.applications().unwrap().is_empty());
    assert_eq!(db.jobs().unwrap().len(), 2);
    db.0.execute_batch("PRAGMA user_version=999;").unwrap();
    drop(db);
    assert!(Store::open(&path).is_err());
    std::fs::remove_file(path).unwrap();
}
use crate::parser::fields::suggest;
pub(super) fn fixture() -> (Source, Vec<PageData>, Profile) {
    let text = "Luz Gomez\nluz@example.org\n09171234567\nIloilo City\nSkills\nPayroll";
    let source = Source::from_saved("txt".into(), text.as_bytes().to_vec()).unwrap();
    let pages = vec![PageData {
        lines: text.lines().map(String::from).collect(),
        ..Default::default()
    }];
    let profile = Profile::from_fields(&suggest(&pages), &source);
    (source, pages, profile)
}
#[test]
fn database_restart_search_edit_archive_restore_and_removal() {
    let (source, pages, mut profile) = fixture();
    let dir = std::env::temp_dir().join(format!(
        "tugmaph-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("fictional.sqlite3");
    let key = Store::open(&path)
        .unwrap()
        .save(None, &profile, &source, &pages, &mut None)
        .unwrap();
    let raw = std::fs::read(&path).unwrap();
    assert!(!raw.windows(9).any(|w| w == b"Luz Gomez"));
    let mut db = Store::open(&path).unwrap();
    let list = db.list().unwrap();
    assert_eq!(list.len(), 1);
    assert!(list[0].matches("gomez payroll"));
    assert!(list[0].matches("+63 917-123-4567"));
    assert!(!list[0].matches("gomez cebu"));
    let item = db.load(key).unwrap();
    assert_eq!(item.source.bytes(), source.bytes());
    assert_eq!(item.pages[0].lines, pages[0].lines);
    assert_eq!(item.profile, profile);
    profile.values[3] = "Cebu City".into();
    let edited = db
        .save(Some(key), &profile, &source, &pages, &mut None)
        .unwrap();
    assert_eq!(db.load(edited).unwrap().profile, profile);
    assert_eq!(
        db.save(Some(key), &profile, &source, &pages, &mut None),
        Err(CONFLICT)
    );
    assert!(db.remove(edited).is_err());
    db.archive(edited, true).unwrap();
    let archived = db.list().unwrap().remove(0);
    assert!(archived.archived);
    db.archive(archived.key, false).unwrap();
    let active = db.list().unwrap().remove(0);
    assert!(!active.archived);
    db.archive(active.key, true).unwrap();
    db.remove(db.list().unwrap()[0].key).unwrap();
    drop(db);
    assert!(Store::open(&path).unwrap().list().unwrap().is_empty());
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}
#[test]
fn invalid_input_duplicate_contacts_and_atomic_failure() {
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    let (source, pages, mut profile) = fixture();
    assert!(
        db.save(None, &profile, &Source::example(), &pages, &mut None)
            .is_err()
    );
    db.save(None, &profile, &source, &pages, &mut None).unwrap();
    profile.values[1].clear();
    profile.values[2] = "+63 917 123 4567".into();
    let mut pending = None;
    assert_eq!(
        db.save(None, &profile, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
    db.save(None, &profile, &source, &pages, &mut pending)
        .unwrap();
    for (i, bad) in [(2, "0"), (1, "abc@."), (0, "   ")] {
        let mut p = profile.clone();
        p.values[i] = bad.into();
        assert!(db.save(None, &p, &source, &pages, &mut pending).is_err());
    }
    assert_eq!(db.list().unwrap().len(), 2);
    db.0.execute_batch("PRAGMA query_only=ON").unwrap();
    assert!(
        db.save(None, &profile, &source, &pages, &mut pending)
            .is_err()
    );
    db.0.execute_batch("PRAGMA query_only=OFF").unwrap();
    assert_eq!(db.list().unwrap().len(), 2);
    db.0.execute_batch("UPDATE applicants SET profile=x'ffff'")
        .unwrap();
    assert!(db.list().is_err());
}

#[test]
fn duplicate_approval_tracks_edits_archives_and_every_matching_record() {
    let mut db = Store::open(Path::new(":memory:")).unwrap();
    let (source, pages, mut a) = fixture();
    let first = db.save(None, &a, &source, &pages, &mut None).unwrap();
    let mut b = a.clone();
    b.values[0] = "Maria Ruiz".into();
    b.values[1] = "maria@example.org".into();
    b.values[2].clear();
    let second = db.save(None, &b, &source, &pages, &mut None).unwrap();
    a.values[1] = "MARIA@example.org".into();
    a.values[2] = "+63 917 123 4567".into();
    let mut pending = None;
    assert_eq!(
        db.save(None, &a, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
    let matches = &pending.as_ref().unwrap().matches;
    assert_eq!(matches.len(), 2);
    assert_eq!(matches[0].reasons, ["Phone"]);
    assert_eq!(matches[1].reasons, ["Email"]);
    db.archive(first, true).unwrap();
    assert_eq!(
        db.save(None, &a, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
    assert!(pending.as_ref().unwrap().matches[1].archived);
    assert!(pending.as_ref().unwrap().changed);
    a.values[3] = "Cebu City".into();
    assert_eq!(
        db.save(None, &a, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
    assert_eq!(
        db.save(Some(second), &a, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
    assert_eq!(pending.as_ref().unwrap().matches.len(), 1);
    assert_eq!(db.list().unwrap().len(), 2);
    let updated = db
        .save(Some(second), &a, &source, &pages, &mut pending)
        .unwrap();
    assert!(pending.is_none());
    assert_eq!(updated.id, second.id);
    assert_eq!(db.list().unwrap().len(), 2);
    assert_eq!(db.load(updated).unwrap().profile, a);
    assert_eq!(
        db.save(None, &a, &source, &pages, &mut pending),
        Err(DUPLICATE)
    );
}

#[test]
fn migrate_v4_pool_membership_is_durable_and_independent() {
    let path = std::env::temp_dir().join(format!(
        "tugmaph-pool-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let mut old = Store(Connection::open(&path).unwrap());
    for sql in [
        include_str!("schema.sql"),
        include_str!("hiring.sql"),
        include_str!("checks.sql"),
        include_str!("meetings.sql"),
    ] {
        old.0.execute_batch(sql).unwrap();
    }
    let (source, pages, mut profile) = fixture();
    let key = old
        .save(None, &profile, &source, &pages, &mut None)
        .unwrap();
    drop(old);
    let mut db = Store::open(&path).unwrap();
    assert!(!db.list().unwrap()[0].pooled);
    db.set_pool(key, true).unwrap();
    assert!(db.set_pool(key, true).is_err());
    profile.values[6].push_str("\nScheduling");
    let edited = db
        .save(Some(key), &profile, &source, &pages, &mut None)
        .unwrap();
    assert!(db.set_pool(key, false).is_err());
    drop(db);
    let db = Store::open(&path).unwrap();
    assert!(db.list().unwrap()[0].pooled);
    assert_eq!(db.load(edited).unwrap().profile, profile);
    db.archive(edited, true).unwrap();
    let archived = &db.list().unwrap()[0];
    assert!(archived.archived && !archived.pooled);
    assert!(db.set_pool(archived.key, true).is_err());
    db.archive(archived.key, false).unwrap();
    let active = &db.list().unwrap()[0];
    assert!(!active.archived && !active.pooled);
    db.set_pool(active.key, true).unwrap();
    db.set_pool(active.key, false).unwrap();
    assert_eq!(db.load(active.key).unwrap().source.bytes(), source.bytes());
    drop(db);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn interrupted_archive_rolls_back_on_restart() {
    use std::os::windows::process::CommandExt;
    const VAR: &str = "TUGMAPH_SYNTHETIC_RESTART";
    let child = std::env::var(VAR).ok();
    let nonce = child
        .as_ref()
        .map(|v| v.parse::<u128>().unwrap())
        .unwrap_or_else(|| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        });
    let root = std::env::temp_dir().join(format!("tugmaph-restart-{nonce}"));
    let path = root.join("fictional.sqlite3");
    if child.is_some() {
        std::fs::create_dir(&root).unwrap();
        let mut db = Store::open(&path).unwrap();
        let (source, pages, profile) = fixture();
        let key = db.save(None, &profile, &source, &pages, &mut None).unwrap();
        db.set_pool(key, true).unwrap();
        db.0.execute_batch(
            "PRAGMA synchronous=FULL; BEGIN IMMEDIATE; UPDATE applicants SET archived=1,pooled=0;",
        )
        .unwrap();
        db.0.cache_flush().unwrap();
        assert!(db.list().unwrap()[0].archived);
        // Simulate termination without running transaction or connection destructors.
        std::process::exit(73);
    }
    let result = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "storage::tests::interrupted_archive_rolls_back_on_restart",
        ])
        .env(VAR, nonce.to_string())
        .creation_flags(0x08000000)
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(73));
    let db = Store::open(&path).unwrap();
    let rows = db.list().unwrap();
    assert_eq!(rows.len(), 1);
    assert!(!rows[0].archived && rows[0].pooled);
    assert_eq!(db.load(rows[0].key).unwrap().profile, fixture().2);
    assert_eq!(
        db.0.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    drop(db);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[cfg(test)]
impl Store {
    pub(crate) fn add_fictional_profiles(&mut self, count: usize) {
        let (source, pages, mut profile) = fixture();
        let document = protect(source.bytes(), true).unwrap();
        let evidence = protect(&serde_json::to_vec(&pages).unwrap(), true).unwrap();
        let tx = self.0.transaction().unwrap();
        {
            let mut insert = tx
                .prepare("INSERT INTO applicants(profile,evidence,document) VALUES(?,?,?)")
                .unwrap();
            for index in 0..count {
                profile.values[0] = format!("Fictional Applicant {index}");
                profile.values[1] = format!("profile{index}@example.org");
                profile.values[2].clear();
                profile.values[6] = if index % 10 == 0 {
                    "Scheduling and records"
                } else {
                    "Inventory"
                }
                .into();
                let data = protect(&serde_json::to_vec(&profile).unwrap(), true).unwrap();
                insert.execute(params![data, evidence, document]).unwrap();
            }
        }
        tx.commit().unwrap();
    }
}
