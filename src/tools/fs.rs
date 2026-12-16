use anyhow::{Context, Result};
use std::fs;
use std::path::Path;

use super::resolve_path;

pub fn read_file(project: &Path, p: &str, allow_outside: bool) -> Result<String> {
    let path = resolve_path(project, p, allow_outside)?;
    fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))
}

pub fn write_file(project: &Path, p: &str, content: &str, allow_outside: bool) -> Result<()> {
    let path = resolve_path(project, p, allow_outside)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(&path, content).with_context(|| format!("write {}", path.display()))
}

pub fn edit_file(project: &Path, p: &str, old: &str, new: &str, allow_outside: bool) -> Result<()> {
    let path = resolve_path(project, p, allow_outside)?;
    let content = fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    if !content.contains(old) {
        return Err(anyhow::anyhow!("old text not found in {}", p));
    }
    let count = content.matches(old).count();
    if count > 1 {
        return Err(anyhow::anyhow!("old text appears {} times, expected 1", count));
    }
    let updated = content.replacen(old, new, 1);
    fs::write(&path, updated).with_context(|| format!("write {}", path.display()))
}

pub fn list_dir(project: &Path, p: &str, allow_outside: bool) -> Result<String> {
    let path = resolve_path(project, p, allow_outside)?;
    let mut entries: Vec<String> = Vec::new();
    for e in fs::read_dir(&path).with_context(|| format!("read_dir {}", path.display()))? {
        let e = e?;
        let name = e.file_name().to_string_lossy().to_string();
        let suffix = if e.file_type()?.is_dir() { "/" } else { "" };
        entries.push(format!("{}{}", name, suffix));
    }
    entries.sort();
    Ok(entries.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::tempdir;

    fn tmp() -> (tempfile::TempDir, PathBuf) {
        let d = tempdir().unwrap();
        let p = d.path().to_path_buf();
        (d, p)
    }

    #[test]
    fn edit_replaces_exact() {
        let (_d, p) = tmp();
        let f = p.join("a.txt");
        fs::write(&f, "hello world").unwrap();
        edit_file(&p, "a.txt", "world", "kestrel", false).unwrap();
        assert_eq!(fs::read_to_string(&f).unwrap(), "hello kestrel");
    }

    #[test]
    fn edit_not_found() {
        let (_d, p) = tmp();
        let f = p.join("a.txt");
        fs::write(&f, "hello world").unwrap();
        assert!(edit_file(&p, "a.txt", "nope", "x", false).is_err());
    }

    #[test]
    fn edit_ambiguous() {
        let (_d, p) = tmp();
        let f = p.join("a.txt");
        fs::write(&f, "a a").unwrap();
        assert!(edit_file(&p, "a.txt", "a", "b", false).is_err());
    }

    #[test]
    fn path_outside_blocked() {
        let (_d, p) = tmp();
        assert!(read_file(&p, "/etc/hostname", false).is_err());
    }
}
