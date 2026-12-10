//! Exact recovery for native models that share large ZIP members.
use std::{collections::BTreeMap, io::Cursor, ops::Range};

use sha2::{Digest, Sha256};
use zip::ZipArchive;

use super::MAX_NATIVE_INPUT;

const MAGIC: &[u8] = b"JDMB1";
const MIN_SHARED_BYTES: usize = 4096;
const MAX_SPANS: usize = 8192;

type CompressedMember = ((usize, u32), Range<usize>);

fn compressed_ranges(bytes: &[u8]) -> Option<Vec<CompressedMember>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).ok()?;
    if archive.len() > super::MAX_ENTRIES as usize {
        return None;
    }
    let mut ranges = Vec::new();
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).ok()?;
        let start = usize::try_from(entry.data_start()?).ok()?;
        let len = usize::try_from(entry.compressed_size()).ok()?;
        let end = start.checked_add(len)?;
        if end > bytes.len() {
            return None;
        }
        if len >= MIN_SHARED_BYTES {
            ranges.push(((len, entry.crc32()), start..end));
        }
    }
    Some(ranges)
}

pub(super) fn compact(original: &[u8], current: &[u8]) -> Option<Vec<u8>> {
    if original.len() as u64 > MAX_NATIVE_INPUT {
        return None;
    }
    // Match by size and CRC before the exact byte comparison. The member's
    // name can change when a chart moves to a different model ordinal.
    let active: BTreeMap<_, _> = compressed_ranges(current)?.into_iter().collect();
    let mut shared: Vec<_> = compressed_ranges(original)?
        .into_iter()
        .filter_map(|(key, range)| {
            let other = active.get(&key)?;
            (original[range.clone()] == current[other.clone()]).then_some((range, other.start))
        })
        .collect();
    shared.sort_unstable_by_key(|(range, _)| range.start);
    if shared.is_empty() || shared.len() * 2 + 1 > MAX_SPANS {
        return None;
    }

    let mut delta = Vec::new();
    delta.extend(MAGIC);
    write_size(&mut delta, original.len());
    delta.extend(Sha256::digest(original));
    let mut cursor = 0;
    for (range, offset) in shared {
        push_literal(&mut delta, original.get(cursor..range.start)?);
        delta.push(1);
        write_size(&mut delta, range.len());
        write_size(&mut delta, offset);
        cursor = range.end;
    }
    push_literal(&mut delta, &original[cursor..]);
    (delta.len() < original.len()).then_some(delta)
}

fn push_literal(delta: &mut Vec<u8>, bytes: &[u8]) {
    if !bytes.is_empty() {
        delta.push(0);
        write_size(delta, bytes.len());
        delta.extend(bytes);
    }
}

fn write_size(delta: &mut Vec<u8>, value: usize) {
    // Native input and its component ranges are bounded below u32::MAX.
    delta.extend((value as u32).to_le_bytes());
}

pub(super) fn expand(delta: &[u8], current: &[u8]) -> Option<Vec<u8>> {
    let mut rest = delta.strip_prefix(MAGIC)?;
    let size = read_size(&mut rest)?;
    if size as u64 > MAX_NATIVE_INPUT {
        return None;
    }
    let (digest, mut rest) = rest.split_at_checked(32)?;
    let mut output = Vec::new();
    for _ in 0..MAX_SPANS {
        let Some((&kind, data)) = rest.split_first() else {
            break;
        };
        rest = data;
        let len = read_size(&mut rest)?;
        if len == 0 || len > size.saturating_sub(output.len()) {
            return None;
        }
        let span = match kind {
            0 => {
                let (span, tail) = rest.split_at_checked(len)?;
                rest = tail;
                span
            }
            1 => {
                let start = read_size(&mut rest)?;
                current.get(start..start.checked_add(len)?)?
            }
            _ => return None,
        };
        output.extend(span);
    }
    (rest.is_empty() && output.len() == size && &Sha256::digest(&output)[..] == digest)
        .then_some(output)
}

fn read_size(input: &mut &[u8]) -> Option<usize> {
    let (bytes, rest) = input.split_at_checked(4)?;
    *input = rest;
    Some(u32::from_le_bytes(bytes.try_into().ok()?) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use joyoffice_opc::{Method, write_archive};

    #[test]
    fn compressed_member_at_a_new_offset_recovers_identical_zip() {
        let data = vec![23; 16_384];
        let original = write_archive(&[
            ("metadata", b"v1", Method::Stored),
            ("payload", &data, Method::Stored),
        ])
        .unwrap();
        let current = write_archive(&[
            ("metadata", b"longer v2", Method::Stored),
            ("renamed-payload", &data, Method::Stored),
        ])
        .unwrap();
        let delta = compact(&original, &current).unwrap();
        assert!(delta.len() < 512);
        assert_eq!(expand(&delta, &current).unwrap(), original);
        assert!(expand(&delta, &original).is_none());
        assert!(expand(&delta[..delta.len() - 1], &current).is_none());
    }
}
