//! Read the format-1 language packs used by JoyWord. Archive names are
//! interpreted as portable tar paths before any filesystem path is built.
use super::storage::{
    Error, IndexError, MAX_PACK_ARCHIVE_BYTES, MAX_PACK_ENTRIES, MAX_PACK_FILE_BYTES,
    MAX_PACK_INDEX_BYTES, MAX_PACK_UNPACKED_BYTES, MAX_PACKS, PackEntry, PackIndex, is_format,
    is_locale, is_sha256, local_source, plain_text, windows_reserved,
};
use ruzstd::decoding::{FrameDecoder, StreamingDecoder};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

const TAR_BLOCK: usize = 512;
const MAX_PACK_FRAMES: usize = 4096;
const STREAM_LIMIT: u64 = MAX_PACK_UNPACKED_BYTES + (MAX_PACK_ENTRIES as u64 + 2) * 1024 + 20 * 512;

type Decoder<'a> = StreamingDecoder<&'a [u8], FrameDecoder>;

struct PackStream<'a> {
    current: Option<Decoder<'a>>,
    remaining_frames: usize,
}

impl<'a> PackStream<'a> {
    fn start(bytes: &'a [u8]) -> Result<Self, String> {
        if bytes.len() as u64 > MAX_PACK_ARCHIVE_BYTES {
            return Err("compressed dictionary exceeds the archive limit".into());
        }
        let decoder = StreamingDecoder::new(bytes).map_err(|e| format!("not zstd: {e}"))?;
        Ok(Self {
            current: Some(decoder),
            remaining_frames: MAX_PACK_FRAMES - 1,
        })
    }
}

impl Read for PackStream<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        while let Some(mut decoder) = self.current.take() {
            let read = decoder.read(buf)?;
            if read != 0 {
                self.current = Some(decoder);
                return Ok(read);
            }
            let (next, workspace) = decoder.into_parts();
            if !next.is_empty() {
                self.remaining_frames = self.remaining_frames.checked_sub(1).ok_or_else(|| {
                    io::Error::other(format!("more than {MAX_PACK_FRAMES} zstd frames"))
                })?;
                self.current = Some(
                    StreamingDecoder::new_with_decoder(next, workspace)
                        .map_err(io::Error::other)?,
                );
            }
        }
        Ok(0)
    }
}

#[derive(Default)]
struct Members {
    written: BTreeSet<PathBuf>,
    payload_bytes: u64,
}

fn member(raw: &[u8], directory: bool) -> Result<PathBuf, String> {
    let name = std::str::from_utf8(raw).map_err(|_| "non-UTF-8 dictionary member")?;
    if name.starts_with('/') || name.contains(['\\', ':']) {
        return Err("dictionary member must be relative".into());
    }
    let mut parts = name
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".");
    let components = (parts.next(), parts.next(), parts.next());
    match (directory, components) {
        (true, (None, None, None)) => Ok(PathBuf::new()),
        (true, (Some("LICENCES"), None, None)) => Ok("LICENCES".into()),
        (
            false,
            (
                Some(root @ ("pack.toml" | "spelling.dic" | "spelling.aff" | "hyphenation.pat")),
                None,
                None,
            ),
        ) => Ok(root.into()),
        (false, (Some("LICENCES"), Some(file), None))
            if file.len() <= 100
                && !file.starts_with('.')
                && !file.ends_with('.')
                && !windows_reserved(file)
                && file
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) =>
        {
            Ok(Path::new("LICENCES").join(file))
        }
        _ => Err(format!(
            "unsupported dictionary member {:?}",
            name.chars().take(160).collect::<String>()
        )),
    }
}

