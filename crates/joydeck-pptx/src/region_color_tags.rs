//! Preserve explicit ChartEx region stops in standard PowerPoint shape tags.
//! Office 16 round-trips these tags and uses the chart's usual automatic scale.

use joydeck_model::chart::{Chart, ChartType, RegionColorPosition};
use joydeck_model::{Shape, ShapeKind};

const TAG: &str = "JOYDECK_REGION_COLOR_STOPS";

pub(super) fn tagged(shape: &Shape) -> Option<Vec<(String, String)>> {
    let ShapeKind::Chart(chart) = &shape.kind else {
        return None;
    };
    if chart.kind != ChartType::RegionMap {
        return None;
    }
    let stops = chart.series.first()?.region_color_positions?;
    let text = stops.map(|stop| match stop {
        Some(RegionColorPosition::Extreme) => "E".into(),
        Some(RegionColorPosition::Number(v)) if v.is_finite() => format!("N{v:E}"),
        Some(RegionColorPosition::Percent(v)) if v.is_finite() => format!("P{v:E}"),
        _ => String::new(),
    });
    if text.iter().all(String::is_empty) {
        return None;
    }
    let mut tags: Vec<_> = shape
        .tags
        .iter()
        .filter(|(name, _)| !name.eq_ignore_ascii_case(TAG))
        .cloned()
        .collect();
    tags.push((TAG.into(), text.join(",")));
    Some(tags)
}

pub(super) fn read(chart: &mut Chart, tags: &mut Vec<(String, String)>) {
    if chart.kind != ChartType::RegionMap {
        return;
    }
    let Some(series) = chart.series.first_mut() else {
        return;
    };
    if let Some((id, stops)) = tags.iter().enumerate().find_map(|(id, (name, text))| {
        name.eq_ignore_ascii_case(TAG)
            .then(|| decode(text))
            .flatten()
            .map(|stops| (id, stops))
    }) {
        if series.region_color_positions.is_none() {
            series.region_color_positions = Some(stops);
        }
        tags.remove(id);
    }
}

fn decode(text: &str) -> Option<[Option<RegionColorPosition>; 3]> {
    let mut fields = text.split(',');
    let mut positions = [None; 3];
    for position in &mut positions {
        let field = fields.next()?;
        let number = |s: &str| s.parse::<f64>().ok().filter(|n| n.is_finite());
        *position = match field {
            "" => None,
            "E" => Some(RegionColorPosition::Extreme),
            _ if field.starts_with('N') => Some(RegionColorPosition::Number(number(&field[1..])?)),
            _ if field.starts_with('P') => Some(RegionColorPosition::Percent(number(&field[1..])?)),
            _ => return None,
        };
    }
    (fields.next().is_none() && positions.iter().any(Option::is_some)).then_some(positions)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn region_tags_round_trip_uppercase_numeric_values() {
        assert_eq!(
            decode("N-8E0,N1.25E0,P9E1"),
            Some([
                Some(RegionColorPosition::Number(-8.0)),
                Some(RegionColorPosition::Number(1.25)),
                Some(RegionColorPosition::Percent(90.0)),
            ])
        );
        assert_eq!(
            decode("E,,E"),
            Some([
                Some(RegionColorPosition::Extreme),
                None,
                Some(RegionColorPosition::Extreme),
            ])
        );
        for tag in ["N12", "E,E,E,E", "NNaN,E,E", ",,"] {
            assert_eq!(decode(tag), None);
        }
    }
}
