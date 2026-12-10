//! Finds the web pages in a coding project so the Code tab can offer
//! "Open in browser", and checks a page before Windows opens it.

use std::path::{Component, Path, PathBuf};

const MAX_PAGES: usize = 8;
const MAX_ENTRIES: usize = 400;
const SKIP: [&str; 6] = ["node_modules", ".git", "target", "dist", ".venv", "__pycache__"];

fn is_page(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("html") || ext.eq_ignore_ascii_case("htm"))
}

/// Web pages in `folder` (and two levels of subfolders), newest first, as
/// paths relative to the folder with `/` separators, each with the Unix time it last changed.
pub(crate) fn find(folder: &Path) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    let mut seen = 0;
    let mut pending = vec![(folder.to_path_buf(), 0)];
    while let Some((dir, depth)) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES { break; }
            let Ok(kind) = entry.file_type() else { continue };
            let path = entry.path();
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if kind.is_dir() {
                if depth < 2 && !name.starts_with('.') && !SKIP.contains(&name.as_ref()) {
                    pending.push((path, depth + 1));
                }
            } else if kind.is_file() && is_page(&path) {
                let modified = entry.metadata().and_then(|meta| meta.modified()).ok();
                if let Ok(relative) = path.strip_prefix(folder) {
                    let relative = relative.components()
                        .map(|part| part.as_os_str().to_string_lossy().into_owned())
                        .collect::<Vec<_>>()
                        .join("/");
                    found.push((modified, relative));
                }
            }
        }
    }
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().take(MAX_PAGES).map(|(modified, path)| {
        let secs = modified.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |age| age.as_secs());
        (path, secs)
    }).collect()
}

/// The full path of a page the page asked to open, only if it is a web page
/// that really is inside the project folder.
pub(crate) fn resolve(folder: &Path, relative: &str) -> Option<PathBuf> {
    if relative.is_empty() || relative.len() > 400 || relative.contains(['\0', ':', '\\']) {
        return None;
    }
    let relative = Path::new(relative);
    if !relative.components().all(|part| matches!(part, Component::Normal(_))) || !is_page(relative) {
        return None;
    }
    let root = folder.canonicalize().ok()?;
    let page = root.join(relative).canonicalize().ok()?;
    (page.starts_with(&root) && page.is_file()).then_some(page)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_pages_and_refuses_anything_outside_the_project() {
        let root = std::env::temp_dir().join(format!("tta-pages-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("site/css")).unwrap();
        std::fs::create_dir_all(root.join("node_modules/pkg")).unwrap();
        std::fs::write(root.join("index.html"), "<h1>Hi</h1>").unwrap();
        std::fs::write(root.join("site/about.HTM"), "about").unwrap();
        std::fs::write(root.join("site/css/style.css"), "body{}").unwrap();
        std::fs::write(root.join("node_modules/pkg/demo.html"), "skip").unwrap();
        std::fs::write(root.join("notes.txt"), "text").unwrap();

        let mut pages: Vec<String> = find(&root).into_iter().map(|(path, _)| path).collect();
        pages.sort();
        assert_eq!(pages, ["index.html", "site/about.HTM"]);

        assert!(resolve(&root, "index.html").is_some());
        assert!(resolve(&root, "site/about.HTM").is_some());
        for bad in ["", "../index.html", "site/../../x.html", "notes.txt", "C:/Windows/x.html",
            "site\\about.HTM", "/index.html", "missing.html"] {
            assert_eq!(resolve(&root, bad), None, "{bad}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
