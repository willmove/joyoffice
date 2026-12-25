//! File transactions and recoverable snapshots. All methods are background work.
use crate::recovery_io as edit;
use crate::{Cancellation, document::MAX_INPUT as MAX_FILE};
type Result<T> = std::result::Result<T, String>;
type Deck = Vec<u8>;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
static IDS: AtomicU64 = AtomicU64::new(1);
static RECENT_WRITE: Mutex<()> = Mutex::new(());
static SAVE_PUBLICATION: Mutex<()> = Mutex::new(());
static APPEARANCE_WRITE: Mutex<()> = Mutex::new(());
static LANGUAGE_WRITE: Mutex<()> = Mutex::new(());
static DOCUMENT_TABS_WRITE: Mutex<()> = Mutex::new(());

#[cfg(test)]
pub(crate) fn test_preference_id() -> u64 {
    IDS.fetch_add(1, Ordering::Relaxed)
}

#[cfg(test)]
#[path = "tests/appearance.rs"]
mod appearance_tests;

/// A small application preference beside the existing recent-file index.
pub fn load_theme(root: &Path) -> Result<joyoffice_theme::ThemePreset> {
    let file = match File::open(root.join("appearance.v1")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(joyoffice_theme::ThemePreset::ClassicLight);
        }
        Err(e) => return Err(e.to_string()),
    };
    let mut value = String::new();
    file.take(129)
        .read_to_string(&mut value)
        .map_err(|e| e.to_string())?;
    if value.len() > 128 {
        return Err("appearance preference exceeds budget".into());
    }
    joyoffice_theme::ThemePreset::from_id(value.trim())
        .ok_or_else(|| "unsupported appearance preference".into())
}

pub fn save_theme(root: &Path, theme: joyoffice_theme::ThemePreset) -> Result<()> {
    let _writer = APPEARANCE_WRITE
        .lock()
        .map_err(|_| "appearance writer unavailable")?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = root.join("appearance.v1");
    let expected = match fingerprint(&path) {
        Ok(fp) => Some(fp),
        Err(_) if !path.exists() => None,
        Err(e) => return Err(e),
    };
    save(&path, &theme.id().as_bytes().to_vec(), expected).map(|_| ())
}

/// Application UI language preference stored beside `appearance.v1`.
pub fn load_locale(root: &Path) -> Result<joyoffice_l10n::UiLocale> {
    let file = match File::open(root.join("language.v1")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(joyoffice_l10n::UiLocale::default());
        }
        Err(e) => return Err(e.to_string()),
    };
    let mut value = String::new();
    file.take(65)
        .read_to_string(&mut value)
        .map_err(|e| e.to_string())?;
    if value.len() > 64 {
        return Err("language preference exceeds budget".into());
    }
    joyoffice_l10n::UiLocale::from_tag(value.trim())
        .ok_or_else(|| "unsupported language preference".into())
}

pub fn save_locale(root: &Path, locale: joyoffice_l10n::UiLocale) -> Result<()> {
    let _writer = LANGUAGE_WRITE
        .lock()
        .map_err(|_| "language writer unavailable")?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = root.join("language.v1");
    let expected = match fingerprint(&path) {
        Ok(fp) => Some(fp),
        Err(_) if !path.exists() => None,
        Err(e) => return Err(e),
    };
    save(&path, &locale.tag().as_bytes().to_vec(), expected).map(|_| ())
}

/// Application document-tabs preference stored beside `language.v1`.
/// Defaults to `false` (multi-window / independent instances).
pub fn load_document_tabs(root: &Path) -> Result<bool> {
    let file = match File::open(root.join("document-tabs.v1")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e.to_string()),
    };
    let mut value = String::new();
    file.take(17)
        .read_to_string(&mut value)
        .map_err(|e| e.to_string())?;
    if value.len() > 16 {
        return Err("document-tabs preference exceeds budget".into());
    }
    match value.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        _ => Err("unsupported document-tabs preference".into()),
    }
}

