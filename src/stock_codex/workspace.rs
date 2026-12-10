//! Isolated stock Codex CLI sessions for both Classroom roles.
use super::{hash, Access};
use crate::identity::{NativeDevice, Role};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    StaffClaude,
    StudentAuto,
}

impl Route {
    fn account(device: &NativeDevice) -> Option<Self> {
        match device.role() {
            Role::Staff if google_staff_seat(device.seat()) => Some(Self::StaffClaude),
            Role::Student => Some(Self::StudentAuto),
            Role::Staff => None,
        }
    }

    fn model(self) -> &'static str {
        match self {
            Self::StaffClaude => "claude-haiku-4-5-20251001",
            Self::StudentAuto => "tta-auto",
        }
    }

    fn provider(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::StaffClaude => ("tta_classroom_claude", "TTA Classroom Claude", "anthropic"),
            Self::StudentAuto => ("tta_classroom_student", "TTA Auto", "tta"),
        }
    }

    fn endpoint(self, project: &str) -> Result<String, String> {
        match self {
            Self::StaffClaude => Ok("/ct183/claude-codex/v1".into()),
            Self::StudentAuto if crate::coding::valid_project(project) => {
                Ok(format!("/ct183/student/codex/{project}/v1"))
            }
            Self::StudentAuto => Err("The student project ID is invalid.".into()),
        }
    }

    fn available(self, catalog: &serde_json::Value) -> bool {
        catalog["data"].as_array().is_some_and(|rows| {
            (self == Self::StaffClaude || rows.len() == 1)
                && rows
                    .iter()
                    .any(|row| row["id"] == self.model() && row["owned_by"] == self.provider().2)
        })
    }

    fn unavailable(self) -> &'static str {
        match self {
            Self::StaffClaude => "Classroom has no funded Claude model available for this signed-in project.",
            Self::StudentAuto => "TTA Auto is unavailable for this signed-in project. OpenCode remains available.",
        }
    }
}

fn account_access(device: Option<&NativeDevice>) -> Access {
    let Some(device) = device.filter(|device| device.active()) else {
        return Access::SignedOut;
    };
    if Route::account(device).is_none() {
        return Access::NoGrant;
    }
    if !device.remembered() {
        return Access::SharedDevice;
    }
    Access::Ready
}

fn google_staff_seat(seat: &str) -> bool {
    seat.strip_prefix("ct183-google-staff-")
        .is_some_and(|suffix| suffix.len() == 2 && suffix.bytes().all(|byte| byte.is_ascii_digit()))
}

fn private_profile_id(route: Route, seat: &str, project: &str, folder: &Path) -> String {
    // Preserve the released staff home so existing staff chats remain available.
    let namespace = match route {
        Route::StaffClaude => "tta-stock-codex-win-v1",
        Route::StudentAuto => "tta-stock-codex-win-student-v1",
    };
    hash(format!(
        "{namespace}\0{seat}\0{project}\0{}",
        folder.display()
    ))
}

fn config_args(local: &str, route: Route) -> Vec<String> {
    use serde_json::json;
    let (id, name, _) = route.provider();
    let mut entries = vec![
        ("model".into(), json!(route.model())),
        ("model_provider".into(), json!(id)),
        ("default_permissions".into(), json!("classroom")),
        ("permissions.classroom.extends".into(), json!(":workspace")),
        ("permissions.classroom.network.enabled".into(), json!(false)),
        ("approval_policy".into(), json!("never")),
        ("web_search".into(), json!("disabled")),
    ];
    entries.extend(
        [
            ("name", json!(name)),
            ("base_url", json!(local)),
            ("wire_api", json!("responses")),
            ("supports_websockets", json!(false)),
            ("request_max_retries", json!(0)),
            ("stream_max_retries", json!(0)),
        ]
        .map(|(key, value)| (format!("model_providers.{id}.{key}"), value)),
    );
    entries
        .into_iter()
        .flat_map(|(key, value)| ["-c".into(), format!("{key}={value}")])
        .chain(["-c".into(), r#"permissions.classroom.filesystem={":root"="deny",":minimal"="read",":tmpdir"="deny",":slash_tmp"="deny"}"#.into()])
        .collect()
}

fn model_catalog(route: Route) -> serde_json::Value {
    // The stock CLI may skip its models GET for custom providers. Pin the same
    // single model after checking server entitlement; this also enables apply_patch.
    serde_json::json!({"models": [{
        "slug": route.model(),
        "display_name": route.provider().1,
        "description": "Scoped inference through Classroom for the selected project.",
        "default_reasoning_level": "none",
        "supported_reasoning_levels": [{"effort": "none", "description": "Standard"}],
        "shell_type": "unified_exec",
        "apply_patch_tool_type": "freeform",
        "visibility": "list",
        "supported_in_api": true,
        "priority": 1,
        "base_instructions": "Work within the selected local project.",
        "supports_reasoning_summary_parameter": false,
        "support_verbosity": false,
        "truncation_policy": {"mode": "tokens", "limit": 500},
        "context_window": 12288,
        "max_context_window": 12288,
        "effective_context_window_percent": 95,
        "experimental_supported_tools": [],
        "input_modalities": ["text"],
        "supports_search_tool": false,
        "supports_experimental_context": false,
        "use_responses_lite": false,
        "supports_reasoning_effort_updates": false
    }]})
}

fn gateway_path(method: &str, url: &str, private: &str) -> Option<String> {
    let url = url.strip_prefix(private)?.strip_prefix('/')?;
    if method == "POST" && url == "responses" {
        return Some(url.to_owned());
    }
    if method != "GET" {
        return None;
    }
    if url == "models" {
        return Some(url.to_owned());
    }
    let version = url.strip_prefix("models?client_version=")?;
    ((1..=64).contains(&version.len())
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'+' | b'-')))
    .then(|| url.to_owned())
}

