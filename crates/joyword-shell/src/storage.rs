//! Document storage: verified export copies and the safe-save pipeline.
//!
//! [`save_export_copy`] (C03/T103, T106) publishes a verified export as a
//! NEW file. Existing destinations (including dangling symlinks) are never
//! overwritten. The chosen directory must support hard links. No fallback
//! writes partial bytes to the destination. Session state and source
//! metadata are untouched. A failure after publication carries the receipt;
//! callers must not pretend nothing was written, blindly retry, or mark a
//! newer session saved.
//!
//! W07 adds the original-file pipeline: [`open_source`] captures a bounded
//! read with an unforgeable [`SourceStamp`], [`check_source`] prechecks
//! conflicts (locks, retargeting, identity, exact bytes), and
//! [`save_original`] re-verifies conflicts, then requires
//! `ExportPlan::origin_bytes` to equal the stamped package.
//! [`save_original_with_lock_token`] skips only the JoyWord lock whose
//! contents equal the caller's token; it does not delete that file.
//! Metadata losses require an explicit choice between a new copy and confirmed
//! replacement. Unix uses exchange rename; Windows uses `ReplaceFileW` with
//! original and displaced backups. Both publish only after sync and read-back.
//! `save_export_copy` remains the verified fallback when replacement is refused.

mod error;
mod locks;
mod metadata;
mod original;
mod plan;
pub use plan::{DocumentVersion, ExportPlan, ExportTarget};
mod source;

pub use error::{
    ConflictDetail, LockKind, LockState, MetadataItem, ReplacementBlocker, SaveOriginalError,
    SourceStage,
};
pub use metadata::VolumeRejection;
pub use original::{
    MetadataCapability, OriginalChoice, OriginalDurability, OriginalReplacementCapabilities,
    SaveOriginalReceipt, original_replacement_capabilities, save_original,
    save_original_with_choice, save_original_with_lock_token,
};
pub use source::{
    OpenedSource, SourceStamp, check_source, check_source_with_lock_token, open_source,
};

use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

/// Best-effort path matching for open tabs. Never use this fallback to authorize a write.
pub fn canonical_or_raw(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveCopyStage {
    Prepare,
    CreateTemporary,
    Write,
    SyncFile,
    Verify,
    Publish,
    Cleanup,
    SyncDirectory,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyDurability {
    /// The file and parent directory both accepted sync requests. This does
    /// not claim testing of power loss or the device's write cache.
    FileAndDirectorySynced,
    /// Publication occurred; no parent sync has completed.
    FileSynced,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveCopyReceipt {
    path: PathBuf,
    version: DocumentVersion,
    bytes: u64,
    durability: CopyDurability,
}

impl SaveCopyReceipt {
    pub fn path(&self) -> &Path {
        &self.path
    }
    pub fn version(&self) -> DocumentVersion {
        self.version
    }
    pub fn bytes(&self) -> u64 {
        self.bytes
    }
    pub fn durability(&self) -> CopyDurability {
        self.durability
    }
}

#[derive(Debug)]
pub struct SaveCopyError {
    stage: SaveCopyStage,
    destination: PathBuf,
    source: io::Error,
    published: Option<SaveCopyReceipt>,
}

impl SaveCopyError {
    pub fn stage(&self) -> SaveCopyStage {
        self.stage
    }
    pub fn destination(&self) -> &Path {
        &self.destination
    }
    pub fn io_error(&self) -> &io::Error {
        &self.source
    }
    /// Some means a complete file was published. Failure concerned cleanup
    /// or directory sync; the destination must not be deleted automatically.
    pub fn published(&self) -> Option<&SaveCopyReceipt> {
        self.published.as_ref()
    }
}

impl fmt::Display for SaveCopyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Document export copy {} at {:?}: {}",
            self.destination.display(),
            self.stage,
            self.source
        )?;
        if self.published.is_some() {
            f.write_str(" (complete file already published)")?;
        }
        Ok(())
    }
}
impl std::error::Error for SaveCopyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// A new copy written because original replacement was not confirmed, plus
/// the metadata losses that confirmation would have accepted or refused.
#[derive(Debug)]
pub struct DefaultCopy {
    pub receipt: SaveCopyReceipt,
    pub losses: Vec<ReplacementBlocker>,
}

