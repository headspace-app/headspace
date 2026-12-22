use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s: OsString = path.as_os_str().to_owned();
    s.push(suffix);
    s.into()
}

/// Write `data` so that readers only ever see the old or the new file, never a partial one.
/// The previous version is kept as `<file>.bak`.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let tmp = with_suffix(path, &format!(".tmp-{}", std::process::id()));
    {
        let mut f = File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    if path.exists() {
        // Best effort: a missing backup must not block saving.
        let _ = fs::copy(path, with_suffix(path, ".bak"));
    }
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

pub(crate) fn backup_invalid(path: &Path) -> Option<PathBuf> {
    let target = with_suffix(path, ".invalid");
    fs::copy(path, &target).ok().map(|_| target)
}

/// Read a JSON file. When it exists but can't be read as `T` (damaged, or written by
/// another version), it is copied to `<file>.invalid` and the previous version
/// (`<file>.bak`) is used if that one reads; `None` when neither does. Nothing is lost
/// silently: the next save would otherwise replace both.
pub(crate) fn read_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let text = fs::read_to_string(path).ok()?;
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            let kept = backup_invalid(path);
            tracing::warn!(path = %path.display(), error = %e, kept = ?kept, "could not read; using the previous version");
            let bak = with_suffix(path, ".bak");
            fs::read_to_string(bak)
                .ok()
                .and_then(|t| serde_json::from_str(&t).ok())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_json_falls_back_to_the_previous_version() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("state.json");
        write_atomic(&p, b"[1]").unwrap();
        write_atomic(&p, b"[1, 2]").unwrap();
        fs::write(&p, b"[1, oops").unwrap();
        assert_eq!(read_json::<Vec<u32>>(&p), Some(vec![1]));
        assert_eq!(
            fs::read_to_string(with_suffix(&p, ".invalid")).unwrap(),
            "[1, oops"
        );
        assert_eq!(
            read_json::<Vec<u32>>(&dir.path().join("missing.json")),
            None
        );
    }

    #[test]
    fn writes_and_keeps_backup() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("nested/file.txt");
        write_atomic(&p, b"one").unwrap();
        write_atomic(&p, b"two").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "two");
        assert_eq!(fs::read_to_string(with_suffix(&p, ".bak")).unwrap(), "one");
        // No temp files left behind.
        let leftovers: Vec<_> = fs::read_dir(p.parent().unwrap())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(leftovers.is_empty());
    }
}
