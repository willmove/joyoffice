//! RIFF/WAVE PCM subset used by local audio and transition sound authoring.
//! Microsoft WAVEFORMATEX and RIFF chunk alignment. No decoder or I/O here.

/// Check the entire RIFF container, including padding, before embedding bytes.
/// The caller also applies its per-file and total document byte budgets.
pub fn validate_pcm_wav(data: &[u8]) -> Result<(), String> {
    pcm_wav_duration(data).map(|_| ())
}

/// Validate the PCM stream and return its duration in milliseconds.
pub fn pcm_wav_duration(data: &[u8]) -> Result<u32, String> {
    let invalid = "expected a complete PCM WAV (mono/stereo, 8–32 bit, up to one hour)";
    let word = |b: &[u8]| u16::from_le_bytes([b[0], b[1]]);
    let dword = |b: &[u8]| u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    if data.len() < 12
        || &data[..4] != b"RIFF"
        || &data[8..12] != b"WAVE"
        || dword(&data[4..]) as usize != data.len() - 8
    {
        return Err(invalid.into());
    }
    let mut chunks = &data[12..];
    let mut format = None;
    let mut duration = None;
    for _ in 0..4096 {
        if chunks.is_empty() {
            return duration.ok_or_else(|| invalid.to_owned());
        }
        let header = chunks.get(..8).ok_or(invalid)?;
        let length = dword(&header[4..]) as usize;
        let (payload, tail) = chunks[8..].split_at_checked(length).ok_or(invalid)?;
        chunks = tail.get(length % 2..).ok_or(invalid)?;
        match &header[..4] {
            b"fmt " => {
                if format.is_some()
                    || !(length == 16 || length == 18 && word(&payload[16..]) == 0)
                    || word(payload) != 1
                {
                    return Err(invalid.into());
                }
                let channels = word(&payload[2..]);
                let rate = dword(&payload[4..]);
                let bytes_per_sec = dword(&payload[8..]);
                let block = word(&payload[12..]);
                let bits = word(&payload[14..]);
                if !matches!(channels, 1 | 2)
                    || !matches!(bits, 8 | 16 | 24 | 32)
                    || !(1_000..=192_000).contains(&rate)
                    || block != channels * (bits / 8)
                    || bytes_per_sec != rate * u32::from(block)
                {
                    return Err(invalid.into());
                }
                format = Some((block, bytes_per_sec));
            }
            b"data" => {
                let (block, bytes_per_sec) = format.ok_or(invalid)?;
                if duration.is_some()
                    || length == 0
                    || !length.is_multiple_of(usize::from(block))
                    || length as u64 > u64::from(bytes_per_sec) * 3600
                {
                    return Err(invalid.into());
                }
                duration = Some((length as u64 * 1000 / u64::from(bytes_per_sec)) as u32);
            }
            _ => {}
        }
    }
    Err("too many WAV chunks".into())
}

#[cfg(test)]
mod tests {
    use super::validate_pcm_wav;

    #[test]
    fn checks_format_chunk_alignment_and_sample_boundaries() {
        let wav = include_bytes!("../../../tests/fixtures/joydeck/media/original-tone.wav");
        assert!(validate_pcm_wav(wav).is_ok());
        assert!(validate_pcm_wav(&wav[..wav.len() - 1]).is_err());
        for at in [0, 4, 8, 12, 16, 20, 22, 24, 28, 32, 34, 36, 40] {
            let mut damaged = wav.to_vec();
            damaged[at] ^= 0x80;
            assert!(validate_pcm_wav(&damaged).is_err(), "offset {at}");
        }
        let mut tagged = wav.to_vec();
        tagged.splice(36..36, *b"JUNK\x01\0\0\0x\0");
        let size = (tagged.len() - 8) as u32;
        tagged[4..8].copy_from_slice(&size.to_le_bytes());
        assert!(validate_pcm_wav(&tagged).is_ok());
        tagged.remove(45);
        tagged[4..8].copy_from_slice(&(size - 1).to_le_bytes());
        assert!(validate_pcm_wav(&tagged).is_err());
    }
}
