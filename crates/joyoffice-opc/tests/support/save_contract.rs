// Included only by product integration tests. No product model or dependency in OPC.
use std::fs;
use std::path::{Path, PathBuf};
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

struct Fixture(PathBuf);
impl Fixture {
    fn new(case: &str) -> TestResult<Self> {
        let root = std::env::temp_dir().join(format!(
            "joyoffice-{EXT}-{case}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        fs::create_dir(&root)?;
        let f = Self(root);
        let mut d = blank(&f.0)?;
        edit(&mut d, "初始")?;
        save(&mut d, &f.path(), true)?;
        assert!(!dirty(&d));
        assert_eq!(content(&open(&f.path())?)?, "初始");
        Ok(f)
    }

    fn path(&self) -> PathBuf {
        self.0.join(format!("共享 原件.{EXT}"))
    }
    fn rescue(&self, d: &mut Doc) -> TestResult {
        assert!(dirty(d));
        assert_eq!(content(d)?, "草稿");
        let copy = self.0.join(format!("副本.{EXT}"));
        save(d, &copy, true)?;
        assert!(!dirty(d));
        assert_eq!(content(&open(&copy)?)?, "草稿");
        edit(d, "继续")?;
        save(d, &copy, false)?;
        assert_eq!(content(&open(&copy)?)?, "继续");
        for entry in fs::read_dir(&self.0)? {
            let name = entry?.file_name();
            let n = name.to_string_lossy();
            assert!(
                !n.ends_with(".sctmp") && !n.starts_with(".prepare-"),
                "leaked {n}"
            );
        }
        Ok(())
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn stale_session_preserves_newer_document_and_can_save_a_copy() -> TestResult {
    let f = Fixture::new("stale")?;
    let path = f.path();
    let mut winner = open(&path)?;
    let mut stale = open(&path)?;
    edit(&mut stale, "草稿")?;
    edit(&mut winner, "新版")?;
    save(&mut winner, &path, false)?;
    assert!(!dirty(&winner));
    let newer = fs::read(&path)?;
    assert!(save(&mut stale, &path, false).is_err());
    f.rescue(&mut stale)?;
    assert_eq!(fs::read(&path)?, newer);
    assert_eq!(content(&open(&path)?)?, "新版");
    Ok(())
}

#[test]
fn same_size_rewrite_is_a_conflict_even_with_restored_mtime() -> TestResult {
    let f = Fixture::new("content")?;
    let path = f.path();
    let mut d = open(&path)?;
    edit(&mut d, "草稿")?;
    let modified = fs::metadata(&path)?.modified()?;
    let mut other = fs::read(&path)?;
    other[0] ^= 1;
    fs::write(&path, &other)?;
    fs::OpenOptions::new()
        .write(true)
        .open(&path)?
        .set_modified(modified)?;
    assert!(save(&mut d, &path, false).is_err());
    f.rescue(&mut d)?;
    assert_eq!(fs::read(&path)?, other);
    Ok(())
}

#[test]
fn deleted_original_is_not_silently_recreated() -> TestResult {
    let f = Fixture::new("deleted")?;
    let path = f.path();
    let mut d = open(&path)?;
    edit(&mut d, "草稿")?;
    fs::remove_file(&path)?;
    assert!(save(&mut d, &path, false).is_err());
    f.rescue(&mut d)?;
    assert!(!path.exists());
    Ok(())
}

#[test]
fn failed_save_as_keeps_original_and_allows_retry() -> TestResult {
    let f = Fixture::new("retry")?;
    let path = f.path();
    let bytes = fs::read(&path)?;
    let mut d = open(&path)?;
    edit(&mut d, "草稿")?;
    let invalid = f.0.join(format!("directory.{EXT}"));
    fs::create_dir(&invalid)?;
    assert!(save(&mut d, &invalid, true).is_err());
    assert!(invalid.is_dir());
    f.rescue(&mut d)?;
    assert_eq!(fs::read(&path)?, bytes);
    Ok(())
}
