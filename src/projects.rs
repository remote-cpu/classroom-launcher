//! Opening projects in Code: cloning from GitHub, copying a folder Codex cannot
//! use into C:\TTA Projects, and the list of recent projects.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};

/// Where new projects go. Codex's Windows sandbox cannot use the user profile,
/// so this is on the system drive.
pub(crate) fn projects_root() -> PathBuf {
    let drive = std::env::var("SystemDrive").ok().filter(|drive| drive.len() == 2).unwrap_or_else(|| "C:".into());
    PathBuf::from(format!("{drive}\\")).join("TTA Projects")
}

fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 100 && name != "." && name != ".."
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

/// Accepts a GitHub link (https://github.com/owner/repo, with or without .git,
/// /tree/..., trailing slash) or "owner/repo". Returns (owner, repo).
pub(crate) fn parse_github(text: &str) -> Option<(String, String)> {
    let text = text.trim();
    let rest = text.strip_prefix("https://github.com/")
        .or_else(|| text.strip_prefix("http://github.com/"))
        .or_else(|| text.strip_prefix("github.com/"))
        .or_else(|| text.strip_prefix("https://www.github.com/"))
        .unwrap_or(text);
    if rest.contains("://") || rest.contains(char::is_whitespace) { return None; }
    let mut parts = rest.split('/').filter(|part| !part.is_empty());
    let owner = parts.next()?;
    let repo = parts.next()?;
    let repo = repo.strip_suffix(".git").unwrap_or(repo);
    if let Some(next) = parts.next() {
        if !matches!(next, "tree" | "blob" | "commits" | "issues" | "pulls") { return None; }
    }
    (safe_name(owner) && safe_name(repo) && !owner.starts_with('.') && !repo.starts_with('.'))
        .then(|| (owner.to_owned(), repo.to_owned()))
}

/// A folder name under `root` that does not exist yet: name, name-2, name-3…
pub(crate) fn unique_folder(root: &Path, name: &str) -> PathBuf {
    let first = root.join(name);
    if !first.exists() { return first; }
    (2..1000).map(|n| root.join(format!("{name}-{n}"))).find(|path| !path.exists())
        .unwrap_or_else(|| root.join(format!("{name}-{}", std::process::id())))
}

/// Git for Windows, if this PC has it.
pub(crate) fn git() -> Option<PathBuf> {
    let candidates = std::env::var_os("PATH").into_iter()
        .flat_map(|paths| std::env::split_paths(&paths).collect::<Vec<_>>())
        .map(|dir| dir.join(if cfg!(windows) { "git.exe" } else { "git" }))
        .chain(["C:\\Program Files\\Git\\cmd\\git.exe", "C:\\Program Files (x86)\\Git\\cmd\\git.exe"].map(PathBuf::from));
    candidates.into_iter().find(|path| path.is_file())
}

fn hide_window(command: &mut std::process::Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let _ = command;
}

/// Clones a GitHub project into C:\TTA Projects. Uses Git when installed (keeps
/// history, so changes can be saved back later); otherwise downloads the
/// project as a ZIP (public projects only, no history).
pub(crate) fn clone_github(link: &str, mut progress: impl FnMut(&str)) -> Result<PathBuf, String> {
    let (owner, repo) = parse_github(link)
        .ok_or("That isn't a GitHub project link. Paste a link like https://github.com/owner/project.")?;
    let root = projects_root();
    std::fs::create_dir_all(&root).map_err(|_| format!("Could not create {}.", root.display()))?;
    let dest = unique_folder(&root, &repo);
    crate::diagnostics::log(&format!("Cloning github.com/{owner}/{repo} into {}", dest.display()));
    let result = match git() {
        Some(git) => {
            progress(&format!("Downloading {owner}/{repo} with Git…"));
            let mut command = std::process::Command::new(git);
            command.args(["clone", "--no-recurse-submodules", "--", &format!("https://github.com/{owner}/{repo}.git")])
                .arg(&dest)
                .env("GIT_TERMINAL_PROMPT", "0")
                .stdin(std::process::Stdio::null());
            hide_window(&mut command);
            match command.output() {
                Ok(output) if output.status.success() => {
                    // The portal keeps its own notes in .tta-local-project; keep them out of Git.
                    let exclude = dest.join(".git").join("info").join("exclude");
                    let mut text = std::fs::read_to_string(&exclude).unwrap_or_default();
                    if !text.contains(".tta-local-project") {
                        text.push_str("\n.tta-local-project/\n");
                        let _ = std::fs::write(&exclude, text);
                    }
                    Ok(())
                }
                Ok(output) => {
                    let error = String::from_utf8_lossy(&output.stderr).to_string();
                    crate::diagnostics::log(&format!("git clone failed: {}", error.trim()));
                    let _ = std::fs::remove_dir_all(&dest);
                    Err(if error.contains("not found") || error.contains("Authentication") || error.contains("could not read Username") {
                        format!("GitHub didn't share {owner}/{repo}. Check the link. If the project is private, sign in to GitHub in Git first, or ask its owner to make it public.")
                    } else {
                        format!("Git could not download {owner}/{repo}. Check the internet connection and try again.")
                    })
                }
                Err(_) => Err("Git could not be started.".into()),
            }
        }
        None => {
            progress(&format!("Downloading {owner}/{repo} as a ZIP (Git isn't installed)…"));
            download_zip(&owner, &repo, &dest)
        }
    };
    result?;
    crate::diagnostics::log(&format!("Cloned {owner}/{repo} into {}", dest.display()));
    Ok(dest)
}

