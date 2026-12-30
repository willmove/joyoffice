//! A short list on the ribbon and the full classic and modern galleries.
use super::*;
use joydeck_engine::ContentAction;
use joydeck_model::chart::ModernChartStyle;
use joydeck_model::{ColorScheme, Rgba as ChartColor, ShapeKind, resolve::Ctx};
use joydeck_render::ClassicChartStyle;

struct Gallery {
    locale: UiLocale,
    scheme: ColorScheme,
    current: u32,
    modern: Option<ModernChartStyle>,
    styles: &'static [u32],
    disabled: bool,
}

fn label(locale: UiLocale, number: u32) -> String {
    let effect = match number {
        1..=8 => "chart.style_flat",
        9..=16 => "chart.style_outline",
        17..=24 => "chart.style_gradient",
        25..=32 => "chart.style_shadow",
        33..=40 => "chart.style_frame",
        _ => "chart.style_dark",
    };
    let palette = match (number - 1) % 8 {
        0 => t(locale, "chart.style_gray").to_owned(),
        1 => t(locale, "chart.style_color").to_owned(),
        slot => tf(
            locale,
            "chart.style_accent",
            &[("num", &(slot - 1).to_string())],
        ),
    };
    tf(
        locale,
        "chart.style_description",
        &[
            ("num", &number.to_string()),
            ("effect", t(locale, effect)),
            ("palette", &palette),
        ],
    )
}

fn swatch(c: ChartColor) -> gpui::Rgba {
    rgb(u32::from_be_bytes([0, c.r, c.g, c.b]))
}

impl Gallery {
    fn modern_tile(&self, design: ModernChartStyle) -> Button {
        let number = design.style.to_string();
        let palette = design.color.to_string();
        let label = tf(
            self.locale,
            "chart.modern_description",
            &[("num", &number), ("palette", &palette)],
        );
        let id = format!("chart-modern-{}-{}", design.style, design.color);
        let mut bars = row().items_end().justify_center().gap(px(3.)).h(px(21.));
        for (i, h) in [12., 19., 9.].into_iter().enumerate() {
            let color = design.series(i).resolve(&self.scheme, None);
            bars = bars.child(div().w(px(9.)).h(px(h)).bg(swatch(color)));
        }
        Button::new(SharedString::from(id.clone()))
            .ghost()
            .w(px(73.))
            .h(px(52.))
            .p_0()
            .selected(self.modern == Some(design))
            .disabled(self.disabled)
            .accessibility_id(id)
            .accessibility_label(label.clone())
            .tooltip(label)
            .child(
                col().gap(px(2.)).items_center().child(bars).child(
                    div()
                        .text_size(px(11.))
                        .line_height(px(14.))
                        .when(design.style == 202, |d| d.font_weight(FontWeight::BOLD))
                        .child(format!("{number} · {palette}")),
                ),
            )
    }

    fn tile(&self, number: u32, expanded: bool) -> Button {
        let style = ClassicChartStyle::new(number);
        let label = label(self.locale, number);
        let base = style
            .background()
            .unwrap_or_else(|| self.scheme.get(joydeck_model::SchemeSlot::Bg1));
        let plot = style.plot().unwrap_or(base);
        let id = if expanded {
            "chart-style-option"
        } else {
            "chart-style"
        };
        let mut bars = div()
            .flex()
            .items_end()
            .justify_center()
            .bg(swatch(plot))
            .size_full()
            .gap(px(3.));
        for (index, height) in [12., 19., 8.].into_iter().enumerate() {
            let color = style.series(&self.scheme, index);
            let bar = div()
                .w(px(8.))
                .h(px(height))
                .bg(swatch(color))
                .when_some(style.gradient(color), |b, [top, bottom]| {
                    b.bg(gpui::linear_gradient(
                        180.,
                        gpui::linear_color_stop(swatch(top), 0.),
                        gpui::linear_color_stop(swatch(bottom), 1.),
                    ))
                })
                .when_some(style.edge(color), |b, edge| {
                    b.border_1().border_color(swatch(edge))
                })
                .when(style.shadow(), |b| b.shadow_sm());
            bars = bars.child(bar);
        }
        Button::new((id, number as usize))
            .ghost()
            .w(px(56.))
            .h(px(50.))
            .p_0()
            .selected(self.current == number)
            .disabled(self.disabled)
            .accessibility_id(format!("{id}-{number}"))
            .accessibility_label(label.clone())
            .tooltip(if self.disabled {
                t(self.locale, "chart.style_unavailable").to_owned()
            } else {
                label
            })
            .child(
                col()
                    .items_center()
                    .gap(px(1.))
                    .child(
                        div()
                            .w(px(46.))
                            .h(px(28.))
                            .p(px(3.))
                            .bg(swatch(base))
                            .border_1()
                            .border_color(rgb(0x888888).opacity(0.45))
                            .child(bars),
                    )
                    .child(div().text_size(px(10.)).line_height(px(12.)).child(tf(
                        self.locale,
                        "chart.style",
                        &[("num", &number.to_string())],
                    ))),
            )
    }
}

