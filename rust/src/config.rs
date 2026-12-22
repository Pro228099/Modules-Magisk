//! Line-preserving `KEY=value` config files.
//!
//! Config files are parsed, never sourced: a hand-edited value must not be
//! able to run shell code.

use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::sys;

#[derive(Clone, Debug)]
enum Line {
    Raw(String),
    Entry { key: String, value: String },
}

#[derive(Clone, Debug)]
pub struct Config {
    path: PathBuf,
    lines: Vec<Line>,
}

impl Config {
    pub fn load(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let mut lines = Vec::new();
        if let Some(text) = sys::read_to_string(&path) {
            for raw in text.lines() {
                let line = raw.trim_end_matches('\r');
                if line.is_empty() || line.starts_with('#') {
                    lines.push(Line::Raw(line.to_string()));
                    continue;
                }
                match line.split_once('=') {
                    Some((key, value)) if !key.is_empty() => lines.push(Line::Entry {
                        key: key.to_string(),
                        value: value.to_string(),
                    }),
                    _ => lines.push(Line::Raw(line.to_string())),
                }
            }
        }
        Self { path, lines }
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.lines.iter().rev().find_map(|line| match line {
            Line::Entry { key: k, value } if k == key => Some(value.as_str()),
            _ => None,
        })
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        match self.get(key) {
            Some("true") => true,
            Some("false") => false,
            _ => default,
        }
    }

    /// Replaces the last matching entry (matching `get`) and drops older
    /// duplicates, or appends a new entry when the key is absent.
    pub fn set(&mut self, key: &str, value: &str) {
        let mut last = None;
        for (index, line) in self.lines.iter().enumerate() {
            if let Line::Entry { key: k, .. } = line {
                if k.as_str() == key {
                    last = Some(index);
                }
            }
        }
        if let Some(last) = last {
            let mut lines = Vec::with_capacity(self.lines.len());
            for (index, line) in self.lines.drain(..).enumerate() {
                match line {
                    Line::Entry { key: k, .. } if k.as_str() == key => {
                        if index == last {
                            lines.push(Line::Entry {
                                key: key.to_string(),
                                value: value.to_string(),
                            });
                        }
                    }
                    other => lines.push(other),
                }
            }
            self.lines = lines;
        } else {
            self.lines.push(Line::Entry {
                key: key.to_string(),
                value: value.to_string(),
            });
        }
    }

    pub fn render(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            match line {
                Line::Raw(raw) => {
                    out.push_str(raw);
                    out.push('\n');
                }
                Line::Entry { key, value } => {
                    out.push_str(key);
                    out.push('=');
                    out.push_str(value);
                    out.push('\n');
                }
            }
        }
        out
    }

    /// Rewrites the config atomically; configs are not bind-mounted.
    pub fn save(&self) -> Result<()> {
        sys::write_atomic(&self.path, self.render().as_bytes())
            .with_context(|| format!("write {}", self.path.display()))
    }

    /// Creates a config with the given header when the file does not exist.
    pub fn ensure_with_header(&mut self, header: &str) {
        if self.lines.is_empty() {
            self.lines.push(Line::Raw(header.to_string()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duplicate_keys_are_last_wins() {
        let dir = std::env::temp_dir().join(format!(
            "mmctl-config-{}-{}",
            std::process::id(),
            crate::sys::unix_seconds()
        ));
        assert!(std::fs::create_dir_all(&dir).is_ok());
        let path = dir.join("config");
        assert!(std::fs::write(&path, "ENABLED=false\nENABLED=true\nOTHER=1\n").is_ok());

        let mut config = Config::load(&path);
        assert_eq!(config.get("ENABLED"), Some("true"));
        config.set("ENABLED", "false");
        assert_eq!(config.get("ENABLED"), Some("false"));
        assert!(config.save().is_ok());

        let reloaded = Config::load(&path);
        assert_eq!(reloaded.get("ENABLED"), Some("false"));
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(text.matches("ENABLED=").count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
