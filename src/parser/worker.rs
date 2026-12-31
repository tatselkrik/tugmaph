use super::*;
use std::{
    fs::File,
    io::{Read, Write},
    os::windows::{
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::CommandExt,
    },
    process::{Child, Command, Stdio},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{Foundation::HANDLE, System::JobObjects::*};

const FAILED: &str =
    "The reader stopped before finishing. Try a different export or a smaller document.";
const MAX_OUTPUT: u64 = 136 * 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(60);

// A disposable child contains parser crashes and has no file path in argv.
// It reads the file bytes only after the parent installs the job limits.
pub fn run_worker() -> bool {
    if std::env::args_os().nth(1).as_deref() != Some(std::ffi::OsStr::new("--read-resume")) {
        return false;
    }
    std::panic::set_hook(Box::new(|_| {}));
    let mut bytes = Vec::new();
    if std::io::stdin()
        .take(MAX_BYTES as u64 + 3)
        .read_to_end(&mut bytes)
        .is_err()
        || bytes.len() < 2
    {
        return true;
    }
    let Some(ext) = EXTENSIONS.get(bytes[0] as usize) else {
        return true;
    };
    // Finish the WinRT apartment and its thread before process shutdown.
    let result = thread::spawn(move || extract(ext, &bytes[2..], bytes[1] != 0))
        .join()
        .unwrap_or(Err(FAILED));
    let mut out = std::io::stdout().lock();
    if serde_json::to_writer(&mut out, &result).is_err() || out.write_all(b"\n").is_err() {
        return true;
    }
    if let Ok(pages) = result {
        for page in pages {
            if out.write_all(&page.rgba).is_err() {
                break;
            }
        }
    }
    true
}
fn limit(child: &Child) -> windows::core::Result<OwnedHandle> {
    let mut config = JOBOBJECT_EXTENDED_LIMIT_INFORMATION {
        ProcessMemoryLimit: 640 * 1024 * 1024,
        ..Default::default()
    };
    config.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_PROCESS_MEMORY
        | JOB_OBJECT_LIMIT_ACTIVE_PROCESS;
    config.BasicLimitInformation.ActiveProcessLimit = 1;
    // SAFETY: own the new job handle exactly once. The process handle is
    // borrowed from the live Child, and the config has the Win32 ABI.
    unsafe {
        let job = CreateJobObjectW(None, None)?;
        let owner = OwnedHandle::from_raw_handle(job.0);
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&config as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
            size_of_val(&config) as u32,
        )?;
        AssignProcessToJobObject(job, HANDLE(child.as_raw_handle()))?;
        Ok(owner)
    }
}

pub struct Source {
    pub ext: String,
    pub example: bool,
    bytes: Vec<u8>,
}
impl Source {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn from_saved(ext: String, bytes: Vec<u8>) -> Result<Self, String> {
        if !EXTENSIONS.contains(&ext.as_str()) || bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(INVALID.into());
        }
        Ok(Self {
            ext,
            bytes,
            example: false,
        })
    }
    pub fn example() -> Self {
        Self {
            ext: "pdf".into(),
            example: true,
            bytes: include_bytes!("../../assets/example.pdf").to_vec(),
        }
    }
    pub fn open(path: &Path) -> Result<Self, String> {
        let ext = extension(path)?;
        if !crate::local::allowed(path) {
            return Err("Choose a résumé on a local fixed drive outside synced folders.".into());
        }
        let file = File::open(path)
            .map_err(|_| "Could not open this file. Check access and try again.")?;
        let meta = file.metadata().map_err(|_| INVALID)?;
        if !meta.is_file() || meta.len() > MAX_BYTES as u64 {
            return Err(LIMIT.into());
        }
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| INVALID)?;
        if bytes.len() > MAX_BYTES {
            return Err(LIMIT.into());
        }
        Ok(Self {
            ext,
            example: false,
            bytes,
        })
    }
    pub fn import(&self, force: bool) -> Result<Vec<PageData>, String> {
        let exe = std::env::current_exe()
            .map_err(|_| FAILED)?
            .with_file_name("tugmaph-reader.exe");
        if !crate::local::allowed(&exe) || !exe.is_file() {
            return Err("Keep tugmaph-reader.exe in the same folder as TugmaPH.".into());
        }
        self.import_with(&exe, force)
    }
    pub(super) fn import_with(&self, exe: &Path, force: bool) -> Result<Vec<PageData>, String> {
        let mut input = vec![
            EXTENSIONS
                .iter()
                .position(|s| *s == self.ext)
                .ok_or(FORMATS)? as u8,
            force as u8,
        ];
        input.extend_from_slice(&self.bytes);
        let mut child = Command::new(exe)
            .arg("--read-resume")
            .creation_flags(0x08000000)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| FAILED)?;
        let Ok(_job) = limit(&child) else {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Windows could not start the limited document reader.".into());
        };
        let mut writer = child.stdin.take().ok_or(FAILED)?;
        let reader = child.stdout.take().ok_or(FAILED)?;
        let transfer = thread::spawn(move || {
            let mut buf = Vec::new();
            writer.write_all(&input)?;
            drop(writer);
            reader.take(MAX_OUTPUT).read_to_end(&mut buf)?;
            Ok::<_, std::io::Error>(buf)
        });
        let start = Instant::now();
        loop {
            if let Some(status) = child.try_wait().map_err(|_| FAILED)? {
                if !status.success() {
                    return Err(FAILED.into());
                }
                break;
            }
            if start.elapsed() > TIMEOUT {
                let _ = child.kill();
                let _ = child.wait();
                return Err("The reader reached its 60-second limit. Try fewer pages.".into());
            }
            thread::sleep(Duration::from_millis(25));
        }
        let output = transfer.join().map_err(|_| FAILED)?.map_err(|_| FAILED)?;
        unpack(&output)
    }
}
fn unpack(output: &[u8]) -> Result<Vec<PageData>, String> {
    let end = output
        .iter()
        .position(|b| *b == b'\n')
        .filter(|n| *n < 2_000_000)
        .ok_or(FAILED)?;
    let mut pages = serde_json::from_slice::<Result<Vec<PageData>, String>>(&output[..end])
        .map_err(|_| FAILED)??;
    if pages.is_empty() || pages.len() > MAX_PAGES {
        return Err(FAILED.into());
    }
    let mut pixels = &output[end + 1..];
    for page in &mut pages {
        if page.width > 2001 || page.height > 2001 {
            return Err(FAILED.into());
        }
        let n = (page.width * page.height * 4) as usize;
        let (bytes, rest) = pixels.split_at_checked(n).ok_or(FAILED)?;
        page.rgba = bytes.to_vec();
        pixels = rest;
    }
    if !pixels.is_empty() {
        return Err(FAILED.into());
    }
    Ok(pages)
}
