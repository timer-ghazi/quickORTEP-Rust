//! Writing the outputs of a run safely.
//!
//! * No output may replace a file the run reads (an input structure, the
//!   config file) or another output of the same run. Paths are compared by
//!   file identity, not as strings: symlinks are resolved before `..` is
//!   collapsed, existing files are compared by device and inode (Unix), and
//!   paths of files that do not exist yet by their resolved form, case-folded
//!   on macOS (whose volumes are usually case-insensitive).
//! * All or nothing: every output is produced in memory first, every
//!   destination is checked, then each file is written to a temporary file in
//!   its destination directory; only when all of them are written are they
//!   renamed into place. On failure the temporary files (and directories the
//!   run created) are removed, so earlier outputs are not replaced.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

use super::error::HeadlessError;

/// One output, produced in memory.
#[derive(Debug, Clone)]
pub struct PendingFile {
    pub path: String,
    pub bytes: Vec<u8>,
    /// 1-based position of the input it belongs to.
    pub input: usize,
}

/// A file the run reads; no output may replace it.
#[derive(Debug, Clone)]
pub struct ReadFile {
    pub path: PathBuf,
    /// "input 2", "the config file", ...
    pub what: String,
}

/// The path the OS will write to: absolute; the longest existing prefix
/// canonicalised (symlinks resolved, then `..`); the rest, which does not
/// exist yet and will be created as plain directories, collapsed lexically;
/// and the result resolved once more, in case that tail leads back into
/// existing directories.
pub fn effective_path(p: &Path) -> PathBuf {
    let abs = if p.is_absolute() {
        p.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(p)
    };
    resolve_existing_prefix(&resolve_existing_prefix(&abs))
}

fn resolve_existing_prefix(abs: &Path) -> PathBuf {
    for ancestor in abs.ancestors() {
        if let Ok(mut out) = std::fs::canonicalize(ancestor) {
            let tail = abs.strip_prefix(ancestor).unwrap_or(Path::new(""));
            for c in tail.components() {
                match c {
                    Component::CurDir => {}
                    Component::ParentDir => {
                        out.pop();
                    }
                    other => out.push(other.as_os_str()),
                }
            }
            return out;
        }
    }
    abs.to_path_buf()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FileId {
    /// device, inode of an existing file (Unix)
    Inode(u64, u64),
    /// resolved path (case-folded on macOS)
    Path(PathBuf),
}

fn file_id(effective: &Path) -> FileId {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let Ok(m) = std::fs::metadata(effective) {
            return FileId::Inode(m.dev(), m.ino());
        }
    }
    #[cfg(target_os = "macos")]
    {
        FileId::Path(PathBuf::from(effective.to_string_lossy().to_lowercase()))
    }
    #[cfg(not(target_os = "macos"))]
    {
        FileId::Path(effective.to_path_buf())
    }
}

const PLACEHOLDERS: &str = "{n} = input position, {name} = file stem, {frame} = frame number, e.g. fig_{n}.svg";

