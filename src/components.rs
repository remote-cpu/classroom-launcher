use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

const RELEASE_API: &str = "https://api.github.com/repos/openai/codex/releases/latest";
const RELEASE_WEB: &str = "https://github.com/openai/codex/releases/download";
const ARCHIVE_LIMIT: u64 = 512 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Progress {
    Checking,
    Downloading { received: u64, total: u64 },
    Verifying,
    Installing,
    Ready,
}

impl Progress {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Checking => "Checking the latest stable OpenAI Codex release",
            Self::Downloading { .. } => "Downloading Codex and its required components",
            Self::Verifying => "Verifying download size and SHA-256",
            Self::Installing => "Installing and checking the local Codex executable",
            Self::Ready => "Codex is ready",
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
    size: u64,
    state: String,
}

fn version(value: &str) -> Option<[u32; 3]> {
    let parts: Vec<_> = value.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty()
                || part.len() > 8
                || !part.bytes().all(|byte| byte.is_ascii_digit())
                || (part.len() > 1 && part.starts_with('0'))
        })
    {
        return None;
    }
    Some([
        parts[0].parse().ok()?,
        parts[1].parse().ok()?,
        parts[2].parse().ok()?,
    ])
}

fn target(os: &str, arch: &str) -> Result<&'static str, String> {
    match (os, arch) {
        ("macos", "aarch64") => Ok("aarch64-apple-darwin"),
        ("macos", "x86_64") => Ok("x86_64-apple-darwin"),
        ("windows", "aarch64") => Ok("aarch64-pc-windows-msvc"),
        ("windows", "x86_64") => Ok("x86_64-pc-windows-msvc"),
        _ => Err("Automatic Codex setup does not support this platform.".into()),
    }
}

fn release_asset(release: &Release, target: &str) -> Result<(String, String, u64), String> {
    let tag = &release.tag_name;
    if release.draft || release.prerelease || tag.strip_prefix("rust-v").and_then(version).is_none()
    {
        return Err("OpenAI's latest release is not a recognized stable Codex version.".into());
    }
    let name = format!("codex-package-{target}.tar.gz");
    let url = format!("{RELEASE_WEB}/{tag}/{name}");
    let mut matches = release.assets.iter().filter(|asset| asset.name == name);
    let asset = matches
        .next()
        .ok_or("This Codex release has no compatible package.")?;
    if matches.next().is_some()
        || asset.browser_download_url != url
        || asset.state != "uploaded"
        || asset.size == 0
        || asset.size > ARCHIVE_LIMIT
    {
        return Err("The official Codex release package metadata is invalid.".into());
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("The official Codex release package has no valid SHA-256 digest.")?;
    Ok((url, digest.to_ascii_lowercase(), asset.size))
}

fn component_root() -> Result<PathBuf, String> {
    let root = crate::identity::storage_root()?.join("codex-components");
    crate::identity::private_dir(&root)?;
    Ok(root)
}

fn executable_name() -> &'static str {
    if cfg!(windows) {
        "codex.exe"
    } else {
        "codex"
    }
}

fn required_files() -> Vec<String> {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let mut entries = vec![
        "codex-package.json".into(),
        format!("bin/codex{suffix}"),
        format!("bin/codex-code-mode-host{suffix}"),
        format!("bin/codex-exec-server{suffix}"),
        format!("codex-path/rg{suffix}"),
    ];
    if cfg!(windows) {
        entries.extend([
            "codex-resources/codex-command-runner.exe".into(),
            "codex-resources/codex-windows-sandbox-setup.exe".into(),
        ]);
    }
    entries
}

