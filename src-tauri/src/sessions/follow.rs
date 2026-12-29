//! Follows a JSONL file that another program keeps appending to.

use std::fs::File;
use std::io::{BufRead, BufReader, Seek, SeekFrom};
use std::path::{Path, PathBuf};

/// Keeps only what the panel shows. Lines are dropped as soon as they are read,
/// so conversation text is never stored.
pub trait LineSink: Default {
    fn line(&mut self, line: &[u8]);
}

pub struct Follower<S> {
    path: PathBuf,
    offset: u64,
    pub state: S,
}

impl<S: LineSink> Follower<S> {
    pub fn new(path: impl AsRef<Path>) -> Self {
        Self {
            path: path.as_ref().to_owned(),
            offset: 0,
            state: S::default(),
        }
    }

    /// Reads what was appended since the last call. An unreadable file keeps the
    /// last known state: the panel shows less instead of failing.
    pub fn poll(&mut self) {
        let Ok(mut file) = File::open(&self.path) else {
            return;
        };
        let length = file.metadata().map_or(self.offset, |meta| meta.len());
        if length < self.offset {
            self.offset = 0;
            self.state = S::default();
        }
        if length == self.offset || file.seek(SeekFrom::Start(self.offset)).is_err() {
            return;
        }
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        while let Ok(read) = reader.read_until(b'\n', &mut line) {
            // A line without its end is still being written: read it next time.
            if !line.ends_with(b"\n") {
                break;
            }
            self.offset += read as u64;
            self.state.line(&line);
            line.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    #[derive(Default)]
    struct Lines(Vec<String>);

    impl LineSink for Lines {
        fn line(&mut self, line: &[u8]) {
            self.0.push(String::from_utf8_lossy(line).trim().to_owned());
        }
    }

    #[test]
    fn reads_only_complete_new_lines() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.jsonl");
        fs::write(&path, "a\nb\npart").unwrap();
        let mut follower = Follower::<Lines>::new(&path);
        follower.poll();
        assert_eq!(follower.state.0, ["a", "b"]);

        let mut file = fs::OpenOptions::new().append(true).open(&path).unwrap();
        writeln!(file, "ial").unwrap();
        follower.poll();
        assert_eq!(follower.state.0, ["a", "b", "partial"]);
    }

    #[test]
    fn starts_over_when_the_file_shrinks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("log.jsonl");
        fs::write(&path, "old line\n").unwrap();
        let mut follower = Follower::<Lines>::new(&path);
        follower.poll();
        fs::write(&path, "new\n").unwrap();
        follower.poll();
        assert_eq!(follower.state.0, ["new"]);
    }
}