/// Refuse (usage error) destinations that are a file the run reads or the
/// same file as another destination; fail (exit 1) for destinations that
/// cannot be written: a directory, or a parent that cannot be created.
pub fn check_destinations(files: &[PendingFile], reads: &[ReadFile]) -> Result<(), HeadlessError> {
    let read_ids: Vec<(FileId, &ReadFile)> =
        reads.iter().map(|r| (file_id(&effective_path(&r.path)), r)).collect();
    let mut seen: Vec<(FileId, &PendingFile, PathBuf)> = Vec::new();
    for f in files {
        let eff = effective_path(Path::new(&f.path));
        let id = file_id(&eff);
        if let Some((_, r)) = read_ids.iter().find(|(rid, _)| *rid == id) {
            return Err(HeadlessError::usage(format!(
                "output '{}' is {} ('{}'), which this run reads; refusing to overwrite it",
                f.path,
                r.what,
                r.path.display()
            )));
        }
        if let Some((_, g, _)) = seen.iter().find(|(sid, _, _)| *sid == id) {
            return Err(HeadlessError::usage(if g.input == f.input {
                format!(
                    "input {} would write '{}' and '{}', which are the same file {}; give each output (-o, --meta) its own path",
                    f.input,
                    g.path,
                    f.path,
                    eff.display()
                )
            } else {
                format!(
                    "inputs {} and {} would both write the same file {} ('{}' and '{}'); make the paths differ with a placeholder: {}",
                    g.input,
                    f.input,
                    eff.display(),
                    g.path,
                    f.path,
                    PLACEHOLDERS
                )
            }));
        }
        seen.push((id, f, eff));
    }
    for (_, f, eff) in &seen {
        if eff.is_dir() {
            return Err(HeadlessError::failure(format!("cannot write '{}': it is a directory", f.path)));
        }
        if let Some(parent) = eff.parent() {
            if let Some(existing) = parent.ancestors().find(|a| a.exists()) {
                if !existing.is_dir() {
                    return Err(HeadlessError::failure(format!(
                        "cannot write '{}': '{}' is a file, not a directory",
                        f.path,
                        existing.display()
                    )));
                }
            }
        }
    }
    Ok(())
}