fn active_install(root: &Path, verify: bool) -> Option<(PathBuf, [u32; 3])> {
    let mut selected = String::new();
    File::open(root.join("active"))
        .ok()?
        .take(160)
        .read_to_string(&mut selected)
        .ok()?;
    let (release, directory) = selected.trim().split_once(' ')?;
    if !directory.starts_with("release-")
        || !directory
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
    {
        return None;
    }
    let directory = root.join(directory);
    let resolved = directory.canonicalize().ok()?;
    if resolved.parent() != Some(root.canonicalize().ok()?.as_path()) {
        return None;
    }
    let fingerprints = read_fingerprints(&directory).ok()?;
    if !required_files()
        .iter()
        .zip(fingerprints)
        .all(|(entry, expected)| {
            let path = directory.join(entry);
            path.symlink_metadata()
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
                && path
                    .canonicalize()
                    .is_ok_and(|path| path.starts_with(&resolved))
                && (!verify || file_digest(&path).is_ok_and(|digest| digest == expected))
        })
    {
        return None;
    }
    Some((
        directory.join("bin").join(executable_name()),
        version(release)?,
    ))
}

fn file_digest(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?.take(ARCHIVE_LIMIT + 1);
    let mut hash = Sha256::new();
    if io::copy(&mut file, &mut hash)? > ARCHIVE_LIMIT {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "component too large",
        ));
    }
    Ok(format!("{:x}", hash.finalize()))
}

fn write_fingerprints(directory: &Path) -> Result<(), String> {
    let verified = required_files()
        .iter()
        .map(|name| file_digest(&directory.join(name)))
        .collect::<io::Result<Vec<_>>>()
        .map_err(|_| "Could not record the verified Codex component digests.")?;
    fs::write(
        directory.join("integrity.json"),
        serde_json::to_vec(&verified)
            .map_err(|_| "Could not encode the verified Codex component digests.")?,
    )
    .map_err(|_| "Could not record the verified Codex component digests.".into())
}

fn read_fingerprints(directory: &Path) -> Result<Vec<String>, ()> {
    let verified: Vec<String> = serde_json::from_reader(
        File::open(directory.join("integrity.json"))
            .map_err(|_| ())?
            .take(2048),
    )
    .map_err(|_| ())?;
    if verified.len() != required_files().len() {
        return Err(());
    }
    Ok(verified)
}

pub(crate) fn codex_cli() -> Result<PathBuf, String> {
    active_install(&component_root()?, true)
        .map(|(executable, _)| executable)
        .ok_or_else(|| "Install Codex and required components from Classroom first.".into())
}

/// Fast GUI readiness check. The launch path verifies every component before executing it.
pub(crate) fn codex_cli_available() -> bool {
    component_root()
        .ok()
        .and_then(|root| active_install(&root, false))
        .is_some()
}

fn agent() -> Result<ureq::Agent, String> {
    let tls =
        native_tls::TlsConnector::new().map_err(|_| "The OS certificate store is unavailable.")?;
    Ok(ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(12))
        .timeout_read(Duration::from_secs(30))
        .timeout(Duration::from_secs(600))
        .tls_connector(Arc::new(tls))
        .build())
}

// A busy school network can exhaust GitHub's anonymous API quota. Only use the
// reviewed package if the official stable-release page still points at that version.
fn pinned_stable(location: Option<&str>, target: &str) -> Result<Release, String> {
    let tag = "rust-v0.175.0";
    if location != Some("https://github.com/openai/codex/releases/tag/rust-v0.175.0") {
        return Err("GitHub's release API is rate-limited. Try again after its limit resets.".into());
    }
    let (sha, size) = match target {
        "aarch64-apple-darwin" => ("b945d88aa513c6eaa7bb8cacf8e81622e87653e72b205babacd8962362000915", 167643989),
        "x86_64-apple-darwin" => ("a90885a085ac952293f87ce98e521948bf9cdb2482e003a76bc64a862e67932c", 181420139),
        "aarch64-pc-windows-msvc" => ("0c67784fd30b62f56fa707cd734f8af5cfee473a4b4276a0a74ea292b979e477", 182886016),
        "x86_64-pc-windows-msvc" => ("d573b2f9ccf380d05a1628b2e17c991230e7efa7064c6899c98653c019a51886", 198048919),
        _ => return Err("No reviewed Codex package for this platform.".into()),
    };
    let name = format!("codex-package-{target}.tar.gz");
    Ok(Release { tag_name: tag.into(), prerelease: false, draft: false, assets: vec![Asset {
        browser_download_url: format!("{RELEASE_WEB}/{tag}/{name}"), name,
        digest: Some(format!("sha256:{sha}")), size, state: "uploaded".into(),
    }] })
}

