//! Finding the packages in a folder, which `pkgutil` does slowly.

use std::fs;
use std::path::Path;

/// The names of the packages in an ordinary folder, sorted. `None` leaves the folder to `pkgutil`.
pub fn packages(folder: &Path) -> Option<Vec<String>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        let name = entry.file_name().into_string().ok()?;
        if name.contains('.') || name == "__init__" {
            continue;
        }
        let path = entry.path();
        if path.join("__init__.py").is_file() {
            found.push(name);
        } else if path.is_dir() && name != "__pycache__" {
            return None;
        }
    }
    found.sort_unstable();
    Some(found)
}
