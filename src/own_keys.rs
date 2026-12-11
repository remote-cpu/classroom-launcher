//! "Use my own API key" for staff: an OpenAI or Anthropic API key kept on this PC,
//! encrypted by Windows for the signed-in Windows user (DPAPI). The key is sent
//! only to its own provider and is never logged, shown again or sent to TTA.

use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Provider {
    OpenAi,
    Anthropic,
}

impl Provider {
    pub(crate) fn parse(name: &str) -> Option<Self> {
        match name {
            "openai" => Some(Self::OpenAi),
            "anthropic" => Some(Self::Anthropic),
            _ => None,
        }
    }
    pub(crate) fn id(self) -> &'static str {
        match self {
            Self::OpenAi => "openai",
            Self::Anthropic => "anthropic",
        }
    }
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::OpenAi => "OpenAI",
            Self::Anthropic => "Claude (Anthropic)",
        }
    }
    /// Preferred models, best first; the first one the key can use is chosen.
    fn preferred(self) -> &'static [&'static str] {
        match self {
            Self::OpenAi => &["gpt-5.2-codex", "gpt-5.1-codex", "gpt-5-codex", "gpt-5.2", "gpt-5.1", "gpt-5"],
            Self::Anthropic => &["claude-sonnet-5-5", "claude-opus-5-5", "claude-sonnet-4-5", "claude-haiku-5-5"],
        }
    }
}

/// The key and model a Code turn uses instead of the TTA gateway.
#[derive(Clone)]
pub(crate) struct OwnKey {
    pub(crate) provider: Provider,
    pub(crate) key: String,
    pub(crate) model: String,
}

impl std::fmt::Debug for OwnKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "OwnKey({}, {})", self.provider.id(), self.model)
    }
}

fn folder() -> Result<PathBuf, String> {
    let root = crate::identity::storage_root().map_err(|_| "The portal's private folder is unavailable.".to_owned())?;
    let dir = root.join("own-keys");
    crate::identity::private_dir(&dir).map_err(|_| "The portal's private folder is unavailable.".to_owned())?;
    Ok(dir)
}

