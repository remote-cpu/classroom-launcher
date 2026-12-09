//! Isolated stock Windows CLI sessions for the two Classroom roles.
use super::{hash, Access};
use crate::identity::{NativeDevice, Role};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    StaffClaude,
    StudentLocal,
}

impl Route {
    fn account(device: &NativeDevice) -> Option<Self> {
        match device.role() {
            Role::Staff if google_staff_seat(device.seat()) => Some(Self::StaffClaude),
            Role::Student => Some(Self::StudentLocal),
            Role::Staff => None,
        }
    }

    fn model(self) -> &'static str {
        match self {
            Self::StaffClaude => "claude-haiku-4-5-20251001",
            Self::StudentLocal => "tta-student-local",
        }
    }

    fn provider(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::StaffClaude => ("tta_classroom_claude", "TTA Classroom Claude", "anthropic"),
            Self::StudentLocal => ("tta_classroom_student", "TTA Student Local", "tta"),
        }
    }

    fn endpoint(self, project: &str) -> Result<String, String> {
        match self {
            Self::StaffClaude => Ok("/ct183/claude-codex/v1".into()),
            Self::StudentLocal if crate::coding::valid_project(project) => {
                Ok(format!("/ct183/student/codex/{project}/v1"))
            }
            Self::StudentLocal => Err("The student project ID is invalid.".into()),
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
            Self::StudentLocal => "The VPS local student model is unavailable for this signed-in project. OpenCode remains available.",
        }
    }
}

const PACKAGE_VERSION: &str = "0.174.0";

// Raw executable digests from the official OpenAI release. The setup guide separately
// checks the full archive, which also includes rg.exe and other runtime files.
#[cfg(all(windows, target_arch = "x86_64"))]
const OFFICIAL_BINARIES: &[(&str, &str)] = &[
    (
        "bin/codex.exe",
        "943ad74573ce3d54e8d052600ce1a43e2aeeba8b9622743915ec4505c94409c4",
    ),
    (
        "bin/codex-code-mode-host.exe",
        "6d736b787fb5c873e7357ee0ec252e1cf93fc523efb2b8668e00b03a7371d148",
    ),
    (
        "codex-resources/codex-command-runner.exe",
        "a47c6b16299b2cb9659c233ecb24aaafb2330fbf894380672f00568f98e6299a",
    ),
    (
        "codex-resources/codex-windows-sandbox-setup.exe",
        "5ec6df756e2c09bd03ad1d7c44283aa154aff234d8a912a650f9a5f1ac2b3e3c",
    ),
];
#[cfg(all(windows, target_arch = "aarch64"))]
const OFFICIAL_BINARIES: &[(&str, &str)] = &[
    (
        "bin/codex.exe",
        "c04346a227c6331ce94f60bb1f446d689c985cc0d9e5da217015311df6529415",
    ),
    (
        "bin/codex-code-mode-host.exe",
        "7cc2ffb832473e627dd8e62e5b2e53c92de454255b7be4750e0aea4a6155b237",
    ),
    (
        "codex-resources/codex-command-runner.exe",
        "59940fd8dc4c9d4aa73704dd49097292aa164343ec4e3f2e1ac691de737488f3",
    ),
    (
        "codex-resources/codex-windows-sandbox-setup.exe",
        "99be9951762117446417f0edfac4265333504626fff80599ae0a7fb57da1e4a7",
    ),
];

fn package_path(local_app_data: &Path) -> PathBuf {
    local_app_data
        .join("TTA Stock Codex CLI")
        .join(PACKAGE_VERSION)
}

fn account_access(device: Option<&NativeDevice>) -> Access {
    let Some(device) = device.filter(|device| device.active()) else {
        return Access::SignedOut;
    };
    if Route::account(device).is_none() {
        return Access::NoWindowsGrant;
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
        Route::StudentLocal => "tta-stock-codex-win-student-v1",
    };
    hash(format!(
        "{namespace}\0{seat}\0{project}\0{}",
        folder.display()
    ))
}

