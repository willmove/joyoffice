//! Translate DrawingML endpoint gradients into stops for an sRGB renderer.

use std::borrow::Cow;

use joydeck_color::Rgba;

// PowerPoint 16 slide export measurements at sixteenths, in linear-light
// sRGB. The second half is derived by swapping the endpoints.
const OFFICE_HALF_RAMP: [f64; 9] = [
    0.0, 0.020451, 0.046867, 0.087778, 0.143135, 0.214346, 0.298949, 0.397185, 0.5,
];

type Stop = (f64, Rgba);

pub(crate) fn render_stops(stops: &[Stop]) -> Cow<'_, [Stop]> {
    let opaque_endpoints = matches!(stops, [(start, first), (end, last)]
        if *start <= 1e-6 && *end >= 1.0 - 1e-6 && first != last && first.a == 255 && last.a == 255);
    let alpha_transition = |pair: &[Stop]| pair[0].0 < pair[1].0 && pair[0].1.a != pair[1].1.a;
    if !opaque_endpoints && !stops.windows(2).any(alpha_transition) {
        return Cow::Borrowed(stops);
    }

    let native_intervals = 2 * (OFFICE_HALF_RAMP.len() - 1);
    // Keep the number of generated intermediate stops bounded for large
    // authored lists. Their original breakpoints are always retained.
    let alpha_intervals = (256 / (stops.len() - 1)).clamp(1, native_intervals);
    let mut sampled =
        Vec::with_capacity(stops.len() + usize::min(256, alpha_intervals * (stops.len() - 1)));
    for pair in stops.windows(2) {
        let [(start, first), (end, last)] = [pair[0], pair[1]];
        sampled.push(pair[0]);
        if !opaque_endpoints && !alpha_transition(pair) {
            continue;
        }
        let intervals = if opaque_endpoints {
            native_intervals
        } else {
            alpha_intervals
        };
        let start_rgb = [first.r, first.g, first.b];
        let end_rgb = [last.r, last.g, last.b];
        let (start_rgb, end_rgb, convert): (_, _, fn(f64) -> u8) = if opaque_endpoints {
            (
                start_rgb.map(linear_srgb),
                end_rgb.map(linear_srgb),
                encode_srgb,
            )
        } else {
            (
                start_rgb.map(f64::from),
                end_rgb.map(f64::from),
                |channel| channel.round() as u8,
            )
        };
        for step in 1..intervals {
            let t = step as f64 / intervals as f64;
            let mix = if opaque_endpoints {
                office_mix(step, intervals)
            } else {
                t
            };
            let [r, g, b] =
                std::array::from_fn(|i| convert(interpolate(start_rgb[i], end_rgb[i], mix)));
            let a = interpolate(f64::from(first.a), f64::from(last.a), t).round() as u8;
            sampled.push((interpolate(start, end, t), Rgba { r, g, b, a }));
        }
    }
    sampled.extend(stops.last().copied());
    Cow::Owned(sampled)
}

fn office_mix(step: usize, intervals: usize) -> f64 {
    let value = OFFICE_HALF_RAMP[step.min(intervals - step)];
    if step > intervals / 2 {
        1.0 - value
    } else {
        value
    }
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
        for ((_, colour), expected) in [painted[4], painted[8], painted[12]]
            .into_iter()
            .zip([105, 186, 238])
        {
            assert!(colour.r.abs_diff(expected) <= 2, "{colour:?} vs {expected}");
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