fn download_zip(owner: &str, repo: &str, dest: &Path) -> Result<(), String> {
    use std::io::Read;
    const LIMIT: u64 = 500 * 1024 * 1024;
    let tls = native_tls::TlsConnector::new().map_err(|_| "The Windows certificate store is unavailable.")?;
    let agent = ureq::AgentBuilder::new().redirects(3)
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(120))
        .tls_connector(std::sync::Arc::new(tls)).build();
    let response = match agent.get(&format!("https://codeload.github.com/{owner}/{repo}/zip/HEAD")).call() {
        Ok(response) => response,
        Err(ureq::Error::Status(404, _)) => return Err(format!(
            "GitHub didn't share {owner}/{repo}. Check the link. Private projects need Git and a GitHub sign-in.")),
        Err(_) => return Err("GitHub could not be reached. Check the internet connection.".into()),
    };
    let work = tempfile::Builder::new().prefix(".download-").tempdir_in(dest.parent().ok_or("Invalid folder.")?)
        .map_err(|_| "Could not prepare the download folder.")?;
    let archive = work.path().join("project.zip");
    let mut bytes = Vec::new();
    response.into_reader().take(LIMIT + 1).read_to_end(&mut bytes).map_err(|_| "The download was interrupted.")?;
    if bytes.len() as u64 > LIMIT { return Err("This project is larger than 500 MB. Install Git to download it.".into()); }
    std::fs::write(&archive, &bytes).map_err(|_| "Could not save the download.")?;
    let unpack = work.path().join("unpacked");
    std::fs::create_dir(&unpack).map_err(|_| "Could not prepare the download folder.")?;
    // Windows 10 and 11 include tar.exe, which reads ZIP files and refuses paths
    // that would escape the folder.
    let mut command = std::process::Command::new(if cfg!(windows) { "C:\\Windows\\System32\\tar.exe" } else { "tar" });
    command.arg("-xf").arg(&archive).arg("-C").arg(&unpack).stdin(std::process::Stdio::null());
    hide_window(&mut command);
    if !command.status().is_ok_and(|status| status.success()) {
        return Err("The downloaded project could not be unpacked.".into());
    }
    // GitHub ZIPs hold one top folder, repo-branch/.
    let mut entries = std::fs::read_dir(&unpack).map_err(|_| "The download was empty.")?.flatten();
    let top = match (entries.next(), entries.next()) {
        (Some(top), None) if top.path().is_dir() => top.path(),
        _ => unpack.clone(),
    };
    std::fs::rename(&top, dest).map_err(|_| format!("Could not move the project into {}.", dest.display()))?;
    Ok(())
}

/// Folders skipped when copying a project: rebuilt by tools, often huge.
const SKIP: &[&str] = &["node_modules", "target", "__pycache__", ".venv", "venv", "dist", "build", ".next"];

