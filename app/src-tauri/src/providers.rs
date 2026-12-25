//! Providers: run a session on something other than your Claude account — a local model (Ollama, LM Studio),
//! OpenRouter, a LiteLLM proxy, or any server that speaks the Anthropic Messages API.
//!
//! Claude Code itself does the work: a provider is just a set of environment variables for its process
//! (ANTHROPIC_BASE_URL, the key, the model names). Everything else in Yeacrew (chat, tools, permissions, roles,
//! teams) is unchanged. Presets live in `providers.json` next to Yeacrew's other settings, readable by you only
//! (mode 0600 on Linux / macOS). A key can also be kept out of the file entirely: name an environment variable
//! instead (`apiKeyEnv`). Keys are never sent back to the interface.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Provider {
    pub id: String,
    pub name: String,
    /// "ollama" | "lmstudio" | "openrouter" | "litellm" | "custom"
    pub kind: String,
    pub base_url: String,
    /// the key itself (kept private in providers.json); empty = none or use `api_key_env`
    #[serde(skip_serializing_if = "String::is_empty")]
    pub api_key: String,
    /// name of an environment variable that holds the key (nothing secret is stored)
    pub api_key_env: String,
    /// model names offered in Yeacrew's pickers
    pub models: Vec<String>,
    /// the model a session starts with (and the "fast" helper model)
    pub default_model: String,
}

/// What the interface sees: never the key itself.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub base_url: String,
    pub has_key: bool,
    pub api_key_env: String,
    pub models: Vec<String>,
    pub default_model: String,
}

impl Provider {
    fn view(&self) -> ProviderView {
        ProviderView {
            id: self.id.clone(),
            name: self.name.clone(),
            kind: self.kind.clone(),
            base_url: self.base_url.clone(),
            has_key: !self.api_key.is_empty() || (!self.api_key_env.is_empty() && std::env::var(&self.api_key_env).is_ok_and(|v| !v.is_empty())),
            api_key_env: self.api_key_env.clone(),
            models: self.models.clone(),
            default_model: self.default_model.clone(),
        }
    }

    fn key(&self) -> String {
        if !self.api_key.is_empty() {
            return self.api_key.clone();
        }
        if self.api_key_env.is_empty() {
            return String::new();
        }
        std::env::var(&self.api_key_env).unwrap_or_default()
    }

    /// The environment Claude Code runs with for this provider.
    pub fn env(&self) -> Vec<(String, String)> {
        let mut e: Vec<(String, String)> = vec![("ANTHROPIC_BASE_URL".into(), self.base_url.trim_end_matches('/').to_string())];
        let key = self.key();
        // local servers ignore the key but Claude Code wants one; hosted ones need the real one
        let token = if key.is_empty() { local_token(&self.kind) } else { key };
        e.push(("ANTHROPIC_AUTH_TOKEN".into(), token));
        // an API key in the environment would be preferred over the token and sent to the wrong place
        e.push(("ANTHROPIC_API_KEY".into(), String::new()));
        if !self.default_model.is_empty() {
            for k in ["ANTHROPIC_MODEL", "ANTHROPIC_SMALL_FAST_MODEL", "ANTHROPIC_DEFAULT_OPUS_MODEL", "ANTHROPIC_DEFAULT_SONNET_MODEL", "ANTHROPIC_DEFAULT_HAIKU_MODEL"] {
                e.push((k.into(), self.default_model.clone()));
            }
        }
        // a third-party server should not get Claude Code's telemetry / update pings
        e.push(("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC".into(), "1".into()));
        e
    }
}

fn local_token(kind: &str) -> String {
    match kind {
        "ollama" => "ollama".into(),
        "lmstudio" => "lm-studio".into(),
        _ => "yeacrew-local".into(),
    }
}

fn path() -> Result<PathBuf, String> {
    Ok(dirs::config_dir().ok_or("no config dir")?.join("agentic-sandbox/providers.json"))
}

