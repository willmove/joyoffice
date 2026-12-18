//! Contextual math tools use the same command path as keyboard input.
use super::{ribbon::Tool, *};
use joyoffice_ui::IconName as I;
use joyword_shell::equation::{STRUCTURES, SYMBOL_SETS};
use serde_json::json;

mod source;
pub(super) const TAB: usize = 17;

impl JoyWord {
    pub(super) fn editing_equation(&self) -> bool {
        self.canvas
            .reader
            .as_ref()
            .is_some_and(|r| r.engine().math.is_some())
    }

    pub(super) fn equation_key(
        &mut self,
        key: &str,
        mods: gpui::Modifiers,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let editing = self.editing_equation();
        if mods.alt && !mods.control && !mods.platform && key == "=" {
            if editing {
                self.latex_dialog(true, w, cx);
            } else {
                self.run_format("insert.equation", &json!({}), w, cx);
            }
            return true;
        }
        if !editing {
            return false;
        }
        let (id, args) = match key {
            "escape" => ("equation.exit", json!({})),
            "left" | "right" | "up" | "down" | "home" | "end" => {
                ("equation.move", json!({"dir":key}))
            }
            "tab" => (
                "equation.move",
                json!({"dir":if mods.shift {"prev"} else {"next"}}),
            ),
            "backspace" => ("equation.backspace", json!({})),
            "delete" => ("equation.delete", json!({})),
            "enter" => ("equation.enter", json!({})),
            _ => return false,
        };
        self.engine_command(id, &args, w, cx);
        true
    }

    fn math_button(
        &self,
        id: &'static str,
        tool: Tool,
        cmd: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        self.ribbon_tool(id, tool, self.format_ready(cmd), false)
            .on_click(cx.listener(move |v, _, w, cx| v.run_format(cmd, &json!({}), w, cx)))
    }

    pub(super) fn equation_ribbon(&self, cx: &Context<Self>) -> gpui::Div {
        let tr = |zh, en| self.shell.tr(zh, en);
        let p = self.palette();
        let tools = self.ribbon_group(
            "math-tools",
            tr("编辑", "Edit"),
            div()
                .flex()
                .gap_1()
                .items_center()
                .child(
                    self.ribbon_tool(
                        "math-source",
                        Tool::new("LaTeX 源码", "LaTeX", I::Pencil).width(76.),
                        self.format_ready("equation.set"),
                        false,
                    )
                    .on_click(cx.listener(|v, _, w, cx| v.latex_dialog(true, w, cx))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            self.math_button(
                                "math-display",
                                Tool::compact("行内 / 独立", "Inline / Display", I::Radical)
                                    .width(114.),
                                "equation.display",
                                cx,
                            ),
                        )
                        .child(self.math_button(
                            "math-number",
                            Tool::compact("公式编号", "Number", I::Sigma).width(114.),
                            "equation.number",
                            cx,
                        ))
                        .child(self.math_button(
                            "math-done",
                            Tool::compact("完成   Esc", "Done   Esc", I::Check).width(114.),
                            "equation.exit",
                            cx,
                        )),
                ),
        );
        let enabled = self.format_ready("equation.insertStructure");
        let mut structures = div().flex().items_center();
        for g in STRUCTURES {
            let (glyph, zh, en) = match g.id {
                "fraction" => ("½", "分式", "Fraction"),
                "script" => ("x²", "上下标", "Script"),
                "radical" => ("√x", "根式", "Radical"),
                "integral" => ("∫", "积分", "Integral"),
                "largeOperator" => ("∑", "大型运算符", "Large Op."),
                "bracket" => ("(x)", "括号", "Bracket"),
                "function" => ("sin", "函数", "Function"),
                "accent" => ("â", "重音", "Accent"),
                "limitLog" => ("lim", "极限与对数", "Limit / Log"),
                "operator" => ("≔", "运算符", "Operator"),
                "matrix" => ("[⋯]", "矩阵", "Matrix"),
                _ => continue,
            };
            let caption = tr(zh, en);
            let trigger = Button::new((g.id, 0usize))
                .ghost()
                .p_0()
                .h(px(70.))
                .w(px(if caption.chars().count() > 4 {
                    70.
                } else {
                    54.
                }))
                .accessibility_label(caption)
                .tooltip(caption)
                .disabled(!enabled)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(1.))
                        .child(
                            div()
                                .text_size(px(23.))
                                .line_height(px(29.))
                                .text_color(rgb(p.accent))
                                .child(glyph),
                        )
                        .child(div().text_size(px(12.)).child(caption))
                        .child(gpui::component::Icon::new(I::ChevronDown).size(px(10.))),
                );
            let choices = g
                .sections
                .iter()
                .flat_map(|(_, templates)| *templates)
                .map(|t| {
                    (
                        tr(template_label(t.id).unwrap_or(t.label), t.label).to_owned(),
                        json!({"id":t.id}),
                    )
                })
                .collect();
            structures = structures.child(self.format_choices(
                g.id,
                trigger,
                "equation.insertStructure",
                choices,
                cx,
            ));
        }
        let symbols = div().flex().flex_col().gap(px(2.)).children(
            [
                ("math-basic", "常用符号", "Basic Math", 0),
                ("math-greek", "希腊字母", "Greek", 1),
                ("math-ops", "运算符号", "Operators", 3),
            ]
            .into_iter()
            .map(|(id, zh, en, index)| {
                let trigger = self.ribbon_tool(
                    (id, 0usize),
                    Tool::compact(zh, en, I::Omega).width(108.),
                    self.format_ready("equation.insertSymbol"),
                    true,
                );
                self.format_choices(
                    id,
                    trigger,
                    "equation.insertSymbol",
                    SYMBOL_SETS[index]
                        .1
                        .chars()
                        .map(|c| (c.to_string(), json!({"char":c})))
                        .collect(),
                    cx,
                )
            }),
        );
        div()
            .flex()
            .items_center()
            .child(tools)
            .child(self.ribbon_group("math-structures", tr("结构", "Structures"), structures))
            .child(self.ribbon_group("math-symbols", tr("符号", "Symbols"), symbols))
    }
}