fn config_args(local: &str, route: Route) -> Vec<String> {
    use serde_json::json;
    let (id, name, _) = route.provider();
    let approval = match route {
        Route::StaffClaude => "on-request",
        Route::StudentLocal => "never",
    };
    let mut entries = vec![
        ("model".into(), json!(route.model())),
        ("model_provider".into(), json!(id)),
        ("sandbox_mode".into(), json!("workspace-write")),
        ("approval_policy".into(), json!(approval)),
        (
            "sandbox_workspace_write.network_access".into(),
            json!(false),
        ),
        ("web_search".into(), json!("disabled")),
        ("windows.sandbox".into(), json!("unelevated")),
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
        .collect()
}

fn student_model_catalog() -> serde_json::Value {
    // The stock CLI may skip its models GET for custom providers. Pin the same
    // single model after checking server entitlement; this also enables apply_patch.
    serde_json::json!({"models": [{
        "slug": Route::StudentLocal.model(),
        "display_name": "TTA Private Student Qwen",
        "description": "Local inference through TTA with short Windows project steps.",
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

#[cfg(windows)]
pub use platform::{device_access, windows_launch};

#[cfg(any(windows, test))]
mod platform {
    use super::*;
    #[cfg(windows)]
    use crate::identity::{exclusive_file, private_dir, random, storage_root, ORIGIN};
    use serde_json::json;
    #[cfg(windows)]
    use sha2::{Digest, Sha256};
    #[cfg(windows)]
    use std::{
        fs::{self, File},
        os::windows::{fs::MetadataExt, process::CommandExt},
        process::Command,
        sync::{
            atomic::{AtomicBool, Ordering},
            Arc,
        },
        thread,
        time::Duration,
    };
    use std::{io::Read, time::Instant};
    #[cfg(any(windows, test))]
    use tiny_http::Server;
    use tiny_http::{Header, Request, Response, StatusCode};

    const LIMIT: usize = 65_536;
    #[cfg(windows)]
    const CREATE_NEW_CONSOLE: u32 = 0x0000_0010;

    #[cfg(windows)]
    pub fn device_access(device: Option<&NativeDevice>) -> Access {
        let scope = account_access(device);
        if scope != Access::Ready {
            return scope;
        }
        if storage_root()
            .ok()
            .and_then(|root| root.parent().map(package_path))
            .is_none_or(|package| normal_file(&package.join("bin/codex.exe")).is_err())
        {
            return Access::NoWindowsProfile;
        }
        Access::WindowsReady
    }

    #[cfg(windows)]
    fn normal_file(path: &Path) -> std::io::Result<()> {
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_file() || metadata.file_attributes() & 0x400 != 0 {
            return Err(std::io::Error::other("A Codex path was redirected."));
        }
        Ok(())
    }

    #[cfg(windows)]
    fn verified_binary(path: &Path, expected: &str) -> Result<File, String> {
        // Keep each verified executable open without write or delete sharing until Codex exits.
        use std::os::windows::fs::OpenOptionsExt;
        let parent = path
            .parent()
            .ok_or("The stock Codex CLI package is incomplete.")?;
        crate::checkout::selected_root(parent)?;
        normal_file(path).map_err(|_| "The stock Codex CLI package is incomplete.")?;
        let mut file = fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(path)
            .map_err(|_| "The stock Codex CLI package is unavailable.")?;
        let mut digest = Sha256::new();
        std::io::copy(&mut file, &mut digest)
            .map_err(|_| "The stock Codex CLI package could not be verified.")?;
        if format!("{:x}", digest.finalize()) != expected {
            return Err("Use the verified OpenAI Codex CLI 0.174.0 package for this Windows architecture. See the Classroom setup guide.".into());
        }
        Ok(file)
    }

    #[cfg(windows)]
    fn upstream() -> Result<ureq::Agent, String> {
        let tls = native_tls::TlsConnector::new()
            .map_err(|_| "The Windows trust store is unavailable.")?;
        Ok(ureq::AgentBuilder::new()
            .redirects(0)
            .timeout_connect(Duration::from_secs(6))
            .timeout_read(Duration::from_secs(100))
            .timeout_write(Duration::from_secs(12))
            .tls_connector(Arc::new(tls))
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

    #[cfg(windows)]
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
    }

    struct Gateway<'a> {
        agent: ureq::Agent,
        authority: Authority,
        device: &'a NativeDevice,
        private: String,
        host: String,
        endpoint: String,
        route: Route,
    }

    impl Gateway<'_> {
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
                (Route::StudentLocal, Authority::Student, Role::Student) => self
                    .device
                    .stock_codex_student_token()
                    .map_err(|error| error.message)?,
                _ => return Err("Classroom approval does not match this gateway.".into()),
            };
            Ok(self
                .agent
                .request(method, &format!("{}/{path}", self.endpoint))
                .set("Authorization", &format!("Bearer {token}")))
        }

        fn verify_catalog(&self) -> Result<(), String> {
            let response = send(
                self.request("GET", "models")?
                    .set("Accept", "application/json"),
                None,
            )?;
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
            Err(self.route.unavailable().into())
        }

        fn serve(&self, mut request: Request) {
            let response = self.response(&mut request);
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

    #[cfg(windows)]
    pub fn windows_launch(
        device: &NativeDevice,
        project_id: &str,
        selected: &Path,
    ) -> Result<(), String> {
        let scope = account_access(Some(device));
        if scope != Access::Ready {
            return Err(scope.message().into());
        }
        let route =
            Route::account(device).ok_or("There is no Codex route for this enrolled account.")?;
        let root = storage_root()?;
        let package = package_path(
            root.parent()
                .ok_or("The private Windows user directory is missing.")?,
        );
        let _verified_binaries = OFFICIAL_BINARIES
            .iter()
            .map(|(name, digest)| verified_binary(&package.join(name), digest))
            .collect::<Result<Vec<_>, _>>()?;
        let executable = package.join("bin/codex.exe");
        let grant = crate::coding::projects(device)?
            .into_iter()
            .find(|project| project.id == project_id)
            .ok_or("This account does not have access to that staging project.")?;
        if !["read", "write", "infer"]
            .iter()
            .all(|action| grant.permissions.contains(*action))
        {
            return Err(
                "This project needs read, edit and inference approval for Codex CLI.".into(),
            );
        }
        let folder = crate::checkout::selected_root(selected)?;
        let local_app_data = root
            .parent()
            .ok_or("The private Windows user directory is missing.")?
            .canonicalize()
            .map_err(|_| "The private Windows user directory could not be verified.")?;
        let windows_home = std::env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .and_then(|path| path.canonicalize().ok())
            .ok_or("The private Windows home is unavailable.")?;
        if folder.starts_with(&local_app_data)
            || local_app_data.starts_with(&folder)
            || folder.starts_with(windows_home.join(".codex"))
            || folder
                .components()
                .any(|part| part.as_os_str().to_string_lossy().starts_with('.'))
        {
            return Err(
                "Choose a dedicated local project folder outside account and settings folders."
                    .into(),
            );
        }
        // Bind this local folder to its project and seat using the same local authority as OpenCode.
        let checkout = crate::checkout::Checkout::open(&folder, device, project_id)?;
        let _project_lock = checkout.lock()?;
        let profile = root.join("stock-codex-windows");
        private_dir(&profile)?;
        let profile = profile.join(private_profile_id(
            route,
            device.seat(),
            project_id,
            &folder,
        ));
        private_dir(&profile)?;
        let _profile_lock = exclusive_file(&profile.join("launch.lock"))?;
        let server = Server::http("127.0.0.1:0")
            .map_err(|_| "Could not open the private Codex CLI gateway.")?;
        let host = server
            .server_addr()
            .to_ip()
            .ok_or("The private gateway is unavailable.")?
            .to_string();
        let private = format!("/{}", random()?);
        let gateway = Gateway {
            agent: upstream()?,
            authority: match route {
                Route::StaffClaude => Authority::Staff(exchange(device, project_id)?),
                Route::StudentLocal => Authority::Student,
            },
            device,
            private,
            host,
            endpoint: format!("{ORIGIN}{}", route.endpoint(project_id)?),
            route,
        };
        gateway.verify_catalog()?;
        let student_catalog = if route == Route::StudentLocal {
            let mut file = tempfile::Builder::new()
                .prefix("student-models-")
                .suffix(".json")
                .tempfile_in(&profile)
                .map_err(|_| "Could not create the private student Codex model catalog.")?;
            serde_json::to_writer(file.as_file_mut(), &student_model_catalog())
                .map_err(|_| "Could not write the private student Codex model catalog.")?;
            Some(file)
        } else {
            None
        };
        let mut command = Command::new(&executable);
        command
            .current_dir(&folder)
            .args(config_args(
                &format!("http://{}{}", gateway.host, gateway.private),
                route,
            ))
            .env_clear()
            .env("CODEX_HOME", &profile)
            .creation_flags(CREATE_NEW_CONSOLE);
        if let Some(catalog) = &student_catalog {
            let path = catalog
                .path()
                .to_str()
                .ok_or("The private student Codex model catalog has an unsupported path.")?;
            command.args(["-c", &format!("model_catalog_json={}", json!(path))]);
        }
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
        ] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        if !device.active() {
            return Err("Sign in again to open Codex CLI.".into());
        }
        let mut child = command
            .spawn()
            .map_err(|_| "The verified Windows Codex CLI could not start.")?;
        let done = AtomicBool::new(false);
        let exit = thread::scope(|scope| {
            scope.spawn(|| {
                while !done.load(Ordering::Acquire) {
                    if let Ok(Some(request)) = server.recv_timeout(Duration::from_millis(60)) {
                        gateway.serve(request);
                    }
                }
            });
            let result = child.wait();
            done.store(true, Ordering::Release);
            result
        })
        .map_err(|_| "Could not confirm the Codex CLI exit.")?;
        if exit.success() {
            Ok(())
        } else {
            Err("The isolated Codex CLI ended with an error.".into())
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
        };
        thread::scope(|scope| {
            scope.spawn(|| {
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
                assert_eq!(body, r#"{"stream":true}"#);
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
                let response = send_fixture("/nonce/responses")
                    .send_string(r#"{"stream":true}"#)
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
            for _ in 0..4 {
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
        assert_eq!(Route::account(&private_student), Some(Route::StudentLocal));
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
        assert!(args.contains(&"windows.sandbox=\"unelevated\"".to_owned()));
        assert!(
            args.contains(&"model_providers.tta_classroom_claude.request_max_retries=0".to_owned())
        );
        assert!(!args.join(" ").contains("/ct183/claude-codex"));
        assert!(!args.join(" ").contains("api_key"));
    }

    #[test]
    fn student_uses_only_a_project_bound_local_model_and_separate_profile() {
        use serde_json::json;
        let student = Route::StudentLocal;
        let staff = Route::StaffClaude;
        assert_eq!(
            student.endpoint("student-workspace-05").unwrap(),
            "/ct183/student/codex/student-workspace-05/v1"
        );
        for invalid in ["../staff", "project?next=x", "project%2Fstaff", ""] {
            assert!(student.endpoint(invalid).is_err());
        }
        let metadata = student_model_catalog();
        let models = metadata["models"].as_array().unwrap();
        assert_eq!(models.len(), 1);
        assert_eq!(models[0]["slug"], student.model());
        assert_eq!(models[0]["apply_patch_tool_type"], "freeform");
        assert_eq!(models[0]["shell_type"], "unified_exec");
        let model = json!({"id":"tta-student-local", "owned_by":"tta"});
        let hosted = json!({"id":"claude-haiku-4-5-20251001", "owned_by":"anthropic"});
        assert!(student.available(&json!({"data":[model]})));
        assert!(!student.available(&json!({"data":[model, hosted]})));
        assert!(!student.available(&json!({"data":[hosted]})));
        assert!(!student
            .available(&json!({"data":[{"id":"tta-student-local","owned_by":"anthropic"}]})));
        assert!(!staff.available(&json!({"data":[model]})));
        assert!(staff.available(&json!({"data":[hosted]})));

        let path = Path::new(r"D:\My Project");
        assert_ne!(
            private_profile_id(student, "same-seat", "test-a", path),
            private_profile_id(staff, "same-seat", "test-a", path)
        );
        let args = config_args("http://127.0.0.1:8080/private", student);
        for expected in [
            r#"model="tta-student-local""#,
            r#"model_provider="tta_classroom_student""#,
            r#"approval_policy="never""#,
            r#"sandbox_mode="workspace-write""#,
            "model_providers.tta_classroom_student.request_max_retries=0",
            "model_providers.tta_classroom_student.stream_max_retries=0",
            "sandbox_workspace_write.network_access=false",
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

    #[test]
    fn the_stock_package_uses_only_the_versioned_private_install_path() {
        assert_eq!(
            package_path(Path::new("/local account")),
            Path::new("/local account/TTA Stock Codex CLI/0.174.0")
        );
    }
}