/// Copies a project Codex can't use where it is (inside the Windows user folder)
/// into C:\TTA Projects. The original stays untouched.
pub(crate) fn copy_project(source: &Path) -> Result<PathBuf, String> {
    let name: String = source.file_name().map(|name| name.to_string_lossy().chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.' | ' ') { ch } else { '-' }).collect())
        .filter(|name: &String| !name.trim().is_empty() && !name.starts_with('.'))
        .unwrap_or_else(|| "project".into());
    let root = projects_root();
    std::fs::create_dir_all(&root).map_err(|_| format!("Could not create {}.", root.display()))?;
    let dest = unique_folder(&root, name.trim());
    let mut files = 0usize;
    let mut bytes = 0u64;
    copy_dir(source, &dest, &mut files, &mut bytes).inspect_err(|_| { let _ = std::fs::remove_dir_all(&dest); })?;
    crate::diagnostics::log(&format!("Copied a project ({files} files, {} MB) into {}", bytes / 1_048_576, dest.display()));
    Ok(dest)
}

fn copy_dir(from: &Path, to: &Path, files: &mut usize, bytes: &mut u64) -> Result<(), String> {
    const MAX_FILES: usize = 50_000;
    const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
    std::fs::create_dir_all(to).map_err(|_| format!("Could not create {}.", to.display()))?;
    for entry in std::fs::read_dir(from).map_err(|_| format!("Could not read {}.", from.display()))?.flatten() {
        let path = entry.path();
        let Ok(kind) = entry.file_type() else { continue };
        if kind.is_symlink() { continue; }
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            if SKIP.iter().any(|skip| entry.file_name() == *skip) { continue; }
            copy_dir(&path, &target, files, bytes)?;
        } else if kind.is_file() {
            *files += 1;
            *bytes += entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            if *files > MAX_FILES || *bytes > MAX_BYTES {
                return Err("This folder is too big to copy (over 50,000 files or 2 GB). Move it to C:\\TTA Projects yourself instead.".into());
            }
            std::fs::copy(&path, &target).map_err(|_| format!("Could not copy {}.", path.display()))?;
        }
    }
    Ok(())
}

fn recent_file() -> Option<PathBuf> {
    crate::identity::storage_root().ok().map(|root| root.join("recent-projects.json"))
}

/// Projects opened recently on this PC, newest first (at most 10).
pub(crate) fn recent() -> Vec<Value> {
    let list: Vec<Value> = recent_file().and_then(|file| std::fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    list.into_iter().filter(|row| row["path"].as_str().is_some_and(|path| Path::new(path).is_dir())).collect()
}

/// Adds a project to the top of the recent list. `source` says where it came from.
pub(crate) fn remember(folder: &Path, source: &str) {
    let path = folder.display().to_string();
    let mut list = recent();
    list.retain(|row| row["path"] != path.as_str());
    let name = folder.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
    let opened = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|time| time.as_secs()).unwrap_or(0);
    list.insert(0, json!({"path": path, "name": name, "source": source, "opened": opened}));
    list.truncate(10);
    if let Some(file) = recent_file() {
        let _ = crate::checkout::atomic(&file, &Value::Array(list).to_string());
    }
}