impl Members {
    fn extract(
        &mut self,
        name: &[u8],
        directory: bool,
        size: u64,
        file: &mut impl Read,
        root: &Path,
    ) -> Result<(), String> {
        let relative = member(name, directory)?;
        let path = root.join(&relative);
        if directory {
            return fs::create_dir_all(path).map_err(|e| e.to_string());
        }
        if size > MAX_PACK_FILE_BYTES {
            return Err(format!(
                "{}: larger than {MAX_PACK_FILE_BYTES} bytes",
                relative.display()
            ));
        }
        self.payload_bytes = self
            .payload_bytes
            .checked_add(size)
            .filter(|&n| n <= MAX_PACK_UNPACKED_BYTES)
            .ok_or("dictionary contents exceed total size limit")?;
        if !self.written.insert(relative) {
            return Err("duplicate dictionary member".into());
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let mut out = File::create_new(path).map_err(|e| e.to_string())?;
        let count = io::copy(file, &mut out).map_err(|e| e.to_string())?;
        if count != size {
            return Err("incomplete dictionary member".into());
        }
        Ok(())
    }

    fn verify(
        &self,
        root: &Path,
        pack: &PackEntry,
        bundled_licence: Option<&str>,
    ) -> Result<(), String> {
        let text =
            fs::read_to_string(root.join("pack.toml")).map_err(|e| format!("pack.toml: {e}"))?;
        let manifest: toml::Table = toml::from_str(&text).map_err(|e| format!("pack.toml: {e}"))?;
        if manifest.get("locale").and_then(toml::Value::as_str) != Some(pack.locale.as_str()) {
            return Err(format!("pack.toml does not name {}", pack.locale));
        }
        if let Some(licence) = bundled_licence {
            if manifest.get("licence").and_then(toml::Value::as_str) != Some(licence) {
                return Err("the language pack and index declare different licences".into());
            }
            let notices = manifest
                .get("licence_texts")
                .and_then(toml::Value::as_array)
                .filter(|notices| !notices.is_empty())
                .ok_or("the language pack has no licence notice list")?;
            for notice in notices {
                let file = notice.as_str().ok_or("invalid licence notice name")?;
                let path = member(format!("LICENCES/{file}").as_bytes(), false)?;
                if !self.written.contains(&path) {
                    return Err(format!("missing licence notice {}", path.display()));
                }
            }
        }
        let has = |name: &str| self.written.contains(Path::new(name));
        if pack.spelling && (!has("spelling.aff") || !has("spelling.dic")) {
            return Err("the index promises a spelling dictionary the archive doesn't have".into());
        }
        if pack.hyphenation && !has("hyphenation.pat") {
            return Err("the index promises hyphenation patterns the archive doesn't have".into());
        }
        Ok(())
    }
}

fn tar_field(field: &[u8]) -> &[u8] {
    field.split(|&byte| byte == 0).next().unwrap_or_default()
}

fn tar_octal(field: &[u8]) -> Result<u64, String> {
    let text = std::str::from_utf8(tar_field(field)).map_err(|_| "non-ASCII ustar number")?;
    u64::from_str_radix(text.trim_matches(' '), 8).map_err(|_| "invalid ustar number".into())
}

fn read_block(input: &mut impl Read, block: &mut [u8]) -> Result<(), String> {
    input
        .read_exact(block)
        .map_err(|e| format!("incomplete dictionary tar block: {e}"))
}

/// The built-in catalogue pins plain POSIX ustar archives. Stream member
/// contents into the existing staging transaction, keeping a single header
/// and at most one record of padding in memory.
fn unpack_ustar(input: &mut impl Read, root: &Path, members: &mut Members) -> Result<(), String> {
    let mut header = [0u8; TAR_BLOCK];
    let mut padding = [0u8; TAR_BLOCK];
    let mut count = 0;
    loop {
        read_block(input, &mut header)?;
        if header.iter().all(|&v| v == 0) {
            read_block(input, &mut header)?;
            return header
                .iter()
                .all(|&v| v == 0)
                .then_some(())
                .ok_or_else(|| "invalid dictionary tar terminator".into());
        }
        if count == MAX_PACK_ENTRIES {
            return Err("too many dictionary members".into());
        }
        count += 1;
        if &header[257..265] != b"ustar\x0000" {
            return Err("expected a POSIX ustar dictionary archive".into());
        }
        let checksum = header
            .iter()
            .enumerate()
            .map(|(index, &byte)| {
                if (148..156).contains(&index) {
                    b' '
                } else {
                    byte
                }
            })
            .map(u64::from)
            .sum::<u64>();
        if checksum != tar_octal(&header[148..156])? {
            return Err("invalid dictionary tar header checksum".into());
        }
        let directory = match header[156] {
            b'5' => true,
            0 | b'0' => false,
            _ => return Err("only dictionary files and folders can be installed".into()),
        };
        let size = tar_octal(&header[124..136])?;
        if directory && size != 0 {
            return Err("dictionary tar directory has a payload".into());
        }
        let name = tar_field(&header[..100]);
        let prefix = tar_field(&header[345..500]);
        let path = if prefix.is_empty() {
            name.to_vec()
        } else {
            [prefix, b"/", name].concat()
        };
        members.extract(&path, directory, size, &mut (&mut *input).take(size), root)?;
        let skip = (TAR_BLOCK - (size % TAR_BLOCK as u64) as usize) % TAR_BLOCK;
        read_block(input, &mut padding[..skip])?;
    }
}

pub(super) fn unpack(
    bytes: &[u8],
    root: &Path,
    pack: &PackEntry,
    bundled_licence: Option<&str>,
) -> Result<(), String> {
    let mut remaining = PackStream::start(bytes)?.take(STREAM_LIMIT + 1);
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let mut members = Members::default();
    if bundled_licence.is_some() {
        unpack_ustar(&mut remaining, root, &mut members)?;
    } else {
        // Explicit custom catalogues may still use GNU or PAX tar metadata.
        let mut archive = tar::Archive::new(&mut remaining);
        for (number, entry) in archive.entries().map_err(|e| e.to_string())?.enumerate() {
            if number >= MAX_PACK_ENTRIES {
                return Err("too many dictionary members".into());
            }
            let mut file = entry.map_err(|e| e.to_string())?;
            let kind = file.header().entry_type();
            if !(kind.is_dir() || kind.is_file()) {
                return Err("only dictionary files and folders can be installed".into());
            }
            let name = file.path_bytes().into_owned();
            members.extract(&name, kind.is_dir(), file.size(), &mut file, root)?;
        }
    }
    let mut padding = [0; 8192];
    loop {
        let n = remaining.read(&mut padding).map_err(|e| e.to_string())?;
        if remaining.limit() == 0 {
            return Err("dictionary tar stream exceeds its byte budget".into());
        }
        if n == 0 {
            break;
        }
        if padding[..n].iter().any(|&v| v != 0) {
            return Err("data after the end of the archive".into());
        }
    }
    members.verify(root, pack, bundled_licence)
}

pub(super) fn parse_index(bytes: &[u8], allow_local: bool) -> Result<PackIndex, Error> {
    fn invalid(reason: impl std::fmt::Display) -> Error {
        Error::Index(IndexError::Invalid(format!(
            "Language pack index: {reason}"
        )))
    }
    if bytes.len() as u64 > MAX_PACK_INDEX_BYTES {
        return Err(Error::Index(IndexError::TooLarge {
            max: MAX_PACK_INDEX_BYTES as usize,
        }));
    }
    let mut index: PackIndex = serde_json::from_slice(bytes)
        .map_err(|e| Error::Index(IndexError::Json(format!("Language pack index: {e}"))))?;
    if index.format != 1 {
        return Err(invalid(format!("unsupported format {}", index.format)));
    }
    if index.packs.len() > MAX_PACKS {
        return Err(invalid("too many packs"));
    }
    let mut locales = BTreeSet::new();
    index.release = plain_text(&index.release);
    for pack in &mut index.packs {
        if !is_locale(&pack.locale) || !locales.insert(pack.locale.as_str()) {
            return Err(invalid(format!(
                "invalid or repeated language tag {:?}",
                pack.locale.chars().take(40).collect::<String>()
            )));
        }
        let for_pack = |reason: &str| invalid(format!("{}: {reason}", pack.locale));
        if pack.size > MAX_PACK_ARCHIVE_BYTES || !is_sha256(&pack.sha256) {
            return Err(for_pack("invalid size or sha256"));
        }
        let archive_allowed = if pack.url.starts_with("https://") {
            https_url(&pack.url)
        } else {
            allow_local && !pack.url.is_empty() && local_source(&pack.url).is_some()
        };
        if !archive_allowed {
            return Err(for_pack("invalid dictionary archive location"));
        }
        if let Some(fallback) = &pack.fallback_url
            && (!pack.url.starts_with("https://") || !https_url(fallback) || fallback == &pack.url)
        {
            return Err(for_pack("invalid dictionary archive fallback"));
        }
        if let Some(source) = &pack.source
            && (source.len() > 2048 || !https_url(source))
        {
            return Err(for_pack("invalid dictionary source URL"));
        }
        for field in [
            &mut pack.name,
            &mut pack.licence,
            &mut pack.class,
            &mut pack.version,
        ] {
            *field = plain_text(field);
        }
    }
    Ok(index)
}

fn https_url(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !text
        .chars()
        .any(|c| c.is_control() || c == ' ' || is_format(c))
        && authority
            .parse::<ureq::http::uri::Authority>()
            .is_ok_and(|host| !host.host().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_pack_requires_the_declared_notice() -> Result<(), Box<dyn std::error::Error>> {
        let index = PackIndex::parse(include_bytes!("../../data/language-pack-index.json"), false)?;
        let mut pack = index
            .packs
            .into_iter()
            .next()
            .ok_or("empty production catalog")?;
        pack.spelling = false;
        pack.hyphenation = false;
        let staging = std::env::temp_dir().join("joyword-notice-tests");
        let root = super::super::storage::Stage::new(&staging)?;
        let manifest = format!(
            "locale = {:?}\nlicence = {:?}\nlicence_texts = [\"COPYING\"]\n",
            pack.locale, pack.licence
        );
        fs::write(root.dir.join("pack.toml"), manifest)?;
        let mut members = Members::default();
        assert!(members.verify(&root.dir, &pack, None).is_ok());
        assert_eq!(
            members.verify(&root.dir, &pack, Some(&pack.licence)),
            Err(format!(
                "missing licence notice {}",
                Path::new("LICENCES").join("COPYING").display()
            ))
        );
        let notice = b"fixture licence";
        members.extract(
            b"LICENCES/COPYING",
            false,
            notice.len() as u64,
            &mut notice.as_slice(),
            &root.dir,
        )?;
        assert!(
            members
                .verify(&root.dir, &pack, Some(&pack.licence))
                .is_ok()
        );
        assert_eq!(
            members.verify(&root.dir, &pack, Some("different licence")),
            Err("the language pack and index declare different licences".into())
        );
        Ok(())
    }

    #[test]
    fn index_preserves_order_and_rejects_oversized_or_duplicate_entries()
    -> Result<(), Box<dyn std::error::Error>> {
        let entry = PackEntry {
            locale: String::new(),
            fallback_url: None,
            name: " Sprache ".into(),
            version: String::new(),
            url: "https://example.org/archive".into(),
            sha256: "a".repeat(64),
            size: 1,
            licence: "MIT".into(),
            class: String::new(),
            spelling: false,
            hyphenation: false,
            source: Some("https://example.org/词典".into()),
        };
        let mut spec = PackIndex {
            format: 1,
            release: "test".into(),
            packs: (0..MAX_PACKS)
                .rev()
                .map(|i| PackEntry {
                    locale: format!("x-{i}"),
                    ..entry.clone()
                })
                .collect(),
        };
        let observed = PackIndex::from_json(&serde_json::to_vec(&spec)?)?;
        assert!(
            observed
                .packs
                .iter()
                .zip(&spec.packs)
                .all(|(a, b)| a.locale == b.locale && a.name == "Sprache")
        );
        spec.packs.push(PackEntry {
            locale: "extra".into(),
            ..entry
        });
        assert!(PackIndex::from_json(&serde_json::to_vec(&spec)?).is_err());
        spec.packs.truncate(MAX_PACKS);
        let repeated = spec.packs[0].clone();
        spec.packs[MAX_PACKS - 1] = repeated;
        assert!(PackIndex::from_json(&serde_json::to_vec(&spec)?).is_err());
        let generous_padding = vec![b' '; MAX_PACK_INDEX_BYTES as usize + 1];
        assert!(matches!(
            PackIndex::from_json(&generous_padding),
            Err(Error::Index(IndexError::TooLarge { .. }))
        ));
        Ok(())
    }

    #[test]
    fn bundled_tar_consumes_a_payload_and_checks_its_framing()
    -> Result<(), Box<dyn std::error::Error>> {
        let bytes = b"locale = 'nb'";
        let mut header = tar::Header::new_ustar();
        header.set_path("pack.toml")?;
        header.set_entry_type(tar::EntryType::Regular);
        header.set_size(bytes.len() as u64);
        header.set_cksum();
        let mut archive = header.as_bytes().to_vec();
        archive.extend(bytes);
        archive.resize(TAR_BLOCK * 4, 0);
        let staging = std::env::temp_dir().join("joyword-ustar-tests");
        let root = super::super::storage::Stage::new(&staging)?;
        let mut members = Members::default();
        unpack_ustar(&mut archive.as_slice(), &root.dir, &mut members)?;
        assert_eq!(fs::read(root.dir.join("pack.toml"))?, bytes);

        let mut truncated = &archive[..archive.len() - 1];
        let truncated_root = super::super::storage::Stage::new(&staging)?;
        assert!(
            unpack_ustar(&mut truncated, &truncated_root.dir, &mut Members::default()).is_err()
        );
        archive[0] ^= 1;
        let invalid_root = super::super::storage::Stage::new(&staging)?;
        assert!(
            unpack_ustar(
                &mut archive.as_slice(),
                &invalid_root.dir,
                &mut Members::default()
            )
            .is_err()
        );
        assert!(fs::read_dir(&invalid_root.dir)?.next().is_none());
        Ok(())
    }

    #[test]
    fn only_portable_payload_names_are_allowed() {
        for name in ["LICENCES/LICENSE-1.0", "./LICENCES//NOTICE", "spelling.dic"] {
            assert!(member(name.as_bytes(), false).is_ok());
        }
        for name in [
            "README",
            "LICENCES/new/NOTICE",
            "LICENCES/.",
            "LICENCES/NUL.txt",
        ] {
            assert!(member(name.as_bytes(), false).is_err());
        }
        assert_eq!(member(b"./", true), Ok(PathBuf::new()));
        assert_eq!(member(b"./LICENCES/", true), Ok("LICENCES".into()));
    }
}
