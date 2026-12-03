//! Persistence of the user's spelling exceptions across processes.

use std::collections::{BTreeSet, HashSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const MAX_BYTES: u64 = 1_000_000;
pub(super) const MAX_WORDS: usize = 100_000;
pub const MAX_CUSTOM_WORD_CHARS: usize = 64;
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

/// Normalize one custom dictionary entry.
pub fn custom_word(word: &str) -> Option<String> {
    let word = word.trim();
    if word.is_empty()
        || word.chars().take(MAX_CUSTOM_WORD_CHARS + 1).count() > MAX_CUSTOM_WORD_CHARS
        || word
            .chars()
            .any(|ch| ch.is_whitespace() || ch.is_control() || ch == char::REPLACEMENT_CHARACTER)
    {
        return None;
    }
    Some(super::dictionary_key(word))
}

pub(super) fn read(path: &Path) -> io::Result<Vec<String>> {
    read_entries(path, false)
}

fn read_entries(path: &Path, for_update: bool) -> io::Result<Vec<String>> {
    if fs::metadata(path).is_ok_and(|m| !m.is_file()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dictionary is not a regular file",
        ));
    }
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    if !file.metadata()?.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "dictionary is not a regular file",
        ));
    }
    let mut data = Vec::new();
    file.take(MAX_BYTES + 1).read_to_end(&mut data)?;
    if data.len() as u64 > MAX_BYTES {
        if for_update {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "existing dictionary exceeds its byte limit",
            ));
        }
        // Avoid turning the beginning of an over-budget last record into a word.
        let end = data[..MAX_BYTES as usize]
            .iter()
            .rposition(|&ch| ch == b'\n')
            .map_or(0, |i| i + 1);
        data.truncate(end);
    }
    Ok(data
        .split(|&byte| byte == b'\n')
        .filter_map(|line| std::str::from_utf8(line).ok().and_then(custom_word))
        .take(MAX_WORDS)
        .collect())
}

fn sibling(path: &Path, suffix: &str) -> io::Result<PathBuf> {
    let Some(name) = path.file_name() else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "missing dictionary filename",
        ));
    };
    let mut filename = std::ffi::OsString::from(".");
    filename.push(name);
    filename.push(suffix);
    Ok(path.with_file_name(filename))
}

fn replace(path: &Path, words: &BTreeSet<String>) -> io::Result<()> {
    let id = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
    let temporary = sibling(path, &format!(".{}-{id}.tmp", std::process::id()))?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let result = (|| {
        for word in words {
            file.write_all(word.as_bytes())?;
            file.write_all(b"\n")?;
        }
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub(super) fn merge_and_write(
    path: &Path,
    active: &HashSet<String>,
    removed: &HashSet<String>,
) -> io::Result<BTreeSet<String>> {
    if let Some(parent) = path.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    // The sidecar stays in place so a writer cannot open a different inode
    // while another owns the lock. Readers always see a complete dictionary.
    let lock = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(sibling(path, ".lock")?)?;
    lock.lock()?;
    let mut words: BTreeSet<_> = active.difference(removed).cloned().collect();
    for word in read_entries(path, true)? {
        if words.len() >= MAX_WORDS {
            break;
        }
        if !removed.contains(&word) {
            words.insert(word);
        }
    }
    let bytes = words.iter().map(|word| word.len() + 1).sum::<usize>();
    if bytes as u64 > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "custom dictionary exceeds its byte limit",
        ));
    }
    replace(path, &words)?;
    Ok(words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[allow(clippy::unwrap_used, reason = "File fixture and assertion setup")]
    fn concurrent_disjoint_updates_preserve_all_words() {
        let dir = std::env::temp_dir().join(format!(
            "joyword-merge-{}-{}",
            std::process::id(),
            NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let path = dir.join("word list.txt");
        std::thread::scope(|scope| {
            for tag in ["alfa", "beta", "delta", "gama"] {
                let path = &path;
                scope.spawn(move || {
                    merge_and_write(path, &HashSet::from([tag.into()]), &HashSet::new()).unwrap();
                });
            }
        });
        assert_eq!(read(&path).unwrap(), ["alfa", "beta", "delta", "gama"]);
        fs::remove_dir_all(dir).unwrap();
    }
}
