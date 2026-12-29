//! Only change layout elements, never the chart type, style or source data.
use super::{Chart, category_chart, chart_label};

pub(super) fn apply(
    chart: &mut Chart,
    number: u8,
    title: Option<&str>,
    axis_title: Option<&str>,
) -> Result<(), String> {
    category_chart(chart)?;
    let layout = chart
        .quick_layouts()
        .find(|l| l.number == number)
        .ok_or("unsupported quick layout for this chart")?;
    for text in title.into_iter().chain(axis_title) {
        chart_label(text)?;
    }
    if layout.matches(chart) {
        return Ok(());
    }
    let caption = |current: &mut Option<String>, visible: bool, default: &str| {
        if visible {
            current.get_or_insert_with(|| default.to_owned());
        } else {
            *current = None;
        }
    };
    caption(
        &mut chart.title,
        layout.title,
        title.unwrap_or("Chart Title"),
    );
    let axis_title = axis_title.unwrap_or("Axis Title");
    caption(&mut chart.axis_titles.0, layout.axis_titles.0, axis_title);
    caption(&mut chart.axis_titles.1, layout.axis_titles.1, axis_title);
    chart.legend = layout.legend.map(str::to_owned);
    chart.legend_overlay = false;
    chart.data_labels = layout.values;
    chart.data_label_percent = layout.percent;
    chart.category_labels = layout.categories;
    chart.data_table = layout.data_table;
    chart.gridlines = layout.gridlines;
    chart.minor_gridlines = layout.minor_gridlines;
    chart.y_hidden = layout.hide_value_axis;
    for series in &mut chart.series {
        series.data_labels = None;
        series.data_label_percent = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use joydeck_model::chart::ChartType;

    #[test]
    fn quick_layouts_are_distinct_bounded_and_reversible() -> Result<(), String> {
        for (kind, count) in [
            (ChartType::Column, 8),
            (ChartType::Line, 8),
            (ChartType::Pie, 7),
        ] {
            let base = Chart::sample(kind);
            assert_eq!(base.quick_layouts().count(), count);
            for layout in base.quick_layouts() {
                let mut changed = base.clone();
                changed.series[0].data_labels = Some(!layout.values);
                changed.title = Some("收入".into());
                apply(
                    &mut changed,
                    layout.number,
                    Some("图表标题"),
                    Some("坐标轴标题"),
                )?;
                assert_eq!(changed.title.as_deref(), layout.title.then_some("收入"));
                assert_eq!(
                    changed.axis_titles.0.as_deref(),
                    layout.axis_titles.0.then_some("坐标轴标题")
                );
                assert_eq!(
                    changed.axis_titles.1.as_deref(),
                    layout.axis_titles.1.then_some("坐标轴标题")
                );
                assert_eq!(
                    changed
                        .quick_layouts()
                        .filter(|l| l.matches(&changed))
                        .collect::<Vec<_>>(),
                    [layout]
                );
                assert_eq!(changed.series, base.series);
                assert_eq!(changed.categories, base.categories);
                assert_eq!(changed.style, base.style);
                let once = changed.clone();
                apply(&mut changed, layout.number, None, None)?;
                assert_eq!(changed, once);
            }
        }
        Ok(())
    }

    #[test]
    fn quick_layout_refuses_unavailable_choices_and_invalid_defaults() {
        let mut c = Chart::sample(ChartType::Column);
        let before = c.clone();
        for (n, text) in [(0, None), (6, None), (2, Some(" ")), (2, Some("a\0b"))] {
            assert!(apply(&mut c, n, text, None).is_err());
            assert_eq!(c, before);
        }
        c.categories.resize(17, String::new());
        assert!(apply(&mut c, 5, None, None).is_err());
        c.date_categories = true;
        assert_eq!(c.quick_layouts().count(), 0);
        c.date_categories = false;
        c.series[0].secondary_axis = true;
        assert_eq!(c.quick_layouts().count(), 0);
        assert_eq!(
            Chart::sample(ChartType::Doughnut).quick_layouts().count(),
            0
        );
    }
}
