//! File access stays on this PC, including newly created files and folders.
use std::{
    io::ErrorKind,
    os::windows::fs::MetadataExt,
    path::{Component, Path, Prefix},
};

// Also compiled by the standalone setup program without Cargo dependencies.
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetDriveTypeW(root: *const u16) -> u32;
}

pub fn allowed(path: &Path) -> bool {
    let mut parts = path.components();
    let Some(Component::Prefix(prefix)) = parts.next() else {
        return false;
    };
    let (Prefix::Disk(drive) | Prefix::VerbatimDisk(drive)) = prefix.kind() else {
        return false;
    };
    if parts.next() != Some(Component::RootDir)
        || !parts
            .all(|c| matches!(c, Component::Normal(n) if !n.as_encoded_bytes().contains(&b':')))
    {
        return false;
    }
    let root = [drive as u16, 58, 92, 0];
    // SAFETY: root is a live, null-terminated UTF-16 drive root.
    if unsafe { GetDriveTypeW(root.as_ptr()) } != 3 {
        return false;
    }

    // Inspect from the root down. Canonicalizing first could follow a junction
    // to a network share. Never open a placeholder to fetch its contents.
    let mut current = std::path::PathBuf::new();
    for component in path.components() {
        current.push(component);
        if !matches!(component, Component::Normal(_)) {
            continue;
        }
        match current.symlink_metadata() {
            Ok(meta) => {
                const REPARSE_OFFLINE_OR_RECALL: u32 = 0x400 | 0x1000 | 0x40000 | 0x400000;
                if meta.file_attributes() & REPARSE_OFFLINE_OR_RECALL != 0 {
                    return false;
                }
            }
            Err(e) => return e.kind() == ErrorKind::NotFound,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_nonlocal_or_ambiguous_paths_before_file_access() {
        for path in [
            r"\\server\share\resume.pdf",
            r"\\?\UNC\server\share\backup.tugmabak",
            r"\\.\pipe\report.csv",
            r"C:resume.txt",
            r"C:\folder\..\resume.pdf",
            r"C:\resume.txt:stream.txt",
            r"relative.docx",
        ] {
            assert!(!allowed(Path::new(path)), "{path}");
        }
    }

    #[test]
    fn accept_local_inputs_and_new_outputs() {
        let cwd = std::env::current_dir().unwrap();
        assert!(allowed(&cwd.join("assets/example.pdf")));
        assert!(allowed(&cwd.canonicalize().unwrap().join("new/report.csv")));
    }
}
