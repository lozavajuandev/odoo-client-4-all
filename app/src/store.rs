//! The list of instances on disk. It never holds passwords or cookies: those
//! stay in each instance's browsing profile, managed by the web engine.

use std::{fs, io, path::Path};

use client_core::Instance;

pub fn load(path: &Path) -> io::Result<Vec<Instance>> {
    match fs::read(path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

/// Writes to a temporary file first, so a crash never leaves half a list.
pub fn save(path: &Path, instances: &[Instance]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_vec_pretty(instances)?)?;
    fs::rename(&temporary, path)
}
