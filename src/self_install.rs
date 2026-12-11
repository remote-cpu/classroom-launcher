//! One-click install for the downloaded portal .exe: no PowerShell script, no
//! administrator. Opening a downloaded copy offers to install (or update) it in
//! %LOCALAPPDATA%\Programs\TTA AI Portal with Start menu and desktop shortcuts
//! and an entry in Settings > Apps, which uninstalls it again.

use std::path::{Path, PathBuf};
use std::process::Command;

const NAME: &str = "The Tech Academy AI Portal";
const KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\TTAAIPortal";

fn install_dir() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("Programs").join("TTA AI Portal"))
}

pub(crate) fn installed_exe() -> Option<PathBuf> {
    install_dir().map(|dir| dir.join("TTA AI Portal.exe"))
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a.to_string_lossy().eq_ignore_ascii_case(&b.to_string_lossy()),
    }
}

fn hidden(command: &mut Command) -> &mut Command {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x0800_0000)
}

fn special_folder(name: &str) -> Option<PathBuf> {
    // Start menu "Programs" and the Desktop, as the shell reports them (OneDrive may move the Desktop).
    let output = hidden(Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &format!("[Environment]::GetFolderPath('{name}')")]))
        .output().ok()?;
    let path = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

fn quote(path: &Path) -> String {
    format!("'{}'", path.display().to_string().replace('\'', "''"))
}

fn shortcuts() -> Vec<PathBuf> {
    [("Programs", format!("{NAME}.lnk")), ("Desktop", "TTA AI Portal.lnk".to_owned())].into_iter()
        .filter_map(|(folder, file)| special_folder(folder).map(|path| path.join(file)))
        .collect()
}

fn make_shortcuts(exe: &Path, dir: &Path) {
    for link in shortcuts() {
        let script = format!(
            "$s=(New-Object -ComObject WScript.Shell).CreateShortcut({}); $s.TargetPath={}; $s.WorkingDirectory={}; \
             $s.IconLocation={}; $s.Description='Ask TTA AI, code and open school apps'; $s.Save()",
            quote(&link), quote(exe), quote(dir), quote(&PathBuf::from(format!("{},0", exe.display()))));
        let _ = hidden(Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script])).status();
    }
}

fn reg(args: &[&str]) {
    let _ = hidden(Command::new("reg.exe").args(args)).status();
}

/// Closes other running copies of the portal (not this one), waiting up to 5 s,
/// then forcing any that remain.
fn close_others() {
    for name in ["TTA AI Portal.exe", "TTA Classroom.exe"] {
        let filter = format!("PID ne {}", std::process::id());
        let _ = hidden(Command::new("taskkill.exe").args(["/IM", name, "/FI", &filter])).status();
    }
    std::thread::sleep(std::time::Duration::from_secs(2));
}

fn copy_in(source: &Path, target: &Path) -> Result<(), String> {
    for attempt in 0..20 {
        if std::fs::copy(source, target).is_ok() { return Ok(()); }
        if attempt == 10 {
            for name in ["TTA AI Portal.exe", "TTA Classroom.exe"] {
                let filter = format!("PID ne {}", std::process::id());
                let _ = hidden(Command::new("taskkill.exe").args(["/F", "/IM", name, "/FI", &filter])).status();
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(500));
    }
    Err(format!("Close {NAME} and open the download again."))
}

fn installed_version(exe: &Path) -> Option<String> {
    let script = format!("(Get-Item -LiteralPath {}).VersionInfo.ProductVersion", quote(exe));
    let output = hidden(Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script])).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

