//! Optional release notifications. No access to the directory or résumés.
use super::*;
use std::{
    path::PathBuf,
    thread::JoinHandle,
    time::{Duration, Instant},
};
use windows::Storage::Streams::{DataReader, InputStreamOptions};
use windows::{
    Foundation::Uri,
    Web::Http::{
        Filters::{HttpBaseProtocolFilter, HttpCookieUsageBehavior},
        HttpClient, HttpCompletionOption,
    },
    Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
    core::Result as WinResult,
};

const RELEASES: &str = "https://github.com/tatselkrik/tugmaph/releases";
const ENDPOINT: &str = "https://api.github.com/repos/tatselkrik/tugmaph/releases?per_page=10";
type Version = [u32; 3];

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

fn version(tag: &str) -> Option<Version> {
    let [a, b, c]: [&str; 3] = tag.split('.').collect::<Vec<_>>().try_into().ok()?;
    if [a, b, c].iter().any(|s| {
        s.len() > 9 || (s.len() > 1 && s.starts_with('0')) || !s.bytes().all(|b| b.is_ascii_digit())
    }) {
        return None;
    }
    Some([a.parse().ok()?, b.parse().ok()?, c.parse().ok()?])
}
fn latest(json: &str, preview: bool) -> Option<Version> {
    let releases: Vec<Release> = serde_json::from_str(json).ok()?;
    releases
        .iter()
        .filter(|r| !r.draft && (preview || !r.prerelease))
        .filter_map(|r| version(r.tag_name.strip_prefix('v')?))
        .max()
}
const LIMIT: usize = 1_000_000;
const TIMEOUT: Duration = Duration::from_secs(12);

fn read_limited(mut read: impl FnMut(&mut [u8]) -> Option<usize>) -> Option<String> {
    let mut buf = [0u8; 8192];
    let mut bytes = Vec::new();
    loop {
        let n = read(&mut buf)?;
        if n == 0 {
            return String::from_utf8(bytes).ok();
        }
        if n > buf.len() || bytes.len() + n > LIMIT {
            return None;
        }
        bytes.extend_from_slice(&buf[..n]);
    }
}

