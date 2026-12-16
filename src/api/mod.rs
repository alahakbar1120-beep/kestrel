mod sse;

use anyhow::{Context, Result};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::mpsc;

pub const BASE_URL: &str = "https://api.groq.com/openai/v1";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Model {
    pub id: String,
}

#[derive(Debug, Deserialize)]
struct ModelsResp {
    data: Vec<Model>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<serde_json::Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
}

impl ChatMessage {
    pub fn system(s: &str) -> Self {
        Self { role: "system".into(), content: s.into(), tool_calls: None, tool_call_id: None }
    }
    pub fn user(s: &str) -> Self {
        Self { role: "user".into(), content: s.into(), tool_calls: None, tool_call_id: None }
    }
    pub fn assistant(s: &str) -> Self {
        Self { role: "assistant".into(), content: s.into(), tool_calls: None, tool_call_id: None }
    }
}

#[derive(Debug, Serialize)]
struct ChatReq<'a> {
    model: &'a str,
    messages: &'a [ChatMessage],
    stream: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    tools: Option<&'a [serde_json::Value]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tool_choice: Option<&'a str>,
}

pub struct GroqClient {
    pub api_key: String,
    pub http: reqwest::Client,
}

impl GroqClient {
    pub fn new(api_key: String) -> Self {
        Self { api_key, http: reqwest::Client::new() }
    }

    pub async fn list_models(&self) -> Result<Vec<Model>> {
        let url = format!("{}/models", BASE_URL);
        let resp = self.http.get(&url)
            .bearer_auth(&self.api_key)
            .send().await.context("request models")?;
        if !resp.status().is_success() {
            let st = resp.status();
            let body = resp.text().await.unwrap_or_default();
            return Err(anyhow::anyhow!("models HTTP {}: {}", st, body));
        }
        let parsed: ModelsResp = resp.json().await.context("parse models")?;
        Ok(parsed.data)
    }

    /// Stream chat completions. Sends deltas through tx. Returns full accumulated text.
    pub async fn stream_chat(
        &self,
        model: &str,
        messages: &[ChatMessage],
        tools: Option<&[serde_json::Value]>,
        tx: mpsc::UnboundedSender<StreamEvent>,
    ) -> Result<String> {
        let url = format!("{}/chat/completions", BASE_URL);
        let body = ChatReq { model, messages, stream: true, tools, tool_choice: tools.map(|_| "auto") };
        let resp = self.http.post(&url)
            .bearer_auth(&self.api_key)
            .json(&body)
            .send().await.context("request chat")?;

        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let msg = friendly_error(status.as_u16(), &body);
            let _ = tx.send(StreamEvent::Error(msg.clone()));
            return Err(anyhow::anyhow!("{}", msg));
        }

        let mut stream = resp.bytes_stream();
        let mut buf = String::new();
        let mut full = String::new();
        let mut tool_calls_acc: Option<serde_json::Value> = None;

        while let Some(chunk) = stream.next().await {
            let chunk = chunk.context("stream chunk")?;
            buf.push_str(&String::from_utf8_lossy(&chunk));
            // process complete lines
            while let Some(idx) = buf.find('\n') {
                let line = buf[..idx].to_string();
                buf = buf[idx+1..].to_string();
                let line = line.trim_end_matches('\r');
                if let Some(rest) = line.strip_prefix("data:") {
                    let data = rest.trim_start();
                    if data.is_empty() { continue; }
                    if data == "[DONE]" {
                        let _ = tx.send(StreamEvent::Done);
                        // if tool calls accumulated, send them
                        if let Some(tc) = tool_calls_acc.take() {
                            let _ = tx.send(StreamEvent::ToolCalls(tc));
                        }
                        return Ok(full);
                    }
                    // parse
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(choices) = v.get("choices").and_then(|c| c.as_array()) {
                            if let Some(choice) = choices.first() {
                                if let Some(delta) = choice.get("delta") {
                                    if let Some(content) = delta.get("content").and_then(|c| c.as_str()) {
                                        full.push_str(content);
                                        let _ = tx.send(StreamEvent::Delta(content.to_string()));
                                    }
                                    if let Some(tc) = delta.get("tool_calls") {
                                        // accumulate
                                        if tool_calls_acc.is_none() {
                                            tool_calls_acc = Some(tc.clone());
                                        } else {
                                            // append (simplified: replace)
                                            tool_calls_acc = Some(tc.clone());
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        let _ = tx.send(StreamEvent::Done);
        Ok(full)
    }
}

#[derive(Debug, Clone)]
pub enum StreamEvent {
    Delta(String),
    ToolCalls(serde_json::Value),
    Done,
    Error(String),
}

pub fn friendly_error(status: u16, body: &str) -> String {
    match status {
        401 => "Ошибка 401: неверный API-ключ. Проверьте ключ (/key).".into(),
        403 => "Ошибка 403: доступ запрещён. Проверьте ключ и права.".into(),
        429 => "Ошибка 429: превышен лимит запросов. Подождите и повторите.".into(),
        _ => format!("Ошибка HTTP {}: {}", status, body.chars().take(200).collect::<String>()),
    }
}

// helper for retry not needed here
pub fn _arc(_a: Arc<()>) {}