pub fn save_document_tabs(root: &Path, enabled: bool) -> Result<()> {
    let _writer = DOCUMENT_TABS_WRITE
        .lock()
        .map_err(|_| "document-tabs writer unavailable")?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let path = root.join("document-tabs.v1");
    let expected = match fingerprint(&path) {
        Ok(fp) => Some(fp),
        Err(_) if !path.exists() => None,
        Err(e) => return Err(e),
    };
    let value = if enabled {
        b"true".to_vec()
    } else {
        b"false".to_vec()
    };
    save(&path, &value, expected).map(|_| ())
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RecentFiles {
    version: u32,
    paths: Vec<PathBuf>,
}
pub fn recent_files(root: &Path) -> Result<Vec<PathBuf>> {
    let file = match File::open(root.join("recent-files.v1")) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.to_string()),
    };
    let mut bytes = vec![];
    file.take(65537)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("recent file list exceeds 64 KiB".into());
    }
    let record: RecentFiles = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if record.version != 1
        || record.paths.len() > 20
        || record.paths.iter().any(|p| !p.is_absolute())
    {
        return Err("unsupported recent file list".into());
    }
    Ok(record.paths)
}
/// A recent path stays visible even when its file is currently unavailable.
#[derive(Clone, Debug)]
pub struct RecentFile {
    pub path: PathBuf,
    pub modified: Option<SystemTime>,
}

/// Read the bounded MRU list and its display metadata off the UI thread.
pub fn recent_file_details(root: &Path) -> Result<Vec<RecentFile>> {
    Ok(recent_files(root)?
        .into_iter()
        .map(|path| {
            let modified = std::fs::metadata(&path)
                .ok()
                .and_then(|m| m.modified().ok());
            RecentFile { path, modified }
        })
        .collect())
}

