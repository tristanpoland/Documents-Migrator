use std::path::{Path, PathBuf};
use crate::junction;
use crate::drive;

/// Read-only snapshot of the current system state.
#[derive(Debug)]
pub struct SystemState {
    pub docs_path: PathBuf,
    pub dest_path: PathBuf,
    pub dest_root: String,
    pub backup_path: PathBuf,
    pub docs_is_junction: bool,
    pub junction_target: Option<String>,
    pub backup_exists: bool,
    pub backup_is_junction: bool,
    pub real_source: Option<PathBuf>,
    pub src_bytes: u64,
    pub dest_bytes: u64,
}

impl SystemState {
    /// Read current state without modifying anything.
    pub fn detect(docs_path: &Path, dest_path: &Path, dest_root: &str) -> Self {
        let backup_path = PathBuf::from(format!("{}.backup", docs_path.to_string_lossy()));
        let backup_exists = backup_path.exists();
        let docs_is_junction = junction::is_junction(docs_path);
        let junction_target = if docs_is_junction {
            junction::junction_target(docs_path)
        } else {
            None
        };
        let backup_is_junction = backup_exists && junction::is_junction(&backup_path);

        let real_source: Option<PathBuf> = if docs_is_junction {
            junction_target.as_ref()
                .map(PathBuf::from)
                .filter(|p| p.exists())
        } else if backup_exists && !backup_is_junction {
            Some(backup_path.clone())
        } else if docs_path.exists() && !docs_is_junction {
            Some(docs_path.to_path_buf())
        } else if backup_exists && !backup_is_junction {
            Some(backup_path.clone())
        } else {
            None
        };

        let src_bytes = real_source.as_ref().map(|p| dir_size(p)).unwrap_or(0);
        let dest_bytes = if dest_path.exists() { dir_size(dest_path) } else { 0 };

        Self {
            docs_path: docs_path.to_path_buf(),
            dest_path: dest_path.to_path_buf(),
            dest_root: dest_root.to_string(),
            backup_path,
            docs_is_junction,
            junction_target,
            backup_exists,
            backup_is_junction,
            real_source,
            src_bytes,
            dest_bytes,
        }
    }
}

/// Recursively sum file sizes under a path.
pub fn dir_size(path: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            if let Ok(meta) = entry.metadata() {
                if meta.is_dir() {
                    total += dir_size(&entry.path());
                } else {
                    total += meta.len();
                }
            }
        }
    }
    total
}
