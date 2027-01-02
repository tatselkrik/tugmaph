use super::*;

#[test]
fn filters_are_field_specific_and_combine_with_keyword_and_pool() {
    let mut dir = Directory::default();
    let source = parser::Source::from_saved("txt".into(), b"Fictional profile".to_vec()).unwrap();
    let pages = [parser::PageData {
        lines: vec!["Fictional profile".into()],
        ..Default::default()
    }];
    let mut profile = storage::Profile {
        values: [
            "Lia Luna",
            "lia@example.org",
            "09171234567",
            "Bacolod City",
            "Payroll assistant",
            "Computer science",
            "Excel\nReporting",
            "Hiligaynon",
            "Records management",
        ]
        .map(String::from),
        ext: "txt".into(),
    };
    let db = dir.store().unwrap();
    let first = db.save(None, &profile, &source, &pages, &mut None).unwrap();
    db.set_pool(first, true).unwrap();
    profile.values[0] = "Lia Ruiz".into();
    profile.values[1].clear();
    profile.values[2].clear();
    profile.values.swap(4, 6);
    let second = db.save(None, &profile, &source, &pages, &mut None).unwrap();
    dir.refresh();
    let search = &mut dir.search;
    search.query = "LIA   reporting".into();
    assert_eq!(search.results(&dir.rows, List::Active).len(), 2);
    search.fields = [
        "reporting EXCEL",
        "payroll",
        "CITY bacolod",
        "Science",
        "Hiligaynon",
        "Records",
    ]
    .map(String::from);
    let rows = search.results(&dir.rows, List::Active);
    assert_eq!(rows.len(), 1);
    assert_eq!(dir.rows[rows[0]].key, first);
    for i in 0..6 {
        let value = std::mem::replace(&mut search.fields[i], "Absent".into());
        assert!(search.results(&dir.rows, List::Active).is_empty());
        search.fields[i] = value;
    }
    search.clear();
    search.query = "+63 917 123 4567".into();
    assert_eq!(search.results(&dir.rows, List::Pool).len(), 1);
    search.clear();
    dir.selected = vec![second, first];
    dir.comparing = true;
    dir.store().unwrap().archive(first, true).unwrap();
    dir.refresh();
    assert_eq!(dir.selected, [second]);
    assert!(!dir.comparing);
    assert!(dir.search.results(&dir.rows, List::Pool).is_empty());
    assert_eq!(dir.search.results(&dir.rows, List::Archived).len(), 1);
}

#[test]
fn headless_filter_pool_compare_and_return_on_both_widths() {
    for (w, x) in [(1280., 246.), (820., 90.)] {
        let size = vec2(w, 840.);
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = TugmaPh::default();
        app.enter_practice().unwrap();
        app.page = Applicants;
        app.directory.refresh();
        let before: Vec<_> = app
            .directory
            .connection()
            .unwrap()
            .applications()
            .unwrap()
            .into_iter()
            .map(|a| (a.key, a.stage))
            .collect();
        let press = |app: &mut TugmaPh, name: &str| ui_tests::press(&ctx, app, size, name);
        let click =
            |app: &mut TugmaPh, left, top| ui_tests::click(&ctx, app, size, pos2(left, top));
        let right = if w > 1000. { 1250. } else { 802. };
        press(&mut app, "Filters");
        click(&mut app, x + 55., 327.);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events: vec![Event::Text("Scheduling".into())],
            ..Default::default()
        };
        let _ = ctx.run_ui(input, |ui| app.draw(ui));
        assert_eq!(app.directory.search.fields[0], "Scheduling");
        press(&mut app, "Hide filters");
        let filtered: Vec<_> = app
            .directory
            .search
            .results(&app.directory.rows, List::Active)
            .iter()
            .map(|&i| app.directory.rows[i].key)
            .collect();
        assert_eq!(filtered.len(), 3);
        for y in [375., 456.] {
            click(&mut app, right - 238., y);
        }
        click(&mut app, x + 155., 200.);
        assert_eq!(app.directory.list, List::Pool);
        for y in [456., 375.] {
            click(&mut app, x + 32., y);
        }
        assert_eq!(app.directory.selected, [filtered[1], filtered[0]]);
        press(&mut app, "Compare · 2");
        assert!(app.directory.comparing);
        press(&mut app, "Back to list");
        assert!(!app.directory.comparing);
        assert_eq!(app.directory.search.active(), 1);
        press(&mut app, "Reset");
        click(&mut app, right - 238., 375.);
        assert_eq!(app.directory.rows.iter().filter(|r| r.pooled).count(), 1);
        click(&mut app, x + 52., 200.);
        assert_eq!(app.directory.list, List::Active);
        press(&mut app, "Clear");
        for y in [375., 456., 537., 618.] {
            click(&mut app, x + 32., y);
        }
        assert_eq!(app.directory.selected.len(), 3);
        press(&mut app, "Compare · 3");
        let after: Vec<_> = app
            .directory
            .connection()
            .unwrap()
            .applications()
            .unwrap()
            .into_iter()
            .map(|a| (a.key, a.stage))
            .collect();
        assert_eq!(before, after);
        press(&mut app, "Open résumé");
        assert_eq!(app.page, Parser);
    }
}