fn release_metadata(agent: &ureq::Agent, target: &str) -> Result<Release, String> {
    let response = match agent.get(RELEASE_API)
        .set("User-Agent", "TTA-Classroom")
        .set("Accept", "application/vnd.github+json").call() {
        Ok(response) => response,
        Err(ureq::Error::Status(code, response)) if matches!(code, 403 | 429)
            && response.header("x-ratelimit-remaining") == Some("0") => {
            let stable = agent.head("https://github.com/openai/codex/releases/latest")
                .set("User-Agent", "TTA-Classroom").call()
                .map_err(|_| "Could not verify OpenAI's latest stable release.")?;
            if stable.status() != 302 { return Err("Could not verify OpenAI's latest stable release.".into()); }
            return pinned_stable(stable.header("Location"), target);
        }
        Err(_) => return Err("Could not check OpenAI's official Codex releases. Try again when online.".into()),
    };
    if response.status() != 200 {
        return Err("OpenAI's official Codex release metadata is unavailable.".into());
    }
    serde_json::from_reader(response.into_reader().take(2 * 1024 * 1024))
        .map_err(|_| "OpenAI's official Codex release metadata could not be read.".into())
}

fn release_redirect(url: &str) -> bool {
    url.strip_prefix("https://")
        .and_then(|path| path.split_once('/'))
        .is_some_and(|(host, _)| {
            matches!(
                host,
                "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
            )
        })
}

fn asset_response(agent: &ureq::Agent, mut url: String) -> Result<ureq::Response, String> {
    for _ in 0..4 {
        let response = agent
            .get(&url)
            .set("User-Agent", "TTA-Classroom")
            .set("Accept-Encoding", "identity")
            .call()
            .map_err(|_| "Could not download the official Codex package. Try again when online.")?;
        match response.status() {
            200 => return Ok(response),
            301 | 302 | 303 | 307 | 308 => {
                url = response
                    .header("Location")
                    .filter(|value| release_redirect(value))
                    .ok_or("The official download redirected to an unrecognized location.")?
                    .into();
            }
            _ => return Err("The official Codex package is unavailable.".into()),
        }
    }
    Err("The official Codex download redirected too many times.".into())
}

fn save_download(
    mut response: impl Read,
    mut file: impl Write,
    expected_size: u64,
    expected_digest: &str,
    progress: &mut impl FnMut(Progress),
) -> Result<(), String> {
    let mut hasher = Sha256::new();
    let mut count = 0;
    let mut buffer = [0; 64 * 1024];
    let mut last = Instant::now();
    progress(Progress::Downloading {
        received: 0,
        total: expected_size,
    });
    loop {
        let read = response
            .read(&mut buffer)
            .map_err(|_| "Codex download was interrupted. Retry the install.")?;
        if read == 0 {
            break;
        }
        count += read as u64;
        if count > expected_size {
            return Err("The Codex download exceeded the official package size.".into());
        }
        file.write_all(&buffer[..read])
            .map_err(|_| "Could not save the Codex download. Check free disk space.")?;
        hasher.update(&buffer[..read]);
        if last.elapsed() >= Duration::from_millis(250) || count == expected_size {
            progress(Progress::Downloading {
                received: count,
                total: expected_size,
            });
            last = Instant::now();
        }
    }
    progress(Progress::Verifying);
    if count != expected_size || format!("{:x}", hasher.finalize()) != expected_digest {
        return Err(
            "The official size or SHA-256 did not match the Codex download. Nothing was installed."
                .into(),
        );
    }
    Ok(())
}

