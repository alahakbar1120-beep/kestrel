use anyhow::Result;
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct ScriptTool {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

pub fn load_scripts(dir: &Path) -> Vec<ScriptTool> {
    let mut out = Vec::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(_) => return out,
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("ts") {
            continue;
        }
        if let Ok(content) = std::fs::read_to_string(&path) {
            let mut name = None;
            let mut desc = None;
            for line in content.lines().take(10) {
                let t = line.trim();
                if let Some(rest) = t.strip_prefix("// @tool name:") {
                    name = Some(rest.trim().to_string());
                } else if let Some(rest) = t.strip_prefix("// @description:") {
                    desc = Some(rest.trim().to_string());
                }
            }
            if let Some(n) = name {
                out.push(ScriptTool {
                    name: n,
                    description: desc.unwrap_or_default(),
                    path,
                });
            }
        }
    }
    out
}

pub fn tool_definitions(scripts: &[ScriptTool]) -> Vec<Value> {
    scripts.iter().map(|s| {
        serde_json::json!({
            "type": "function",
            "function": {
                "name": s.name,
                "description": s.description,
                "parameters": {
                    "type": "object",
                    "properties": {},
                    "additionalProperties": true
                }
            }
        })
    }).collect()
}

pub async fn run_script(path: &Path, args: &Value) -> Result<String> {
    let mut cmd = tokio::process::Command::new("node");
    cmd.arg("--experimental-strip-types").arg(path);
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());
    let mut child = cmd.spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        use tokio::io::AsyncWriteExt;
        let _ = stdin.write_all(args.to_string().as_bytes()).await;
    }
    let output = child.wait_with_output().await?;
    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    if let Ok(v) = serde_json::from_str::<Value>(&stdout) {
        if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
            return Err(anyhow::anyhow!("{}", err));
        }
        if let Some(out) = v.get("output").and_then(|e| e.as_str()) {
            return Ok(out.to_string());
        }
    }
    if !output.status.success() {
        return Err(anyhow::anyhow!("{}", String::from_utf8_lossy(&output.stderr)));
    }
    Ok(stdout)
}