impl Viewer {
    #[inline(never)]
    pub(super) fn chart_style_gallery(&self, cx: &mut Context<Self>) -> Div {
        let selected = self.editor.as_ref().and_then(|editor| {
            let [id] = editor.session.selection().shapes.as_slice() else {
                return None;
            };
            let shape = self.current_slide()?.shape(*id)?;
            let ShapeKind::Chart(chart) = &shape.kind else {
                return None;
            };
            Some((
                if chart.design.modern().is_some() {
                    0
                } else {
                    chart.style
                },
                chart.design.modern(),
                ContentAction::modern_chart_styles(chart),
                !shape.locked && ContentAction::chart_style_editable(chart),
            ))
        });
        let (current, modern, styles, editable) = selected.unwrap_or((0, None, &[], false));
        let scheme = self
            .editor
            .as_ref()
            .and_then(|editor| {
                let model = editor.session.model();
                Some(Ctx::for_slide(model, model.slide_at(self.page)?)?.scheme)
            })
            .unwrap_or_else(|| joydeck_model::theme::Theme::default().colors);
        let gallery = Gallery {
            scheme,
            current,
            modern,
            styles,
            locale: self.locale,
            disabled: !editable || self.loading || self.composing(),
        };
        let mut tiles = super::gallery(self.palette());
        let middle = if matches!(current, 1..=48) && !matches!(current, 2 | 42) {
            current
        } else {
            3
        };
        for number in [2, middle, 42] {
            tiles = tiles.child(
                gallery
                    .tile(number, false)
                    .on_click(cx.listener(move |s, _, w, cx| s.choose_chart_style(number, w, cx))),
            );
        }
        let view = cx.entity().downgrade();
        let all = Popover::new("chart-styles-menu")
            .trigger(
                tool(
                    "chart-styles",
                    I::LayoutGrid,
                    self.t("chart.all_styles"),
                    BLUE,
                )
                .accessibility_id("chart-styles")
                .dropdown_caret(true)
                .disabled(gallery.disabled),
            )
            .content(move |_, _, cx| {
                let popup = cx.entity().downgrade();
                let mut grid = col().gap_1();
                if !gallery.styles.is_empty() {
                    let mut modern = row().gap_1();
                    for &style in gallery.styles {
                        for color in ModernChartStyle::PALETTES {
                            let design = ModernChartStyle {
                                style,
                                color,
                                compact: gallery.modern.is_some_and(|s| s.compact),
                            };
                            let popup = popup.clone();
                            let view = view.clone();
                            modern = modern.child(gallery.modern_tile(design).on_click(
                                move |_, w, cx| {
                                    let _ = popup.update(cx, |p, cx| p.dismiss(w, cx));
                                    let _ = view.update(cx, |s, cx| {
                                        s.dispatch(
                                            Command::Content {
                                                action: ContentAction::ModernChartStyle {
                                                    style,
                                                    color,
                                                },
                                            },
                                            w,
                                            cx,
                                        );
                                        s.focus.focus(w, cx);
                                    });
                                },
                            ));
                        }
                    }
                    grid = grid
                        .child(
                            div()
                                .text_size(px(12.))
                                .child(t(gallery.locale, "chart.modern")),
                        )
                        .child(modern)
                        .child(
                            div()
                                .text_size(px(12.))
                                .child(t(gallery.locale, "chart.classic")),
                        );
                }
                for row_index in 0..6 {
                    let mut line = row().gap_1();
                    for column in 1..=8 {
                        let number = row_index * 8 + column;
                        let popup = popup.clone();
                        let view = view.clone();
                        line = line.child(gallery.tile(number, true).on_click(move |_, w, cx| {
                            let _ = popup.update(cx, |p, cx| p.dismiss(w, cx));
                            let _ = view.update(cx, |s, cx| s.choose_chart_style(number, w, cx));
                        }));
                    }
                    grid = grid.child(line);
                }
                grid
            });
        row().child(tiles).child(all)
    }

    fn choose_chart_style(&mut self, style: u32, w: &mut Window, cx: &mut Context<Self>) {
        self.dispatch(
            Command::Content {
                action: ContentAction::ChartStyle { style },
            },
            w,
            cx,
        );
        self.focus.focus(w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{UiLocale, label};

    #[test]
    fn chart_style_accessibility_labels_name_the_effect_and_accent() {
        assert_eq!(label(UiLocale::ZhCn, 42), "图表样式 42，深色背景，彩色");
        assert_eq!(
            label(UiLocale::En, 19),
            "Chart style 19, Gradient, Accent 1"
        );
        assert_eq!(label(UiLocale::ZhCn, 1), "图表样式 1，纯色，灰度");
    }
}
