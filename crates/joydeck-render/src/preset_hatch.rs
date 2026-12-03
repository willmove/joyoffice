//! Draw DrawingML preset fills using tiles measured from PowerPoint 16.
use std::sync::Arc;

use joydeck_color::Rgba;
use kurbo::{Affine, BezPath};
use vello_cpu::{Image, ImageSource, Pixmap, RenderContext, color::PremulRgba8, peniko};

const CELL_POINTS: f64 = 0.75;
const TILE_SIDE: usize = 8;
const DEFAULT_MASK: [u8; TILE_SIDE] = [0xaa, 0x55, 0xaa, 0x55, 0xaa, 0x55, 0xaa, 0x55];

// The least significant byte is the first row. Each row is most significant
// bit first. The order is the public preset chooser order.
#[rustfmt::skip]
const MASKS: &[(&str, u64)] = &[
    ("pct5", 0x0000000800000080),
    ("pct10", 0x0008008000080080),
    ("pct20", 0x0022008800220088),
    ("pct25", 0x2288228822882288),
    ("pct30", 0x11aa44aa11aa44aa),
    ("pct40", 0x15aa55aa51aa55aa),
    ("pct50", 0x55aa55aa55aa55aa),
    ("pct60", 0x55bb55ee55bb55ee),
    ("pct70", 0xdd77dd77dd77dd77),
    ("pct75", 0xffddff77ffddff77),
    ("pct80", 0xfffeffeffffeffef),
    ("pct90", 0x7ffffffff7ffffff),
    ("horz", 0x00000000000000ff),
    ("vert", 0x8080808080808080),
    ("ltHorz", 0x000000ff000000ff),
    ("ltVert", 0x8888888888888888),
    ("dkHorz", 0x0000ffff0000ffff),
    ("dkVert", 0xcccccccccccccccc),
    ("narHorz", 0x00ff00ff00ff00ff),
    ("narVert", 0x5555555555555555),
    ("dashHorz", 0x0000000f000000f0),
    ("dashVert", 0x0808080880808080),
    ("cross", 0x80808080808080ff),
    ("dnDiag", 0x0102040810204080),
    ("upDiag", 0x8040201008040201),
    ("ltDnDiag", 0x1122448811224488),
    ("ltUpDiag", 0x8844221188442211),
    ("dkDnDiag", 0x993366cc993366cc),
    ("dkUpDiag", 0x99cc663399cc6633),
    ("wdDnDiag", 0x83070e1c3870e0c1),
    ("wdUpDiag", 0xc1e070381c0e0783),
    ("dashDnDiag", 0x0000112244880000),
    ("dashUpDiag", 0x0000884422110000),
    ("diagCross", 0x8142241818244281),
    ("smCheck", 0x9966669999666699),
    ("lgCheck", 0x0f0f0f0ff0f0f0f0),
    ("smGrid", 0x888888ff888888ff),
    ("lgGrid", 0x80808080808080ff),
    ("dotGrid", 0x00800080008000aa),
    ("smConfetti", 0x0420011002400880),
    ("lgConfetti", 0x8d0cc0d81b0330b1),
    ("horzBrick", 0x080808ff808080ff),
    ("diagBrick", 0x8142241808040201),
    ("solidDmnd", 0x0010387cfe7c3810),
    ("openDmnd", 0x0182442810284482),
    ("dotDmnd", 0x0022000800220080),
    ("plaid", 0xf0f0f0f055aa55aa),
    ("sphere", 0xf8f898778f8f8977),
    ("weave", 0x5122148845225488),
    ("divot", 0x8001800010081000),
    ("shingle", 0x0101020c30488403),
    ("wave", 0xc0251800c0251800),
    ("trellis", 0x99ff66ff99ff66ff),
    ("zigZag", 0x1824428118244281),
];

pub fn presets() -> impl Iterator<Item = &'static str> {
    MASKS.iter().map(|&(name, _)| name)
}

pub fn tile(name: &str) -> [u8; TILE_SIDE] {
    MASKS
        .iter()
        .find_map(|&(key, mask)| (key == name).then(|| mask.to_le_bytes()))
        .unwrap_or(DEFAULT_MASK)
}

pub fn is_fg(mask: &[u8; TILE_SIDE], column: usize, row: usize) -> bool {
    let shift = TILE_SIDE - 1 - column % TILE_SIDE;
    (mask[row % TILE_SIDE] >> shift) & 1 == 1
}

fn premultiply(ink: Rgba, opacity: f64) -> PremulRgba8 {
    let a = (f64::from(ink.a) * opacity.clamp(0.0, 1.0)).round() as u8;
    let scale = |component| ((u16::from(component) * u16::from(a) + 127) / 255) as u8;
    PremulRgba8 {
        r: scale(ink.r),
        g: scale(ink.g),
        b: scale(ink.b),
        a,
    }
}

pub(crate) fn fill(
    context: &mut RenderContext,
    name: &str,
    foreground: Rgba,
    background: Rgba,
    opacity: f64,
    shape: &BezPath,
    to_output: Affine,
) {
    let determinant = to_output.determinant();
    if !determinant.is_finite() || determinant.abs() <= 1e-12 {
        return;
    }

    let inks = [
        premultiply(background, opacity),
        premultiply(foreground, opacity),
    ];
    let pixels = tile(name)
        .into_iter()
        .flat_map(|row| {
            (0..TILE_SIDE)
                .rev()
                .map(move |bit| inks[usize::from(row >> bit & 1)])
        })
        .collect();
    let source = ImageSource::Pixmap(Arc::new(Pixmap::from_parts(
        pixels,
        TILE_SIDE as u16,
        TILE_SIDE as u16,
    )));
    let transform_scale = crate::scale_of(to_output);
    let pixels_per_point = if transform_scale.is_finite() && transform_scale > 0.0 {
        transform_scale
    } else {
        1.0
    };

    context.set_transform(to_output);
    context.set_paint(Image {
        image: source,
        sampler: peniko::ImageSampler {
            x_extend: peniko::Extend::Repeat,
            y_extend: peniko::Extend::Repeat,
            quality: peniko::ImageQuality::Medium,
            alpha: 1.0,
        },
    });
    // Anchor the tile to slide output coordinates so adjacent shapes share its phase.
    context
        .set_paint_transform(to_output.inverse() * Affine::scale(CELL_POINTS * pixels_per_point));
    context.fill_path(shape);
    context.reset_paint_transform();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_have_distinct_names_and_use_both_inks() {
        let names: std::collections::BTreeSet<_> = presets().collect();
        assert_eq!(names.len(), 54);
        for name in names {
            let mask = tile(name);
            let count = mask.iter().map(|row| row.count_ones()).sum::<u32>();
            assert!((1..64).contains(&count), "{name}");
        }
        assert_eq!(tile("unrecognized"), tile("pct50"));
        assert!(is_fg(&tile("pct5"), 16, 32));
    }
}
