#![cfg_attr(not(any(test, debug_assertions)), windows_subsystem = "windows")]

mod directory;
mod hiring;
mod meetings;
mod overview;
mod reports;
mod storage;
use tugmaph::parser;
mod practice;
mod resume;
mod samples;
mod shell;
mod style;
#[cfg(test)]
mod ui_tests;
mod views;
use eframe::egui::*;
use style::*;

// Keep the original Windows application identity across display name changes.
const ID: &str = "io.github.tatselkrik.tugma";
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug, Hash)]
enum Page {
    #[default]
    Overview,
    Jobs,
    Applicants,
    Pipeline,
    Interviews,
    Parser,
    Reports,
    Settings,
}
use Page::*;
const PAGES: [Page; 8] = [
    Overview, Jobs, Applicants, Pipeline, Interviews, Parser, Reports, Settings,
];

impl Page {
    fn title(self) -> &'static str {
        match self {
            Overview => "Overview",
            Jobs => "Job openings",
            Applicants => "Applicants",
            Pipeline => "Pipeline",
            Interviews => "Interviews",
            Parser => "Résumé parser",
            Reports => "Reports",
            Settings => "Settings",
        }
    }
    fn glyph(self) -> Icon {
        match self {
            Overview => Icon::Grid,
            Jobs => Icon::Bag,
            Applicants => Icon::People,
            Pipeline => Icon::Flow,
            Interviews => Icon::Calendar,
            Parser => Icon::Scan,
            Reports => Icon::Chart,
            Settings => Icon::Sliders,
        }
    }
}

#[derive(Default)]
struct TugmaPh {
    page: Page,
    collapsed: bool,
    hidden: bool,
    review: resume::Review,
    directory: directory::Directory,
    hiring: hiring::Hiring,
    schedule: meetings::Schedule,
    reports: reports::Reports,
    recovery: views::Recovery,
    last_page: Option<Page>,
    previous: Option<Box<TugmaPh>>,
    practice_prompt: bool,
    practice_error: Option<&'static str>,
    confirm_exit: bool,
    closing: bool,
}

fn main() -> eframe::Result {
    let app = TugmaPh::default();
    let size = vec2(1280., 840.);
    #[cfg(feature = "preview")]
    let (app, size) = {
        let mut app = app;
        if let Ok(page) = std::env::var("TUGMAPH_VIEW") {
            app.page = PAGES
                .into_iter()
                .find(|p| p.title() == page)
                .unwrap_or_default();
        }
        if matches!(
            app.page,
            Parser | Applicants | Jobs | Pipeline | Overview | Interviews | Reports
        ) {
            app.review.preview(&mut app.directory, app.page);
            app.hiring.preview(
                &mut app.directory,
                std::env::var_os("TUGMAPH_SCREENING").is_some(),
            );
            app.schedule.preview(&mut app.directory);
            if let Ok(mode) = std::env::var("TUGMAPH_FORM") {
                match mode.as_str() {
                    "meeting" => app.schedule.start(),
                    "offer" => {
                        app.schedule.offers = true;
                        app.schedule.start()
                    }
                    "job" => app.hiring.start(Jobs),
                    "application" => app.hiring.start(Pipeline),
                    _ => {}
                }
            }
        }
        (
            app,
            if std::env::var_os("TUGMAPH_COMPACT").is_some() {
                vec2(860., 600.)
            } else {
                size
            },
        )
    };
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("TugmaPH  •  Applicant Tracking System")
            .with_app_id(ID)
            .with_icon(shell::app_icon())
            .with_drag_and_drop(false)
            .with_inner_size(size)
            .with_min_inner_size([820., 540.]),
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(
        ID,
        options,
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            cc.egui_ctx.set_theme(Theme::Light);
            Ok(Box::new(app))
        }),
    )
}

impl eframe::App for TugmaPh {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if !self.hidden && !ui.input(|i| i.key_pressed(Key::F9)) {
            self.review.poll(ui.ctx(), &mut self.directory);
        }
        self.draw(ui);
        self.handle_close(ui.ctx());
    }
}

impl TugmaPh {
    fn editing(&self, page: Page) -> bool {
        match page {
            Jobs | Pipeline => self.hiring.editing(page),
            Interviews => self.schedule.editing(),
            _ => false,
        }
    }

