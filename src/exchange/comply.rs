use eframe::egui::*;
use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    path::{Component, Path, PathBuf, Prefix},
    process::{Command, Stdio},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows::{Win32::Storage::FileSystem::GetDriveTypeW, core::PCWSTR};

const MANUAL: &str = "Could not start a review. Open the saved DOCX manually in ComplyPH.";
const UNSUPPORTED: &str =
    "This version does not support direct review. Open the DOCX manually in ComplyPH.";
const CHANGED: &str = "The saved file changed or is unavailable. Check the file before opening it.";
const LOCAL: &str = "Choose a local copy on a fixed drive, or open the DOCX manually.";
type Result<T> = std::result::Result<T, &'static str>;

pub struct OfferExport {
    path: PathBuf,
    bytes: Vec<u8>,
    pending: Option<JoinHandle<Result<()>>>,
    message: Option<&'static str>,
}

impl OfferExport {
    pub(super) fn new(path: PathBuf, bytes: Vec<u8>) -> Self {
        Self {
            path,
            bytes,
            pending: None,
            message: None,
        }
    }

    pub fn show(&mut self, ctx: &Context) -> bool {
        if self.pending.as_ref().is_some_and(|job| job.is_finished()) {
            let job = self.pending.take().unwrap();
            self.message = Some(match job.join() {
                Ok(Ok(())) => "Review requested. Check ComplyPH for the document.",
                Ok(Err(e)) => e,
                Err(_) => MANUAL,
            });
        }
        let mut done = false;
        let frame = Frame::window(&ctx.style_of(Theme::Light))
            .fill(Color32::WHITE)
            .inner_margin(22)
            .corner_radius(12);
        let modal = Modal::new(Id::unique("offer-export")).frame(frame).show(ctx, |ui| {
            ui.set_width(405.);
            ui.style_mut().override_font_id = Some(crate::font(15., "regular"));
            ui.spacing_mut().item_spacing.y = 10.;
            ui.label(RichText::new("Offer DOCX saved").font(crate::font(20., "medium")).color(crate::INK));
            ui.label("This unencrypted file contains only the offer wording. Save the offer separately to keep it in TugmaPH.");
            if self.pending.is_some() {
                ui.label("Checking ComplyPH support…");
                ctx.request_repaint_after(Duration::from_millis(100));
            } else if let Some(message) = self.message {
                ui.label(message);
            } else {
                ui.label("Open it manually or choose a trusted ComplyPH.exe for a one-time review. ComplyPH will receive the file path. No status will be changed.");
                if ui.add_sized([180., 34.], Button::new(RichText::new("Open in ComplyPH").color(Color32::WHITE)).fill(crate::GREEN)).clicked()
                    && let Some(exe) = rfd::FileDialog::new()
                        .set_title("Select a trusted ComplyPH.exe to run")
                        .add_filter("ComplyPH", &["exe"])
                        .pick_file()
                {
                    let path = self.path.clone();
                    let bytes = self.bytes.clone();
                    self.pending = Some(thread::spawn(move || launch(&exe, &path, &bytes)));
                    ctx.request_repaint();
                }
            }
            if self.pending.is_none() {
                done = ui.add_sized([90., 32.], Button::new("Done")).clicked();
            }
        });
        done || (self.pending.is_none() && modal.should_close())
    }
}

pub(crate) fn fixed_disk(path: &Path) -> bool {
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = prefix.kind() else {
        return false;
    };
    let root = [drive as u16, 58, 92, 0];
    // SAFETY: root is a live, null-terminated UTF-16 drive root.
    path.is_absolute() && unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } == 3
}

fn checked(path: &Path) -> Result<(PathBuf, File)> {
    if !fixed_disk(path) {
        return Err(LOCAL);
    }
    let full = path.canonicalize().map_err(|_| LOCAL)?;
    if !fixed_disk(&full) || full.is_symlink() || !full.is_file() {
        return Err(LOCAL);
    }
    // Permit other readers, but deny writes and replacement during the probe.
    let file = OpenOptions::new()
        .read(true)
        .share_mode(1)
        .open(&full)
        .map_err(|_| LOCAL)?;
    Ok((full, file))
}