/// Write every file or none: temporary files first, renames last; on failure
/// remove what this run created. Call `check_destinations` first.
pub fn write_all(files: &[PendingFile]) -> Result<(), HeadlessError> {
    let targets: Vec<PathBuf> = files.iter().map(|f| effective_path(Path::new(&f.path))).collect();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut temps: Vec<PathBuf> = Vec::new();

    let cleanup = |temps: &[PathBuf], created_dirs: &[PathBuf]| {
        for t in temps {
            let _ = std::fs::remove_file(t);
        }
        for d in created_dirs.iter().rev() {
            let _ = std::fs::remove_dir(d);
        }
    };

    for (k, (f, target)) in files.iter().zip(&targets).enumerate() {
        let parent = target.parent().unwrap_or(Path::new("/")).to_path_buf();
        let missing: Vec<PathBuf> = parent.ancestors().take_while(|a| !a.exists()).map(Path::to_path_buf).collect();
        for d in missing.iter().rev() {
            if let Err(e) = std::fs::create_dir(d) {
                cleanup(&temps, &created_dirs);
                return Err(HeadlessError::failure(format!("cannot create directory '{}': {}", d.display(), e)));
            }
            created_dirs.push(d.clone());
        }
        let name = target.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let tmp = parent.join(format!(".{}.quickortep-{}-{}.tmp", name, std::process::id(), k));
        let written = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .and_then(|mut file| file.write_all(&f.bytes).and_then(|_| file.flush()));
        if let Err(e) = written {
            let _ = std::fs::remove_file(&tmp);
            cleanup(&temps, &created_dirs);
            return Err(HeadlessError::failure(format!("cannot write '{}': {}", f.path, e)));
        }
        temps.push(tmp);
    }

    // a directory in the way would make its rename fail after earlier
    // renames had replaced files: check all of them before renaming any
    if let Some((f, _)) = files.iter().zip(&targets).find(|(_, t)| t.is_dir()) {
        cleanup(&temps, &created_dirs);
        return Err(HeadlessError::failure(format!("cannot write '{}': it is a directory", f.path)));
    }
    for (k, (tmp, target)) in temps.iter().zip(&targets).enumerate() {
        if let Err(e) = std::fs::rename(tmp, target) {
            // the files renamed before this one are already in place
            cleanup(&temps[k..], &[]);
            return Err(HeadlessError::failure(format!("cannot write '{}': {}", files[k].path, e)));
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn pending(path: &Path, input: usize) -> PendingFile {
        PendingFile { path: path.to_string_lossy().into_owned(), bytes: b"new".to_vec(), input }
    }

    #[test]
    fn effective_path_resolves_symlinks_before_dotdot() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::create_dir_all(root.join("real/deep")).unwrap();
        std::os::unix::fs::symlink(root.join("real/deep"), root.join("link")).unwrap();
        let p = root.join("link/new/../../input.xyz");
        assert_eq!(effective_path(&p), root.join("real/input.xyz"));
        // a lexical collapse would have given root/input.xyz
        assert_eq!(effective_path(&root.join("a/./b/../c.svg")), root.join("a/c.svg"));
    }

    #[test]
    fn outputs_may_not_replace_files_the_run_reads() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::create_dir_all(root.join("real/deep")).unwrap();
        std::os::unix::fs::symlink(root.join("real/deep"), root.join("link")).unwrap();
        std::fs::write(root.join("real/input.xyz"), "x").unwrap();
        let reads = [ReadFile { path: root.join("real/input.xyz"), what: "input 1".into() }];
        let e = check_destinations(&[pending(&root.join("link/new/../../input.xyz"), 1)], &reads).unwrap_err();
        assert_eq!(e.exit_code(), 2);
        assert!(e.message().contains("input 1"), "{}", e);
        // a hard link to the input is the input
        std::fs::hard_link(root.join("real/input.xyz"), root.join("hard.json")).unwrap();
        assert!(check_destinations(&[pending(&root.join("hard.json"), 1)], &reads).is_err());
        assert!(check_destinations(&[pending(&root.join("other.json"), 1)], &reads).is_ok());
    }

    #[test]
    fn same_file_twice_is_a_collision() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::write(root.join("a.svg"), "old").unwrap();
        std::os::unix::fs::symlink(root.join("a.svg"), root.join("alias.svg")).unwrap();
        let e = check_destinations(&[pending(&root.join("a.svg"), 1), pending(&root.join("alias.svg"), 2)], &[]).unwrap_err();
        assert!(e.message().contains("inputs 1 and 2"), "{}", e);
        #[cfg(target_os = "macos")]
        {
            let e = check_destinations(&[pending(&root.join("x/Fig.svg"), 1), pending(&root.join("x/fig.SVG"), 2)], &[]);
            assert!(e.is_err(), "case-only difference on macOS");
        }
    }

    #[test]
    fn a_failing_write_replaces_nothing() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::write(root.join("old.svg"), "old").unwrap();
        std::fs::create_dir(root.join("blocked.svg")).unwrap();
        let files = [pending(&root.join("old.svg"), 1), pending(&root.join("blocked.svg"), 1)];
        let e = check_destinations(&files, &[]).unwrap_err();
        assert_eq!(e.exit_code(), 1);
        // and even without the check, write_all leaves old.svg alone
        assert!(write_all(&files).is_err());
        assert_eq!(std::fs::read_to_string(root.join("old.svg")).unwrap(), "old");
        let leftovers: Vec<_> = std::fs::read_dir(&root).unwrap().filter_map(|e| e.ok()).map(|e| e.file_name()).collect();
        assert_eq!(leftovers.len(), 2, "no temporary files left: {:?}", leftovers);
    }

    #[test]
    fn write_all_creates_directories_and_replaces_files() {
        let d = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(d.path()).unwrap();
        std::fs::write(root.join("old.svg"), "old").unwrap();
        let files = [pending(&root.join("old.svg"), 1), pending(&root.join("sub/dir/new.png"), 1)];
        check_destinations(&files, &[]).unwrap();
        write_all(&files).unwrap();
        assert_eq!(std::fs::read(root.join("old.svg")).unwrap(), b"new");
        assert_eq!(std::fs::read(root.join("sub/dir/new.png")).unwrap(), b"new");
        // a parent that is a file
        std::fs::write(root.join("plain"), "x").unwrap();
        let e = check_destinations(&[pending(&root.join("plain/x.svg"), 1)], &[]).unwrap_err();
        assert!(e.message().contains("is a file"), "{}", e);
    }
}
