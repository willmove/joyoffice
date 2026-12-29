//! DrawingML has no layout-number field. Compare the chart elements instead.
//! These presets follow PowerPoint ApplyLayout for the current 2D chart family.

use super::{Chart, ChartType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuickLayout {
    pub number: u8,
    pub title: bool,
    pub legend: Option<&'static str>,
    pub values: bool,
    pub categories: bool,
    pub percent: bool,
    pub gridlines: bool,
    pub minor_gridlines: bool,
    pub hide_value_axis: bool,
    pub axis_titles: (bool, bool),
    pub data_table: bool,
}

const fn base(number: u8, legend: Option<&'static str>) -> QuickLayout {
    QuickLayout {
        number,
        title: true,
        legend,
        values: false,
        categories: false,
        percent: false,
        gridlines: false,
        minor_gridlines: false,
        hide_value_axis: false,
        axis_titles: (false, false),
        data_table: false,
    }
}

const VALUES: QuickLayout = QuickLayout {
    values: true,
    hide_value_axis: true,
    ..base(2, Some("t"))
};
const STANDARD: QuickLayout = QuickLayout {
    gridlines: true,
    ..base(3, Some("b"))
};
const TABLE: QuickLayout = QuickLayout {
    gridlines: true,
    axis_titles: (false, true),
    data_table: true,
    ..base(5, None)
};
const AXES: QuickLayout = QuickLayout {
    gridlines: true,
    axis_titles: (true, true),
    ..base(9, Some("r"))
};

const COLUMN: &[QuickLayout] = &[
    QuickLayout {
        gridlines: true,
        ..base(1, Some("r"))
    },
    VALUES,
    STANDARD,
    QuickLayout {
        title: false,
        values: true,
        ..base(4, Some("b"))
    },
    TABLE,
    QuickLayout {
        number: 7,
        title: false,
        minor_gridlines: true,
        ..AXES
    },
    QuickLayout {
        axis_titles: (true, true),
        ..base(8, None)
    },
    AXES,
];
const LINE: &[QuickLayout] = &[
    QuickLayout {
        gridlines: true,
        axis_titles: (false, true),
        ..base(1, Some("r"))
    },
    VALUES,
    STANDARD,
    QuickLayout {
        title: false,
        ..base(4, Some("b"))
    },
    TABLE,
    QuickLayout {
        number: 7,
        title: false,
        ..AXES
    },
    QuickLayout {
        gridlines: true,
        values: true,
        ..base(9, Some("r"))
    },
    QuickLayout { number: 10, ..AXES },
];
const PIE: &[QuickLayout] = &[
    QuickLayout {
        categories: true,
        percent: true,
        ..base(1, None)
    },
    QuickLayout {
        percent: true,
        ..base(2, Some("t"))
    },
    QuickLayout {
        title: false,
        ..base(3, Some("b"))
    },
    QuickLayout {
        title: false,
        categories: true,
        values: true,
        ..base(4, None)
    },
    QuickLayout {
        categories: true,
        ..base(5, None)
    },
    QuickLayout {
        percent: true,
        ..base(6, Some("r"))
    },
    QuickLayout {
        title: false,
        ..base(7, Some("r"))
    },
];

impl QuickLayout {
    pub fn matches(self, c: &Chart) -> bool {
        c.title.is_some() == self.title
            && c.legend.as_deref() == self.legend
            && !c.legend_overlay
            && c.series.iter().all(|s| {
                c.series_data_labels(s) == self.values
                    && c.series_data_label_percent(s) == self.percent
            })
            && c.category_labels == self.categories
            && c.data_table == self.data_table
            && (c.kind == ChartType::Pie
                || (c.gridlines == self.gridlines
                    && c.minor_gridlines == self.minor_gridlines
                    && c.y_hidden == self.hide_value_axis
                    && (c.axis_titles.0.is_some(), c.axis_titles.1.is_some()) == self.axis_titles))
    }
}

impl Chart {
    /// Available layout choices, including their public Office numbering.
    pub fn quick_layouts(&self) -> impl Iterator<Item = QuickLayout> + '_ {
        let layouts = match self.kind {
            _ if self.quick_layout_locked
                || self.series.is_empty()
                || self.series.len() > 64
                || self.categories.is_empty()
                || self.categories.len() > 4096
                || self.series.len().saturating_mul(self.categories.len()) > 65_536
                || self.date_categories
                || !self.category_levels.is_empty()
                || self
                    .series
                    .iter()
                    .any(|s| s.secondary_axis || s.kind.is_some()) =>
            {
                &[][..]
            }
            ChartType::Column => COLUMN,
            ChartType::Line | ChartType::LineMarkers => LINE,
            ChartType::Pie => PIE,
            _ => &[],
        };
        layouts.iter().copied().filter(|layout| {
            !layout.data_table || (self.categories.len() <= 16 && self.series.len() <= 8)
        })
    }
}
