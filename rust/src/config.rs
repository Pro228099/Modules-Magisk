//! Line-preserving `KEY=value` config files.
//!
//! Config files are parsed, never sourced: a hand-edited value must not be
//! able to run shell code.

use std::path::{Path, PathBuf};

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

    pub fn path(&self) -> &Path {
        &self.path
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

    pub fn get_u64(&self, key: &str) -> Option<u64> {
        self.get(key).and_then(|value| value.parse().ok())
    }

    pub fn get_u16(&self, key: &str) -> Option<u16> {
        self.get(key).and_then(|value| value.parse().ok())
    }

    pub fn contains(&self, key: &str) -> bool {
        self.get(key).is_some()
    }

    /// Replaces the first matching entry or appends a new one.
    pub fn set(&mut self, key: &str, value: &str) {
        for line in &mut self.lines {
            if let Line::Entry { key: k, value: v } = line {
                if k == key {
                    *v = value.to_string();
                    return;
                }
            }
        }
        self.lines.push(Line::Entry {
            key: key.to_string(),
            value: value.to_string(),
        });
    }

    pub fn remove(&mut self, key: &str) {
        self.lines.retain(|line| match line {
            Line::Entry { key: k, .. } => k != key,
            Line::Raw(_) => true,
        });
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

    /// Rewrites the file in place so its inode and permissions are kept.
    pub fn save(&self) -> Result<()> {
        sys::write_in_place(&self.path, self.render().as_bytes())
            .with_context(|| format!("write {}", self.path.display()))
    }

    /// Creates a config with the given header when the file does not exist.
    pub fn ensure_with_header(&mut self, header: &str) {
        if self.lines.is_empty() {
            self.lines.push(Line::Raw(header.to_string()));
        }
    }
}
