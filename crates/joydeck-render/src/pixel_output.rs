//! Pixel readback and encoding for the rendered premultiplied surface.
use crate::images;
use std::io::Cursor;

pub const MAX_SIDE: u32 = 16_000;

/// Premultiplied RGBA8 in row-major order.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    /// Read pixels as straight RGBA, including the stored RGB at zero alpha.
    pub fn to_straight(&self) -> Vec<u8> {
        let mut pixels = self.pixels.clone();
        for pixel in pixels.as_chunks_mut::<4>().0 {
            *pixel = straight(*pixel);
        }
        pixels
    }

    pub fn straight_at(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let column = (y as usize)
            .checked_mul(self.width as usize)?
            .checked_add(x as usize)?;
        self.pixels
            .as_chunks::<4>()
            .0
            .get(column)
            .copied()
            .map(straight)
    }

    /// Sample the visible colour. Transparent and out-of-frame pixels are zeroed.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        self.straight_at(x, y)
            .filter(|rgba| rgba[3] != 0)
            .unwrap_or([0; 4])
    }

    pub fn to_png(&self) -> Vec<u8> {
        let Some(length) = self.encoded_size(4) else {
            return Vec::new();
        };
        let mut pixels = self.to_straight();
        pixels.resize(length, 0);
        let mut bytes = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut bytes);
        let result = image::ImageEncoder::write_image(
            encoder,
            &pixels,
            self.width,
            self.height,
            image::ExtendedColorType::Rgba8,
        );
        encoded(bytes, result)
    }

    /// Encode PNG and write resolution in its physical pixel dimensions chunk.
    pub fn to_png_at(&self, dpi: f64) -> Vec<u8> {
        images::stamp_png_dpi(&self.to_png(), dpi)
    }

    pub fn to_jpeg(&self, quality: u8) -> Vec<u8> {
        self.to_jpeg_at(quality, None)
    }

    /// Encode JPEG with optional JFIF resolution in whole dots per inch.
    pub fn to_jpeg_at(&self, quality: u8, dpi: Option<f64>) -> Vec<u8> {
        let Some(length) = self.encoded_size(3) else {
            return Vec::new();
        };
        if self.pixels.len() / 4 < length / 3 {
            return Vec::new();
        }
        let mut rgb = Vec::with_capacity(length);
        for pixel in self.pixels.as_chunks::<4>().0.iter().take(length / 3) {
            let [r, g, b, _] = straight(*pixel);
            rgb.extend([r, g, b]);
        }
        let mut bytes = Vec::new();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
            Cursor::new(&mut bytes),
            quality.clamp(1, 100),
        );
        if let Some(dpi) = dpi.filter(|d| (1.0..=f64::from(u16::MAX)).contains(d)) {
            encoder.set_pixel_density(image::codecs::jpeg::PixelDensity::dpi(dpi.round() as u16));
        }
        let result = encoder.encode(
            &rgb,
            self.width,
            self.height,
            image::ExtendedColorType::Rgb8,
        );
        encoded(bytes, result)
    }

    fn encoded_size(&self, channels: usize) -> Option<usize> {
        if !(1..=MAX_SIDE).contains(&self.width) || !(1..=MAX_SIDE).contains(&self.height) {
            return None;
        }
        (self.width as usize)
            .checked_mul(self.height as usize)?
            .checked_mul(channels)
    }
}

fn straight(mut rgba: [u8; 4]) -> [u8; 4] {
    let [rgb @ .., a] = &mut rgba;
    let alpha = u32::from(*a);
    if alpha != 0 && alpha != 255 {
        for channel in rgb {
            let scaled = (255 * u32::from(*channel) + alpha / 2) / alpha;
            *channel = scaled.min(255) as u8;
        }
    }
    rgba
}

fn encoded(bytes: Vec<u8>, result: image::ImageResult<()>) -> Vec<u8> {
    if let Err(err) = result {
        log::error!("picture encoding failed: {err}");
        Vec::new()
    } else {
        bytes
    }
}

pub fn dpi_for_scale(pixels_per_point: f64) -> f64 {
    if pixels_per_point.is_finite() && pixels_per_point > 0.0 {
        (pixels_per_point * 72.0).clamp(1.0, 10_000.0)
    } else {
        72.0
    }
}

/// Resolution stored in a PNG pHYs chunk or JPEG JFIF header.
pub fn image_dpi(bytes: &[u8]) -> Option<(f64, f64)> {
    images::dpi(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readback_preserves_encoding_alpha_and_image_bounds() {
        let surface = Image {
            width: 1,
            height: 2,
            pixels: vec![64, 32, 16, 128, 7, 8, 9, 0],
        };
        assert_eq!(surface.to_straight(), [128, 64, 32, 128, 7, 8, 9, 0]);
        assert_eq!(surface.pixel(0, 1), [0; 4]);
        assert_eq!(surface.pixel(1, 0), [0; 4]);
        assert_eq!(surface.straight_at(1, 0), None);
        assert_eq!(
            image_dpi(&surface.to_png_at(144.0)).map(|(x, y)| (x.round(), y.round())),
            Some((144.0, 144.0))
        );
        assert_eq!(
            image_dpi(&surface.to_jpeg_at(90, Some(144.0))),
            Some((144.0, 144.0))
        );
    }
}
