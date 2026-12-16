use serde_json::Value;

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct SseEvent {
    pub data: String,
}

#[allow(dead_code)]
pub fn parse_sse_chunk(chunk: &str) -> Vec<SseEvent> {
    let mut events = Vec::new();
    for line in chunk.lines() {
        let line = line.trim_end_matches('\r');
        if let Some(rest) = line.strip_prefix("data:") {
            let data = rest.trim_start().to_string();
            if !data.is_empty() {
                events.push(SseEvent { data });
            }
        }
    }
    events
}

pub fn is_done(data: &str) -> bool {
    data.trim() == "[DONE]"
}

#[allow(dead_code)]
pub fn extract_delta(data: &str) -> Option<String> {
    if is_done(data) {
        return None;
    }
    let v: Value = serde_json::from_str(data).ok()?;
    let delta = v.get("choices")?.get(0)?.get("delta")?.get("content")?;
    delta.as_str().map(|s| s.to_string())
}

#[allow(dead_code)]
pub fn extract_tool_calls(data: &str) -> Option<Value> {
    if is_done(data) {
        return None;
    }
    let v: Value = serde_json::from_str(data).ok()?;
    v.get("choices")?.get(0)?.get("delta")?.get("tool_calls").cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_basic() {
        let chunk = "data: {\"a\":1}\n\ndata: [DONE]\n";
        let ev = parse_sse_chunk(chunk);
        assert_eq!(ev.len(), 2);
        assert_eq!(ev[0].data, "{\"a\":1}");
    }
    #[test]
    fn extract_delta_content() {
        let data = r#"{"choices":[{"delta":{"content":"Hello"}}]}"#;
        assert_eq!(extract_delta(data), Some("Hello".into()));
    }
    #[test]
    fn done_returns_none() {
        assert!(extract_delta("[DONE]").is_none());
    }
    #[test]
    fn multi_line_data() {
        let chunk = "data: {\"x\":1}\ndata: {\"x\":2}\n";
        let ev = parse_sse_chunk(chunk);
        assert_eq!(ev.len(), 2);
    }
}