fn launch(exe: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    let (exe, _guard) = checked(exe)?;
    if !exe
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("ComplyPH.exe"))
    {
        return Err("Choose the ComplyPH.exe from your trusted installation.");
    }
    let (path, doc) = checked(path)?;
    if !path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("docx"))
    {
        return Err(CHANGED);
    }
    let mut on_disk = Vec::new();
    (&doc)
        .take(bytes.len() as u64 + 1)
        .read_to_end(&mut on_disk)
        .map_err(|_| CHANGED)?;
    if on_disk != bytes {
        return Err(CHANGED);
    }
    let command = || {
        let mut c = Command::new(&exe);
        c.current_dir(exe.parent().unwrap())
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x08000000);
        c
    };
    let mut probe = command()
        .arg("--supports-offer-review")
        .spawn()
        .map_err(|_| MANUAL)?;
    let start = Instant::now();
    loop {
        match probe.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) => return Err(UNSUPPORTED),
            Ok(None) if start.elapsed() < Duration::from_secs(5) => {
                thread::sleep(Duration::from_millis(40))
            }
            _ => {
                let _ = probe.kill();
                let _ = probe.wait();
                return Err(MANUAL);
            }
        }
    }
    // Only the explicit review command gets the saved path. No shell or private fields.
    command()
        .arg("--review-offer")
        .arg(&path)
        .spawn()
        .map_err(|_| MANUAL)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_network_and_unqualified_paths() {
        for path in [
            r"ComplyPH.exe",
            r"C:ComplyPH.exe",
            r"\\server\share\ComplyPH.exe",
            r"\\?\UNC\server\share\ComplyPH.exe",
        ] {
            assert!(!fixed_disk(Path::new(path)));
        }
    }

    #[test]
    #[ignore = "Builds a temporary Rust receiver stub to test Windows argument boundaries"]
    fn one_time_review_uses_only_the_confirmed_document() {
        use std::fs;
        let dir = std::env::temp_dir().join(format!(
            "TugmaPH sender {}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&dir).unwrap();
        let exe = dir.join("ComplyPH.exe");
        let stub = dir.join("receiver.rs");
        fs::write(
            &stub,
            r#"
            use std::{fs, path::Path};
            fn main() {
                let args:Vec<_>=std::env::args_os().skip(1).collect();
                if args.len()==1 && args[0]=="--supports-offer-review" {
                    fs::write("probed", []).unwrap();
                    std::process::exit(if Path::new("supported").exists(){0}else{2});
                }
                if args.len()==2 && args[0]=="--review-offer" && Path::new(&args[1]).is_absolute()
                    && args[1]==Path::new("Plan & terms (ñ).docx").canonicalize().unwrap()
                    && Path::new("probed").exists() {
                    fs::write("received", []).unwrap();
                } else {
                    fs::write("unexpected", []).unwrap();
                }
            }
        "#,
        )
        .unwrap();
        assert!(
            Command::new("rustc")
                .arg(&stub)
                .arg("-o")
                .arg(&exe)
                .status()
                .unwrap()
                .success()
        );
        let path = dir.join("Plan & terms (ñ).docx");
        let bytes = super::super::docx("Fictional offer wording").unwrap();
        fs::write(&path, &bytes).unwrap();
        assert_eq!(launch(&exe, &path, b"modified"), Err(CHANGED));
        assert!(!dir.join("probed").exists());
        assert_eq!(launch(&exe, &path, &bytes), Err(UNSUPPORTED));
        assert!(dir.join("probed").exists() && !dir.join("received").exists());
        fs::remove_file(dir.join("probed")).unwrap();
        fs::write(dir.join("supported"), []).unwrap();
        launch(&exe, &path, &bytes).unwrap();
        let started = Instant::now();
        while !dir.join("received").exists() && started.elapsed() < Duration::from_secs(5) {
            thread::sleep(Duration::from_millis(50));
        }
        assert!(dir.join("received").exists() && !dir.join("unexpected").exists());
        // Only the disposable test files created above belong to this run.
        for file in [
            "receiver.rs",
            "supported",
            "probed",
            "received",
            "Plan & terms (ñ).docx",
        ] {
            fs::remove_file(dir.join(file)).unwrap();
        }
        for _ in 0..40 {
            if fs::remove_file(&exe).is_ok() {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
        let symbols = exe.with_extension("pdb");
        if symbols.exists() {
            fs::remove_file(symbols).unwrap();
        }
        fs::remove_dir(dir).unwrap();
    }
}