fn system_tar() -> Result<PathBuf, String> {
    #[cfg(windows)]
    let path = {
        // The process environment cannot select the system executable.
        let mut system = [0u16; 260];
        #[link(name = "kernel32")]
        extern "system" {
            fn GetSystemDirectoryW(buffer: *mut u16, size: u32) -> u32;
        }
        let len = unsafe { GetSystemDirectoryW(system.as_mut_ptr(), system.len() as u32) } as usize;
        if len == 0 || len >= system.len() {
            return Err("The Windows system directory could not be found.".into());
        }
        use std::os::windows::ffi::OsStringExt;
        PathBuf::from(std::ffi::OsString::from_wide(&system[..len])).join("tar.exe")
    };
    #[cfg(not(windows))]
    let path = PathBuf::from("/usr/bin/tar");
    if path.is_file() {
        Ok(path)
    } else {
        Err(
            "The OS archive component is unavailable. Update the operating system and retry."
                .into(),
        )
    }
}

fn hidden_command(path: &Path) -> Command {
    let mut command = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command.stdin(Stdio::null()).stderr(Stdio::null());
    command
}

fn unpack(archive: &Path, destination: &Path) -> Result<(), String> {
    let tar = system_tar()?;
    for name in required_files() {
        let path = destination.join(&name);
        crate::identity::private_dir(path.parent().ok_or("The Codex package path is invalid.")?)?;
        let mut file =
            File::create(&path).map_err(|_| "Could not write a required Codex component.")?;
        let mut reader = hidden_command(&tar)
            .arg("-xOf")
            .arg(archive)
            .arg(&name)
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| "Could not open the verified Codex archive.")?;
        let output = reader.stdout.take().expect("archive process uses a pipe");
        let copied = io::copy(&mut output.take(ARCHIVE_LIMIT + 1), &mut file);
        let valid_size = matches!(copied, Ok(size) if size > 0 && size <= ARCHIVE_LIMIT);
        if !valid_size {
            let _ = reader.kill();
        }
        if !reader.wait().is_ok_and(|status| status.success()) || !valid_size {
            return Err(format!(
                "Could not extract required Codex component {name}."
            ));
        }
        if name != "codex-package.json" {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(fs::Permissions::from_mode(0o700))
                    .map_err(|_| "Could not set local Codex executable permissions.")?;
            }
            #[cfg(windows)]
            {
                use std::ffi::OsString;
                let mut stream: OsString = path.into_os_string();
                stream.push(":Zone.Identifier");
                fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n").map_err(|_| {
                    "Could not preserve Windows Internet-zone provenance for Codex."
                })?;
            }
        }
    }
    Ok(())
}

fn verify_signatures(directory: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    for entry in required_files()
        .into_iter()
        .filter(|entry| entry != "codex-package.json")
    {
        let status = hidden_command(Path::new("/usr/bin/codesign"))
            .args([
                "--verify",
                "--strict",
                "-R=anchor apple generic and certificate leaf[subject.OU] = \"2DC432GLL2\"",
            ])
            .arg(directory.join(&entry))
            .stdout(Stdio::null())
            .status();
        if !status.is_ok_and(|status| status.success()) {
            return Err(format!(
                "macOS could not verify OpenAI's code signature for {entry}."
            ));
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = directory;
    Ok(())
}

fn probe(executable: &Path, directory: &Path, arguments: &[&str]) -> Result<String, String> {
    let home = tempfile::tempdir_in(directory)
        .map_err(|_| "Could not prepare an isolated Codex startup check.")?;
    let output = tempfile::tempfile_in(home.path())
        .map_err(|_| "Could not check the installed Codex version.")?;
    let mut child = hidden_command(executable)
        .args(arguments)
        .current_dir(home.path())
        .env("CODEX_HOME", home.path())
        .stdout(
            output
                .try_clone()
                .map_err(|_| "Could not check the installed Codex version.")?,
        )
        .spawn()
        .map_err(|_| "The verified Codex executable could not start on this OS.")?;
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) if start.elapsed() < Duration::from_secs(15) => {
                std::thread::sleep(Duration::from_millis(25));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("The verified Codex executable did not pass its startup check.".into());
            }
        }
    }
    let mut contents = String::new();
    let mut output = output;
    use std::io::{Seek, SeekFrom};
    output
        .seek(SeekFrom::Start(0))
        .map_err(|_| "Could not read the installed Codex version.")?;
    output
        .take(64 * 1024)
        .read_to_string(&mut contents)
        .map_err(|_| "Could not read the installed Codex version.")?;
    Ok(contents)
}