#[derive(Debug)]
pub enum DefaultSaveError {
    Copy(SaveCopyError),
}

impl fmt::Display for DefaultSaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Copy(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for DefaultSaveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Copy(error) => Some(error),
        }
    }
}

/// Default save path: write `destination` as a new file and leave the opened
/// source bytes unchanged. Metadata that cannot be preserved or observed is
/// reported on the receipt. An observation failure still writes the copy and
/// lists every metadata item as unobservable; it does not replace the source.
pub fn save_default_copy(
    plan: &ExportPlan,
    source: &SourceStamp,
    destination: &Path,
) -> Result<DefaultCopy, DefaultSaveError> {
    let losses = match metadata::observe(source.path()) {
        Ok(observed) => observed.losses,
        Err(_) => vec![
            ReplacementBlocker::UnobservableMetadata(error::MetadataItem::Ownership),
            ReplacementBlocker::UnobservableMetadata(error::MetadataItem::Acl),
            ReplacementBlocker::UnobservableMetadata(error::MetadataItem::ExtendedAttributes),
            ReplacementBlocker::UnobservableMetadata(error::MetadataItem::CreationTime),
            ReplacementBlocker::UnobservableMetadata(error::MetadataItem::Links),
            ReplacementBlocker::UnobservableMetadata(error::MetadataItem::ProvenanceMarks),
        ],
    };
    let before = fs::read(source.path()).ok();
    let receipt = save_export_copy(plan, destination).map_err(DefaultSaveError::Copy)?;
    if let Some(before) = before {
        // The copy path must not have been implemented as an in-place rewrite.
        debug_assert_eq!(
            fs::read(source.path()).ok().as_deref(),
            Some(before.as_slice())
        );
    }
    Ok(DefaultCopy { receipt, losses })
}

/// Write/sync/verify a private temporary file in the destination directory,
/// then publish a hard link with no overwrite. The resulting version receipt
/// does not change document origin, backing, undo history or dirty state.
///
/// Directories, files and symlinks already at the target are refused. The
/// extension must agree with the verified plan (docx/dotx/docm/dotm).
/// Windows reports FileSynced because directory fsync is not provided by this
/// implementation. Unix directory-sync errors report an already-published
/// receipt. Remote filesystems and actual power loss require separate tests.
pub fn save_export_copy(
    plan: &ExportPlan,
    destination: &Path,
) -> Result<SaveCopyReceipt, SaveCopyError> {
    save_copy_inner(plan, destination, |_, _| Ok(()))
}

