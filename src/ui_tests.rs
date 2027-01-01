use super::*;
#[test]
fn closing_from_another_page_keeps_open_forms() {
    let ctx = Context::default();
    let mut app = TugmaPh::default();
    app.hiring.start(Pipeline);
    app.hiring.start(Jobs);
    app.schedule.start();
    let mut input = RawInput::default();
    input
        .viewports
        .get_mut(&ViewportId::ROOT)
        .unwrap()
        .events
        .push(ViewportEvent::Close);
    let output = ctx.run_ui(input, |ui| app.handle_close(ui.ctx()));
    assert!(
        output.viewport_output[&ViewportId::ROOT]
            .commands
            .contains(&ViewportCommand::CancelClose)
    );
    assert!(app.confirm_exit);
    assert!(app.editing(Pipeline) && app.editing(Jobs) && app.editing(Interviews));
    assert_eq!(app.page, Overview);
}
#[test]
fn create_job_and_open_its_pipeline() {
    let size = vec2(1280., 840.);
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = TugmaPh {
        page: Jobs,
        ..Default::default()
    };
    let at = |app: &mut TugmaPh, x, y| click(&ctx, app, size, pos2(x, y));
    at(&mut app, 1150., 112.);
    at(&mut app, 402., 279.);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
        events: vec![Event::Text("Operations assistant".into())],
        ..Default::default()
    };
    let _ = ctx.run_ui(input, |ui| app.draw(ui));
    at(&mut app, 318., 684.);
    assert_eq!(app.hiring.jobs.len(), 1, "{:?}", app.hiring.error);
    assert_eq!(app.hiring.jobs[0].details.title, "Operations assistant");
    at(&mut app, 321., 399.);
    assert_eq!(app.page, Pipeline);
}

pub(super) fn press(ctx: &Context, app: &mut TugmaPh, size: Vec2, name: &str) {
    let frame = |app: &mut TugmaPh| {
        ctx.run_ui(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
                ..Default::default()
            },
            |ui| app.draw(ui),
        )
    };
    let _ = frame(app);
    let output = frame(app);
    let center = output
        .shapes
        .iter()
        .rev()
        .find_map(|s| {
            if let epaint::Shape::Text(t) = &s.shape
                && t.galley.text() == name
            {
                Some(t.visual_bounding_rect().center())
            } else {
                None
            }
        })
        .unwrap_or_else(|| panic!("missing {name}"));
    click(ctx, app, size, center);
}
pub(super) fn click(ctx: &Context, app: &mut TugmaPh, size: Vec2, pos: Pos2) {
    for pressed in [None, Some(true), Some(false)] {
        let mut events = vec![Event::PointerMoved(pos)];
        if let Some(pressed) = pressed {
            events.push(Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            });
        }
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let output = ctx.run_ui(input, |ui| app.draw(ui));
        assert!(!output.shapes.is_empty());
    }
}
#[test]
fn sidebar_navigates_at_both_widths() {
    for size in [vec2(1280., 840.), vec2(820., 540.)] {
        let ctx = Context::default();
        fonts(&ctx);
        let mut app = TugmaPh::default();
        for (y, target) in [
            (184., Jobs),
            (230., Applicants),
            (276., Pipeline),
            (322., Interviews),
            (420., Parser),
            (466., Reports),
            (512., Settings),
            (138., Overview),
        ] {
            click(&ctx, &mut app, size, pos2(35., y));
            assert_eq!(app.page, target);
        }
    }
}
#[test]
fn overview_links_and_collapse() {
    let size = vec2(1280., 840.);
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = TugmaPh::default();
    for (x, y, target) in [
        (1190., 114., Parser),
        (840., 322., Pipeline),
        (1200., 322., Jobs),
        (1200., 563., Applicants),
    ] {
        app.page = Overview;
        click(&ctx, &mut app, size, pos2(x, y));
        assert_eq!(app.page, target);
    }
    click(&ctx, &mut app, size, pos2(249., 30.));
    assert!(app.collapsed);
    click(&ctx, &mut app, size, pos2(105., 30.));
    assert!(!app.collapsed);
}

#[cfg(feature = "preview")]
mod render;