#[test]
fn archive_windows_and_filter_cache_follow_changes() {
    let mut app = TugmaPh::default();
    app.enter_practice().unwrap();
    let dir = &mut app.directory;
    dir.refresh();
    let keys: Vec<_> = dir.rows.iter().take(6).map(|r| r.key).collect();
    for &key in &keys {
        dir.connection().unwrap().archive(key, true).unwrap();
    }
    dir.refresh();
    for (row, days) in dir
        .rows
        .iter_mut()
        .filter(|r| r.archived)
        .zip([89, 90, 179, 180, 364, 365])
    {
        assert_eq!(row.archive_days, 0);
        row.archive_days = days;
    }
    for (limit, count) in [(0, 6), (90, 5), (180, 3), (365, 1)] {
        dir.search.days = limit;
        assert_eq!(
            dir.results
                .get(&dir.search, &dir.rows, List::Archived)
                .len(),
            count
        );
        assert_eq!(
            dir.results.get(&dir.search, &dir.rows, List::Active).len(),
            4
        );
    }
    dir.search.clear();
    dir.list = List::Archived;
    assert_eq!(dir.results.get(&dir.search, &dir.rows, dir.list).len(), 6);
    let key = dir.rows.iter().find(|r| r.archived).unwrap().key;
    dir.change(key, false);
    assert_eq!(dir.results.get(&dir.search, &dir.rows, dir.list).len(), 5);
    assert_eq!(dir.rows.len(), 10);
}

#[test]
fn keyboard_search_privacy_and_zoom_preserve_the_workspace() {
    let ctx = Context::default();
    fonts(&ctx);
    let size = vec2(820., 540.);
    let mut app = TugmaPh::default();
    app.enter_practice().unwrap();
    app.page = Applicants;
    let frame = |app: &mut TugmaPh, events| {
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                events,
                ..Default::default()
            },
            |ui| app.draw(ui),
        )
    };
    let key = |key, modifiers| Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    };
    let _ = frame(&mut app, vec![]);
    let _ = frame(&mut app, vec![key(eframe::egui::Key::F, Modifiers::CTRL)]);
    let _ = frame(&mut app, vec![Event::Text("Mika".into())]);
    assert_eq!(app.directory.search.query, "Mika");
    for events in [
        vec![key(eframe::egui::Key::F9, Modifiers::NONE)],
        vec![Event::Text("hidden input".into())],
    ] {
        let output = frame(&mut app, events);
        assert!(app.hidden);
        let text: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                epaint::Shape::Text(t) => Some(t.galley.text()),
                _ => None,
            })
            .collect();
        assert!(text.contains(&"Workspace hidden"));
        assert!(
            text.iter()
                .all(|s| !s.contains("Mika") && !s.contains('@') && !s.contains("Applicants"))
        );
    }
    ui_tests::press(&ctx, &mut app, size, "Show workspace");
    assert!(!app.hidden);
    assert_eq!(app.directory.search.query, "Mika");
    assert_eq!(app.directory.rows.len(), 10);
    ui_tests::press(&ctx, &mut app, size, "Hide · F9");
    assert!(app.hidden);
    ui_tests::press(&ctx, &mut app, size, "Show workspace");
    for (name, next) in [("Zoom 100%", 1.1), ("Zoom 110%", 1.25), ("Zoom 125%", 1.)] {
        ui_tests::press(&ctx, &mut app, size, name);
        let _ = frame(&mut app, vec![]);
        assert_eq!(ctx.zoom_factor(), next);
    }
}

#[test]
fn another_connection_invalidates_a_warm_directory() {
    let root = std::env::temp_dir().join(format!(
        "tugmaph-refresh-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let path = root.join("fixture.sqlite3");
    let mut dir = Directory {
        db: Some(Store::open(&path).unwrap()),
        ..Default::default()
    };
    dir.refresh();
    let mut other = Store::open(&path).unwrap();
    let src = parser::Source::from_saved("txt".into(), b"Ana Luna".to_vec()).unwrap();
    let pages = [parser::PageData {
        lines: vec!["Ana Luna".into()],
        ..Default::default()
    }];
    let profile = storage::Profile::from_fields(&parser::fields::suggest(&pages), &src);
    let key = other.save(None, &profile, &src, &pages, &mut None).unwrap();
    dir.refresh();
    assert_eq!(dir.counts, [1, 0, 0]);
    other.set_pool(key, true).unwrap();
    dir.refresh();
    assert_eq!(dir.counts, [1, 1, 0]);
    other.archive(key, true).unwrap();
    dir.refresh();
    assert_eq!(dir.counts, [0, 0, 1]);
    drop(other);
    drop(dir);
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(root).unwrap();
}

#[test]
#[ignore = "Local synthetic load exercise with 10,000 Windows-protected profiles"]
fn large_directory_cache() {
    use std::time::Instant;
    let mut dir = Directory::default();
    dir.store().unwrap().add_fictional_profiles(10_000);
    let start = Instant::now();
    dir.refresh();
    let cold = start.elapsed();
    assert_eq!(dir.rows.len(), 10_000);
    let start = Instant::now();
    for _ in 0..20 {
        dir.refresh();
    }
    let warm = start.elapsed();
    dir.search.query = "applicant".into();
    dir.search.fields[0] = "scheduling".into();
    let start = Instant::now();
    let first = dir.results.get(&dir.search, &dir.rows, List::Active);
    let filter = start.elapsed();
    assert_eq!(first.len(), 1000);
    let start = Instant::now();
    for _ in 0..1000 {
        assert_eq!(
            std::hint::black_box(dir.results.get(&dir.search, &dir.rows, List::Active)).len(),
            1000
        );
    }
    let repeated = start.elapsed();
    dir.search.fields[0] = "inventory".into();
    assert_eq!(
        dir.results.get(&dir.search, &dir.rows, List::Active).len(),
        9000
    );
    eprintln!(
        "10k directory cold {cold:?}, 20 warm refreshes {warm:?}, first search {filter:?}, 1000 cached searches {repeated:?}"
    );
}