fn verify_execution(directory: &Path, expected: &str) -> Result<(), String> {
    let executable = directory.join("bin").join(executable_name());
    if probe(&executable, directory, &["--version"])?
        .trim()
        .strip_prefix("codex-cli ")
        != Some(expected)
    {
        return Err("The installed Codex version did not match the official release.".into());
    }
    let help = probe(
        &executable,
        directory,
        &[
            "exec",
            "--strict-config",
            "--ignore-user-config",
            "--ignore-rules",
            "--disable",
            "hooks",
            "--json",
            "--skip-git-repo-check",
            "resume",
            "--help",
        ],
    )?;
    if !help.contains("SESSION_ID") {
        return Err(
            "The verified Codex version does not support resuming Classroom conversations.".into(),
        );
    }
    Ok(())
}

pub(crate) fn install_codex_cli(mut progress: impl FnMut(Progress)) -> Result<PathBuf, String> {
    progress(Progress::Checking);
    let target = target(std::env::consts::OS, std::env::consts::ARCH)?;
    let root = component_root()?;
    let _lock = crate::identity::exclusive_file(&root.join("install.lock"))
        .map_err(|_| "Could not lock the private Codex installer. If another install is running, wait for it to finish.")?;
    let agent = agent()?;
    let release = release_metadata(&agent, target)?;
    let (url, digest, size) = release_asset(&release, target)?;
    let available = &release.tag_name["rust-v".len()..];
    if let Some((existing, installed)) = active_install(&root, true) {
        if installed >= version(available).ok_or("The Codex release version is invalid.")? {
            progress(Progress::Ready);
            return Ok(existing);
        }
    }

    let mut archive = tempfile::NamedTempFile::new_in(&root)
        .map_err(|_| "Could not prepare the Codex download.")?;
    save_download(
        asset_response(&agent, url)?.into_reader(),
        archive.as_file_mut(),
        size,
        &digest,
        &mut progress,
    )?;
    archive
        .as_file()
        .sync_all()
        .map_err(|_| "Could not save the verified Codex download.")?;
    progress(Progress::Installing);
    let stage = new_stage(&root)?;
    unpack(archive.path(), stage.path())?;
    verify_signatures(stage.path())?;
    verify_execution(stage.path(), available)?;
    write_fingerprints(stage.path())?;
    let installed = activate(&root, stage, available)?;
    progress(Progress::Ready);
    Ok(installed)
}

fn new_stage(root: &Path) -> Result<tempfile::TempDir, String> {
    let mut builder = tempfile::Builder::new();
    builder.prefix("release-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o700));
    }
    let stage = builder
        .tempdir_in(root)
        .map_err(|_| "Could not prepare the new private Codex version.")?;
    crate::identity::private_dir(stage.path())?;
    Ok(stage)
}

fn activate(root: &Path, stage: tempfile::TempDir, available: &str) -> Result<PathBuf, String> {
    let directory = stage
        .path()
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("The install path is invalid.")?;
    let mut marker = tempfile::NamedTempFile::new_in(root)
        .map_err(|_| "Could not prepare to activate the new Codex version.")?;
    writeln!(marker, "{available} {directory}")
        .and_then(|_| marker.as_file().sync_all())
        .map_err(|_| "Could not record the new Codex version.")?;
    marker
        .persist(root.join("active"))
        .map_err(|_| "Could not activate the new Codex version.")?;
    Ok(stage.keep().join("bin").join(executable_name()))
}

#[cfg(test)]
mod tests;