fn settings() -> Value {
    folder().ok().and_then(|dir| std::fs::read_to_string(dir.join("settings.json")).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_else(|| json!({"use": "tta", "models": {}}))
}

fn save_settings(value: &Value) -> Result<(), String> {
    std::fs::write(folder()?.join("settings.json"), value.to_string()).map_err(|_| "The setting could not be saved.".into())
}

/// A key's shape, checked before anything is sent anywhere.
pub(crate) fn plausible(provider: Provider, key: &str) -> bool {
    let prefix = match provider {
        Provider::OpenAi => "sk-",
        Provider::Anthropic => "sk-ant-",
    };
    key.starts_with(prefix) && (20..=400).contains(&key.len())
        && key.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

/// Picks the best preferred model the provider's model list offers.
pub(crate) fn choose_model(provider: Provider, list: &Value) -> Option<String> {
    let ids: Vec<&str> = list["data"].as_array().into_iter().flatten().filter_map(|row| row["id"].as_str()).collect();
    provider.preferred().iter().find(|wanted| ids.contains(wanted)).map(|model| (*model).to_owned())
        .or_else(|| match provider {
            // Newer releases than this list: take the first Claude Sonnet, else any Claude.
            Provider::Anthropic => ids.iter().find(|id| id.starts_with("claude-sonnet")).or(ids.first()).map(|id| (*id).to_owned()),
            Provider::OpenAi => ids.iter().find(|id| id.starts_with("gpt-5")).map(|id| (*id).to_owned()),
        })
}

/// HTTPS client using the Windows certificate store (ureq has no TLS of its own in this build).
fn agent() -> Result<ureq::Agent, String> {
    let tls = native_tls::TlsConnector::new().map_err(|_| "The Windows certificate store is unavailable.".to_owned())?;
    Ok(ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(std::time::Duration::from_secs(20))
        .tls_connector(std::sync::Arc::new(tls))
        .build())
}

/// Checks the key with the provider's free model list and stores it encrypted.
/// Returns the model that will be used.
pub(crate) fn save(provider: Provider, key: &str) -> Result<String, String> {
    let key = key.trim();
    if !plausible(provider, key) {
        return Err(format!("That doesn't look like a {} API key. Copy the whole key from the provider's website.", provider.label()));
    }
    let agent = agent()?;
    let request = match provider {
        Provider::OpenAi => agent.get("https://api.openai.com/v1/models").set("Authorization", &format!("Bearer {key}")),
        Provider::Anthropic => agent.get("https://api.anthropic.com/v1/models?limit=100")
            .set("x-api-key", key).set("anthropic-version", "2023-06-01"),
    };
    let list: Value = match request.call() {
        Ok(response) => response.into_json().map_err(|_| "The provider gave an unexpected answer.".to_owned())?,
        Err(ureq::Error::Status(401 | 403, _)) => return Err(format!("{} refused this key. Check you copied all of it and that it is active.", provider.label())),
        Err(ureq::Error::Status(status, _)) => return Err(format!("{} could not check the key right now (status {status}). Try again later.", provider.label())),
        Err(_) => return Err(format!("{} could not be reached. Check the internet connection.", provider.label())),
    };
    let model = choose_model(provider, &list)
        .ok_or_else(|| format!("This key has no access to a suitable coding model on {}.", provider.label()))?;
    let sealed = protect(key.as_bytes())?;
    std::fs::write(folder()?.join(format!("{}.key", provider.id())), sealed).map_err(|_| "The key could not be saved.".to_owned())?;
    let mut value = settings();
    value["models"][provider.id()] = json!(model);
    value["use"] = json!(provider.id());
    save_settings(&value)?;
    crate::diagnostics::log(&format!("Own API key saved for {} (model {model})", provider.id()));
    Ok(model)
}

pub(crate) fn remove(provider: Provider) -> Result<(), String> {
    let _ = std::fs::remove_file(folder()?.join(format!("{}.key", provider.id())));
    let mut value = settings();
    if value["use"] == provider.id() {
        value["use"] = json!("tta");
    }
    if let Some(models) = value["models"].as_object_mut() {
        models.remove(provider.id());
    }
    save_settings(&value)?;
    crate::diagnostics::log(&format!("Own API key removed for {}", provider.id()));
    Ok(())
}

/// Chooses who pays for Code: "tta", or a provider whose key is saved.
pub(crate) fn choose(name: &str) -> Result<(), String> {
    if name != "tta" {
        let provider = Provider::parse(name).ok_or("Unknown choice.")?;
        if !saved(provider) {
            return Err(format!("Add your {} key first.", provider.label()));
        }
    }
    let mut value = settings();
    value["use"] = json!(name);
    save_settings(&value)
}

fn saved(provider: Provider) -> bool {
    folder().is_ok_and(|dir| dir.join(format!("{}.key", provider.id())).is_file())
}

/// The key Code should use now, if the user chose one of their own.
pub(crate) fn in_use() -> Option<OwnKey> {
    let value = settings();
    let provider = Provider::parse(value["use"].as_str()?)?;
    let model = value["models"][provider.id()].as_str()?.to_owned();
    let sealed = std::fs::read(folder().ok()?.join(format!("{}.key", provider.id()))).ok()?;
    let key = String::from_utf8(unprotect(&sealed).ok()?).ok()?;
    plausible(provider, &key).then_some(OwnKey { provider, key, model })
}

/// What the settings panel shows. Never includes the keys.
pub(crate) fn status() -> Value {
    let value = settings();
    let row = |provider: Provider| json!({"saved": saved(provider), "model": value["models"][provider.id()]});
    json!({"use": value["use"], "openai": row(Provider::OpenAi), "anthropic": row(Provider::Anthropic)})
}

#[cfg(windows)]
mod dpapi {
    use std::ffi::c_void;
    #[repr(C)]
    pub(super) struct Blob { pub(super) size: u32, pub(super) data: *mut u8 }
    #[link(name = "Crypt32")]
    extern "system" {
        pub(super) fn CryptProtectData(input: *const Blob, description: *const u16, entropy: *const Blob,
            reserved: *mut c_void, prompt: *mut c_void, flags: u32, output: *mut Blob) -> i32;
        pub(super) fn CryptUnprotectData(input: *const Blob, description: *mut *mut u16, entropy: *const Blob,
            reserved: *mut c_void, prompt: *mut c_void, flags: u32, output: *mut Blob) -> i32;
    }
    #[link(name = "Kernel32")]
    extern "system" {
        pub(super) fn LocalFree(memory: *mut c_void) -> *mut c_void;
    }
}

const ENTROPY: &[u8] = b"tta-ai-portal-own-api-key-v1";

#[cfg(windows)]
fn protect(data: &[u8]) -> Result<Vec<u8>, String> { crypt(data, true) }
#[cfg(windows)]
fn unprotect(data: &[u8]) -> Result<Vec<u8>, String> { crypt(data, false) }

#[cfg(windows)]
fn crypt(data: &[u8], seal: bool) -> Result<Vec<u8>, String> {
    use dpapi::*;
    let input = Blob { size: data.len() as u32, data: data.as_ptr() as *mut u8 };
    let entropy = Blob { size: ENTROPY.len() as u32, data: ENTROPY.as_ptr() as *mut u8 };
    let mut output = Blob { size: 0, data: std::ptr::null_mut() };
    // CRYPTPROTECT_UI_FORBIDDEN
    let ok = unsafe {
        if seal {
            CryptProtectData(&input, std::ptr::null(), &entropy, std::ptr::null_mut(), std::ptr::null_mut(), 1, &mut output)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), &entropy, std::ptr::null_mut(), std::ptr::null_mut(), 1, &mut output)
        }
    };
    if ok == 0 || output.data.is_null() {
        return Err("Windows could not protect the key.".into());
    }
    let result = unsafe { std::slice::from_raw_parts(output.data, output.size as usize).to_vec() };
    unsafe { LocalFree(output.data.cast()); }
    Ok(result)
}

