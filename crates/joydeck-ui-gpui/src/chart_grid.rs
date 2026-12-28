//! Small category charts use a worksheet-shaped editor. The corner is a caption,
//! so the first input is the first series name (B1).
use super::*;
use joydeck_model::Chart;

#[derive(Clone, Copy)]
pub(super) struct Grid {
    rows: usize,
    cols: usize,
}

impl Grid {
    pub(super) fn new(chart: &Chart) -> Option<Self> {
        ContentAction::chart_grid_editable(chart).then_some(Self {
            rows: chart.categories.len(),
            cols: chart.series.len(),
        })
    }

    pub(super) fn fields(
        self,
        locale: UiLocale,
        chart: &Chart,
    ) -> (String, Vec<(&'static str, String)>) {
        let title = tf(
            locale,
            "form.chart_data_title",
            &[
                ("series", &self.cols.to_string()),
                ("cats", &self.rows.to_string()),
            ],
        );
        let mut fields = Vec::new();
        for series in &chart.series {
            fields.push(("series", series.name.clone()));
        }
        for (row, category) in chart.categories.iter().enumerate() {
            fields.push(("category", category.clone()));
            for series in &chart.series {
                fields.push((
                    "value",
                    series.values[row]
                        .map(|v| v.to_string())
                        .unwrap_or_default(),
                ));
            }
        }
        (title, fields)
    }

    fn label(locale: UiLocale, row: usize, col: usize) -> String {
        if row == 0 {
            tf(locale, "chart.series_name", &[("num", &col.to_string())])
        } else if col == 0 {
            tf(locale, "chart.grid_row", &[("row", &row.to_string())])
        } else {
            tf(
                locale,
                "chart.grid_cell",
                &[("row", &row.to_string()), ("col", &col.to_string())],
            )
        }
    }

    pub(super) fn render(self, locale: UiLocale, inputs: &[Entity<InputState>]) -> Div {
        let mut grid = div().flex().flex_col().gap_1().flex_shrink_0();
        for row in 0..=self.rows {
            let mut line = div().w_full().flex().gap_1().items_center();
            for col in 0..=self.cols {
                let cell = div().min_w_0().flex_1();
                if row == 0 && col == 0 {
                    line = line.child(cell.text_sm().child(t(locale, "chart.grid_category")));
                    continue;
                }
                let index = row * (self.cols + 1) + col - 1;
                let input = Input::new(&inputs[index])
                    .accessibility_id(format!("chart-grid-{row}-{col}"))
                    .aria_label(Self::label(locale, row, col));
                line = line.child(cell.child(input));
            }
            grid = grid.child(line);
        }
        grid
    }

    pub(super) fn parse(self, locale: UiLocale, values: &[String]) -> Result<Command, String> {
        if values.len() != self.cols + self.rows * (self.cols + 1) {
            return Err(t(locale, "dialog.doc_changed").into());
        }
        let mut series_names = Vec::new();
        let mut categories = Vec::new();
        let mut rows: Vec<Vec<f64>> = vec![Vec::new(); self.rows];
        for (index, value) in values.iter().enumerate() {
            let row = (index + 1) / (self.cols + 1);
            let col = (index + 1) % (self.cols + 1);
            let invalid = |key| tf(locale, key, &[("cell", &Self::label(locale, row, col))]);
            if row == 0 || col == 0 {
                if value.trim().is_empty()
                    || value.len() > 4096
                    || value.chars().any(char::is_control)
                {
                    return Err(invalid("chart.grid_err_label"));
                }
                if row == 0 {
                    series_names.push(value.clone());
                } else {
                    categories.push(value.clone());
                }
            } else {
                let n = value
                    .trim()
                    .parse::<f64>()
                    .ok()
                    .filter(|n| n.is_finite() && n.abs() <= 1e12)
                    .ok_or_else(|| invalid("chart.grid_err_number"))?;
                rows[row - 1].push(n);
            }
        }
        Ok(Command::Content {
            action: ContentAction::ChartData {
                categories,
                series_names,
                rows,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Chart, Command, ContentAction, Grid, UiLocale};
    use joydeck_model::chart::ChartType;

    #[test]
    fn row_major_fields_keep_labels_distinct_and_point_to_the_bad_cell() -> Result<(), String> {
        let chart = Chart::sample(ChartType::Column);
        let grid = Grid::new(&chart).ok_or("expected a dense grid")?;
        let locale = UiLocale::ZhCn;
        let (_, fields) = grid.fields(locale, &chart);
        let mut values: Vec<_> = fields.into_iter().map(|(_, value)| value).collect();
        assert_eq!(values.len(), 19);
        values[1] = "成本".into();
        values[7] = "夏".into();
        values[9] = "18.5".into();
        let Command::Content {
            action:
                ContentAction::ChartData {
                    categories,
                    series_names,
                    rows,
                },
        } = grid.parse(locale, &values)?
        else {
            return Err("expected a grid command".into());
        };
        assert_eq!(categories[1], "夏");
        assert_eq!(series_names[1], "成本");
        assert_eq!(rows[1], [2.8, 18.5, 2.4]);
        for invalid in ["", "NaN", "inf", "1e13", "bad"] {
            values[9] = invalid.into();
            assert!(
                grid.parse(locale, &values)
                    .is_err_and(|e| e.contains("类别 2，系列 2"))
            );
        }
        values[1] = " ".into();
        assert!(
            grid.parse(UiLocale::En, &values)
                .is_err_and(|e| e.contains("Series 2"))
        );
        Ok(())
    }

    #[test]
    fn sparse_large_and_date_charts_stay_on_the_single_cell_form() {
        let mut chart = Chart::sample(ChartType::Pie);
        assert!(Grid::new(&chart).is_some());
        chart.date_categories = true;
        assert!(Grid::new(&chart).is_none());
        chart.date_categories = false;
        chart.series[0].values[0] = None;
        assert!(Grid::new(&chart).is_none());
        chart.series[0].values = vec![Some(0.); 9];
        chart.categories = vec!["X".into(); 9];
        assert!(Grid::new(&chart).is_none());
    }
}
