//! Built separately after the two release binaries. No elevation or downloads.
#![windows_subsystem = "windows"]
mod local;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const VERSION: &str = env!("TUGMAPH_VERSION");
const FILES: [(&str, &[u8]); 2] = [
    (
        "tugmaph-reader.exe",
        include_bytes!(concat!(env!("TUGMAPH_BIN"), "/tugmaph-reader.exe")),
    ),
    (
        "tugmaph.exe",
        include_bytes!(concat!(env!("TUGMAPH_BIN"), "/tugmaph.exe")),
    ),
];

fn install(parent: &Path) -> io::Result<PathBuf> {
    if !local::allowed(parent) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    fs::create_dir_all(parent)?;
    let target = parent.join(format!("TugmaPH-{VERSION}"));
    fs::create_dir(&target)?;
    for (name, data) in FILES {
        let path = target.join(name);
        let mut f = fs::File::create_new(&path)?;
        f.write_all(data)?;
        f.sync_all()?;
        drop(f);
        if fs::read(path)? != data {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(target)
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: isize, message: *const u16, title: *const u16, flags: u32) -> i32;
}
fn dialog(text: &str, flags: u32) -> i32 {
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<_>>();
    let title = wide(&format!("TugmaPH {VERSION} setup"));
    let message = wide(text);
    // SAFETY: valid zero-terminated strings remain alive until the dialog closes.
    unsafe { MessageBoxW(0, message.as_ptr(), title.as_ptr(), flags) }
}
#[link(name = "shell32")]
unsafe extern "system" {
    fn ShellExecuteW(
        owner: isize,
        verb: *const u16,
        path: *const u16,
        params: *const u16,
        cwd: *const u16,
        show: i32,
    ) -> isize;
}
fn show_folder(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    let folder: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let null = std::ptr::null();
    // SAFETY: the installed directory is a terminated UTF-16 path. No arguments or shell text.
    unsafe {
        ShellExecuteW(0, null, folder.as_ptr(), null, null, 1);
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !args.is_empty() {
        // Explicit extraction never falls through to the interactive installation.
        std::process::exit(
            if args.len() == 2 && args[0] == "--extract-to" && install(Path::new(&args[1])).is_ok()
            {
                0
            } else {
                1
            },
        );
    }
    let Some(root) = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
    else {
        dialog(
            "Cannot locate your Windows profile. Use the portable ZIP instead.",
            16,
        );
        return;
    };
    let parent = root.join("Programs");
    if dialog(
        &format!(
            "Install TugmaPH and its reader for your Windows account?\n\n{}\\TugmaPH-{VERSION}\n\nExisting versions and hiring records stay in place. Close older versions before opening this one.",
            parent.display()
        ),
        4 | 32 | 256,
    ) != 6
    {
        return;
    }
    match install(&parent) {
        Ok(path) => {
            let message = format!(
                "Installed in {}\n\nOpen the folder to run tugmaph.exe or pin it to Start?",
                path.display()
            );
            if dialog(&message, 4 | 64) == 6 {
                show_folder(&path);
            }
        }
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            dialog(
                "The installation folder already exists. No files were replaced. Check the installed version or use the portable ZIP.",
                48,
            );
        }
        Err(_) => {
            dialog(
                "Setup could not verify the installation. Do not use an incomplete copy. Check disk space or use the portable ZIP.",
                16,
            );
        }
    }
}
