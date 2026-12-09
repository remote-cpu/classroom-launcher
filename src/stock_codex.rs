//! Local admission and launch plan for a separately scoped, operator-installed Codex profile.
use crate::identity::{NativeDevice, Role};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Ready,
    SignedOut,
    SharedDevice,
    NoGrant,
    NoWindowsProfile,
    NoWindowsGrant,
    WindowsReady,
}

impl Access {
    pub fn message(self) -> &'static str {
        match self {
            Self::Ready => "Use the authorized Codex profile with a local project.",
            Self::SignedOut => "Sign in to check your coding access.",
            Self::SharedDevice => "The scoped Codex profile is available only on a remembered private device.",
            Self::NoGrant => "Classroom Desktop has no scoped Codex profile for this account on this Mac. OpenCode remains available.",
            Self::NoWindowsProfile => "A verified stock Codex CLI has not been set up for this Windows account. OpenCode remains available.",
            Self::NoWindowsGrant => "This Windows Codex CLI route requires a verified enrolled staff account. OpenCode remains available.",
            Self::WindowsReady => "Open stock Codex CLI with a local project, subject to Classroom Claude availability.",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    version: u8,
    account_sha256: String,
    profile_sha256: String,
    helper_sha256: String,
    client_sha256: String,
}

fn hash(value: impl AsRef<[u8]>) -> String {
    Sha256::digest(value).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn account_hash(seat: &str) -> String {
    hash(format!("tta-stock-codex-owner-v1\0staff\0{seat}"))
}

fn access(device: Option<&NativeDevice>, windows: bool, binding: Option<&Binding>) -> Access {
    let Some(device) = device.filter(|device| device.active()) else { return Access::SignedOut; };
    account_access(device.role(), device.seat(), device.remembered(), windows, binding)
}

fn account_access(role: Role, seat: &str, remembered: bool, windows: bool, binding: Option<&Binding>) -> Access {
    if windows { return Access::NoWindowsProfile; }
    if role != Role::Staff { return Access::NoGrant; }
    let permitted = binding.is_some_and(|binding| binding.version == 1
        && binding.account_sha256 == account_hash(seat));
    if !permitted { return Access::NoGrant; }
    if !remembered { return Access::SharedDevice; }
    Access::Ready
}

#[cfg(any(windows, test))]
mod windows;

#[cfg(windows)]
pub use windows::{device_access, windows_launch};

#[cfg(target_os = "macos")]
pub use mac::{device_access, Launch, Profile};

#[cfg(target_os = "macos")]
mod mac {
    use super::*;
    use std::{
        ffi::OsString,
        fs::{self, File},
        io::Read,
        os::unix::fs::MetadataExt,
        path::{Path, PathBuf},
        process::{Command, Stdio},
    };

    const APP: &str = "/Applications/ChatGPT.app";
    const BINARY: &str = "/Applications/ChatGPT.app/Contents/MacOS/ChatGPT";
    const PYTHON: &str = "/Library/Frameworks/Python.framework/Versions/3.13/bin/python3";
    const REQUIREMENT: &str = r#"-R=identifier "com.openai.codex" and anchor apple generic and certificate leaf[subject.OU] = "2DC432GLL2""#;

    extern "C" { fn getuid() -> u32; }

    #[derive(Debug, PartialEq, Eq)]
    pub enum Launch {
        Opened,
        AlreadyOpen(u32),
    }

    pub struct Profile {
        root: PathBuf,
        owner_home: PathBuf,
    }

    pub fn device_access(device: Option<&NativeDevice>) -> Access {
        let metadata = Profile::discover().and_then(|profile| profile.binding());
        access(device, false, metadata.as_ref().ok())
    }

    impl Profile {
        pub fn discover() -> Result<Self, String> {
            let home = std::env::var_os("HOME").map(PathBuf::from)
                .filter(|path| path.is_absolute() && path.parent().is_some())
                .ok_or("The private home folder is unavailable.")?;
            let root = home.join("Library/Application Support/TTA Stock Codex Desktop");
            private_dir(&root)?;
            Ok(Self { root, owner_home: home })
        }

        fn binding(&self) -> Result<Binding, String> {
            let bytes = private_bytes(&self.root.join("classroom-codex-binding.json"), 2048)?;
            serde_json::from_slice(&bytes).map_err(|_| "The local Codex enrollment is invalid.".into())
        }

        // Keep the native desktop's isolated state and operator-approved profile exactly as installed.
        pub fn authorize(&self, device: &NativeDevice) -> Result<(), String> {
            let binding = self.binding()?;
            let scope = access(Some(device), false, Some(&binding));
            if scope != Access::Ready { return Err(scope.message().into()); }
            self.validate_installed(&binding)
        }

        fn validate_installed(&self, binding: &Binding) -> Result<(), String> {
            if binding.version != 1 { return Err("The local Codex enrollment is invalid.".into()); }
            let config = self.root.join("home/config.toml");
            let helper = self.root.join("gateway-client/desktop_session.py");
            let client = self.root.join("gateway-client/gateway_client.py");
            for child in ["home", "window", "gateway-client"] { private_dir(&self.root.join(child))?; }
            if hash(private_bytes(&config, 65_536)?) != binding.profile_sha256
                || hash(private_bytes(&helper, 65_536)?) != binding.helper_sha256
                || hash(private_bytes(&client, 65_536)?) != binding.client_sha256 {
                return Err("The installed Codex profile changed. Reverify its Classroom enrollment before using it.".into());
            }
            let verified = Command::new("/usr/bin/codesign")
                .args(["--verify", "--strict", REQUIREMENT, APP])
                .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()
                .is_ok_and(|status| status.success());
            if !verified || !Path::new(PYTHON).is_file() {
                return Err("The approved Codex Desktop or its existing gateway helper is unavailable.".into());
            }
            Ok(())
        }

        pub fn still_scoped_window(&self, pid: u32) -> bool {
            running_profile(&self.marker()).is_ok_and(|observed| observed == Some(pid))
        }

        fn marker(&self) -> OsString {
            let mut marker = OsString::from("--user-data-dir=");
            marker.push(self.root.join("window"));
            marker
        }

        pub fn folder(&self, selected: &Path) -> Result<PathBuf, String> {
            let folder = crate::checkout::selected_root(selected)?;
            let relative = folder.strip_prefix(&self.owner_home)
                .map_err(|_| "Choose a dedicated project folder in your Mac home directory.")?;
            if relative.as_os_str().is_empty()
                || relative.components().any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
                || relative.starts_with("Library") {
                return Err("Choose a dedicated project folder outside account, Library and settings folders.".into());
            }
            Ok(folder)
        }

        fn open_arguments(&self, folder: &Path) -> Vec<OsString> {
            let mut profile = OsString::from("CODEX_HOME=");
            profile.push(self.root.join("home"));
            let mut window = OsString::from("CODEX_ELECTRON_USER_DATA_PATH=");
            window.push(self.root.join("window"));
            let mut project = OsString::from("--open-project=");
            project.push(folder);
            vec!["-n".into(), "--env".into(), profile, "--env".into(), window,
                 APP.into(), "--args".into(), self.marker(), project]
        }

        pub fn launch(&self, device: &NativeDevice, selected: &Path) -> Result<Launch, String> {
            self.authorize(device)?;
            let folder = self.folder(selected)?;
            // Authenticate with the current Classroom grant before touching the separate profile.
            // Its own installed helper authenticates with the existing owner gateway independently.
            crate::coding::projects(device)?;
            let active_profile = running_profile(&self.marker())?;
            if !device.active() { return Err("Sign in again before opening Codex.".into()); }
            let launched = if let Some(pid) = active_profile {
                Launch::AlreadyOpen(pid)
            } else {
                let opened = Command::new("/usr/bin/open").args(self.open_arguments(&folder))
                    .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status()
                    .map_err(|_| "macOS could not open the authorized Codex profile.")?;
                if !opened.success() { return Err("macOS could not open the authorized Codex profile.".into()); }
                Launch::Opened
            };
            let helper = Command::new(PYTHON).arg(self.root.join("gateway-client/desktop_session.py"))
                .arg("--start").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
                .status().is_ok_and(|status| status.success());
            if helper { Ok(launched) } else {
                Err("The isolated Codex window was found or opened, but the existing gateway helper could not start.".into())
            }
        }
    }

    fn running_profile(marker: &std::ffi::OsStr) -> Result<Option<u32>, String> {
        const ERROR: &str = "Could not safely identify the scoped Codex window.";
        let marker = marker.to_str().ok_or(ERROR)?;
        let list = Command::new("/usr/bin/pgrep").args(["-x", "ChatGPT"])
            .output().map_err(|_| ERROR)?;
        if list.status.code() == Some(1) { return Ok(None); }
        if !list.status.success() || list.stdout.len() > 1024 { return Err(ERROR.into()); }
        let pids = std::str::from_utf8(&list.stdout).map_err(|_| ERROR)?;
        for pid in pids.lines().map(str::trim) {
            if pid.parse::<u32>().is_err() { return Err(ERROR.into()); }
            let process = Command::new("/bin/ps").args(["-ww", "-p", pid, "-o", "pid=", "-o", "command="])
                .output().map_err(|_| ERROR)?;
            if process.status.code() == Some(1) { continue; }
            if !process.status.success() || process.stdout.len() > 8192 { return Err(ERROR.into()); }
            let command = std::str::from_utf8(&process.stdout).map_err(|_| ERROR)?;
            if let Some(pid) = profile_pid(command, marker) { return Ok(Some(pid)); }
        }
        Ok(None)
    }

    fn profile_pid(list: &str, marker: &str) -> Option<u32> {
        list.lines().find_map(|line| {
            let (pid, command) = line.trim().split_once(char::is_whitespace)?;
            let args = command.trim_start().strip_prefix(BINARY)?.strip_prefix(' ')?;
            let (_, suffix) = args.split_once(marker)?;
            let prefix = args.find(marker)?;
            let delimited = (prefix == 0 || args.as_bytes()[prefix - 1] == b' ')
                && (suffix.is_empty() || suffix.starts_with(' '));
            delimited.then(|| pid.parse().ok()).flatten()
        })
    }

    fn private_dir(path: &Path) -> Result<(), String> {
        let metadata = fs::symlink_metadata(path).map_err(|_| "The scoped Codex profile is unavailable.")?;
        if !metadata.is_dir() || metadata.uid() != unsafe { getuid() }
            || metadata.mode() & 0o077 != 0
            || path.ancestors().any(|ancestor| ancestor.is_symlink()) {
            return Err("The scoped Codex profile must be in your private local folders.".into());
        }
        Ok(())
    }

    fn private_bytes(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
        let metadata = fs::symlink_metadata(path).map_err(|_| "The scoped Codex enrollment is unavailable.")?;
        if !metadata.is_file() || metadata.nlink() != 1 || metadata.uid() != unsafe { getuid() }
            || metadata.mode() & 0o077 != 0 || metadata.len() > limit {
            return Err("The scoped Codex enrollment must be private.".into());
        }
        let mut bytes = Vec::new();
        File::open(path).and_then(|file| file.take(limit + 1).read_to_end(&mut bytes))
            .map_err(|_| "Could not read the scoped Codex enrollment.")?;
        if bytes.len() as u64 > limit { return Err("The scoped Codex enrollment is too large.".into()); }
        Ok(bytes)
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        #[ignore = "read-only probe requires this Mac's already-installed owner profile"]
        fn validate_existing_native_profile_metadata() {
            let actual = Profile::discover().unwrap();
            let binding = actual.binding().unwrap();
            actual.validate_installed(&binding).unwrap();
            let marker = actual.marker();
            assert!(running_profile(&marker).unwrap().is_some(), "The scoped stock window is not running");
            println!("Verified installed profile integrity, official signature and exact running scoped window. No credentials or provider calls.");
        }

        #[test]
        fn cold_open_never_targets_the_default_profile_and_keeps_space_paths_literal() {
            let profile = Profile {
                root: "/Users/Synthetic User/Library/Application Support/TTA Stock Codex Desktop".into(),
                owner_home: "/Users/Synthetic User".into(),
            };
            let args = profile.open_arguments(Path::new("/Users/Synthetic User/example app"));
            assert_eq!(args[0], "-n");
            assert_eq!(args[2], "CODEX_HOME=/Users/Synthetic User/Library/Application Support/TTA Stock Codex Desktop/home");
            assert_eq!(args[4], "CODEX_ELECTRON_USER_DATA_PATH=/Users/Synthetic User/Library/Application Support/TTA Stock Codex Desktop/window");
            assert_eq!(args[8], "--open-project=/Users/Synthetic User/example app");
        }

        #[test]
        fn active_check_ignores_primary_helpers_and_other_profile_prefix_matches() {
            let marker = "--user-data-dir=/Parents and Spaces/owner-profile";
            let source = format!("  200 {BINARY}\n  201 {BINARY} {marker}-backup\n  202 {BINARY}Helper {marker}\n  203 {BINARY} {marker} --open-project=/test path\n");
            assert_eq!(profile_pid(&source, marker), Some(203));
        }

        #[test]
        fn folder_validation_rejects_account_directories_and_redirects() {
            let temp = tempfile::tempdir().unwrap();
            let home = temp.path().canonicalize().unwrap();
            let profile = Profile { root: home.join("Library"), owner_home: home.clone() };
            let project = home.join("My project");
            let settings = home.join(".codex");
            fs::create_dir(&project).unwrap();
            fs::create_dir(&settings).unwrap();
            std::os::unix::fs::symlink(&project, home.join("redirect")).unwrap();
            assert_eq!(profile.folder(&project).unwrap(), project);
            assert!(profile.folder(&home).is_err());
            assert!(profile.folder(&settings).is_err());
            assert!(profile.folder(&home.join("redirect")).is_err());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denies_unbound_staff_and_student_and_does_not_claim_windows_access() {
        let staff = crate::identity::fixture_portal(Role::Staff, |_, _| panic!("Admission is offline"));
        let student = crate::identity::fixture_portal(Role::Student, |_, _| panic!("Admission is offline"));
        let binding = Binding {
            version: 1, account_sha256: account_hash(staff.seat()),
            profile_sha256: String::new(), helper_sha256: String::new(), client_sha256: String::new(),
        };
        assert_eq!(access(None, false, Some(&binding)), Access::SignedOut);
        assert_eq!(access(Some(&student), false, Some(&binding)), Access::NoGrant);
        assert_eq!(access(Some(&staff), false, None), Access::NoGrant);
        assert_eq!(access(Some(&staff), false, Some(&binding)), Access::SharedDevice);
        assert_eq!(access(Some(&staff), true, Some(&binding)), Access::NoWindowsProfile);
        assert_eq!(account_access(Role::Staff, staff.seat(), true, false, Some(&binding)), Access::Ready);
        assert_eq!(account_access(Role::Staff, "different-fixture", true, false, Some(&binding)), Access::NoGrant);
    }
}
