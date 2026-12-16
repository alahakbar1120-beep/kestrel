use anyhow::Result;
use serde_json::Value;
use std::path::{Path, PathBuf};

pub mod fs;
pub mod shell;

#[derive(Debug, Clone)]
pub struct ToolResult {
    pub output: String,
    pub is_error: bool,
}

pub fn resolve_path(project: &Path, p: &str, allow_outside: bool) -> Result<PathBuf> {
    let path = if Path::new(p).is_absolute() {
        PathBuf::from(p)
    } else {
        project.join(p)
    };
    // canonicalize best-effort
    let canon = path.clone();
    if !allow_outside {
        // ensure within project
        let proj = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
        let target = path.canonicalize().unwrap_or_else(|_| path.clone());
        if !target.starts_with(&proj) {
            return Err(anyhow::anyhow!("path outside project not allowed: {}", p));
        }
    }
    Ok(canon)
}

pub fn tool_definitions() -> Vec<Value> {
    vec![
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "read_file",
                "description": "Read a file from the project",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"}
                    },
                    "required": ["path"]
                }
            }
        }),
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "write_file",
                "description": "Write content to a file (creates or overwrites)",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "content": {"type": "string"}
                    },
                    "required": ["path", "content"]
                }
            }
        }),
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "edit_file",
                "description": "Replace exact text in a file",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"},
                        "old": {"type": "string"},
                        "new": {"type": "string"}
                    },
                    "required": ["path", "old", "new"]
                }
            }
        }),
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "list_dir",
                "description": "List directory contents",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "path": {"type": "string"}
                    },
                    "required": ["path"]
                }
            }
        }),
        serde_json::json!({
            "type": "function",
            "function": {
                "name": "run_shell",
                "description": "Run a shell command",
                "parameters": {
                    "type": "object",
                    "properties": {
                        "command": {"type": "string"}
                    },
                    "required": ["command"]
                }
            }
        }),
    ]
}

pub fn execute_tool(name: &str, args: &Value, project: &Path, allow_outside: bool) -> ToolResult {
    match name {
        "read_file" => {
            let p = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            match fs::read_file(project, p, allow_outside) {
                Ok(c) => ToolResult { output: c, is_error: false },
                Err(e) => ToolResult { output: format!("error: {}", e), is_error: true },
            }
        }
        "write_file" => {
            let p = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let c = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            match fs::write_file(project, p, c, allow_outside) {
                Ok(_) => ToolResult { output: format!("written {}", p), is_error: false },
                Err(e) => ToolResult { output: format!("error: {}", e), is_error: true },
            }
        }
        "edit_file" => {
            let p = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let old = args.get("old").and_then(|v| v.as_str()).unwrap_or("");
            let new = args.get("new").and_then(|v| v.as_str()).unwrap_or("");
            match fs::edit_file(project, p, old, new, allow_outside) {
                Ok(_) => ToolResult { output: format!("edited {}", p), is_error: false },
                Err(e) => ToolResult { output: format!("error: {}", e), is_error: true },
            }
        }
        "list_dir" => {
            let p = args.get("path").and_then(|v| v.as_str()).unwrap_or(".");
            match fs::list_dir(project, p, allow_outside) {
                Ok(c) => ToolResult { output: c, is_error: false },
                Err(e) => ToolResult { output: format!("error: {}", e), is_error: true },
            }
        }
        "run_shell" => {
            let cmd = args.get("command").and_then(|v| v.as_str()).unwrap_or("");
            match shell::run_shell(cmd, project) {
                Ok(c) => ToolResult { output: c, is_error: false },
                Err(e) => ToolResult { output: format!("error: {}", e), is_error: true },
            }
        }
        _ => ToolResult { output: format!("unknown tool: {}", name), is_error: true },
    }
}