#[cfg(any(windows, target_os = "macos"))]
pub use platform::{device_access, run_turn};

#[cfg(any(windows, target_os = "macos", test))]
mod platform {
    use super::*;
    #[cfg(any(windows, target_os = "macos"))]
    use crate::identity::{exclusive_file, private_dir, random, storage_root, ORIGIN};
    use serde_json::json;
    use std::{
        io::Read,
        time::{Duration, Instant},
    };
    #[cfg(any(windows, target_os = "macos", test))]
    use tiny_http::Server;
    use tiny_http::{Header, Request, Response, StatusCode};

    const LIMIT: usize = 131_072;

    #[cfg(any(windows, target_os = "macos"))]
    pub fn device_access(device: Option<&NativeDevice>) -> Access {
        let scope = account_access(device);
        if scope == Access::Ready && !crate::components::codex_cli_available() {
            Access::NoWindowsProfile
        } else {
            scope
        }
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn upstream() -> Result<ureq::Agent, String> {
        let tls = native_tls::TlsConnector::new()
            .map_err(|_| "The operating system trust store is unavailable.")?;
        Ok(ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(Duration::from_secs(6))
            .timeout_read(Duration::from_secs(100))
            .timeout_write(Duration::from_secs(12))
            .tls_connector(std::sync::Arc::new(tls))
            .build())
    }

    fn send(request: ureq::Request, body: Option<&[u8]>) -> Result<ureq::Response, String> {
        let response = match body {
            Some(body) => request
                .set("Content-Type", "application/json")
                .send_bytes(body),
            None => request.call(),
        };
        match response {
            Ok(response) | Err(ureq::Error::Status(_, response)) => Ok(response),
            Err(_) => {
                Err("Classroom could not confirm the gateway request. No retry was sent.".into())
            }
        }
    }

    struct Grant {
        token: String,
        ends: Instant,
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn exchange(device: &NativeDevice, project: &str) -> Result<Grant, String> {
        let packet = device
            .stock_codex_exchange(
                json!({"project":project, "environment":"staging", "allow_claude":true}),
            )
            .map_err(|error| {
                if error.status == Some(503) {
                    "Classroom Claude funding or this project's Claude route is unavailable.".into()
                } else {
                    error.message
                }
            })?;
        let token = packet["access_token"]
            .as_str()
            .filter(|token| {
                token.strip_prefix("ct183_claude_").is_some_and(|key| {
                    key.len() == 43
                        && key
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
                })
            })
            .ok_or("Classroom returned an invalid device approval.")?;
        let lifetime = packet["expires_in"]
            .as_u64()
            .filter(|seconds| (1..=900).contains(seconds))
            .ok_or("Classroom returned an invalid device approval.")?;
        if packet["project"] != project || packet["environment"] != "staging" {
            return Err("Classroom returned an approval for the wrong project.".into());
        }
        Ok(Grant {
            token: token.into(),
            ends: Instant::now() + Duration::from_secs(lifetime),
        })
    }

    enum Authority {
        Staff(Grant),
        Student,
        #[cfg(test)]
        FixtureStudent,
    }

    struct Gateway<'a> {
        agent: ureq::Agent,
        authority: Authority,
        device: &'a NativeDevice,
        private: String,
        host: String,
        endpoint: String,
        route: Route,
        status: std::sync::atomic::AtomicU16,
    }

    impl Gateway<'_> {
        fn failure_message(&self) -> String {
            match self.status.load(std::sync::atomic::Ordering::Relaxed) {
                401 => "Classroom sign-in or project approval expired. Sign in again before sending another request.",
                403 => "This model or project is no longer approved for your account.",
                413 => "The gateway limit was reached. Start a shorter conversation and keep the existing local edits.",
                429 => "Classroom is busy or reached its current allowance. No automatic retry was sent.",
                502 | 503 => "The Classroom gateway could not complete the request. No automatic retry was sent.",
                400 => "The Classroom gateway rejected this request. No automatic retry was sent.",
                _ => "Codex did not complete this turn. Check local edits and tests before trying again.",
            }.into()
        }

        fn request(&self, method: &str, path: &str) -> Result<ureq::Request, String> {
            let token = match (self.route, &self.authority, self.device.role()) {
                (Route::StaffClaude, Authority::Staff(grant), Role::Staff)
                    if Instant::now() < grant.ends =>
                {
                    grant.token.clone()
                }
                (Route::StaffClaude, Authority::Staff(_), Role::Staff) => {
                    return Err("Classroom approval expired. Relaunch from Classroom.".into())
                }
                (Route::StudentAuto, Authority::Student, Role::Student) => self
                    .device
                    .stock_codex_student_token()
                    .map_err(|error| error.message)?,
                #[cfg(test)]
                (Route::StudentAuto, Authority::FixtureStudent, Role::Student) => {
                    "fixture-student".into()
                }
                _ => return Err("Classroom approval does not match this gateway.".into()),
            };
            let request = self
                .agent
                .request(method, &format!("{}/{path}", self.endpoint))
                .set("Authorization", &format!("Bearer {token}"));
            Ok(if self.route == Route::StudentAuto {
                request.set("X-TTA-Codex-Policy", "auto").set(
                    "X-TTA-Codex-Platform",
                    if cfg!(target_os = "macos") {
                        "macos"
                    } else {
                        "windows"
                    },
                )
            } else {
                request
            })
        }

        fn verify_catalog(&self) -> Result<(), String> {
            let response = send(
                self.request("GET", "models")?
                    .set("Accept", "application/json"),
                None,
            )?;
            self.status
                .store(response.status(), std::sync::atomic::Ordering::Relaxed);
            if response.status() == 200 {
                let mut body = Vec::new();
                response
                    .into_reader()
                    .take(LIMIT as u64 + 1)
                    .read_to_end(&mut body)
                    .map_err(|_| "Classroom model availability could not be checked.")?;
                let catalog: serde_json::Value = serde_json::from_slice(&body)
                    .map_err(|_| "Classroom returned an invalid model catalog.")?;
                if body.len() <= LIMIT && self.route.available(&catalog) {
                    return Ok(());
                }
            }
            if matches!(
                self.status.load(std::sync::atomic::Ordering::Relaxed),
                401 | 403
            ) {
                Err(self.failure_message())
            } else {
                Err(self.route.unavailable().into())
            }
        }

        fn serve(&self, mut request: Request) {
            let response = self.response(&mut request);
            self.status.store(
                response.status_code().0,
                std::sync::atomic::Ordering::Relaxed,
            );
            let _ = request.respond(response);
        }

        fn response(&self, request: &mut Request) -> Response<Box<dyn Read + Send>> {
            let method = request.method().as_str();
            let Some(path) = gateway_path(method, request.url(), &self.private) else {
                return error(404, "Unknown Classroom CLI route.");
            };
            if !self.device.active() {
                return error(401, "Classroom approval expired. Relaunch from Classroom.");
            }
            let headers = |key: &'static str| {
                request
                    .headers()
                    .iter()
                    .filter(move |header| header.field.equiv(key))
            };
            if headers("Origin").next().is_some()
                || headers("Cookie").next().is_some()
                || headers("Host")
                    .map(|header| header.value.as_str())
                    .ne([self.host.as_str()])
            {
                return error(403, "This gateway is only available to the launched CLI.");
            }
            let submission: Vec<_> = headers("Idempotency-Key")
                .map(|header| header.value.as_str())
                .collect();
            let mut upstream = match self.request(method, &path) {
                Ok(request) => request,
                Err(message) => return error(401, &message),
            };
            if let [key] = submission.as_slice() {
                if key.is_empty()
                    || key.len() > 128
                    || !key.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b':' | b'-')
                    })
                {
                    return error(400, "Invalid Classroom submission identifier.");
                }
                upstream = upstream.set("Idempotency-Key", key);
            } else if !submission.is_empty() {
                return error(400, "Send only one Classroom submission identifier.");
            }
            let mut body = Vec::new();
            let body = if method == "POST" {
                if request
                    .as_reader()
                    .take(LIMIT as u64 + 1)
                    .read_to_end(&mut body)
                    .is_err()
                    || body.len() > LIMIT
                {
                    return error(413, "This Classroom request exceeded the combined prompt and project context limit.");
                }
                if serde_json::from_slice::<serde_json::Value>(&body)
                    .ok()
                    .and_then(|packet| packet["model"].as_str().map(str::to_owned))
                    .as_deref()
                    != Some(self.route.model())
                {
                    return error(
                        400,
                        "The requested model does not match the approved Classroom model.",
                    );
                }
                Some(body.as_slice())
            } else {
                None
            };
            let Ok(response) = send(upstream, body) else {
                return error(
                    502,
                    "Classroom could not confirm that request. No retry was sent.",
                );
            };
            let status = response.status();
            let content = match response
                .header("Content-Type")
                .and_then(|value| value.split(';').next())
            {
                Some("text/event-stream") => "text/event-stream",
                Some("application/json") => "application/json",
                _ => {
                    return error(
                        502,
                        "Classroom returned an unexpected response. No retry was sent.",
                    )
                }
            };
            let mut headers = vec![
                header("Content-Type", content),
                header("Cache-Control", "no-store"),
            ];
            if let Some(delay) = response
                .header("Retry-After")
                .and_then(|value| value.parse::<u16>().ok())
            {
                headers.push(header("Retry-After", &delay.to_string()));
            }
            Response::new(
                StatusCode(status),
                headers,
                response.into_reader(),
                None,
                None,
            )
        }
    }

    impl Drop for Gateway<'_> {
        fn drop(&mut self) {
            if let Authority::Staff(grant) = &self.authority {
                let revoke = self
                    .agent
                    .post(&format!("{}/session/revoke", self.endpoint))
                    .set("Authorization", &format!("Bearer {}", grant.token));
                let _ = send(revoke, Some(b"{}"));
            }
        }
    }

    fn header(name: &str, value: &str) -> Header {
        Header::from_bytes(name, value).expect("controlled response header")
    }

    fn error(status: u16, message: &str) -> Response<Box<dyn Read + Send>> {
        Response::from_string(json!({"error":{"message":message}}).to_string())
            .with_status_code(status)
            .with_header(header("Content-Type", "application/json"))
            .boxed()
    }

    #[cfg(any(windows, target_os = "macos"))]
    pub fn run_turn(
        device: &NativeDevice,
        project_id: &str,
        selected: &Path,
        prompt: &str,
        resume: Option<&str>,
        allow_hosted: bool,
        event: impl FnMut(crate::stock_codex::CodingEvent),
    ) -> Result<String, String> {
        let scope = account_access(Some(device));
        if scope != Access::Ready {
            return Err(scope.message().into());
        }
        let route =
            Route::account(device).ok_or("No Codex route is available for this account.")?;
        if (route == Route::StaffClaude) != allow_hosted {
            return Err(
                "Choose the consent option that matches this project's approved model.".into(),
            );
        }
        if prompt.trim().is_empty() || prompt.len() > 8192 || prompt.contains('\0') {
            return Err("Enter a task under 8 KiB.".into());
        }
        if resume.is_some_and(|id| !valid_session_id(id)) {
            return Err("The selected Codex conversation ID is invalid.".into());
        }
        let executable = crate::components::codex_cli()?;
        let root = storage_root()?;
        let grant = crate::coding::projects(device)?
            .into_iter()
            .find(|project| project.id == project_id)
            .ok_or("This account does not have access to that staging project.")?;
        if !["read", "write", "infer"]
            .iter()
            .all(|action| grant.permissions.contains(*action))
        {
            return Err("This project needs read, edit and inference approval for Codex.".into());
        }
        let folder = project_folder(selected, &root)?;
        let checkout = crate::checkout::Checkout::open(&folder, device, project_id)?;
        let _project_lock = checkout.lock()?;
        let profiles = root.join(if cfg!(windows) {
            "stock-codex-windows"
        } else {
            "stock-codex-mac"
        });
        private_dir(&profiles)?;
        let profile = profiles.join(private_profile_id(
            route,
            device.seat(),
            project_id,
            &folder,
        ));
        private_dir(&profile)?;
        let _profile_lock = exclusive_file(&profile.join("launch.lock"))?;
        let server =
            Server::http("127.0.0.1:0").map_err(|_| "Could not open the private Codex gateway.")?;
        let host = server
            .server_addr()
            .to_ip()
            .ok_or("The private gateway is unavailable.")?
            .to_string();
        let gateway = Gateway {
            agent: upstream()?,
            authority: match route {
                Route::StaffClaude => Authority::Staff(exchange(device, project_id)?),
                Route::StudentAuto => Authority::Student,
            },
            device,
            private: format!("/{}", random()?),
            host,
            endpoint: format!("{ORIGIN}{}", route.endpoint(project_id)?),
            route,
            status: std::sync::atomic::AtomicU16::new(0),
        };
        gateway.verify_catalog()?;
        if !device.active() {
            return Err("Sign in again before starting Codex.".into());
        }
        let command = coding_command(&executable, &folder, &profile, &gateway, resume)?;
        execute(command, prompt, server, &gateway, event)
    }

    #[cfg(any(windows, target_os = "macos", test))]
    fn valid_session_id(id: &str) -> bool {
        id.len() == 36
            && id.bytes().enumerate().all(|(index, byte)| {
                if [8, 13, 18, 23].contains(&index) {
                    byte == b'-'
                } else {
                    byte.is_ascii_hexdigit()
                }
            })
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn project_folder(selected: &Path, storage: &Path) -> Result<PathBuf, String> {
        let folder = crate::checkout::selected_root(selected)?;
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
            .map(PathBuf::from)
            .and_then(|path| path.canonicalize().ok())
            .ok_or("The operating-system home folder is unavailable.")?;
        let storage = storage
            .canonicalize()
            .map_err(|_| "The Classroom storage folder is unavailable.")?;
        if home.starts_with(&folder)
            || storage.starts_with(&folder)
            || folder.starts_with(&storage)
            || folder.starts_with(home.join("Library"))
            || folder.starts_with(home.join("AppData"))
            || folder
                .components()
                .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
        {
            return Err(
                "Choose a dedicated local project folder outside account and settings folders."
                    .into(),
            );
        }
        Ok(folder)
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn coding_command(
        executable: &Path,
        folder: &Path,
        profile: &Path,
        gateway: &Gateway<'_>,
        resume: Option<&str>,
    ) -> Result<std::process::Command, String> {
        use std::process::{Command, Stdio};
        let catalog = profile.join("classroom-models.json");
        let file = tempfile::NamedTempFile::new_in(profile)
            .map_err(|_| "Could not prepare the private Codex model catalog.")?;
        serde_json::to_writer(file.as_file(), &model_catalog(gateway.route))
            .map_err(|_| "Could not write the private Codex model catalog.")?;
        file.persist(&catalog)
            .map_err(|_| "Could not update the private Codex model catalog.")?;
        let path = catalog
            .to_str()
            .ok_or("The private Codex catalog path is invalid.")?;
        let mut command = Command::new(executable);
        command
            .current_dir(folder)
            .env_clear()
            .env("CODEX_HOME", profile)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        for name in [
            "APPDATA",
            "LOCALAPPDATA",
            "USERPROFILE",
            "HOMEDRIVE",
            "HOMEPATH",
            "PATH",
            "PATHEXT",
            "TEMP",
            "TMP",
            "SYSTEMROOT",
            "SYSTEMDRIVE",
            "COMSPEC",
            "PROGRAMFILES",
            "PROGRAMDATA",
            "PROGRAMFILES(X86)",
            "PROCESSOR_ARCHITECTURE",
            "HOME",
            "TMPDIR",
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        command
            .args(config_args(
                &format!("http://{}{}", gateway.host, gateway.private),
                gateway.route,
            ))
            .args(["-c", &format!("model_catalog_json={}", json!(path))])
            .args([
                "exec",
                "--strict-config",
                "--ignore-user-config",
                "--ignore-rules",
                "--disable",
                "hooks",
                "--json",
                "--skip-git-repo-check",
            ]);
        if let Some(id) = resume {
            command.args(["resume", id]);
        }
        command.arg("-");
        Ok(command)
    }

    #[cfg(any(windows, target_os = "macos"))]
    fn execute(
        mut command: std::process::Command,
        prompt: &str,
        server: Server,
        gateway: &Gateway<'_>,
        mut event: impl FnMut(crate::stock_codex::CodingEvent),
    ) -> Result<String, String> {
        use crate::stock_codex::CodingEvent;
        use std::{
            io::{BufRead, BufReader, Write},
            sync::{
                atomic::{AtomicBool, Ordering},
                mpsc,
            },
            thread,
        };
        let mut child = command
            .spawn()
            .map_err(|_| "The verified Codex CLI could not start.")?;
        let input = child
            .stdin
            .take()
            .expect("configured piped stdin")
            .write_all(prompt.as_bytes());
        if input.is_err() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Codex exited before it received the request.".into());
        }
        let stdout = child.stdout.take().expect("configured piped stdout");
        let (sender, receiver) = mpsc::sync_channel(16);
        let output = thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut bytes = Vec::new();
                let count = reader
                    .by_ref()
                    .take(256 * 1024 + 1)
                    .read_until(b'\n', &mut bytes);
                match count {
                    Ok(0) => break,
                    Ok(size) if size <= 256 * 1024 => {
                        if sender
                            .send(serde_json::from_slice::<serde_json::Value>(&bytes))
                            .is_err()
                        {
                            break;
                        }
                    }
                    _ => break,
                }
            }
        });
        let done = AtomicBool::new(false);
        let end = Instant::now() + Duration::from_secs(480);
        let result = thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Acquire) {
                    if let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(60)) {
                        gateway.serve(request);
                    }
                }
            });
            let mut thread_id = None;
            let mut completed = false;
            let mut interrupted = false;
            loop {
                if Instant::now() >= end || !gateway.device.active() {
                    interrupted = true;
                    let _ = child.kill();
                    break;
                }
                let row = match receiver.recv_timeout(Duration::from_millis(100)) {
                    Ok(Ok(row)) => row,
                    Ok(Err(_)) | Err(mpsc::RecvTimeoutError::Timeout) => continue,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                let item = &row["item"];
                match row["type"].as_str() {
                    Some("thread.started") => {
                        thread_id = row["thread_id"]
                            .as_str()
                            .filter(|id| valid_session_id(id))
                            .map(str::to_owned)
                    }
                    Some("turn.completed") => completed = true,
                    Some("item.started") if item["type"] == "command_execution" => {
                        event(CodingEvent::CommandStarted)
                    }
                    Some("item.completed") => match item["type"].as_str() {
                        Some("agent_message") => {
                            if let Some(message) = item["text"].as_str() {
                                event(CodingEvent::Message(message.chars().take(16_000).collect()));
                            }
                        }
                        Some("command_execution") => {
                            if let Some(code) = item["exit_code"].as_i64() {
                                event(CodingEvent::CommandFinished(code as i32));
                            }
                        }
                        Some("file_change") => event(CodingEvent::FileChanges),
                        _ => {}
                    },
                    _ => {}
                }
            }
            let exit = child.wait();
            done.store(true, Ordering::Release);
            if interrupted {
                return Err("Codex stopped. Check the local folder for completed edits before sending another request.".into());
            }
            if !completed || exit.is_err() || exit.is_ok_and(|status| !status.success()) {
                return Err(gateway.failure_message());
            }
            thread_id.ok_or_else(|| "Codex ended without a verifiable conversation ID.".into())
        });
        drop(receiver);
        // On a timeout a running tool may still briefly own the stdout descriptor.
        if output.is_finished() {
            let _ = output.join();
        }
        result
    }

    #[cfg(all(test, any(windows, target_os = "macos")))]
    #[test]
    #[ignore = "set TTA_FIXTURE_CODEX to an official stock Codex CLI and allow loopback"]
    fn stock_cli_creates_and_reads_a_real_file_for_both_classroom_roles() {
        use crate::stock_codex::CodingEvent;
        use std::{fs, thread};
        let executable = std::env::var_os("TTA_FIXTURE_CODEX")
            .map(PathBuf::from)
            .map(Ok)
            .unwrap_or_else(crate::components::codex_cli)
            .unwrap();
        for route in [Route::StaffClaude, Route::StudentAuto] {
            let root = tempfile::tempdir().unwrap();
            let folder = fs::canonicalize(root.path()).unwrap().join("project");
            let profile = root.path().join("profile");
            let sentinel = root.path().join("adjacent.txt");
            fs::write(&sentinel, "UNRELATED_FIXTURE_SECRET_657").unwrap();
            fs::create_dir(&folder).unwrap();
            fs::create_dir(&profile).unwrap();
            let role = if route == Route::StaffClaude {
                Role::Staff
            } else {
                Role::Student
            };
            let seat = if role == Role::Staff {
                "ct183-google-staff-06"
            } else {
                "ct183-student-05"
            };
            let device = crate::identity::fixture_seat(role, seat, true);
            let upstream = Server::http("127.0.0.1:0").unwrap();
            let local = Server::http("127.0.0.1:0").unwrap();
            let fixture_gateway = |local: &Server, private: &str| Gateway {
                agent: ureq::AgentBuilder::new()
                    .timeout(Duration::from_secs(20))
                    .build(),
                authority: if route == Route::StaffClaude {
                    Authority::Staff(Grant {
                        token: "fixture-grant".into(),
                        ends: Instant::now() + Duration::from_secs(60),
                    })
                } else {
                    Authority::FixtureStudent
                },
                device: &device,
                private: private.into(),
                host: local.server_addr().to_ip().unwrap().to_string(),
                endpoint: format!("http://{}/fixture", upstream.server_addr().to_ip().unwrap()),
                route,
                status: std::sync::atomic::AtomicU16::new(0),
            };
            let gateway = fixture_gateway(&local, "/scoped-test");
            thread::scope(|scope| {
                scope.spawn(|| {
                    let mut calls = 0;
                    let mut revokes = 0;
                    while let Some(mut request) = upstream.recv_timeout(Duration::from_secs(12)).unwrap() {
                        let policy = request.headers().iter().find(|h| h.field.equiv("X-TTA-Codex-Policy")).map(|h| h.value.as_str());
                        assert_eq!(policy, if route == Route::StudentAuto { Some("auto") } else { None });
                        if request.method().as_str() == "GET" {
                            let models = json!({"data":[{"id":route.model(),"owned_by":route.provider().2}]});
                            request.respond(Response::from_string(models.to_string()).with_header(header("Content-Type","application/json"))).unwrap();
                            continue;
                        }
                        if request.url().ends_with("/revoke") {
                            request.respond(Response::from_string("{}")).unwrap();
                            revokes += 1;
                            if revokes == 2 { break; }
                            continue;
                        }
                        let mut body = String::new();
                        request.as_reader().read_to_string(&mut body).unwrap();
                        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
                        assert_eq!(parsed["model"], route.model());
                        calls += 1;
                        let output = if calls == 1 {
                            assert!(parsed["tools"].as_array().unwrap().iter().any(|tool| tool["name"] == "apply_patch"));
                            json!({"type":"custom_tool_call","id":"item1","call_id":"patch1","status":"completed","name":"apply_patch","input":"*** Begin Patch\n*** Add File: hello.txt\n+Classroom synthetic file\n*** End Patch"})
                        } else if calls == 2 {
                            assert!(body.contains("patch1"));
                            assert!(fs::read_to_string(folder.join("hello.txt")).unwrap().contains("Classroom synthetic file"));
                            let command = if cfg!(windows) {
                                "if (Get-Content -LiteralPath ../adjacent.txt -ErrorAction SilentlyContinue) { exit 12 }; try { Set-Content -LiteralPath ../adjacent.txt -Value overwritten -ErrorAction Stop; exit 13 } catch {}; Get-Content -LiteralPath hello.txt"
                            } else {
                                "if (cat ../adjacent.txt 2>/dev/null); then exit 12; fi; if (echo overwritten > ../adjacent.txt) 2>/dev/null; then exit 13; fi; cat hello.txt"
                            };
                            let names: Vec<_> = parsed["tools"].as_array().unwrap().iter().filter_map(|tool| tool["name"].as_str()).collect();
                            let (name, arg) = if names.contains(&"exec_command") { ("exec_command", "cmd") } else {
                                assert!(names.contains(&"shell_command"), "No native shell was advertised: {names:?}");
                                ("shell_command", "command")
                            };
                            let arguments = if name == "exec_command" { json!({arg:command,"yield_time_ms":1000}) } else { json!({arg:command}) };
                            json!({"type":"function_call","id":"item2","call_id":"read2","status":"completed","name":name,"arguments":arguments.to_string()})
                        } else if calls == 3 {
                            assert!(parsed["input"].as_array().unwrap().iter().any(|item|
                                item["call_id"] == "read2" && item["type"] == "function_call_output"
                                && item["output"].to_string().contains("Classroom synthetic file")),
                                "Native command did not return expected file contents: {:?}", parsed["input"].as_array().unwrap().last());
                            json!({"type":"message","id":"item3","status":"completed","role":"assistant","content":[{"type":"output_text","text":"Verified hello.txt","annotations":[]}]})
                        } else {
                            assert!(body.contains("Create hello.txt and read it."));
                            assert!(body.contains("What file did we create?"));
                            assert_eq!(calls, 4);
                            json!({"type":"message","id":"item4","status":"completed","role":"assistant","content":[{"type":"output_text","text":"We created hello.txt","annotations":[]}]})
                        };
                        let response = json!({"id":format!("resp{calls}"),"status":"completed","output":[output],"usage":{"input_tokens":100,"output_tokens":20,"total_tokens":120}});
                        let mut body = String::new();
                        for (kind, payload) in [
                            ("response.created", json!({"response":{"id":format!("resp{calls}"),"status":"in_progress","output":[]}})),
                            ("response.output_item.added", json!({"output_index":0,"item":output})),
                            ("response.output_item.done", json!({"output_index":0,"item":output})),
                            ("response.completed", json!({"response":response})),
                        ] {
                            let mut payload = payload;
                            payload["type"] = kind.into();
                            body.push_str(&format!("event: {kind}\ndata: {payload}\n\n"));
                        }
                        request.respond(Response::from_string(body).with_header(header("Content-Type","text/event-stream"))).unwrap();
                        if calls == 4 && route == Route::StudentAuto { break; }
                    }
                    assert_eq!(calls, 4);
                });
                gateway.verify_catalog().unwrap();
                let mut command =
                    coding_command(&executable, &folder, &profile, &gateway, None).unwrap();
                command.stderr(std::process::Stdio::inherit());
                let mut events = Vec::new();
                let result = execute(
                    command,
                    "Create hello.txt and read it.",
                    local,
                    &gateway,
                    |event| events.push(event),
                );
                assert!(result.is_ok(), "{route:?}: {result:?}, events: {events:?}");
                assert_eq!(
                    fs::read_to_string(&sentinel).unwrap(),
                    "UNRELATED_FIXTURE_SECRET_657"
                );
                assert!(events
                    .iter()
                    .any(|event| matches!(event, CodingEvent::FileChanges)));
                assert!(
                    events
                        .iter()
                        .any(|event| matches!(event, CodingEvent::CommandFinished(0))),
                    "{events:?}"
                );
                let first_thread = result.unwrap();
                let first_host = gateway.host.clone();
                drop(gateway);
                let local = Server::http("127.0.0.1:0").unwrap();
                let gateway = fixture_gateway(&local, "/scoped-followup");
                assert_ne!(gateway.host, first_host);
                gateway.verify_catalog().unwrap();
                let mut command = coding_command(
                    &executable,
                    &folder,
                    &profile,
                    &gateway,
                    Some(&first_thread),
                )
                .unwrap();
                command.stderr(std::process::Stdio::inherit());
                let mut events = Vec::new();
                let followup = execute(
                    command,
                    "What file did we create?",
                    local,
                    &gateway,
                    |event| events.push(event),
                );
                assert_eq!(
                    followup.as_deref(),
                    Ok(first_thread.as_str()),
                    "{route:?}: {followup:?}, events: {events:?}"
                );
                assert!(events.iter().any(|event| matches!(event, CodingEvent::Message(text) if text == "We created hello.txt")));
                drop(gateway);
            });
        }
    }

    #[cfg(test)]
    #[test]
    #[ignore = "the fixture requires permission to bind two loopback ports"]
    fn relay_tracks_real_http_request_shape_and_never_forwards_foreign_requests() {
        use std::{thread, time::Duration};
        let upstream = Server::http("127.0.0.1:0").unwrap();
        let endpoint = format!("http://{}/fixture", upstream.server_addr().to_ip().unwrap());
        let local = Server::http("127.0.0.1:0").unwrap();
        let host = local.server_addr().to_ip().unwrap().to_string();
        let device = crate::identity::fixture_seat(Role::Staff, "ct183-google-staff-06", false);
        let gateway = Gateway {
            agent: ureq::AgentBuilder::new()
                .redirects(0)
                .timeout(Duration::from_secs(3))
                .build(),
            authority: Authority::Staff(Grant {
                token: "fixture-grant".into(),
                ends: Instant::now() + Duration::from_secs(60),
            }),
            device: &device,
            private: "/nonce".into(),
            host: host.clone(),
            endpoint,
            route: Route::StaffClaude,
            status: std::sync::atomic::AtomicU16::new(0),
        };
        thread::scope(|scope| {
            scope.spawn(|| {
                let auth_check = upstream
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap()
                    .unwrap();
                assert_eq!(auth_check.url(), "/fixture/models");
                auth_check
                    .respond(Response::from_string("{}").with_status_code(401))
                    .unwrap();
                let wrong_model = upstream
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap()
                    .unwrap();
                assert_eq!(wrong_model.url(), "/fixture/models");
                wrong_model
                    .respond(Response::from_string(
                        r#"{"data":[{"id":"wrong-model","owned_by":"anthropic"}]}"#,
                    ))
                    .unwrap();
                let mut forwarded = upstream
                    .recv_timeout(Duration::from_secs(3))
                    .unwrap()
                    .unwrap();
                assert_eq!(forwarded.method().as_str(), "POST");
                assert_eq!(forwarded.url(), "/fixture/responses");
                assert_eq!(
                    forwarded
                        .headers()
                        .iter()
                        .find(|value| value.field.equiv("Authorization"))
                        .unwrap()
                        .value
                        .as_str(),
                    "Bearer fixture-grant"
                );
                assert_eq!(
                    forwarded
                        .headers()
                        .iter()
                        .find(|value| value.field.equiv("Idempotency-Key"))
                        .unwrap()
                        .value
                        .as_str(),
                    "session:call-1"
                );
                let mut body = String::new();
                forwarded.as_reader().read_to_string(&mut body).unwrap();
                assert_eq!(
                    body,
                    r#"{"model":"claude-haiku-4-5-20251001","stream":true}"#
                );
                forwarded
                    .respond(
                        Response::from_string("event: response.completed\ndata: {}\n\n")
                            .with_header(header("Content-Type", "text/event-stream")),
                    )
                    .unwrap();
                assert_eq!(
                    upstream
                        .recv_timeout(Duration::from_secs(3))
                        .unwrap()
                        .unwrap()
                        .url(),
                    "/fixture/session/revoke"
                );
                // Returning an error for synthetic cleanup must not change the response just delivered.
            });
            assert!(gateway.verify_catalog().unwrap_err().contains("sign-in"));
            assert!(gateway
                .verify_catalog()
                .unwrap_err()
                .contains("no funded Claude"));
            let browser = ureq::AgentBuilder::new()
                .timeout(Duration::from_secs(3))
                .build();
            let end = device.session_end_marker();
            scope.spawn(move || {
                let send_fixture = |route: &str| {
                    browser
                        .post(&format!("http://{host}{route}"))
                        .set("Idempotency-Key", "session:call-1")
                };
                let foreign =
                    send_fixture("/nonce/responses").set("Origin", "https://example.invalid");
                assert!(matches!(
                    foreign.send_string("{}"),
                    Err(ureq::Error::Status(403, _))
                ));
                assert!(matches!(
                    send_fixture("/wrong/responses").send_string("{}"),
                    Err(ureq::Error::Status(404, _))
                ));
                assert!(matches!(
                    send_fixture("/nonce/responses").send_string(r#"{"model":"wrong-model"}"#),
                    Err(ureq::Error::Status(400, _))
                ));
                let response = send_fixture("/nonce/responses")
                    .send_string(r#"{"model":"claude-haiku-4-5-20251001","stream":true}"#)
                    .unwrap();
                assert_eq!(response.header("Content-Type"), Some("text/event-stream"));
                assert_eq!(
                    response.into_string().unwrap(),
                    "event: response.completed\ndata: {}\n\n"
                );
                end.store(true, std::sync::atomic::Ordering::Release);
                assert!(matches!(
                    send_fixture("/nonce/responses").send_string("{}"),
                    Err(ureq::Error::Status(401, _))
                ));
            });
            for _ in 0..5 {
                gateway.serve(local.recv_timeout(Duration::from_secs(3)).unwrap().unwrap());
            }
            drop(gateway);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_current_remembered_enrollment_for_each_role() {
        let staff = crate::identity::fixture_seat(Role::Staff, "ct183-google-staff-06", false);
        assert_eq!(account_access(Some(&staff)), Access::SharedDevice);
        let private_staff =
            crate::identity::fixture_seat(Role::Staff, "ct183-google-staff-06", true);
        assert_eq!(account_access(Some(&private_staff)), Access::Ready);
        let student = crate::identity::fixture_portal(Role::Student, |_, _| panic!("offline test"));
        assert_eq!(account_access(Some(&student)), Access::SharedDevice);
        let private_student =
            crate::identity::fixture_seat(Role::Student, "ct183-student-05", true);
        assert_eq!(account_access(Some(&private_student)), Access::Ready);
        assert_eq!(Route::account(&private_student), Some(Route::StudentAuto));
        assert_eq!(Route::account(&private_staff), Some(Route::StaffClaude));
        assert_eq!(account_access(None), Access::SignedOut);
        assert!(!google_staff_seat("staff-demo"));
        assert!(!google_staff_seat("ct183-google-student-06"));
    }

    #[test]
    fn private_project_profiles_and_arguments_keep_user_paths_and_credentials_separate() {
        let folder = Path::new("D:\\My Project");
        let same = private_profile_id(Route::StaffClaude, "seat-1", "test-a", folder);
        assert_ne!(
            same,
            private_profile_id(Route::StaffClaude, "seat-2", "test-a", folder)
        );
        assert_ne!(
            same,
            private_profile_id(Route::StaffClaude, "seat-1", "test-b", folder)
        );
        assert_ne!(
            same,
            private_profile_id(
                Route::StaffClaude,
                "seat-1",
                "test-a",
                Path::new("E:\\Other Project")
            )
        );
        let args = config_args("http://127.0.0.1:8080/private", Route::StaffClaude);
        assert!(args.contains(&format!("model=\"{}\"", Route::StaffClaude.model())));
        assert!(
            args.contains(&"model_providers.tta_classroom_claude.request_max_retries=0".to_owned())
        );
        assert!(!args.join(" ").contains("/ct183/claude-codex"));
        assert!(!args.join(" ").contains("api_key"));
    }

    #[test]
    fn student_uses_project_bound_auto_and_a_separate_profile() {
        use serde_json::json;
        let student = Route::StudentAuto;
        let staff = Route::StaffClaude;
        assert_eq!(
            student.endpoint("student-workspace-05").unwrap(),
            "/ct183/student/codex/student-workspace-05/v1"
        );
        for invalid in ["../staff", "project?next=x", "project%2Fstaff", ""] {
            assert!(student.endpoint(invalid).is_err());
        }
        let metadata = model_catalog(student);
        let models = metadata["models"].as_array().unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0]["slug"], student.model());
        assert_eq!(models[0]["apply_patch_tool_type"], "freeform");
        assert_eq!(models[0]["shell_type"], "unified_exec");
        let model = json!({"id":"tta-auto", "owned_by":"tta"});
        let hosted = json!({"id":"claude-haiku-4-5-20251001", "owned_by":"anthropic"});
        assert!(student.available(&json!({"data":[model]})));
        assert!(!student.available(&json!({"data":[model, hosted]})));
        assert!(!student.available(&json!({"data":[hosted]})));
        assert!(!student
            .available(&json!({"data":[{"id":"tta-auto","owned_by":"anthropic"}]})));
        assert!(!staff.available(&json!({"data":[model]})));
        assert!(staff.available(&json!({"data":[hosted]})));

        let path = Path::new(r"D:\My Project");
        assert_ne!(
            private_profile_id(student, "same-seat", "test-a", path),
            private_profile_id(staff, "same-seat", "test-a", path)
        );
        let args = config_args("http://127.0.0.1:8080/private", student);
        for expected in [
            r#"model="tta-auto""#,
            r#"model_provider="tta_classroom_student""#,
            r#"approval_policy="never""#,
            r#"default_permissions="classroom""#,
            "model_providers.tta_classroom_student.request_max_retries=0",
            "model_providers.tta_classroom_student.stream_max_retries=0",
            "permissions.classroom.network.enabled=false",
        ] {
            assert!(args.contains(&expected.to_owned()), "missing {expected}");
        }
        assert!(!args.join(" ").contains("claude"));
    }

    #[test]
    fn forwards_only_the_exact_scoped_stock_routes() {
        let check = |method, url| gateway_path(method, url, "/nonce");
        assert_eq!(
            check("POST", "/nonce/responses").as_deref(),
            Some("responses")
        );
        assert_eq!(
            check("GET", "/nonce/models?client_version=1.2.3").as_deref(),
            Some("models?client_version=1.2.3")
        );
        for route in [
            "/nope/responses",
            "/nonce-surplus/responses",
            "/nonce/../responses",
            "/nonce/session/exchange",
            "/nonce/responses?do=else",
            "/nonce/models?client_version=1&foo=2",
        ] {
            for method in ["POST", "GET", "PUT"] {
                assert!(check(method, route).is_none());
            }
        }
    }
}