pub(crate) fn load() -> Vec<Provider> {
    path().ok().and_then(|p| std::fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save(list: &[Provider]) -> Result<(), String> {
    let p = path()?;
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let tmp = p.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(list).map_err(|e| e.to_string())?;
    {
        use std::io::Write;
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            o.mode(0o600); // the file may hold keys: you only
        }
        let mut f = o.open(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, &p).map_err(|e| e.to_string())
}

/// The environment variables for a provider id (None if unknown). Used when a session starts.
pub(crate) fn env_for(id: &str) -> Option<Vec<(String, String)>> {
    load().into_iter().find(|p| p.id == id).map(|p| p.env())
}

#[tauri::command]
pub fn providers_list() -> Vec<ProviderView> {
    load().iter().map(Provider::view).collect()
}

/// Add or change a provider. `api_key` None / "" keeps the stored key; "-" removes it.
#[tauri::command]
pub fn provider_save(provider: Provider, api_key: Option<String>) -> Result<ProviderView, String> {
    let mut p = provider;
    p.name = p.name.trim().to_string();
    p.base_url = p.base_url.trim().to_string();
    if p.name.is_empty() {
        return Err("give the provider a name".into());
    }
    if !(p.base_url.starts_with("http://") || p.base_url.starts_with("https://")) {
        return Err("the address must start with http:// or https://".into());
    }
    if !p.api_key_env.is_empty() && !p.api_key_env.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("an environment variable name has only letters, digits and _".into());
    }
    p.models.retain(|m| !m.trim().is_empty());
    let mut list = load();
    if p.id.is_empty() {
        p.id = format!("p{}", uuid::Uuid::new_v4().simple().to_string()[..8].to_string());
    }
    let old = list.iter().find(|x| x.id == p.id).map(|x| x.api_key.clone()).unwrap_or_default();
    p.api_key = match api_key.as_deref() {
        None | Some("") => old,
        Some("-") => String::new(),
        Some(k) => k.trim().to_string(),
    };
    match list.iter().position(|x| x.id == p.id) {
        Some(i) => list[i] = p.clone(),
        None => list.push(p.clone()),
    }
    save(&list)?;
    Ok(p.view())
}

#[tauri::command]
pub fn provider_delete(id: String) -> Result<(), String> {
    let mut list = load();
    list.retain(|p| p.id != id);
    save(&list)
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Probe {
    pub ok: bool,
    pub models: Vec<String>,
    pub error: String,
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(2)).timeout(Duration::from_secs(8)).build()
}

/// Model names from a server's own list: Ollama's /api/tags, else the OpenAI-style /v1/models.
pub(crate) fn fetch_models(base: &str, kind: &str, key: &str) -> Result<Vec<String>, String> {
    let base = base.trim_end_matches('/');
    let get = |url: String| -> Result<serde_json::Value, String> {
        let mut r = agent().get(&url);
        if !key.is_empty() {
            r = r.set("Authorization", &format!("Bearer {key}"));
        }
        r.call().map_err(|e| e.to_string())?.into_json::<serde_json::Value>().map_err(|e| e.to_string())
    };
    if kind == "ollama" {
        if let Ok(v) = get(format!("{base}/api/tags")) {
            let names: Vec<String> = v["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(String::from)).collect();
            return Ok(names);
        }
    }
    let url = if base.ends_with("/v1") { format!("{base}/models") } else { format!("{base}/v1/models") };
    let v = get(url)?;
    Ok(v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(String::from)).collect())
}

/// "Test connection": is the server there, and which models does it list? (Uses the stored key of `id` when given.)
#[tauri::command]
pub async fn provider_probe(base_url: String, kind: String, api_key: Option<String>, id: Option<String>) -> Probe {
    tauri::async_runtime::spawn_blocking(move || {
        let key = match api_key.filter(|k| !k.is_empty() && k != "-") {
            Some(k) => k,
            None => id.and_then(|i| load().into_iter().find(|p| p.id == i)).map(|p| p.key()).unwrap_or_default(),
        };
        match fetch_models(&base_url, &kind, &key) {
            Ok(models) => Probe { ok: true, models, error: String::new() },
            Err(e) => Probe { ok: false, models: vec![], error: e },
        }
    })
    .await
    .unwrap_or_default()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detected {
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub models: Vec<String>,
}

/// Local model servers answering on their usual ports (Ollama 11434, LM Studio 1234). Nothing leaves this computer.
#[tauri::command]
pub async fn providers_detect() -> Vec<Detected> {
    tauri::async_runtime::spawn_blocking(|| {
        let mut out = vec![];
        for (kind, name, base) in [("ollama", "Ollama", "http://localhost:11434"), ("lmstudio", "LM Studio", "http://localhost:1234")] {
            let quick = ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(600)).timeout(Duration::from_secs(3)).build();
            let probe = |url: String| quick.get(&url).call().ok().and_then(|r| r.into_json::<serde_json::Value>().ok());
            let models: Option<Vec<String>> = if kind == "ollama" {
                probe(format!("{base}/api/tags")).map(|v| v["models"].as_array().into_iter().flatten().filter_map(|m| m["name"].as_str().map(String::from)).collect())
            } else {
                probe(format!("{base}/v1/models")).map(|v| v["data"].as_array().into_iter().flatten().filter_map(|m| m["id"].as_str().map(String::from)).collect())
            };
            if let Some(models) = models {
                out.push(Detected { kind: kind.into(), name: name.into(), base_url: base.into(), models });
            }
        }
        out
    })
    .await
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(kind: &str) -> Provider {
        Provider { id: "x".into(), name: "T".into(), kind: kind.into(), base_url: "http://localhost:11434/".into(), default_model: "qwen3:8b".into(), ..Default::default() }
    }

    #[test]
    fn env_points_claude_code_at_the_server_and_blanks_the_api_key() {
        let e: std::collections::HashMap<_, _> = p("ollama").env().into_iter().collect();
        assert_eq!(e["ANTHROPIC_BASE_URL"], "http://localhost:11434", "no trailing slash");
        assert_eq!(e["ANTHROPIC_AUTH_TOKEN"], "ollama", "local servers get a placeholder token");
        assert_eq!(e["ANTHROPIC_API_KEY"], "", "never the user's Anthropic key");
        for k in ["ANTHROPIC_MODEL", "ANTHROPIC_SMALL_FAST_MODEL", "ANTHROPIC_DEFAULT_OPUS_MODEL", "ANTHROPIC_DEFAULT_SONNET_MODEL", "ANTHROPIC_DEFAULT_HAIKU_MODEL"] {
            assert_eq!(e[k], "qwen3:8b");
        }
        assert_eq!(e["CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC"], "1");
    }

    #[test]
    fn a_real_key_wins_over_the_placeholder_and_env_names_are_read_at_start() {
        let mut a = p("openrouter");
        a.api_key = "sk-or-123".into();
        assert_eq!(a.env().into_iter().find(|(k, _)| k == "ANTHROPIC_AUTH_TOKEN").unwrap().1, "sk-or-123");
        let mut b = p("openrouter");
        b.api_key_env = "YEACREW_TEST_KEY_THAT_IS_NOT_SET".into();
        assert!(!b.view().has_key);
        assert_eq!(b.env().into_iter().find(|(k, _)| k == "ANTHROPIC_AUTH_TOKEN").unwrap().1, "yeacrew-local");
    }

    #[test]
    fn the_view_never_carries_the_key() {
        let mut a = p("custom");
        a.api_key = "secret".into();
        let v = serde_json::to_string(&a.view()).unwrap();
        assert!(!v.contains("secret"));
        assert!(v.contains("\"hasKey\":true"));
    }

    #[test]
    fn no_default_model_means_claude_code_keeps_its_own_names() {
        let mut a = p("custom");
        a.default_model.clear();
        assert!(!a.env().iter().any(|(k, _)| k == "ANTHROPIC_MODEL"));
    }
}