mod labels;
use labels::template_label;

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use gpui::component::WindowExt;
    use std::sync::atomic::AtomicBool;
    #[gpui::test]
    fn equation_shortcuts_tab_and_latex_focus(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(bind_document_keys);
        let mut editor = None;
        let (_, cx) = cx.add_window_view(|w, cx| {
            let view = cx.new(|cx| JoyWord::new(w, cx));
            editor = Some(view.clone());
            gpui::base::Root::new(view, w, cx)
        });
        let view = editor.unwrap();
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                let r = joyword_shell::reader::Reader::blank(&AtomicBool::new(false)).unwrap();
                let id = r.engine().document_id();
                v.canvas.reader = Some(r);
                v.install_input(id, cx);
                w.focus(&v.focus, cx);
            });
            w.draw(cx).clear(cx);
        });
        cx.simulate_keystrokes("alt-=");
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                assert_eq!(v.tab, TAB);
                assert!(v.editing_equation());
                v.try_edit(
                    "equation.insertStructure",
                    &json!({"id":"frac.stacked"}),
                    w,
                    cx,
                )
                .unwrap();
            })
        });
        cx.simulate_keystrokes("a tab b");
        let before = view.update(cx, |v, _| {
            let r = v.canvas.reader.as_mut().unwrap();
            assert_eq!(
                r.execute("equation.get", &json!({})).unwrap()["latex"],
                r"\frac{a}{b}"
            );
            r.engine().rev()
        });
        cx.simulate_keystrokes("alt-=");
        cx.update(|w, cx| {
            w.draw(cx).clear(cx);
            assert!(w.has_active_dialog(cx));
        });
        cx.simulate_keystrokes("secondary-a x");
        view.read_with(cx, |v, _| {
            assert_eq!(v.canvas.reader.as_ref().unwrap().engine().rev(), before)
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let apply = cx.debug_bounds("math-apply").unwrap();
        cx.simulate_click(apply.center(), gpui::Modifiers::default());
        view.update(cx, |v, _| {
            let r = v.canvas.reader.as_mut().unwrap();
            assert_eq!(r.execute("equation.get", &json!({})).unwrap()["latex"], "x");
        });
        cx.simulate_keystrokes("escape");
        view.read_with(cx, |v, _| assert!(!v.editing_equation()));
    }
}
