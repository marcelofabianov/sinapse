//! Small readers for `/sys`. A missing file means a missing sensor, not an error.

use std::fs;
use std::path::{Path, PathBuf};

pub fn read_text(path: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(path)
        .ok()
        .map(|text| text.trim().to_owned())
}

pub fn read_u64(path: impl AsRef<Path>) -> Option<u64> {
    read_text(path)?.parse().ok()
}

/// hwmon reports temperatures in thousandths of a degree.
pub fn read_celsius(path: impl AsRef<Path>) -> Option<f32> {
    read_u64(path).map(|value| value as f32 / 1_000.0)
}

pub fn children(dir: impl AsRef<Path>) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut paths: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();
    paths
}

pub fn find_hwmon(names: &[&str]) -> Option<PathBuf> {
    children("/sys/class/hwmon")
        .into_iter()
        .find(|dir| read_text(dir.join("name")).is_some_and(|name| names.contains(&name.as_str())))
}