// One deadline for headers and all chunks. Cancel the outstanding WinRT
// operation on timeout so a disconnected PC can retry without restarting.
fn await_ready(
    deadline: Instant,
    mut running: impl FnMut() -> Option<bool>,
    cancel: impl FnOnce(),
) -> Option<()> {
    while running()? {
        if Instant::now() >= deadline {
            cancel();
            return None;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Some(())
}
fn client_and_url() -> WinResult<(HttpClient, Uri)> {
    let filter = HttpBaseProtocolFilter::new()?;
    filter.SetAllowAutoRedirect(false)?;
    filter.SetAllowUI(false)?;
    filter.SetCookieUsageBehavior(HttpCookieUsageBehavior::NoCookies)?;
    let client = HttpClient::Create(&filter)?;
    client
        .DefaultRequestHeaders()?
        .TryAppendWithoutValidation(&"User-Agent".into(), &"TugmaPH-ReleaseCheck".into())?;
    let url = Uri::CreateUri(&ENDPOINT.into())?;
    Ok((client, url))
}
fn read_public_versions() -> Option<String> {
    let deadline = Instant::now() + TIMEOUT;
    macro_rules! wait {
        ($request:expr) => {{
            let op = $request.ok()?;
            // WinRT AsyncStatus::Started is zero.
            await_ready(
                deadline,
                || Some(op.Status().ok()?.0 == 0),
                || {
                    let _ = op.Cancel();
                },
            )?;
            op.GetResults().ok()?
        }};
    }
    let (client, url) = client_and_url().ok()?;
    let response =
        wait!(client.GetWithOptionAsync(&url, HttpCompletionOption::ResponseHeadersRead));
    if !response.IsSuccessStatusCode().ok()? {
        return None;
    }
    let content = response.Content().ok()?;
    let stream = wait!(content.ReadAsInputStreamAsync());
    let reader = DataReader::CreateDataReader(&stream).ok()?;
    reader
        .SetInputStreamOptions(InputStreamOptions::Partial)
        .ok()?;
    read_limited(|buf| {
        if Instant::now() >= deadline {
            return None;
        }
        let n = wait!(reader.LoadAsync(buf.len() as u32)) as usize;
        if n > 0 {
            reader.ReadBytes(buf.get_mut(..n)?).ok()?;
        }
        Some(n)
    })
}
fn check() -> Option<Version> {
    // SAFETY: only invoked on a fresh dedicated thread. Balance successful initialization.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.ok()?;
    let result = read_public_versions();
    unsafe { RoUninitialize() };
    latest(&result?, env!("CARGO_PKG_VERSION_MAJOR") == "0")
}

#[derive(Default)]
pub struct Updates {
    started: bool,
    enabled: bool,
    pending: Option<JoinHandle<Option<Version>>>,
    newer: bool,
    status: String,
    warning: bool,
    focus: bool,
}
fn preference() -> Option<PathBuf> {
    if cfg!(any(test, feature = "preview")) {
        return None;
    }
    let parent = PathBuf::from(std::env::var_os("LOCALAPPDATA")?);
    parent
        .is_absolute()
        .then(|| parent.join("TugmaPH").join("release-check.txt"))
}
fn opted_in(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut buf = [0; 14];
    std::fs::File::open(path)
        .and_then(|mut f| {
            f.read_exact(&mut buf)?;
            f.metadata()
        })
        .is_ok_and(|info| info.len() == 14 && &buf == b"check-on-start")
}
fn set(path: &std::path::Path, enabled: bool) -> std::io::Result<()> {
    use std::io::Write;
    if enabled {
        std::fs::create_dir_all(path.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
        std::fs::File::create_new(path)?.write_all(b"check-on-start")
    } else if opted_in(path) {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}
impl Updates {
    pub fn checking(&self) -> bool {
        self.pending.is_some()
    }
    pub fn available(&self) -> bool {
        self.newer
    }
    pub fn focus(&mut self) {
        self.focus = true;
    }
    fn finish(&mut self, result: Option<Version>) {
        self.warning = result.is_none();
        self.newer = result.is_some_and(|v| Some(v) > version(env!("CARGO_PKG_VERSION")));
        self.status = match result {
            Some([major, minor, patch]) if self.newer => {
                format!("v{major}.{minor}.{patch} available on GitHub")
            }
            Some(_) => "No newer version found.".into(),
            None => "GitHub unavailable. Try again later.".into(),
        };
    }
    fn start(&mut self) {
        if self.pending.is_none() {
            self.warning = false;
            self.status = "Checking public releases…".into();
            self.pending = std::thread::Builder::new().spawn(check).ok();
            if self.pending.is_none() {
                self.finish(None);
            }
        }
    }
    pub fn poll(&mut self, ctx: &Context) {
        if !self.started {
            self.started = true;
            self.enabled = preference().is_some_and(|path| opted_in(&path));
            if self.enabled {
                self.start();
            }
        }
        if let Some(job) = &self.pending {
            if job.is_finished() {
                let result = self.pending.take().unwrap().join().ok().flatten();
                self.finish(result);
            } else {
                ctx.request_repaint_after(Duration::from_millis(300));
            }
        }
    }
    pub fn show(&mut self, ui: &mut Ui, r: Rect) {
        let (x, y) = (r.left(), r.top() + 368.);
        let bounds = area(x, y, r.width(), 144.);
        if std::mem::take(&mut self.focus) {
            ui.scroll_to_rect(bounds, Some(Align::Center));
        }
        let p = ui.painter();
        panel(p, bounds);
        strong(
            p,
            x + 24.,
            y + 28.,
            concat!("Updates   ·   v", env!("CARGO_PKG_VERSION")),
            17.,
            INK,
        );
        label(
            p,
            x + 24.,
            y + 61.,
            "Checks contact GitHub for public versions. You control downloads and installation.",
            13.5,
            DIM,
        );
        let tone = if self.warning {
            GOLD
        } else if self.newer {
            TEAL
        } else {
            BLUE
        };
        fill(p, area(x + 20., y + 86., r.width() - 40., 40.), 8, tone.1);
        let mut options = resume::pane(ui, area(x + 32., y + 96., r.width() - 64., 28.));
        let mut enabled = self.enabled;
        options.horizontal(|ui| {
            if ui
                .checkbox(
                    &mut enabled,
                    RichText::new("Check on startup")
                        .font(font(14., "medium"))
                        .color(INK),
                )
                .changed()
            {
                if preference().is_some_and(|p| set(&p, enabled).is_ok()) {
                    self.enabled = enabled;
                    if self.pending.is_none() && !self.newer {
                        self.warning = false;
                        self.status.clear();
                    }
                } else {
                    self.status = "Could not change this setting.".into();
                    self.warning = true;
                }
            }
            ui.add_space(12.);
            ui.label(
                RichText::new(if self.status.is_empty() {
                    if self.enabled {
                        "Automatic checks on"
                    } else {
                        "Automatic checks off"
                    }
                } else {
                    &self.status
                })
                .font(font(13.5, "medium"))
                .color(tone.0),
            );
        });
        if self.pending.is_some() {
            mid(
                ui.painter(),
                r.right() - 255.,
                y + 28.,
                "Checking…",
                13.,
                DIM,
            );
        } else if resume::button(
            ui,
            area(r.right() - 315., y + 10., 120., 36.),
            "Check now",
            false,
        ) {
            self.start();
            ui.ctx().request_repaint();
        }
        if resume::button(
            ui,
            area(r.right() - 184., y + 10., 160., 36.),
            "View on GitHub",
            true,
        ) {
            ui.ctx().open_url(OpenUrl::new_tab(RELEASES));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_reads_and_timeout_cancel() {
        use std::io::Read;
        for size in [1, 8192, LIMIT, LIMIT + 1] {
            let data = vec![b'a'; size];
            let mut input = data.as_slice();
            let result = read_limited(|buf| input.read(buf).ok());
            assert_eq!(result.map(|s| s.len()), (size <= LIMIT).then_some(size));
        }
        assert!(read_limited(|_| None).is_none());
        let mut cancelled = false;
        assert!(await_ready(Instant::now(), || Some(true), || cancelled = true).is_none());
        assert!(cancelled);
        assert!(await_ready(Instant::now(), || Some(false), || panic!("completed")).is_some());
    }
    #[test]
    fn failure_clears_old_alert_and_retry_recovers() {
        let mut state = Updates::default();
        state.finish(Some([9, 1, 0]));
        assert!(state.available());
        state.finish(None);
        assert!(state.warning && !state.available() && state.status.contains("unavailable"));
        state.finish(version(env!("CARGO_PKG_VERSION")));
        assert!(!state.warning && !state.available());
        state.finish(Some([9, 1, 0]));
        assert!(state.available() && state.status.contains("9.1.0"));
    }
    #[test]
    fn public_release_endpoint_when_requested() {
        if std::env::var("TUGMAPH_TEST_RELEASE_CHECK").as_deref() != Ok("1") {
            return;
        }
        let result = std::thread::spawn(check).join().unwrap();
        assert!(
            result >= Some([0, 2, 0]),
            "No published TugmaPH version was returned"
        );
        println!("Version received: {result:?}");
    }
    #[test]
    fn private_by_default_and_explicit_opt_in() {
        let mut state = Updates::default();
        state.poll(&Context::default());
        assert!(!state.enabled && state.pending.is_none());
        let path = std::env::temp_dir().join(format!(
            "fictional-updates-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert!(!opted_in(&path));
        set(&path, true).unwrap();
        assert!(opted_in(&path));
        set(&path, false).unwrap();
        assert!(!opted_in(&path));
    }
    #[test]
    fn only_numeric_versions_in_the_current_channel() {
        let data = r#"[{"tag_name":"v0.9.9","draft":false,"prerelease":false},{"tag_name":"v0.10.0","draft":false,"prerelease":true},{"tag_name":"v2.0.0","draft":true,"prerelease":false},{"tag_name":"v9.0.0/path","draft":false,"prerelease":false}]"#;
        assert_eq!(latest(data, true), Some([0, 10, 0]));
        assert_eq!(latest(data, false), Some([0, 9, 9]));
        for bad in ["", "[]", "null", "{}"] {
            assert_eq!(latest(bad, true), None);
        }
    }
}
