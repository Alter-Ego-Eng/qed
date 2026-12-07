//! The Claude Messages API as a patch source, over plain HTTPS (there is no
//! official Rust SDK).
//!
//! - Credentials: `ANTHROPIC_API_KEY` (sent as `x-api-key`), else
//!   `ANTHROPIC_AUTH_TOKEN` (a bearer token, for example from
//!   `ant auth print-credentials --access-token`).
//! - The conversation is append-only: each reply is sent back exactly as it
//!   came, thinking blocks included, then the feedback. The instructions and
//!   grammar are a cached system prompt, and automatic caching covers the
//!   growing conversation, so a repair round pays mostly for cache reads.
//! - Adaptive thinking, with the effort set explicitly; server-side fallback
//!   when a safety classifier declines a request; a declined or truncated reply
//!   is an error, never a patch.

use std::time::Duration;

use serde_json::{Value, json};

use crate::{PatchSource, Proposal, Request, SourceError, Usage, extract_patch};
use crate::{feedback_message, first_message, system_prompt};

pub const DEFAULT_MODEL: &str = "claude-opus-5-5";
pub const DEFAULT_EFFORT: &str = "high";
const BASE_URL: &str = "https://api.anthropic.com";
const VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const MAX_TOKENS: u32 = 16_000;
const ATTEMPTS: u32 = 3;

enum Credential {
    ApiKey(String),
    Bearer(String),
}

pub struct ClaudeSource {
    model: String,
    effort: String,
    url: String,
    credential: Credential,
    agent: ureq::Agent,
    system: Option<String>,
    messages: Vec<Value>,
}

impl ClaudeSource {
    /// A source with credentials from the environment. `model` and `effort`
    /// default to [`DEFAULT_MODEL`] and [`DEFAULT_EFFORT`].
    pub fn from_env(model: Option<&str>, effort: Option<&str>) -> Result<Self, SourceError> {
        let credential = match (
            std::env::var("ANTHROPIC_API_KEY"),
            std::env::var("ANTHROPIC_AUTH_TOKEN"),
        ) {
            (Ok(k), _) if !k.is_empty() => Credential::ApiKey(k),
            (_, Ok(t)) if !t.is_empty() => Credential::Bearer(t),
            _ => {
                return Err(SourceError(
                    "no Claude credentials: run `ant auth login` and set \
                     ANTHROPIC_AUTH_TOKEN=$(ant auth print-credentials --access-token), \
                     or set ANTHROPIC_API_KEY"
                        .into(),
                ));
            }
        };
        let base = std::env::var("ANTHROPIC_BASE_URL").ok();
        Ok(Self::with_endpoint(
            model,
            effort,
            base.as_deref().unwrap_or(BASE_URL),
            credential,
        ))
    }

    /// A source for an explicit endpoint (`https://api.anthropic.com`, or a
    /// proxy or test server) and API key.
    pub fn new(model: Option<&str>, effort: Option<&str>, base_url: &str, api_key: &str) -> Self {
        Self::with_endpoint(
            model,
            effort,
            base_url,
            Credential::ApiKey(api_key.to_string()),
        )
    }

    fn with_endpoint(
        model: Option<&str>,
        effort: Option<&str>,
        base_url: &str,
        credential: Credential,
    ) -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(600)))
            .build()
            .into();
        Self {
            model: model.unwrap_or(DEFAULT_MODEL).to_string(),
            effort: effort.unwrap_or(DEFAULT_EFFORT).to_string(),
            url: format!("{}/v1/messages", base_url.trim_end_matches('/')),
            credential,
            agent,
            system: None,
            messages: Vec::new(),
        }
    }

    fn body(&self) -> Value {
        json!({
            "model": self.model,
            "max_tokens": MAX_TOKENS,
            "thinking": {"type": "adaptive"},
            "output_config": {"effort": self.effort},
            "fallbacks": "default",
            "cache_control": {"type": "ephemeral"},
            "system": [{
                "type": "text",
                "text": self.system.as_deref().unwrap_or_default(),
                "cache_control": {"type": "ephemeral"},
            }],
            "messages": self.messages,
        })
    }

    fn send(&self) -> Result<Value, SourceError> {
        let body = self.body();
        let mut last = String::new();
        for attempt in 0..ATTEMPTS {
            let req = self
                .agent
                .post(&self.url)
                .header("content-type", "application/json")
                .header("anthropic-version", VERSION)
                .header("anthropic-beta", FALLBACK_BETA);
            let req = match &self.credential {
                Credential::ApiKey(k) => req.header("x-api-key", k),
                Credential::Bearer(t) => req.header("authorization", &format!("Bearer {t}")),
            };
            let mut resp = req
                .send_json(&body)
                .map_err(|e| SourceError(format!("Claude API: {e}")))?;
            let status = resp.status().as_u16();
            let retry_after = resp
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            let value: Value = resp.body_mut().read_json().map_err(|e| {
                SourceError(format!("Claude API: unreadable reply ({status}): {e}"))
            })?;
            if status == 200 {
                return Ok(value);
            }
            last = format!(
                "Claude API: {status}: {}",
                value["error"]["message"].as_str().unwrap_or("no message")
            );
            // Rate limits, overload and server errors are worth another try.
            if !(status == 429 || status >= 500) {
                break;
            }
            std::thread::sleep(Duration::from_secs(
                retry_after.unwrap_or(2u64.pow(attempt + 1)),
            ));
        }
        Err(SourceError(last))
    }
}

impl PatchSource for ClaudeSource {
    fn propose(&mut self, request: &Request<'_>) -> Result<Option<Proposal>, SourceError> {
        match request.feedback {
            None => {
                self.system = Some(system_prompt(request.grammar));
                self.messages = vec![json!({
                    "role": "user",
                    "content": first_message(request.model, request.change),
                })];
            }
            Some(feedback) => self.messages.push(json!({
                "role": "user",
                "content": feedback_message(feedback),
            })),
        }
        let reply = self.send()?;
        match reply["stop_reason"].as_str() {
            Some("end_turn" | "stop_sequence") => {}
            Some("refusal") => {
                return Err(SourceError(format!(
                    "Claude declined the request ({})",
                    reply["stop_details"]["category"]
                        .as_str()
                        .unwrap_or("no category")
                )));
            }
            other => {
                return Err(SourceError(format!(
                    "Claude stopped before finishing the patch ({})",
                    other.unwrap_or("unknown")
                )));
            }
        }
        let content = reply["content"].clone();
        let text: String = content
            .as_array()
            .into_iter()
            .flatten()
            .filter(|b| b["type"] == "text")
            .filter_map(|b| b["text"].as_str())
            .collect();
        // The reply goes back exactly as it came (append-only history).
        self.messages
            .push(json!({"role": "assistant", "content": content}));
        let u = &reply["usage"];
        let n = |k: &str| u[k].as_u64().unwrap_or(0);
        Ok(Some(Proposal {
            patch: extract_patch(&text),
            usage: Some(Usage {
                input_tokens: n("input_tokens"),
                output_tokens: n("output_tokens"),
                cache_read_input_tokens: n("cache_read_input_tokens"),
                cache_creation_input_tokens: n("cache_creation_input_tokens"),
            }),
        }))
    }
}