    fn handle_close(&mut self, ctx: &Context) {
        if self.closing {
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.confirm_exit = self.directory.practice
                || self.review.edited()
                || PAGES.iter().any(|p| self.editing(*p));
            if self.confirm_exit {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            }
        }
        if !self.confirm_exit {
            return;
        }
        let dialog = Modal::new(Id::unique("exit")).show(ctx, |ui| {
            ui.set_width(365.);
            ui.heading("Close TugmaPH?");
            ui.add_space(8.);
            ui.label(if self.directory.practice {
                "Closing discards every practice record and change."
            } else {
                "Unsaved changes in these screens will be lost."
            });
            for page in PAGES {
                if !self.hidden && (self.editing(page) || (page == Parser && self.review.edited()))
                {
                    ui.label(RichText::new(page.title()).strong().color(GREEN));
                }
            }
            ui.add_space(12.);
            ui.horizontal(|ui| {
                if ui.button("Keep working").clicked() {
                    self.confirm_exit = false;
                }
                if ui.button("Discard and exit").clicked() {
                    self.closing = true;
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            });
        });
        if dialog.should_close() {
            self.confirm_exit = false;
        }
    }

    fn draw(&mut self, ui: &mut Ui) {
        let bounds = ui.max_rect();
        if ui.input(|i| i.key_pressed(Key::F9)) {
            self.hidden = true;
        }
        if self.hidden {
            self.cover(ui, bounds);
            return;
        }
        ui.visuals_mut().selection.bg_fill = MINT;
        ui.visuals_mut().selection.stroke = Stroke::new(1., PINE);
        let compact = bounds.width() < 1040.;
        let side = if compact || self.collapsed { 72. } else { 216. };
        let available = bounds.width() - side;
        let pad = if available < 900. { 18. } else { 30. };
        let x = bounds.left() + side;
        let y = bounds.top();
        fill(ui.painter(), bounds, 0, BG);
        self.sidebar(ui, area(bounds.left(), y, side, bounds.height()));
        if self.last_page != Some(self.page) {
            if matches!(self.page, Jobs | Pipeline | Overview | Interviews) {
                self.hiring.refresh(&mut self.directory);
                self.schedule.refresh(&self.directory);
            }
            if self.page == Reports {
                self.reports.refresh(&mut self.directory);
            }
            self.last_page = Some(self.page);
        }
        self.topbar(ui, area(x, y, available, 62.), compact);
        if self.hidden {
            self.cover(ui, bounds);
            return;
        }

        let body = area(x, y + 62., available, bounds.height() - 62.);
        let mut content = ui.new_child(
            UiBuilder::new()
                .id_salt(("workspace", self.directory.practice))
                .max_rect(body)
                .layout(Layout::top_down(Align::Min)),
        );
        content.set_clip_rect(body);
        if available < 700. + 2. * pad {
            content.style_mut().spacing.scroll = eframe::egui::style::ScrollStyle::solid();
        }
        let current = self.page;
        ScrollArea::both()
            .id_salt(current)
            .auto_shrink([false, false])
            .show(&mut content, |ui| {
                let w = (available - 2. * pad).max(700.);
                let h = match current {
                    Overview => 770.,
                    Parser => 760.,
                    Applicants => 760.,
                    Pipeline | Jobs | Interviews | Reports => 760.,
                    Settings => 540.,
                };
                let (canvas, _) = ui.allocate_exact_size(vec2(w + 2. * pad, h), Sense::hover());
                let r = area(canvas.left() + pad, canvas.top(), w, h);
                self.heading(ui, r);
                let r = area(r.left(), r.top() + 104., r.width(), r.height() - 104.);
                match current {
                    Overview => self.dashboard(ui, r),
                    Jobs => {
                        if self.hiring.openings(ui, r, &mut self.directory) {
                            self.page = Pipeline;
                        }
                    }
                    Applicants => {
                        if let Some(key) = self.directory.show(ui, r, &self.review) {
                            self.page = Parser;
                            self.review.open(key);
                        }
                    }
                    Pipeline => {
                        if let Some((key, position)) =
                            self.hiring.pipeline(ui, r, &mut self.directory)
                        {
                            if self.review.busy() {
                                self.hiring.error = Some(
                                    "Finish the current résumé task before opening another source.",
                                );
                            } else {
                                self.hiring.error = None;
                                self.page = Parser;
                                self.review.open_at(key, position);
                            }
                        }
                    }
                    Interviews => self.schedule.show(ui, r, &mut self.directory, &self.hiring),
                    Reports => self.reports.show(ui, r, &mut self.directory),
                    Parser => {
                        if self.review.show(ui, r, &mut self.directory) {
                            self.page = Applicants;
                        }
                    }
                    Settings if self.directory.practice => self.practice_settings(ui, r),
                    Settings => {
                        let busy = self.review.busy()
                            || self.review.edited()
                            || PAGES.iter().any(|p| self.editing(*p));
                        self.recovery.show(ui, r, &mut self.directory, busy);
                    }
                }
            });
        if !self.confirm_exit {
            self.practice_dialog(ui.ctx());
        }
    }
}
