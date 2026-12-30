//! Family-specific gallery. Keep the Office numbers even when a choice
//! requiring per-point labels or an extra axis isn't available.
use super::*;
use joydeck_engine::ContentAction;
use joydeck_model::{ShapeKind, chart::QuickLayout};

fn details(locale: UiLocale, layout: QuickLayout) -> (String, String) {
    let mut first = vec![t(
        locale,
        if layout.title {
            "chart.layout_title"
        } else {
            "chart.layout_no_title"
        },
    )];
    if let Some(pos) = layout.legend {
        first.push(t(
            locale,
            match pos {
                "b" => "chart.layout_legend_bottom",
                "t" => "chart.layout_legend_top",
                _ => "chart.layout_legend_right",
            },
        ));
    }
    let second = [
        (layout.categories, "chart.layout_category"),
        (layout.values, "chart.layout_values"),
        (layout.percent, "chart.layout_percent"),
        (layout.axis_titles.0, "chart.layout_axes"),
        (
            !layout.axis_titles.0 && layout.axis_titles.1,
            "chart.layout_value_axis",
        ),
        (
            layout.gridlines && !layout.minor_gridlines && !layout.data_table,
            "chart.layout_grid",
        ),
        (layout.minor_gridlines, "chart.layout_minor"),
        (layout.data_table, "chart.layout_table"),
    ]
    .into_iter()
    .filter(|(visible, _)| *visible)
    .map(|(_, key)| t(locale, key))
    .collect::<Vec<_>>();
    (first.join(" · "), second.join(" · "))
}

fn preview(kind: ChartType, layout: QuickLayout) -> Div {
    let icon = match kind {
        ChartType::Pie => I::ChartPie,
        ChartType::Column => I::ChartColumn,
        _ => I::ChartLine,
    };
    let line = |width| div().h(px(2.)).w(px(width)).bg(rgb(0x8591a5));
    let key = || {
        row()
            .gap(px(2.))
            .children([0x4472c4, 0xed7d31, 0x70ad47].map(|c| div().size(px(4.)).bg(rgb(c))))
    };
    let plot = row()
        .gap(px(3.))
        .items_center()
        .when(layout.axis_titles.1, |p| {
            p.child(div().h(px(15.)).w(px(2.)).bg(rgb(0x8591a5)))
        })
        .child(Icon::new(icon).size(px(24.)).text_color(rgb(BLUE)))
        .when(layout.legend == Some("r"), |p| {
            p.child(col().gap_1().child(line(7.)).child(line(7.)))
        });
    col()
        .items_center()
        .justify_center()
        .gap(px(2.))
        .w(px(53.))
        .h(px(49.))
        .bg(rgb(0xffffff))
        .border_1()
        .border_color(rgb(0xcbd5e1))
        .when(layout.title, |p| p.child(line(21.)))
        .when(layout.legend == Some("t"), |p| p.child(key()))
        .child(plot)
        .when(layout.axis_titles.0, |p| p.child(line(14.)))
        .when(layout.data_table, |p| p.child(line(34.)).child(line(34.)))
        .when(layout.legend == Some("b"), |p| p.child(key()))
}

fn tile(locale: UiLocale, kind: ChartType, layout: QuickLayout, selected: bool) -> Button {
    let title = tf(
        locale,
        "chart.layout",
        &[("num", &layout.number.to_string())],
    );
    let (first, second) = details(locale, layout);
    let name = format!("{title} · {first} · {second}")
        .trim_end_matches(" · ")
        .to_owned();
    Button::new(("chart-layout-option", layout.number as usize))
        .ghost()
        .selected(selected)
        .accessibility_id(format!("chart-layout-option-{}", layout.number))
        .accessibility_label(name.clone())
        .tooltip(name)
        .w(px(234.))
        .h(px(66.))
        .p_0()
        .child(
            row()
                .items_center()
                .gap_2()
                .child(preview(kind, layout))
                .child(
                    col()
                        .w(px(158.))
                        .items_start()
                        .text_size(px(11.))
                        .line_height(px(15.))
                        .child(div().text_size(px(13.)).child(title))
                        .child(first)
                        .when(!second.is_empty(), |c| c.child(second)),
                ),
        )
}

impl Viewer {
    pub(super) fn chart_layout_gallery(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let locale = self.locale;
        let selected = self.editor.as_ref().and_then(|editor| {
            let [id] = editor.session.selection().shapes.as_slice() else {
                return None;
            };
            let shape = self.current_slide()?.shape(*id)?;
            let ShapeKind::Chart(chart) = &shape.kind else {
                return None;
            };
            (!shape.locked).then_some(chart)
        });
        let kind = selected.map_or(ChartType::Column, |c| c.kind);
        let choices: Vec<_> = selected
            .into_iter()
            .flat_map(|chart| {
                chart
                    .quick_layouts()
                    .map(|layout| (layout, layout.matches(chart)))
            })
            .collect();
        let disabled = choices.is_empty() || self.loading || self.composing();
        let view = cx.entity().downgrade();
        Popover::new("chart-layout-menu")
            .trigger(
                tool(
                    "chart-layout",
                    I::PanelsTopLeft,
                    self.t("chart.quick_layout"),
                    BLUE,
                )
                .dropdown_caret(true)
                .accessibility_id("chart-layout")
                .disabled(disabled)
                .when(disabled, |b| {
                    b.tooltip(t(locale, "chart.layout_unavailable"))
                }),
            )
            .content(move |_, _, cx| {
                let popup = cx.entity().downgrade();
                let mut grid = col().gap_1();
                for pair in choices.chunks(2) {
                    let mut line = row().gap_1();
                    for &(layout, active) in pair {
                        let popup = popup.clone();
                        let view = view.clone();
                        line = line.child(tile(locale, kind, layout, active).on_click(
                            move |_, w, cx| {
                                let _ = popup.update(cx, |p, cx| p.dismiss(w, cx));
                                let _ = view.update(cx, |s, cx| {
                                    s.choose_chart_layout(layout.number, w, cx)
                                });
                            },
                        ));
                    }
                    grid = grid.child(line);
                }
                grid
            })
    }

    fn choose_chart_layout(&mut self, layout: u8, w: &mut Window, cx: &mut Context<Self>) {
        self.dispatch(
            Command::Content {
                action: ContentAction::ChartQuickLayout {
                    layout,
                    title: Some(self.t("form.chart_title").to_owned()),
                    axis_title: Some(self.t("chart.axis_title").to_owned()),
                },
            },
            w,
            cx,
        );
        self.focus.focus(w, cx);
    }
}