// A private boundary hook allows deterministic failures around real IO, not
// fake in-memory success. Production always executes the real operations.
fn save_copy_inner(
    plan: &ExportPlan,
    destination: &Path,
    mut before: impl FnMut(SaveCopyStage, &Path) -> io::Result<()>,
) -> Result<SaveCopyReceipt, SaveCopyError> {
    let fail = |stage, source, published| SaveCopyError {
        stage,
        destination: destination.to_path_buf(),
        source,
        published,
    };
    before(SaveCopyStage::Prepare, destination)
        .map_err(|e| fail(SaveCopyStage::Prepare, e, None))?;
    if destination.file_name().is_none() || !plan.target().matches(destination) {
        return Err(fail(
            SaveCopyStage::Prepare,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "destination extension must match export type",
            ),
            None,
        ));
    }
    let parent = destination
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let parent = fs::canonicalize(parent).map_err(|e| fail(SaveCopyStage::Prepare, e, None))?;
    let file_name = destination.file_name().ok_or_else(|| {
        fail(
            SaveCopyStage::Prepare,
            io::Error::new(io::ErrorKind::InvalidInput, "destination has no file name"),
            None,
        )
    })?;
    let target = parent.join(file_name);
    match fs::symlink_metadata(&target) {
        Ok(_) => {
            return Err(fail(
                SaveCopyStage::Prepare,
                io::Error::new(io::ErrorKind::AlreadyExists, "destination exists"),
                None,
            ));
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(fail(SaveCopyStage::Prepare, e, None)),
    }
    before(SaveCopyStage::CreateTemporary, &parent)
        .map_err(|e| fail(SaveCopyStage::CreateTemporary, e, None))?;
    let mut temporary = tempfile::Builder::new()
        .prefix(".joyword-export-")
        .tempfile_in(&parent)
        .map_err(|e| fail(SaveCopyStage::CreateTemporary, e, None))?;
    before(SaveCopyStage::Write, temporary.path())
        .and_then(|_| temporary.write_all(plan.bytes()))
        .map_err(|e| fail(SaveCopyStage::Write, e, None))?;
    before(SaveCopyStage::SyncFile, temporary.path())
        .and_then(|_| temporary.as_file().sync_all())
        .map_err(|e| fail(SaveCopyStage::SyncFile, e, None))?;
    before(SaveCopyStage::Verify, temporary.path())
        .and_then(|_| verify_bytes(temporary.as_file_mut(), plan.bytes()))
        .map_err(|e| fail(SaveCopyStage::Verify, e, None))?;
    // The OS operation itself refuses an existing target, including one
    // created after the initial check. No check-then-truncate race.
    before(SaveCopyStage::Publish, temporary.path())
        .and_then(|_| fs::hard_link(temporary.path(), &target))
        .map_err(|e| fail(SaveCopyStage::Publish, e, None))?;
    let receipt = SaveCopyReceipt {
        path: target,
        version: plan.version(),
        bytes: plan.bytes().len() as u64,
        durability: CopyDurability::FileSynced,
    };
    before(SaveCopyStage::Cleanup, temporary.path())
        .and_then(|_| temporary.close())
        .map_err(|e| fail(SaveCopyStage::Cleanup, e, Some(receipt.clone())))?;
    before(SaveCopyStage::SyncDirectory, &parent)
        .and_then(|_| sync_directory(&parent))
        .map_err(|e| fail(SaveCopyStage::SyncDirectory, e, Some(receipt.clone())))?;
    Ok(SaveCopyReceipt {
        durability: if cfg!(unix) {
            CopyDurability::FileAndDirectorySynced
        } else {
            CopyDurability::FileSynced
        },
        ..receipt
    })
}

pub(crate) fn verify_bytes(file: &mut File, expected: &[u8]) -> io::Result<()> {
    if file.metadata()?.len() != expected.len() as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "temporary file length mismatch",
        ));
    }
    file.seek(SeekFrom::Start(0))?;
    let mut buffer = [0u8; 64 * 1024];
    for chunk in expected.chunks(buffer.len()) {
        let read = &mut buffer[..chunk.len()];
        file.read_exact(read)?;
        if read != chunk {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "temporary file byte mismatch",
            ));
        }
    }
    // Also reject appended data if the size changed during read-back.
    if file.read(&mut buffer[..1])? != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "temporary file grew during verification",
        ));
    }
    Ok(())
}

#[cfg(unix)]
pub(crate) fn sync_directory(parent: &Path) -> io::Result<()> {
    File::open(parent)?.sync_all()
}
#[cfg(not(unix))]
pub(crate) fn sync_directory(_: &Path) -> io::Result<()> {
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "Test setup and assertions")]
mod migration_tests {
    use super::*;
    #[test]
    fn tab_identity_resolves_existing_paths_and_preserves_missing_paths() {
        let dir = tempfile::tempdir().unwrap();
        let here = dir.path().join(".");
        assert_eq!(canonical_or_raw(&here), fs::canonicalize(&here).unwrap());
        let missing = dir.path().join("missing.docx");
        assert_eq!(canonical_or_raw(&missing), missing);
    }

    #[test]
    fn copy_failures_before_publication_never_create_the_destination() {
        let doc = joyword_docx::read(crate::reader::WELCOME).unwrap();
        let plan = ExportPlan::build(&doc, 1, None).unwrap();
        for stage in [
            SaveCopyStage::Prepare,
            SaveCopyStage::CreateTemporary,
            SaveCopyStage::Write,
            SaveCopyStage::SyncFile,
            SaveCopyStage::Verify,
            SaveCopyStage::Publish,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("copy.docx");
            let error = save_copy_inner(&plan, &path, |at, _| {
                if at == stage {
                    Err(io::Error::other("injected disk/write failure"))
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
            assert!(error.published().is_none());
            assert!(!path.exists());
        }
    }
}