#[cfg(not(windows))]
fn protect(_: &[u8]) -> Result<Vec<u8>, String> { Err("Own API keys are available on Windows only.".into()) }
#[cfg(not(windows))]
fn unprotect(_: &[u8]) -> Result<Vec<u8>, String> { Err("Own API keys are available on Windows only.".into()) }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_key_shapes_and_chooses_models() {
        assert!(plausible(Provider::OpenAi, &format!("sk-proj-{}", "a".repeat(40))));
        assert!(!plausible(Provider::OpenAi, "sk-short"));
        assert!(!plausible(Provider::Anthropic, &format!("sk-proj-{}", "a".repeat(40))));
        assert!(plausible(Provider::Anthropic, &format!("sk-ant-api03-{}", "b".repeat(40))));
        assert!(!plausible(Provider::Anthropic, &format!("sk-ant-api03-{} x", "b".repeat(40))));
        let list = json!({"data": [{"id": "gpt-4.1"}, {"id": "gpt-5.1"}, {"id": "gpt-5-codex"}]});
        assert_eq!(choose_model(Provider::OpenAi, &list).as_deref(), Some("gpt-5-codex"));
        let claude = json!({"data": [{"id": "claude-haiku-5-5"}, {"id": "claude-sonnet-5-5"}]});
        assert_eq!(choose_model(Provider::Anthropic, &claude).as_deref(), Some("claude-sonnet-5-5"));
        let future = json!({"data": [{"id": "claude-sonnet-6-0"}]});
        assert_eq!(choose_model(Provider::Anthropic, &future).as_deref(), Some("claude-sonnet-6-0"));
        assert_eq!(choose_model(Provider::OpenAi, &json!({"data": [{"id": "gpt-4o"}]})), None);
    }

    #[test]
    #[ignore = "contacts api.anthropic.com and api.openai.com with a fake key (no credit used)"]
    fn providers_are_reached_and_refuse_a_fake_key() {
        for (provider, key) in [(Provider::Anthropic, format!("sk-ant-api03-{}", "x".repeat(40))),
                                (Provider::OpenAi, format!("sk-proj-{}", "x".repeat(40)))] {
            let error = save(provider, &key).unwrap_err();
            assert!(error.contains("refused this key"), "{error}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_encryption_round_trips() {
        let sealed = protect(b"sk-test-secret").unwrap();
        assert!(!sealed.windows(14).any(|part| part == b"sk-test-secret"));
        assert_eq!(unprotect(&sealed).unwrap(), b"sk-test-secret");
    }
}