/// How to run a project, worked out from its files.
#[derive(Debug, PartialEq)]
pub(crate) enum RunPlan {
    /// Open a web page in the browser.
    Page(PathBuf),
    /// Run commands in a new console window: what it is, the tool it needs, the command line.
    Console { what: String, tool: &'static str, command: String },
}

/// Picks how to run the project in `folder`: a Node app (npm run dev/start),
/// a Python app (main.py, app.py, manage.py runserver) or a web page (index.html).
pub(crate) fn run_plan(folder: &Path) -> Result<RunPlan, String> {
    if let Ok(text) = std::fs::read_to_string(folder.join("package.json")) {
        let package: Value = serde_json::from_str(&text).map_err(|_| "package.json can't be read. Ask the assistant to fix it.")?;
        let script = ["dev", "start", "serve"].into_iter().find(|name| package["scripts"][name].is_string())
            .ok_or("This Node project has no dev or start script. Ask the assistant: \"How do I run this project?\"")?;
        let install = if folder.join("node_modules").is_dir() { "" } else { "npm install && " };
        return Ok(RunPlan::Console { what: format!("the Node app (npm run {script})"), tool: "node",
            command: format!("{install}npm run {script}") });
    }
    let python = |file: &str| folder.join(file).is_file();
    let requirements = if python("requirements.txt") { "python -m pip install -r requirements.txt && " } else { "" };
    if python("manage.py") {
        return Ok(RunPlan::Console { what: "the Django app".into(), tool: "python",
            command: format!("{requirements}python manage.py runserver") });
    }
    if let Some(file) = ["main.py", "app.py", "game.py", "run.py"].into_iter().find(|file| python(file)) {
        return Ok(RunPlan::Console { what: format!("the Python program ({file})"), tool: "python",
            command: format!("{requirements}python {file}") });
    }
    for page in ["index.html", "public/index.html", "site/index.html", "docs/index.html"] {
        if folder.join(page).is_file() { return Ok(RunPlan::Page(folder.join(page))); }
    }
    Err("The portal can't tell how to run this project yet. Ask the assistant: \"How do I run this project?\"".into())
}

/// True when the program (node, python) can be started on this PC.
pub(crate) fn tool_installed(tool: &str) -> bool {
    let mut command = std::process::Command::new(if cfg!(windows) { "where.exe" } else { "which" });
    command.arg(tool).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    hide_window(&mut command);
    command.status().is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works_out_how_to_run_a_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(run_plan(root).is_err());
        std::fs::write(root.join("index.html"), "<h1>hi</h1>").unwrap();
        assert_eq!(run_plan(root).unwrap(), RunPlan::Page(root.join("index.html")));
        std::fs::write(root.join("app.py"), "print(1)").unwrap();
        std::fs::write(root.join("requirements.txt"), "flask").unwrap();
        assert_eq!(run_plan(root).unwrap(), RunPlan::Console { what: "the Python program (app.py)".into(), tool: "python",
            command: "python -m pip install -r requirements.txt && python app.py".into() });
        std::fs::write(root.join("package.json"), r#"{"scripts":{"start":"node x","dev":"vite"}}"#).unwrap();
        assert_eq!(run_plan(root).unwrap(), RunPlan::Console { what: "the Node app (npm run dev)".into(), tool: "node",
            command: "npm install && npm run dev".into() });
        std::fs::write(root.join("package.json"), r#"{"scripts":{"build":"x"}}"#).unwrap();
        assert!(run_plan(root).is_err());
    }


    #[test]
    #[ignore = "downloads github.com/octocat/Hello-World"]
    fn clones_a_real_public_project_with_git_and_as_a_zip() {
        let with_git = clone_github("https://github.com/octocat/Hello-World", |_| {}).unwrap();
        assert!(with_git.join("README").is_file() && with_git.join(".git").is_dir());
        assert!(std::fs::read_to_string(with_git.join(".git/info/exclude")).unwrap().contains(".tta-local-project"));
        let temp = tempfile::tempdir().unwrap();
        let zip = temp.path().join("hello");
        download_zip("octocat", "Hello-World", &zip).unwrap();
        assert!(zip.join("README").is_file() && !zip.join(".git").exists());
        assert!(clone_github("https://github.com/octocat/this-project-does-not-exist-123", |_| {}).unwrap_err().contains("didn't share"));
        std::fs::remove_dir_all(&with_git).unwrap();
    }

    #[test]
    fn reads_github_links() {
        let expect = Some(("tta".to_owned(), "pet-site".to_owned()));
        for link in ["https://github.com/tta/pet-site", "https://github.com/tta/pet-site.git", "https://github.com/tta/pet-site/",
                     "github.com/tta/pet-site", "tta/pet-site", " https://github.com/tta/pet-site/tree/main/src "] {
            assert_eq!(parse_github(link), expect, "{link}");
        }
        for bad in ["https://gitlab.com/tta/pet-site", "https://github.com/tta", "https://github.com/../x", "tta/pet site",
                    "https://github.com/tta/pet-site/settings", "file:///C:/x", "tta/.git", "https://github.com/tta/pet;rm"] {
            assert_eq!(parse_github(bad), None, "{bad}");
        }
    }

    #[test]
    fn copies_a_project_without_rebuilt_folders_and_picks_free_names() {
        let root = tempfile::tempdir().unwrap();
        let source = root.path().join("site");
        std::fs::create_dir_all(source.join("node_modules/lib")).unwrap();
        std::fs::create_dir_all(source.join("css")).unwrap();
        std::fs::write(source.join("index.html"), "hi").unwrap();
        std::fs::write(source.join("css/site.css"), "body{}").unwrap();
        std::fs::write(source.join("node_modules/lib/big.js"), "x").unwrap();
        let dest = root.path().join("copy");
        let (mut files, mut bytes) = (0, 0);
        copy_dir(&source, &dest, &mut files, &mut bytes).unwrap();
        assert_eq!(files, 2);
        assert!(dest.join("css/site.css").is_file() && !dest.join("node_modules").exists());
        assert_eq!(unique_folder(root.path(), "site"), root.path().join("site-2"));
        assert_eq!(unique_folder(root.path(), "new"), root.path().join("new"));
    }
}
