use super::*;
use crate::{directory::Directory, resume::button, storage::Backup};
#[derive(Default)]
pub struct Recovery {
    pending: Option<Backup>,
    note: Option<Result<String, &'static str>>,
}
impl Recovery {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, dir: &mut Directory, busy: bool) {
        let p = ui.painter();
        let x = r.left();
        let y = r.top();
        let w = r.width();
        for (j, heading) in ["Résumé processing", "Workspace"].iter().enumerate() {
            let top = y + j as f32 * 192.;
            panel(p, area(x, top, w, 176.));
            strong(p, x + 24., top + 30., heading, 18., INK);
            for (i, (glyph, name, text, value)) in [
                [
                    (
                        Icon::Monitor,
                        "Offline parsing",
                        "Save reviewed profiles and résumés under your Windows account.",
                        "On",
                    ),
                    (
                        Icon::Cloud,
                        "Cloud assistance",
                        "Optional in a future version. No documents are sent.",
                        "Off",
                    ),
                ],
                [
                    (
                        Icon::File,
                        "Profile storage",
                        "Protected under the current Windows account",
                        "Local",
                    ),
                    (
                        Icon::Clock,
                        "Time zone",
                        "Philippine Standard Time",
                        "UTC+8",
                    ),
                ],
            ][j]
                .iter()
                .enumerate()
            {
                let cy = top + 84. + i as f32 * 58.;
                rule(p, x + 24., cy - 29., w - 48.);
                tile(
                    p,
                    x + 43.,
                    cy,
                    *glyph,
                    if *value == "Off" { BLUE } else { TEAL },
                );
                strong(p, x + 78., cy - 11., name, 15.5, INK);
                label(p, x + 78., cy + 12., text, 14., DIM);
                if *value == "Off" {
                    right(p, r.right() - 78., cy, value, 14., DIM);
                    fill(
                        p,
                        area(r.right() - 65., cy - 11., 40., 22.),
                        11,
                        c(0xb6c5c2),
                    );
                    dot(p, r.right() - 54., cy, 8., PAPER);
                } else {
                    right(p, r.right() - 25., cy, value, 14., GREEN);
                }
            }
        }
        let top = y + 384.;
        panel(p, area(x, top, w, 156.));
        strong(p, x + 24., top + 30., "Backup & recovery", 18., INK);
        label(
            p,
            x + 24.,
            top + 65.,
            "Includes archived records and saved résumés. Store in a private folder on this PC.",
            14.,
            BODY,
        );
        label(
            p,
            x + 24.,
            top + 88.,
            "Requires the original Windows account. Restore only into an unused workspace. Limit 128 MiB.",
            13.5,
            DIM,
        );
        if button(
            ui,
            area(r.right() - 320., top + 12., 142., 38.),
            "Check backup",
            false,
        ) {
            self.note = None;
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Verify a protected TugmaPH backup")
                .add_filter("TugmaPH backup", &["tugmabak"])
                .pick_file()
            {
                match Backup::read(&path) {
                    Ok(backup) => self.pending = Some(backup),
                    Err(e) => self.note = Some(Err(e)),
                }
            }
        }
        if button(
            ui,
            area(r.right() - 166., top + 12., 142., 38.),
            "Save backup",
            true,
        ) {
            self.note = None;
            if let Some(path) = rfd::FileDialog::new()
                .set_title("Save a protected copy of all saved records")
                .add_filter("TugmaPH backup", &["tugmabak"])
                .set_file_name("TugmaPH.tugmabak")
                .save_file()
            {
                self.note = Some(dir.store().and_then(|db| db.backup(&path)).map(|c| {
                    format!(
                        "Backup saved · {} applicants · {} jobs · {} applications",
                        c[0], c[1], c[2]
                    )
                }));
            }
        }
        let (message, tone) = match &self.note {
            Some(Ok(text)) => (text.as_str(), TEAL),
            Some(Err(e)) => (*e, GOLD),
            None => (
                "Backups keep separate copies, even after you delete a profile.",
                BLUE,
            ),
        };
        fill(p, area(x + 20., top + 106., w - 40., 34.), 8, tone.1);
        label(p, x + 32., top + 123., message, 13., tone.0);
        label(
            p,
            x,
            y + 562.,
            concat!(
                "TugmaPH   ·   v",
                env!("CARGO_PKG_VERSION"),
                "   ·   Local applicant directory"
            ),
            13.,
            DIM,
        );

        let updates = area(r.right() - 167., y + 544., 167., 36.);
        let link = shell::link(ui, updates, "updates", "Releases on GitHub");
        right(
            p,
            updates.right(),
            updates.center().y,
            "Releases on GitHub",
            13.5,
            GREEN,
        );
        if link
            .on_hover_text("Opens the release page in your browser. Downloads are manual.")
            .clicked()
        {
            ui.ctx().open_url(OpenUrl::new_tab(
                "https://github.com/tatselkrik/tugmaph/releases",
            ));
        }
        if let Some(backup) = &self.pending {
            let mut done = false;
            let modal=Modal::new(Id::unique("backup-check")).show(ui.ctx(), |ui| {
            ui.set_width(394.);
            ui.heading("Backup verified");
            ui.add_space(8.);
            let [profiles,jobs,apps,changes,records]=backup.counts;
            ui.label(format!("{profiles} applicants including archives · {jobs} jobs\n{apps} applications · {changes} stage entries\n{records} interviews and offers"));
            ui.add_space(10.);
            let ready=match dir.store().and_then(|db|db.unused()) {
              Ok(false)=>{ui.label("This workspace has been used. Existing records will stay as they are.");false},
              Err(e)=>{ui.label(e);false},
              Ok(true) if busy=>{ui.label("Finish open drafts and résumé tasks before restoring.");false},
              Ok(true)=>{ui.label("Restore these saved records into this empty workspace?");true},
            };
            ui.add_space(12.);
            ui.horizontal(|ui|{
                done=ui.add_sized([98.,36.],Button::new("Close")).clicked();
                if ready && ui.add_sized([155.,36.],Button::new(RichText::new("Restore backup").color(PAPER)).fill(GREEN)).clicked(){
                    self.note=Some(dir.store().and_then(|db|db.restore(backup)).map(|()|{
                        dir.refresh();
                        "Restored. Open Applicants to review the saved profiles.".to_owned()
                    }));
                    done=true;
                }
            });
        });
            if done || modal.should_close() {
                self.pending = None;
            }
        }
    }
}
