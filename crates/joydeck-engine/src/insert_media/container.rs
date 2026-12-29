//! Cheap structural preflight before probing and again before committing a clip.
use super::{MAX_CLIP_BYTES, MediaFormat};
impl MediaFormat {
    pub fn validate_container(self, data: &[u8]) -> Result<(), String> {
        if data.is_empty() || data.len() > MAX_CLIP_BYTES {
            return Err("media must be nonempty and at most 32 MiB".into());
        }
        match self {
            Self::Wav => crate::validate_pcm_wav(data),
            Self::Mp3 => check_mp3(data),
            Self::Mp4 | Self::M4a => check_mp4(data, self == Self::Mp4),
        }
    }
}

// Require a Layer III sync word after the optional ID3v2 tag. The decoder then
// establishes whether the stream is actually playable.
fn check_mp3(data: &[u8]) -> Result<(), String> {
    let invalid = "invalid MPEG Layer III header";
    let offset = if data.starts_with(b"ID3") {
        let size = data
            .get(6..10)
            .ok_or(invalid)?
            .iter()
            .try_fold(0usize, |n, &b| {
                (b < 128).then_some((n << 7) | usize::from(b))
            })
            .ok_or(invalid)?;
        size + if data[3] == 4 && data[5] & 0x10 != 0 {
            20
        } else {
            10
        }
    } else {
        0
    };
    let header = data.get(offset..offset + 4).ok_or(invalid)?;
    if header[0] != 0xff
        || header[1] & 0xe6 != 0xe2
        || header[1] & 0x18 == 8
        || matches!(header[2] >> 4, 0 | 15)
        || header[2] & 0x0c == 0x0c
    {
        return Err(invalid.into());
    }
    Ok(())
}

// ISO BMFF box lengths include the header. Only descend through the known
// movie/track/media hierarchy, without allocating or decoding sample tables.
fn boxes(mut data: &[u8]) -> impl Iterator<Item = Result<(&[u8], &[u8]), &'static str>> {
    std::iter::from_fn(move || {
        if data.is_empty() {
            return None;
        }
        let rest = std::mem::take(&mut data);
        let parsed = (|| {
            let tag = rest.get(4..8)?;
            let (len, header) = match u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) {
                0 => (rest.len(), 8),
                1 => (
                    usize::try_from(u64::from_be_bytes(rest.get(8..16)?.try_into().ok()?)).ok()?,
                    16,
                ),
                len => (len as usize, 8),
            };
            let body = rest.get(header..len)?;
            data = &rest[len..];
            Some((tag, body))
        })();
        Some(parsed.ok_or("invalid or truncated MP4 box"))
    })
}

fn check_mp4(data: &[u8], video: bool) -> Result<(), String> {
    let mut movie = None;
    let mut payload = false;
    let mut atoms = boxes(data);
    let Some((b"ftyp", brands)) = atoms.next().transpose()? else {
        return Err("missing MP4 file type".into());
    };
    if brands.len() < 8
        || brands.len() > 4096
        || !brands.len().is_multiple_of(4)
        || !brands
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .any(|(index, brand)| {
                index != 1
                    && matches!(
                        brand,
                        b"isom"
                            | b"mp41"
                            | b"mp42"
                            | b"avc1"
                            | b"M4A "
                            | b"M4V "
                            | b"iso2"
                            | b"iso5"
                            | b"iso6"
                    )
            })
    {
        return Err("unrecognized MP4 brand".into());
    }
    for (index, atom) in atoms.enumerate() {
        if index >= 4096 {
            return Err("too many MP4 boxes".into());
        }
        match atom? {
            (b"mdat", bytes) if !bytes.is_empty() => payload = true,
            (b"moov", _) if movie.is_some() => return Err("duplicate MP4 movie".into()),
            (b"moov", bytes) => movie = Some(bytes),
            _ => (),
        }
    }
    let mut streams = Streams::default();
    streams.scan(movie.ok_or("missing MP4 movie")?, 0)?;
    if !payload || !streams.local || streams.video != video || (!video && !streams.audio) {
        return Err("MP4 tracks do not match the selected media type".into());
    }
    Ok(())
}

#[derive(Default)]
struct Streams {
    count: usize,
    local: bool,
    video: bool,
    audio: bool,
}

impl Streams {
    fn scan(&mut self, bytes: &[u8], depth: usize) -> Result<(), String> {
        for atom in boxes(bytes) {
            self.count += 1;
            if self.count > 8192 {
                return Err("too many MP4 metadata boxes".into());
            }
            match (depth, atom?) {
                (0, (b"trak", body))
                | (1, (b"mdia", body))
                | (2, (b"minf", body))
                | (3, (b"dinf", body)) => self.scan(body, depth + 1)?,
                (2, (b"hdlr", body)) => match body.get(8..12) {
                    Some(b"vide") => self.video = true,
                    Some(b"soun") => self.audio = true,
                    _ => (),
                },
                // The normal self-contained URL entry has flag 1 and no path.
                (4, (b"dref", body)) => {
                    if body != b"\0\0\0\0\0\0\0\x01\0\0\0\x0curl \0\0\0\x01" {
                        return Err("external MP4 data references are not supported".into());
                    }
                    self.local = true;
                }
                _ => (),
            }
        }
        Ok(())
    }
}
