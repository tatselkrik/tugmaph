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
    assert_eq!(rows[0].key, first);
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
            .map(|a| a.key)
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