pub fn remember_file(root: &Path, path: &Path) -> Result<()> {
    let _writer = RECENT_WRITE
        .lock()
        .map_err(|_| "recent file writer unavailable")?;
    let path = path.canonicalize().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let index = root.join("recent-files.v1");
    let expected = match fingerprint(&index) {
        Ok(fp) => Some(fp),
        Err(_) if !index.exists() => None,
        Err(e) => return Err(e),
    };
    let mut paths = recent_files(root)?;
    paths.retain(|p| p != &path);
    paths.insert(0, path);
    paths.truncate(20);
    let bytes =
        serde_json::to_vec(&RecentFiles { version: 1, paths }).map_err(|e| e.to_string())?;
    if bytes.len() > 65536 {
        return Err("recent file list exceeds 64 KiB".into());
    }
    save(&index, &bytes, expected).map(|_| ())
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fingerprint {
    pub size: u64,
    pub sha256: String,
}
pub fn fingerprint(path: &Path) -> Result<Fingerprint> {
    fingerprint_cancellable(path, &Cancellation::default())
}
pub(crate) fn fingerprint_cancellable(path: &Path, cancel: &Cancellation) -> Result<Fingerprint> {
    cancel.check()?;
    let f = File::open(path).map_err(|e| e.to_string())?;
    let mut f = f.take(MAX_FILE + 1);
    let mut buffer = [0; 64 * 1024];
    let mut hash = Sha256::new();
    let mut size = 0;
    loop {
        cancel.check()?;
        let read = match f.read(&mut buffer) {
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.to_string()),
        };
        if read == 0 {
            break;
        }
        size += read as u64;
        if size > MAX_FILE {
            return Err("文件超过预算".into());
        }
        hash.update(&buffer[..read]);
    }
    Ok(Fingerprint {
        size,
        sha256: format!("{:x}", hash.finalize()),
    })
}
impl Fingerprint {
    pub(crate) fn of_bytes(bytes: &[u8]) -> Self {
        Self {
            size: bytes.len() as u64,
            sha256: format!("{:x}", Sha256::digest(bytes)),
        }
    }
}
#[derive(Debug)]
pub enum SaveError {
    Conflict(&'static str),
    Other(String),
}
impl SaveError {
    pub fn message(&self) -> &str {
        match self {
            Self::Conflict(message) => message,
            Self::Other(message) => message,
        }
    }
}
impl From<String> for SaveError {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}
pub fn save(path: &Path, deck: &Deck, expected: Option<Fingerprint>) -> Result<Fingerprint> {
    save_checked(path, deck, expected).map_err(|e| e.message().to_owned())
}
pub(crate) fn save_checked(
    path: &Path,
    deck: &Deck,
    expected: Option<Fingerprint>,
) -> std::result::Result<Fingerprint, SaveError> {
    if deck.len() as u64 > MAX_FILE {
        return Err(SaveError::Other("文件超过写入预算".into()));
    }
    if let Some(e) = &expected
        && fingerprint(path).as_ref() != Ok(e)
    {
        return Err(SaveError::Conflict(
            "文件已被外部修改或删除，请重新打开或另存",
        ));
    }
    let temp = path.with_file_name(format!(
        ".prepare-{}-{}-{}.joydeck",
        std::process::id(),
        stamp(),
        IDS.fetch_add(1, Ordering::Relaxed)
    ));
    // This is already a private prepare file, not a published destination.
    // Writing it directly avoids a second hard-link publication (and a pending
    // deleted alias on Windows) before the actual atomic commit.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)
        .map_err(|e| format!("create prepare file: {e}"))?;
    let result = (|| {
        file.write_all(deck)
            .and_then(|_| file.sync_all())
            .map_err(|e| format!("write prepare file: {e}"))?;
        drop(file);
        let prepared = fingerprint(&temp)?;
        // Compare and publish under the same guard for concurrent saves in
        // this process. Encoding and writing private staging can overlap.
        let _publication = SAVE_PUBLICATION
            .lock()
            .map_err(|_| "save publication lock unavailable".to_string())?;
        if let Some(e) = expected {
            if fingerprint(path).as_ref() != Ok(&e) {
                return Err(SaveError::Conflict("提交前检测到外部修改，请另存"));
            }
            crate::platform::replace_file(&temp, path)?;
        } else {
            std::fs::hard_link(&temp, path)
                .map_err(|e| format!("无法新建目标（可能已存在）：{e}"))?;
        }
        Ok(prepared)
    })();
    let _ = std::fs::remove_file(&temp);
    result
}
pub fn open(path: &Path) -> Result<(Deck, Fingerprint)> {
    let before = fingerprint(path)?;
    let deck = edit::open_editable(path)?;
    if fingerprint(path)? != before {
        return Err("读取期间文件发生变化".into());
    }
    Ok((deck, before))
}
fn stamp() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Record {
    #[serde(default)]
    pub legacy: bool,
    pub session: String,
    pub revision: u64,
    pub source: Option<PathBuf>,
    pub source_fingerprint: Option<Fingerprint>,
    pub created: u128,
    pub snapshot: PathBuf,
}
#[derive(Clone, Debug)]
pub struct Entry {
    pub record: Record,
    pub active: bool,
    pub problem: Option<String>,
}
struct State {
    lease: Option<File>,
    latest: u64,
    clean: Option<u64>,
    closed: bool,
}
#[derive(Clone)]
pub struct Recovery {
    pub root: PathBuf,
    pub session: String,
    state: Arc<Mutex<State>>,
}
impl Recovery {
    pub fn new(root: PathBuf) -> Self {
        Self {
            root,
            session: format!(
                "{}-{}-{}",
                std::process::id(),
                stamp(),
                IDS.fetch_add(1, Ordering::Relaxed)
            ),
            state: Arc::new(Mutex::new(State {
                lease: None,
                latest: 0,
                clean: None,
                closed: false,
            })),
        }
    }
    pub fn write(
        &self,
        revision: u64,
        deck: &Deck,
        source: Option<PathBuf>,
        fp: Option<Fingerprint>,
    ) -> Result<()> {
        let mut state = self.state.lock().map_err(|_| "恢复锁错误")?;
        if state.closed || revision < state.latest || state.clean.is_some_and(|r| revision <= r) {
            return Ok(());
        }
        let reserve = deck.len() as u64 + 65536;
        self.prune((1024u64 * 1024 * 1024).saturating_sub(reserve))?;
        std::fs::create_dir_all(&self.root).map_err(|e| e.to_string())?;
        if state.lease.is_none() {
            let f = OpenOptions::new()
                .write(true)
                .read(true)
                .create_new(true)
                .open(self.root.join(format!("{}.lock", self.session)))
                .map_err(|e| e.to_string())?;
            f.try_lock().map_err(|e| e.to_string())?;
            state.lease = Some(f);
        }
        let snapshot = self
            .root
            .join(format!("{}-{revision}.joydeck", self.session));
        edit::save(&snapshot, deck)?;
        let record = Record {
            legacy: false,
            session: self.session.clone(),
            revision,
            source,
            source_fingerprint: fp,
            created: stamp(),
            snapshot: snapshot.file_name().ok_or("恢复快照文件名缺失")?.into(),
        };
        let bytes = serde_json::to_vec(&record).map_err(|e| e.to_string())?;
        let meta = snapshot.with_extension("json");
        let temp = meta.with_extension("pending");
        let mut f = OpenOptions::new()
            .create(true)
            .truncate(true)
            .write(true)
            .open(&temp)
            .map_err(|e| e.to_string())?;
        f.write_all(&bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        std::fs::rename(&temp, &meta).map_err(|e| e.to_string())?;
        state.latest = revision;
        let mut mine = records(&self.root)?
            .into_iter()
            .filter(|r| r.session == self.session)
            .collect::<Vec<_>>();
        mine.sort_by_key(|r| r.created);
        while mine.len() > 3 {
            remove_record(&self.root, &mine.remove(0))?;
        }
        drop(state);
        self.prune(1024 * 1024 * 1024)?;
        Ok(())
    }
    pub fn clean(&self, revision: u64) -> Result<()> {
        let mut s = self.state.lock().map_err(|_| "恢复锁错误")?;
        s.clean = Some(s.clean.map_or(revision, |v| v.max(revision)));
        for r in records(&self.root)?
            .into_iter()
            .filter(|r| r.session == self.session && r.revision <= revision)
        {
            remove_record(&self.root, &r)?;
        }
        Ok(())
    }
    pub fn clean_restored(&self, r: &Record) -> Result<()> {
        valid_record(r)?;
        if r.legacy {
            return Ok(());
        }
        let own = if r.session == self.session {
            Some(self.state.lock().map_err(|_| "恢复锁错误")?)
        } else {
            None
        };
        let lock = if own.is_none() {
            Some(lease(&self.root, &r.session)?)
        } else {
            None
        };
        if let Some(f) = &lock {
            f.try_lock().map_err(|_| "源恢复会话仍被使用")?;
        }
        for candidate in records(&self.root)?
            .into_iter()
            .filter(|v| v.session == r.session && v.revision <= r.revision)
        {
            remove_record(&self.root, &candidate)?;
        }
        Ok(())
    }
    pub fn discard(&self) -> Result<()> {
        let mut s = self.state.lock().map_err(|_| "恢复锁错误")?;
        s.closed = true;
        for r in records(&self.root)?
            .into_iter()
            .filter(|r| r.session == self.session)
        {
            remove_record(&self.root, &r)?;
        }
        s.lease = None;
        Ok(())
    }
    pub fn list(&self) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        for r in records(&self.root)? {
            let lease = if r.legacy || r.session == self.session {
                None
            } else {
                Some(lease(&self.root, &r.session)?)
            };
            let active = lease.as_ref().is_some_and(|f| f.try_lock().is_err());
            let path = self.root.join(&r.snapshot);
            let problem = if active {
                None
            } else {
                match edit::open_editable(&path) {
                    Ok(_) => None,
                    Err(e) => {
                        if !r.legacy {
                            let _ = std::fs::rename(&path, path.with_extension("bad"));
                        }
                        Some(format!("快照损坏或版本不支持，已隔离：{e}"))
                    }
                }
            };
            entries.push(Entry {
                record: r,
                active,
                problem,
            });
        }
        if self.root.exists() {
            for e in std::fs::read_dir(&self.root)
                .map_err(|e| e.to_string())?
                .take(20000)
            {
                let p = e.map_err(|e| e.to_string())?.path();
                if p.extension().is_some_and(|v| v == "index-bad") {
                    entries.push(Entry {
                        record: Record {
                            legacy: false,
                            session: "0".into(),
                            revision: 0,
                            source: Some(p),
                            source_fingerprint: None,
                            created: 0,
                            snapshot: PathBuf::new(),
                        },
                        active: false,
                        problem: Some("恢复索引损坏，已隔离并保留原始文件".into()),
                    });
                }
            }
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.record.created));
        Ok(entries)
    }
    pub fn restore(&self, r: &Record) -> Result<Deck> {
        valid_record(r)?;
        if r.legacy {
            return open(&self.root.join(&r.snapshot)).map(|v| v.0);
        }
        let f = if r.session == self.session {
            None
        } else {
            Some(lease(&self.root, &r.session)?)
        };
        if let Some(f) = f.as_ref() {
            f.try_lock().map_err(|_| "快照仍被另一实例使用")?;
        }
        edit::open_editable(&self.root.join(&r.snapshot))
    }
    pub fn prune(&self, budget: u64) -> Result<()> {
        let mut all = records(&self.root)?;
        all.sort_by_key(|r| r.created);
        let mut total = if self.root.exists() {
            std::fs::read_dir(&self.root)
                .map_err(|e| e.to_string())?
                .filter_map(|e| e.ok())
                .map(|e| e.metadata().map_or(0, |m| m.len()))
                .sum::<u64>()
        } else {
            0
        };
        for r in all {
            if total <= budget {
                break;
            }
            if r.legacy || r.session == self.session {
                continue;
            }
            let f = lease(&self.root, &r.session)?;
            if f.try_lock().is_err() {
                continue;
            }
            let size = std::fs::metadata(self.root.join(&r.snapshot)).map_or(0, |m| m.len())
                + std::fs::metadata(self.root.join(&r.snapshot).with_extension("json"))
                    .map_or(0, |m| m.len());
            if remove_record(&self.root, &r).is_ok() {
                total = total.saturating_sub(size);
            }
        }
        if total > budget {
            return Err("恢复存储预算已满，活跃会话快照未删除".into());
        }
        Ok(())
    }
}
fn lease(root: &Path, session: &str) -> Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join(format!("{session}.lock")))
        .map_err(|e| e.to_string())
}
fn valid_record(r: &Record) -> Result<()> {
    let name = r
        .snapshot
        .file_name()
        .map(|v| v.to_string_lossy())
        .ok_or("恢复路径为空")?;
    let safe_name = if r.legacy {
        name.strip_prefix("session-").is_some_and(|v| {
            v.strip_suffix(".joydeck")
                .is_some_and(|v| v.bytes().all(|b| b.is_ascii_digit() || b == b'-'))
        })
    } else {
        name == format!("{}-{}.joydeck", r.session, r.revision)
    };
    if r.session.is_empty()
        || !r.session.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        || r.snapshot.components().count() != 1
        || !safe_name
        || r.snapshot.extension().is_none_or(|e| e != "joydeck")
    {
        return Err("恢复索引路径无效".into());
    }
    Ok(())
}
fn records(root: &Path) -> Result<Vec<Record>> {
    if !root.exists() {
        return Ok(vec![]);
    }
    let mut out = Vec::new();
    let mut count = 0;
    for e in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        count += 1;
        if count > 20000 {
            return Err("恢复目录项超限，需要清理".into());
        }
        let p = e.map_err(|e| e.to_string())?.path();
        if p.extension().is_some_and(|e| e == "joydeck")
            && p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("session-"))
            && !p.with_extension("json").exists()
        {
            let name = p.file_name().ok_or("恢复文件名缺失")?;
            let digest = Sha256::digest(name.to_string_lossy().as_bytes());
            let mut prefix = [0u8; 8];
            prefix.copy_from_slice(&digest[..8]);
            let id = u64::from_le_bytes(prefix);
            let created = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos());
            let r = Record {
                legacy: true,
                session: format!("0-{id}"),
                revision: 0,
                source: Some(p.clone()),
                source_fingerprint: None,
                created,
                snapshot: name.into(),
            };
            if valid_record(&r).is_ok() {
                out.push(r);
            }
            continue;
        }
        if p.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let mut bytes = Vec::new();
        File::open(&p)
            .and_then(|file| file.take(65537).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        if bytes.len() > 65536 {
            let _ = std::fs::rename(&p, p.with_extension("index-bad"));
            continue;
        }
        match serde_json::from_slice::<Record>(&bytes) {
            Ok(r) if valid_record(&r).is_ok() && p.file_stem() == r.snapshot.file_stem() => {
                out.push(r)
            }
            _ => {
                let _ = std::fs::rename(&p, p.with_extension("index-bad"));
            }
        }
    }
    Ok(out)
}
fn remove_record(root: &Path, r: &Record) -> Result<()> {
    if r.legacy {
        return Ok(());
    }
    valid_record(r)?;
    for path in [
        root.join(&r.snapshot),
        root.join(&r.snapshot).with_extension("json"),
        root.join(&r.snapshot).with_extension("bad"),
    ] {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("无法清理恢复文件 {}：{e}", path.display())),
        }
    }
    Ok(())
}
