//! Narrow adapter into JoyOffice's verified, version-bound storage pipelines.
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DocumentVersion(pub(crate) u64);
impl DocumentVersion {
    pub fn get(self) -> u64 {
        self.0
    }
}
impl std::fmt::Display for DocumentVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "v{}", self.0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportTarget {
    Docx,
    Dotx,
    Docm,
    Dotm,
    Markdown,
}
impl ExportTarget {
    pub(super) fn matches(self, path: &std::path::Path) -> bool {
        let ext = crate::advanced::extension(path);
        match self {
            Self::Docx => ext == "docx",
            Self::Dotx => ext == "dotx",
            Self::Docm => ext == "docm",
            Self::Dotm => ext == "dotm",
            Self::Markdown => matches!(ext.as_str(), "md" | "markdown"),
        }
    }
}
pub struct ExportPlan {
    target: ExportTarget,
    bytes: Vec<u8>,
    origin: Option<Arc<[u8]>>,
    version: DocumentVersion,
}
impl ExportPlan {
    // Only for bytes already checked and opened by the legacy recovery reader.
    pub(crate) fn from_recovered_package(bytes: &[u8], version: u64) -> Result<Self, String> {
        use joyoffice_opc::Target;
        let package =
            joyoffice_opc::Package::read(bytes, &Default::default()).map_err(|e| e.to_string())?;
        let main = package.relationships(None).iter().find_map(|rel| {
            if rel.kind.ends_with("/officeDocument")
                && let Target::Internal(name) = &rel.target
            {
                return package.part(name.as_str());
            }
            None
        });
        if main.and_then(|part| part.content_type.as_deref())
            != Some(joyword_docx::Flavor::Document.main_content_type())
        {
            return Err("Recovery copy requires a DOCX package".into());
        }
        Ok(Self {
            target: ExportTarget::Docx,
            bytes: bytes.to_vec(),
            origin: None,
            version: DocumentVersion(version),
        })
    }
    pub fn build(
        doc: &joyword_engine::doc::Document,
        version: u64,
        origin: Option<Arc<[u8]>>,
    ) -> Result<Self, String> {
        let bytes = joyword_docx::write(doc).map_err(|e| e.to_string())?;
        joyoffice_opc::Package::read(&bytes, &Default::default()).map_err(|e| e.to_string())?;
        let back = joyword_docx::read(&bytes).map_err(|e| e.to_string())?;
        if back.plain_text(joyword_engine::doc::StoryRef::Body)
            != doc.plain_text(joyword_engine::doc::StoryRef::Body)
        {
            return Err("DOCX export failed text read-back verification".into());
        }
        Ok(Self {
            target: ExportTarget::Docx,
            bytes,
            origin,
            version: DocumentVersion(version),
        })
    }
    pub(crate) fn markdown(
        source: String,
        version: u64,
        origin: Option<Arc<[u8]>>,
    ) -> Result<Self, String> {
        if source.len() as u64 > crate::reader::MAX_INPUT_BYTES || source.contains('\0') {
            return Err("Invalid or oversized Markdown source".into());
        }
        Ok(Self {
            target: ExportTarget::Markdown,
            bytes: source.into_bytes(),
            origin,
            version: DocumentVersion(version),
        })
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn origin_bytes(&self) -> Option<&[u8]> {
        self.origin.as_deref()
    }
    pub fn version(&self) -> DocumentVersion {
        self.version
    }
    pub fn target(&self) -> ExportTarget {
        self.target
    }
}
