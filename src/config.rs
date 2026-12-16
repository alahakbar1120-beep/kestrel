use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Config {
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub theme: Option<String>,
    #[serde(default)]
    pub allow_outside_project: bool,
}

impl Config {
    pub fn path() -> Result<PathBuf> {
        let dirs = directories::ProjectDirs::from("com", "kestrel", "kestrel")
            .context("could not determine config dir")?;
        let dir = dirs.config_dir();
        fs::create_dir_all(dir).context("create config dir")?;
        Ok(dir.join("config.toml"))
    }

    pub fn load() -> Result<Self> {
        // env overrides
        let path = Self::path()?;
        let mut cfg = if path.exists() {
            let s = fs::read_to_string(&path).context("read config")?;
            toml::from_str(&s).context("parse config")?
        } else {
            Self::default()
        };
        if let Ok(k) = std::env::var("GROQ_API_KEY") {
            if !k.is_empty() {
                cfg.api_key = Some(k);
            }
        }
        Ok(cfg)
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::path()?;
        let s = toml::to_string_pretty(self).context("serialize config")?;
        fs::write(&path, s).context("write config")?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = fs::metadata(&path)?.permissions();
            perm.set_mode(0o600);
            fs::set_permissions(&path, perm)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_empty() {
        let c: Config = toml::from_str("").unwrap();
        assert!(c.api_key.is_none());
        assert!(!c.allow_outside_project);
    }
    #[test]
    fn roundtrip() {
        let c = Config {
            api_key: Some("sk-abc".into()),
            model: Some("llama-3.3-70b-versatile".into()),
            theme: Some("dark".into()),
            allow_outside_project: true,
        };
        let s = toml::to_string_pretty(&c).unwrap();
        let c2: Config = toml::from_str(&s).unwrap();
        assert_eq!(c.api_key, c2.api_key);
        assert_eq!(c.model, c2.model);
        assert_eq!(c.allow_outside_project, c2.allow_outside_project);
    }
}