fn newer(candidate: &str, current: &str) -> bool {
    let parse = |text: &str| text.split('.').map(|part| part.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    parse(candidate) > parse(current)
}

/// Installs this .exe. Returns the installed path.
pub(crate) fn install() -> Result<PathBuf, String> {
    let source = std::env::current_exe().map_err(|_| "This program's location is unknown.")?;
    let dir = install_dir().ok_or("The Windows apps folder is unavailable.")?;
    let exe = dir.join("TTA AI Portal.exe");
    close_others();
    std::fs::create_dir_all(&dir).map_err(|_| format!("Could not create {}.", dir.display()))?;
    copy_in(&source, &exe)?;
    // The older "TTA Classroom" install this app replaces.
    if let Some(base) = std::env::var_os("LOCALAPPDATA") {
        let _ = std::fs::remove_dir_all(PathBuf::from(base).join("Programs").join("TTA Classroom"));
    }
    reg(&["delete", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\TTAClassroom", "/f"]);
    for folder in ["Programs", "Desktop"] {
        if let Some(path) = special_folder(folder) { let _ = std::fs::remove_file(path.join("TTA Classroom.lnk")); }
    }
    make_shortcuts(&exe, &dir);
    let exe_text = exe.display().to_string();
    let size_kb = std::fs::metadata(&exe).map(|meta| meta.len() / 1024).unwrap_or(0).to_string();
    for (name, value) in [("DisplayName", NAME.to_owned()), ("DisplayVersion", crate::VERSION.to_owned()),
                          ("Publisher", "The Tech Academy".to_owned()), ("DisplayIcon", format!("{exe_text},0")),
                          ("InstallLocation", dir.display().to_string()), ("UninstallString", format!("\"{exe_text}\" --uninstall"))] {
        reg(&["add", KEY, "/v", name, "/t", "REG_SZ", "/d", &value, "/f"]);
    }
    for (name, value) in [("NoModify", "1"), ("NoRepair", "1"), ("EstimatedSize", size_kb.as_str())] {
        reg(&["add", KEY, "/v", name, "/t", "REG_DWORD", "/d", value, "/f"]);
    }
    crate::diagnostics::log(&format!("Installed {} into {}", crate::VERSION, dir.display()));
    Ok(exe)
}

/// Runs before the window opens. When this is a downloaded copy, offers to
/// install it; returns true when the caller should exit (the installed copy was started).
pub(crate) fn offer_install() -> bool {
    if std::env::args_os().len() > 1 { return false; }
    let (Ok(current), Some(target)) = (std::env::current_exe(), installed_exe()) else { return false; };
    if same_file(&current, &target) { return false; }
    // A development build run from the project's target folder never offers itself.
    if current.components().any(|part| part.as_os_str() == "target") { return false; }
    let installed = target.is_file().then(|| installed_version(&target)).flatten();
    let question = match &installed {
        Some(version) if version == crate::VERSION =>
            format!("{NAME} {version} is already installed.\n\nOpen the installed copy instead? (Choose No to run this copy without installing.)"),
        Some(version) if newer(version, crate::VERSION) =>
            format!("A newer version ({version}) is already installed. This file is {}.\n\nOpen the installed copy instead?", crate::VERSION),
        Some(version) =>
            format!("Update {NAME} from {version} to {}?\n\nYour sign-in, chats and projects are kept. The open portal will close.", crate::VERSION),
        None =>
            format!("Install {NAME} {} on this PC?\n\nIt adds Start menu and desktop shortcuts and appears in Settings > Apps, where you can uninstall it. No administrator rights are needed.\n\nChoose No to run it once without installing.", crate::VERSION),
    };
    if crate::windows_ui::ask_question(NAME, &question) != 6 { return false; }
    let open_existing = installed.as_deref().is_some_and(|version| !newer(crate::VERSION, version));
    let exe = if open_existing { target } else {
        match install() {
            Ok(exe) => exe,
            Err(error) => { crate::windows_ui::ask_question(NAME, &format!("Installation did not finish: {error}")); return false; }
        }
    };
    Command::new(&exe).current_dir(exe.parent().unwrap_or(Path::new("."))).spawn().is_ok()
}

/// "--uninstall", from Settings > Apps. Projects in C:\TTA Projects are kept.
pub(crate) fn uninstall() {
    if crate::windows_ui::ask_question(NAME, &format!("Remove {NAME} from this PC?\n\nYour projects in C:\\TTA Projects are kept.")) != 6 { return; }
    close_others();
    if let Some(dir) = install_dir() {
        for link in shortcuts() { let _ = std::fs::remove_file(link); }
        reg(&["delete", KEY, "/f"]);
        // This program runs from the folder being removed, so remove it once it has exited.
        use std::os::windows::process::CommandExt;
        let _ = hidden(Command::new("cmd.exe").raw_arg(format!("/c timeout /t 2 >nul & rmdir /s /q \"{}\"", dir.display()))).spawn();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn compares_versions_numerically() {
        assert!(super::newer("0.1.19", "0.1.9"));
        assert!(super::newer("0.2.0", "0.1.30"));
        assert!(!super::newer("0.1.19", "0.1.19"));
        assert!(!super::newer("0.1.8", "0.1.19"));
    }
}
