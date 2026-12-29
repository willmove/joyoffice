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
                let id = format!("chart-grid-{row}-{col}");
                let input = Input::new(&inputs[index])
                    .id(id.clone())
                    .accessibility_id(id)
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
    use crate::viewer::{Viewer, document_session::SharedDocument, ribbon_tabs::RibbonTab};
    use gpui_kit::{
        self as gpui, AppContext, Focusable, TestAppContext,
        base::Root,
        px, size,
        test::{TestQueryExt as _, TestWindowExt as _},
    };
    use joydeck_model::chart::ChartType;

    #[gpui::test]
    fn grid_and_notes_have_independent_keyboard_and_accessibility_focus(cx: &mut TestAppContext) {
        assert_eq!(exercise_grid(cx), Ok(()));
    }

    fn chart_window(
        cx: &mut TestAppContext,
    ) -> Result<(gpui::Entity<Viewer>, u64, &mut gpui::VisualTestContext), String> {
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::apply_theme(joyoffice_ui::ThemePreset::ClassicDark, None, cx);
            joyoffice_ui::apply_locale(UiLocale::ZhCn, cx);
            crate::viewer::bind(cx);
            cx.set_reduce_motion(true);
        });
        let mut editor = joydeck_shell::editor::Editor::new(std::env::temp_dir())?;
        let action = ContentAction::InsertChart {
            chart_type: ChartType::Column,
            title: None,
            series_names: vec!["A".into(), "B".into(), "C".into()],
        };
        editor.session.execute(Command::Content { action })?;
        let revision = editor.session.revision();
        let selection = editor.session.selection().clone();
        let mut viewer = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let view = cx.new(|cx| {
                let mut view = Viewer::new(true, window, cx);
                let document = SharedDocument::create(editor, None, cx);
                view.attach_document(document, Some(selection), false, cx);
                view.install_notes(window, cx);
                view.ribbon = RibbonTab::ChartDesign;
                view
            });
            viewer = Some(view.clone());
            Root::new(view, window, cx)
        });
        let view = viewer.ok_or("viewer missing")?;
        Ok((view, revision, cx))
    }

    #[gpui::test]
    fn quick_layout_uses_the_selected_chart(cx: &mut TestAppContext) {
        assert_eq!(exercise_layout(cx), Ok(()));
    }

    fn exercise_layout(cx: &mut TestAppContext) -> Result<(), String> {
        let (view, revision, cx) = chart_window(cx)?;
        cx.simulate_resize(size(px(930.), px(760.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("chart-layout", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.elements()
                    .iter()
                    .filter(|node| node
                        .author_id()
                        .is_some_and(|id| id.starts_with("chart-layout-option-")))
                    .count(),
                8
            );
            assert_eq!(
                w.find(("chart-layout-option", 2usize)).label(),
                Some("布局 2 · 标题 · 顶部图例 · 数据值")
            );
            w.click(("chart-layout-option", 2usize), cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find(("chart-layout-option", 2usize)).is_none());
            let viewer = view.read(cx);
            assert_eq!(viewer.editor.as_ref().map(|e|e.session.revision()), Some(revision+1));
            let slide = viewer.current_slide().ok_or("slide missing")?;
            assert!(slide.shapes.iter().any(|s| matches!(&s.kind,
                joydeck_model::ShapeKind::Chart(c) if c.data_labels && c.y_hidden && c.legend.as_deref() == Some("t"))));
            Ok(())
        })
    }

    #[gpui::test]
    fn chart_gallery_and_transition_sound_share_one_edit_session(cx: &mut TestAppContext) {
        assert_eq!(exercise_ribbon(cx), Ok(()));
    }

    fn exercise_ribbon(cx: &mut TestAppContext) -> Result<(), String> {
        let (view, _, cx) = chart_window(cx)?;
        cx.simulate_resize(size(px(1330.), px(850.)));
        let click = |cx: &mut gpui::VisualTestContext, id: &'static str| {
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click(id, cx);
            });
            cx.run_until_parked();
        };
        click(cx, "chart-styles");
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(
                w.elements()
                    .iter()
                    .filter(|node| node
                        .author_id()
                        .is_some_and(|id| id.starts_with("chart-style-option-")))
                    .count(),
                48
            );
        });
        cx.update(|w, cx| w.click(("chart-style-option", 42usize), cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let slide = view.read(cx).current_slide().ok_or("slide missing")?;
            assert!(
                slide
                    .shapes
                    .iter()
                    .any(|s| matches!(&s.kind,joydeck_model::ShapeKind::Chart(c) if c.style==42))
            );
            Ok::<_, String>(())
        })?;
        click(cx, "tab-transitions");
        click(cx, "trans-sound");
        click(cx, "trans.sound_pick");
        let tone = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/joydeck/media/original-tone.wav");
        cx.simulate_path_prompt_response(|_| Some(vec![tone]));
        cx.run_until_parked();
        click(cx, "trans-sound-loop");
        cx.update(|_, cx| {
            assert!(
                view.read(cx)
                    .current_slide()
                    .and_then(|s| s.transition.as_ref())
                    .is_some_and(|t| t.sound.is_some() && t.sound_loop && !t.stop_sound)
            );
        });
        click(cx, "trans-sound");
        click(cx, "trans.sound_stop");
        cx.update(|_, cx| {
            assert!(
                view.read(cx)
                    .current_slide()
                    .and_then(|s| s.transition.as_ref())
                    .is_some_and(|t| t.sound.is_none() && !t.sound_loop && t.stop_sound)
            );
        });
        click(cx, "trans-sound");
        click(cx, "trans.sound_none");
        cx.update(|_, cx| {
            assert!(
                view.read(cx)
                    .current_slide()
                    .is_some_and(|s| s.transition.is_none())
            );
        });
        Ok(())
    }

    #[gpui::test]
    fn insert_media_ribbon_uses_local_file_prompts(cx: &mut TestAppContext) {
        assert_eq!(exercise_insert(cx), Ok(()));
    }

    fn exercise_insert(cx: &mut TestAppContext) -> Result<(), String> {
        let (view, revision, cx) = chart_window(cx)?;
        cx.simulate_resize(size(px(1680.), px(900.)));
        let click = |cx: &mut gpui::VisualTestContext, id: &'static str| {
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click(id, cx)
            });
            cx.run_until_parked();
        };
        click(cx, "tab-insert");
        click(cx, "insert-video");
        cx.simulate_path_prompt_response(|_| None);
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).editor.as_ref().map(|e| e.session.revision()),
                Some(revision)
            );
        });
        let media = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tests/fixtures/joydeck/media");
        let mut insert = |id: &'static str, name: &str, video: bool| {
            if cx.update(|_, cx| view.read(cx).ribbon != RibbonTab::Insert) {
                click(cx, "tab-insert");
            }
            click(cx, id);
            cx.simulate_path_prompt_response(|_| Some(vec![media.join(name)]));
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                let s = view.read(cx);
                assert!(
                    s.current_slide()
                        .is_some_and(|slide| slide.shapes.iter().any(|shape| {
                            matches!(&shape.kind, joydeck_model::ShapeKind::Media(clip)
                            if clip.video == video && clip.poster.is_some())
                        })),
                    "{id}: {}",
                    s.message
                );
            });
        };
        insert("insert-audio", "original-tone.wav", false);
        #[cfg(windows)]
        insert("insert-video", "original-h264-aac.mp4", true);
        Ok(())
    }

    fn exercise_grid(cx: &mut TestAppContext) -> Result<(), String> {
        let (view, revision, cx) = chart_window(cx)?;
        cx.simulate_resize(size(px(930.), px(760.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            view.update(cx, |s, cx| s.edit_notes(w, cx));
            w.render_frame(cx);
            assert!(
                view.read(cx)
                    .notes_input
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(w)
            );
            w.click("chart-data", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let assert_focus = |w: &gpui::Window, id: &'static str| {
                let cell = w.find(id);
                assert_eq!(cell.author_id(), Some(id));
                assert_eq!(cell.focused(), Some(true));
                assert_eq!(cell.role(), Some(gpui::Role::TextInput));
                let nodes = w.elements();
                let editors: Vec<_> = nodes
                    .iter()
                    .filter(|node| {
                        node.author_id().is_some_and(|name| {
                            name == "speaker-notes" || name.starts_with("chart-grid-")
                        })
                    })
                    .collect();
                assert_eq!(editors.len(), 20);
                let ids: std::collections::BTreeSet<_> =
                    editors.iter().filter_map(|e| e.author_id()).collect();
                assert!(ids.contains("speaker-notes"));
                assert_eq!(ids.len(), editors.len());
                let focused: Vec<_> = editors
                    .iter()
                    .filter(|e| e.focused() == Some(true))
                    .filter_map(|e| e.author_id())
                    .collect();
                assert_eq!(focused, [id]);
            };
            assert_focus(w, "chart-grid-0-1");
            w.click("chart-grid-2-1", cx);
            assert_focus(w, "chart-grid-2-1");
            w.press("tab", cx);
            assert_focus(w, "chart-grid-2-2");
            assert_eq!(w.find("chart-grid-2-2").value(), Some("4.1"));
            w.press("shift-tab", cx);
            assert_focus(w, "chart-grid-2-1");
            assert_eq!(w.find("chart-grid-2-1").label(), Some("类别 2，系列 1"));
            w.input("9", cx);
            assert!(
                w.find("chart-grid-2-1")
                    .value()
                    .is_some_and(|s| s.contains('9'))
            );
            assert!(
                !view
                    .read(cx)
                    .notes_input
                    .read(cx)
                    .focus_handle(cx)
                    .is_focused(w)
            );
            w.press("escape", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("chart-grid-2-1").is_none());
            let trigger = w.find("chart-data");
            assert_eq!(trigger.focused(), Some(true));
            assert_eq!(trigger.author_id(), Some("chart-data"));
            assert_eq!(trigger.label(), Some("编辑数据"));
            assert_eq!(trigger.description(), Some("修改系列名、类别和数值。"));
            let viewer = view.read(cx);
            assert_eq!(viewer.notes_input.read(cx).value().as_ref(), "");
            assert_eq!(
                viewer
                    .editor
                    .as_ref()
                    .map(|editor| editor.session.revision()),
                Some(revision)
            );
            w.click("chart-data", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("chart-grid-0-1").focused(), Some(true));
            assert_eq!(w.find("chart-grid-2-1").value(), Some("2.8"));
            w.click("apply-content", cx);
            w.render_frame(cx);
            assert!(w.try_find("chart-grid-0-1").is_none());
            assert_eq!(w.find("chart-data").focused(), Some(true));
        });
        Ok(())
    }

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
