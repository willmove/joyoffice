//! Translate DrawingML endpoint gradients into stops for an sRGB renderer.

use std::borrow::Cow;

use joydeck_color::Rgba;

// Linear-light weights measured from PowerPoint 16 slide exports. Use a
// denser grid near the dark endpoint, where a small change in light produces
// a much larger change in the encoded channel than in the midtones.
const OFFICE_HALF_RAMP: &[(f64, f64)] = &[
    (1.0 / 1024.0, 0.0009),
    (2.0 / 1024.0, 0.00175),
    (4.0 / 1024.0, 0.003387),
    (8.0 / 1024.0, 0.004679),
    (12.0 / 1024.0, 0.006049),
    (16.0 / 1024.0, 0.007499),
    (24.0 / 1024.0, 0.009721),
    (32.0 / 1024.0, 0.011612),
    (48.0 / 1024.0, 0.016807),
    (1.0 / 16.0, 0.023153),
    (3.0 / 32.0, 0.034340),
    (2.0 / 16.0, 0.049707),
    (3.0 / 16.0, 0.087778),
    (4.0 / 16.0, 0.143135),
    (5.0 / 16.0, 0.214346),
    (6.0 / 16.0, 0.298949),
    (7.0 / 16.0, 0.397185),
];

type Stop = (f64, Rgba);

pub(crate) fn render_stops(stops: &[Stop]) -> Cow<'_, [Stop]> {
    if let [(start, first), (end, last)] = *stops
        && start <= 1e-6
        && end >= 1.0 - 1e-6
        && first != last
        && first.a == 255
        && last.a == 255
    {
        return Cow::Owned(opaque_ramp((start, first), (end, last)));
    }
    let alpha_transition = |pair: &[Stop]| pair[0].0 < pair[1].0 && pair[0].1.a != pair[1].1.a;
    if !stops.windows(2).any(alpha_transition) {
        return Cow::Borrowed(stops);
    }

    // Bound additional stops without changing any authored breakpoints.
    let intervals = (256 / (stops.len() - 1)).clamp(1, 16);
    let mut sampled = Vec::with_capacity(stops.len() + (intervals - 1) * (stops.len() - 1));
    for pair in stops.windows(2) {
        let [(start, first), (end, last)] = [pair[0], pair[1]];
        sampled.push(pair[0]);
        if !alpha_transition(pair) {
            continue;
        }
        let from = [first.r, first.g, first.b, first.a].map(f64::from);
        let to = [last.r, last.g, last.b, last.a].map(f64::from);
        for step in 1..intervals {
            let t = step as f64 / intervals as f64;
            let [r, g, b, a] =
                std::array::from_fn(|i| interpolate(from[i], to[i], t).round() as u8);
            sampled.push((interpolate(start, end, t), Rgba { r, g, b, a }));
        }
    }
    sampled.extend(stops.last().copied());
    Cow::Owned(sampled)
}

fn opaque_ramp(start: Stop, end: Stop) -> Vec<Stop> {
    let (_, first) = start;
    let (_, last) = end;
    let first_rgb = [first.r, first.g, first.b].map(linear_srgb);
    let last_rgb = [last.r, last.g, last.b].map(linear_srgb);
    let stop_at = |position, blend| {
        let [r, g, b] =
            std::array::from_fn(|i| encode_srgb(interpolate(first_rgb[i], last_rgb[i], blend)));
        (interpolate(start.0, end.0, position), Rgba::rgb(r, g, b))
    };

    let mut sampled = Vec::with_capacity(2 * OFFICE_HALF_RAMP.len() + 3);
    sampled.push(start);
    sampled.extend(OFFICE_HALF_RAMP.iter().map(|&(t, w)| stop_at(t, w)));
    sampled.push(stop_at(0.5, 0.5));
    sampled.extend(
        OFFICE_HALF_RAMP
            .iter()
            .rev()
            .map(|&(t, w)| stop_at(1.0 - t, 1.0 - w)),
    );
    sampled.push(end);
    sampled
}

fn interpolate(first: f64, last: f64, fraction: f64) -> f64 {
    first + fraction * (last - first)
}

// IEC 61966-2-1 transfer functions for the normalized channel values.
fn linear_srgb(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn encode_srgb(channel: f64) -> u8 {
    let encoded = if channel <= 0.0031308 {
        12.92 * channel
    } else {
        1.055 * channel.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_span_opaque_stops_follow_powerpoint_export() {
        let painted = render_stops(&[(0.0, Rgba::rgb(0, 0, 0)), (1.0, Rgba::rgb(255, 255, 255))])
            .into_owned();
        for (offset, expected) in [(1.0 / 256.0, 11), (0.25, 105), (0.5, 186), (0.75, 238)] {
            assert!(
                painted
                    .iter()
                    .any(|&(position, rgb)| position == offset && rgb.r.abs_diff(expected) <= 2)
            );
        }
    }

    #[test]
    fn changed_opacity_samples_encoded_channels_and_preserves_endpoints() {
        let first = Rgba::rgb(255, 0, 0);
        let last = Rgba {
            r: 0,
            g: 0,
            b: 255,
            a: 128,
        };
        let stops = [(0.0, first), (1.0, last)];
        let painted = render_stops(&stops);
        assert_eq!(painted.first(), stops.first());
        assert_eq!(painted.last(), stops.last());
        assert_eq!(
            painted[8],
            (
                0.5,
                Rgba {
                    r: 128,
                    g: 0,
                    b: 128,
                    a: 192
                }
            )
        );
    }

    #[test]
    fn preserves_authored_intermediate_stops_and_partial_ranges() {
        let first = Rgba::rgb(0, 128, 0);
        let last = Rgba::rgb(255, 0, 0);
        assert!(matches!(
            render_stops(&[(0.2, first), (1.0, last)]),
            Cow::Borrowed(_)
        ));
        assert!(matches!(
            render_stops(&[(0.0, first), (0.5, first), (0.5, last), (1.0, last)]),
            Cow::Borrowed(_)
        ));
    }
}
