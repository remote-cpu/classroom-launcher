//! What the coding assistant changed in the project folder during one request, with undo.
//!
//! Before each Code request the portal keeps a private copy of the folder's ordinary files
//! (small files only, without dependency and build folders). Afterwards it compares the
//! folder with that copy, and "Undo" puts the copy back.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

const SKIP: &[&str] = &[".git", "node_modules", "target", "__pycache__", ".venv", "venv", "dist", "build", ".next", ".cache"];
const MAX_FILE: u64 = 2 * 1024 * 1024;
const MAX_FILES: usize = 5000;
const MAX_TOTAL: u64 = 150 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Change {
    pub path: String,
    /// "added", "changed" or "deleted".
    pub kind: &'static str,
}

/// The folder as it was before a request.
pub struct Snapshot {
    folder: PathBuf,
    copy: PathBuf,
    files: BTreeMap<String, (u64, Option<SystemTime>)>,
    /// False when the folder was too large to copy whole; undo is then unavailable.
    complete: bool,
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf, fs::Metadata)>, complete: &mut bool) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Ok(meta) = entry.metadata() else { continue };
        let path = entry.path();
        if meta.file_type().is_symlink() { continue; }
        if meta.is_dir() {
            if !SKIP.contains(&name.as_str()) { walk(root, &path, out, complete); }
        } else if meta.is_file() {
            if out.len() >= MAX_FILES { *complete = false; return; }
            let Ok(relative) = path.strip_prefix(root) else { continue };
            out.push((relative.to_string_lossy().replace('\\', "/"), path, meta));
        }
    }
}

fn list(folder: &Path) -> (Vec<(String, PathBuf, fs::Metadata)>, bool) {
    let mut out = Vec::new();
    let mut complete = true;
    walk(folder, folder, &mut out, &mut complete);
    (out, complete)
}

impl Snapshot {
    /// Copies the folder's files into `store` (emptied first).
    pub fn take(folder: &Path, store: &Path) -> Snapshot {
        let _ = fs::remove_dir_all(store);
        let _ = fs::create_dir_all(store);
        let (entries, mut complete) = list(folder);
        let mut files = BTreeMap::new();
        let mut total = 0;
        for (relative, path, meta) in entries {
            files.insert(relative.clone(), (meta.len(), meta.modified().ok()));
            if !complete { continue; }
            if meta.len() > MAX_FILE || total + meta.len() > MAX_TOTAL { complete = false; continue; }
            let target = store.join(&relative);
            if let Some(parent) = target.parent() { let _ = fs::create_dir_all(parent); }
            if fs::copy(&path, &target).is_err() { complete = false; }
            total += meta.len();
        }
        Snapshot { folder: folder.to_owned(), copy: store.to_owned(), files, complete }
    }

    /// Files added, changed or deleted since the snapshot.
    pub fn changes(&self) -> Vec<Change> {
        let (now, _) = list(&self.folder);
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for (relative, _, meta) in now {
            seen.insert(relative.clone());
            match self.files.get(&relative) {
                None => out.push(Change { path: relative, kind: "added" }),
                Some((size, modified)) if *size != meta.len() || *modified != meta.modified().ok() =>
                    out.push(Change { path: relative, kind: "changed" }),
                _ => {}
            }
        }
        for relative in self.files.keys().filter(|path| !seen.contains(*path)) {
            out.push(Change { path: relative.clone(), kind: "deleted" });
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }

    pub fn can_undo(&self) -> bool { self.complete }

    /// Puts the folder back as it was. Returns how many files were restored or removed.
    pub fn undo(&self) -> Result<usize, String> {
        if !self.complete {
            return Err("This folder was too large to keep a full copy, so these changes cannot be undone here.".into());
        }
        let mut count = 0;
        for change in self.changes() {
            let target = self.folder.join(&change.path);
            match change.kind {
                "added" => { if fs::remove_file(&target).is_ok() { count += 1; } }
                _ => {
                    if let Some(parent) = target.parent() { let _ = fs::create_dir_all(parent); }
                    fs::copy(self.copy.join(&change.path), &target)
                        .map_err(|_| format!("Could not restore {}. Close any program using it and try again.", change.path))?;
                    count += 1;
                }
            }
        }
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_and_undoes_what_changed() {
        let folder = tempfile::tempdir().unwrap();
        let store = tempfile::tempdir().unwrap();
        fs::write(folder.path().join("keep.txt"), "same").unwrap();
        fs::write(folder.path().join("edit.txt"), "before").unwrap();
        fs::write(folder.path().join("gone.txt"), "bye").unwrap();
        fs::create_dir_all(folder.path().join("node_modules/x")).unwrap();
        fs::write(folder.path().join("node_modules/x/a.js"), "dep").unwrap();
        let snapshot = Snapshot::take(folder.path(), &store.path().join("s"));
        fs::write(folder.path().join("edit.txt"), "after, longer").unwrap();
        fs::remove_file(folder.path().join("gone.txt")).unwrap();
        fs::create_dir_all(folder.path().join("src")).unwrap();
        fs::write(folder.path().join("src/new.txt"), "new").unwrap();
        fs::write(folder.path().join("node_modules/x/b.js"), "ignored").unwrap();
        let changes = snapshot.changes();
        assert_eq!(changes, vec![
            Change { path: "edit.txt".into(), kind: "changed" },
            Change { path: "gone.txt".into(), kind: "deleted" },
            Change { path: "src/new.txt".into(), kind: "added" },
        ]);
        assert_eq!(snapshot.undo().unwrap(), 3);
        assert_eq!(fs::read_to_string(folder.path().join("edit.txt")).unwrap(), "before");
        assert_eq!(fs::read_to_string(folder.path().join("gone.txt")).unwrap(), "bye");
        assert!(!folder.path().join("src/new.txt").exists());
        assert!(snapshot.changes().is_empty());
    }
}
