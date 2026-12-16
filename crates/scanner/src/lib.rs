//! Bounded, read-only inventory of a web application source tree.
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    Html,
    Css,
    JavaScript,
    TypeScript,
    Json,
    Other,
}
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: String,
    pub kind: FileKind,
    pub bytes: u64,
}
#[derive(Debug, Clone, Default)]
pub struct Signals {
    pub electron: bool,
    pub react: bool,
    pub vue: bool,
    pub html: bool,
    pub css: bool,
    pub javascript: bool,
    pub typescript: bool,
}
#[derive(Debug, Clone)]
pub struct Dependency {
    pub name: String,
    pub version: String,
}
#[derive(Debug, Clone)]
pub struct ScanReport {
    pub root: String,
    pub files: Vec<FileEntry>,
    pub dependencies: Vec<Dependency>,
    pub signals: Signals,
    pub warnings: Vec<String>,
    pub truncated: bool,
}
#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub max_files: usize,
    pub max_file_bytes: u64,
    pub max_total_bytes: u64,
}
impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            max_files: 20_000,
            max_file_bytes: 2 * 1024 * 1024,
            max_total_bytes: 128 * 1024 * 1024,
        }
    }
}

#[derive(Debug)]
pub enum ScanError {
    MissingRoot(PathBuf),
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}
impl std::fmt::Display for ScanError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MissingRoot(p) => write!(f, "project directory does not exist: {}", p.display()),
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
        }
    }
}
impl std::error::Error for ScanError {}

/// Scans source files without executing them. Symlinks and common generated/vendor directories are skipped.
pub fn scan(root: &Path, options: &ScanOptions) -> Result<ScanReport, ScanError> {
    if !root.is_dir() {
        return Err(ScanError::MissingRoot(root.to_path_buf()));
    }
    let canonical = root.canonicalize().map_err(|source| ScanError::Io {
        path: root.to_path_buf(),
        source,
    })?;
    let mut report = ScanReport {
        root: canonical.display().to_string(),
        files: Vec::new(),
        dependencies: Vec::new(),
        signals: Signals::default(),
        warnings: Vec::new(),
        truncated: false,
    };
    let mut stack = vec![canonical.clone()];
    let mut total = 0u64;
    let mut deps = BTreeSet::new();
    while let Some(dir) = stack.pop() {
        let entries = fs::read_dir(&dir).map_err(|source| ScanError::Io {
            path: dir.clone(),
            source,
        })?;
        let mut paths = Vec::new();
        for item in entries {
            match item {
                Ok(e) => paths.push(e.path()),
                Err(e) => report
                    .warnings
                    .push(format!("could not read directory entry: {e}")),
            }
        }
        paths.sort();
        for path in paths.into_iter().rev() {
            let rel = path.strip_prefix(&canonical).unwrap_or(&path);
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.starts_with('.') && name != "." {
                continue;
            }
            if path.is_symlink() {
                continue;
            }
            if path.is_dir() {
                if !matches!(
                    name,
                    "node_modules" | "target" | "dist" | "build" | ".git" | ".next" | "vendor"
                ) {
                    stack.push(path);
                }
                continue;
            }
            if !path.is_file() {
                continue;
            }
            if report.files.len() >= options.max_files || total >= options.max_total_bytes {
                report.truncated = true;
                break;
            }
            let meta = fs::metadata(&path).map_err(|source| ScanError::Io {
                path: path.clone(),
                source,
            })?;
            let size = meta.len();
            if size > options.max_file_bytes {
                report.warnings.push(format!(
                    "skipped oversized file: {} ({} bytes)",
                    rel.display(),
                    size
                ));
                report.truncated = true;
                continue;
            }
            if total.saturating_add(size) > options.max_total_bytes {
                report.truncated = true;
                break;
            }
            total += size;
            let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
                continue;
            };
            let kind = match ext.to_ascii_lowercase().as_str() {
                "html" | "htm" => FileKind::Html,
                "css" => FileKind::Css,
                "js" | "mjs" | "cjs" => FileKind::JavaScript,
                "ts" | "tsx" => FileKind::TypeScript,
                "json" => FileKind::Json,
                _ => FileKind::Other,
            };
            match kind {
                FileKind::Html => report.signals.html = true,
                FileKind::Css => report.signals.css = true,
                FileKind::JavaScript => report.signals.javascript = true,
                FileKind::TypeScript => report.signals.typescript = true,
                _ => {}
            }
            if matches!(kind, FileKind::Json) && name == "package.json" {
                if let Ok(text) = fs::read_to_string(&path) {
                    report.signals.electron |= text.contains("\"electron\"");
                    report.signals.react |= text.contains("\"react\"");
                    report.signals.vue |= text.contains("\"vue\"");
                    parse_dependency_names(&text, &mut deps);
                } else {
                    report.warnings.push(format!(
                        "package.json is not valid UTF-8: {}",
                        rel.display()
                    ));
                }
            }
            report.files.push(FileEntry {
                path: rel.to_string_lossy().replace('\\', "/"),
                kind,
                bytes: size,
            });
        }
        if report.truncated
            && (report.files.len() >= options.max_files || total >= options.max_total_bytes)
        {
            break;
        }
    }
    report.files.sort_by(|a, b| a.path.cmp(&b.path));
    report.dependencies = deps
        .into_iter()
        .map(|name| Dependency {
            name,
            version: String::new(),
        })
        .collect();
    if report.truncated {
        report
            .warnings
            .push("scan reached a configured safety limit; inventory may be incomplete".into());
    }
    Ok(report)
}

// Collects names only; dependency versions and nested package semantics are intentionally deferred to extraction.
fn parse_dependency_names(text: &str, out: &mut BTreeSet<String>) {
    for section in [
        "dependencies",
        "devDependencies",
        "peerDependencies",
        "optionalDependencies",
    ] {
        let marker = format!("\"{section}\"");
        let Some(start) = text.find(&marker).and_then(|i| {
            text[i + marker.len()..]
                .find('{')
                .map(|j| i + marker.len() + j + 1)
        }) else {
            continue;
        };
        let tail = &text[start..];
        let Some(end) = tail.find('}') else { continue };
        let mut rest = &tail[..end];
        while let Some(q) = rest.find('"') {
            rest = &rest[q + 1..];
            let Some(stop) = rest.find('"') else { break };
            let key = &rest[..stop];
            rest = &rest[stop + 1..];
            if rest.trim_start().starts_with(':') {
                out.insert(key.to_string());
            }
        }
    }
}
