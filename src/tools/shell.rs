use anyhow::Result;
use std::process::Command;

pub fn run_shell(cmd: &str, cwd: &std::path::Path) -> Result<String> {
    let output = if cfg!(target_os = "windows") {
        Command::new("cmd").args(["/C", cmd]).current_dir(cwd).output()?
    } else {
        Command::new("sh").args(["-c", cmd]).current_dir(cwd).output()?
    };
    let mut out = String::new();
    if !output.stdout.is_empty() {
        out.push_str(&String::from_utf8_lossy(&output.stdout));
    }
    if !output.stderr.is_empty() {
        if !out.is_empty() { out.push('\n'); }
        out.push_str(&String::from_utf8_lossy(&output.stderr));
    }
    if !output.status.success() {
        out.push_str(&format!("\n[exit {}]", output.status.code().unwrap_or(-1)));
    }
    Ok(out)
}
