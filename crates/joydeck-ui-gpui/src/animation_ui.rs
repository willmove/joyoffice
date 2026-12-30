//! Object animation controls edit the current slide through the normal document session.
use super::chrome::{RIBBON_HEIGHT, col, group, row, tool};
use super::ribbon_reference::{BLUE, GREEN, gallery};
use super::*;
use crate::l10n::t;
use gpui_kit::component::{Icon, Selectable, Sizable, button::ButtonVariants};
use joydeck_engine::{Command, ContentAction};
use joydeck_model::anim::{AnimClass, AnimStart, TextBuild};
use joyoffice_ui::IconName as I;

const EFFECTS: &[(&str, I, &str)] = &[
    ("appear", I::Star, "anim.appear"),
    ("fade", I::Blend, "anim.fade"),
    ("fly", I::ArrowUp, "anim.fly_in"),
    ("blinds", I::TextAlignJustify, "anim.blinds"),
    ("spin", I::RotateCw, "anim.spin"),
    ("growShrink", I::MoveDiagonal, "anim.grow_shrink"),
    ("fadeOut", I::Blend, "anim.fade_out"),
    ("flyOut", I::ArrowDown, "anim.fly_out"),
    ("disappear", I::Star, "anim.disappear"),
    ("lines", I::MoveRight, "anim.lines"),
    ("arcs", I::Spline, "anim.arcs"),
    ("turns", I::CornerDownRight, "anim.turns"),
    ("customPath", I::Pencil, "anim.custom"),
];

impl Viewer {
    pub(super) fn single_target(&self) -> Option<ShapeId> {
        let [id] = self.editor.as_ref()?.session.selection().shapes.as_slice() else {
            return None;
        };
        self.current_slide()?
            .shapes
            .iter()
            .find(|s| s.id == *id)
            .map(|s| s.id)
    }

    pub(super) fn ribbon_animations(&self, cx: &mut Context<Self>) -> Div {
        if self.motion_draft.is_some() {
            return self.motion_ribbon(cx);
        }
        let locale = self.locale;
        let slide = self.current_slide();
        let disabled = self
            .single_target()
            .and_then(|id| slide?.shape(id))
            .is_none_or(|s| s.locked);
        let mut bar = row().h(px(RIBBON_HEIGHT)).child(group(
            t(locale, "anim.group.preview"),
            tool(
                "animation-preview",
                I::MonitorPlay,
                t(locale, "trans.preview"),
                GREEN,
            )
            .disabled(slide.is_none())
            .on_click(cx.listener(|s, _, _, cx| s.start_show(false, false, cx))),
        ));
        for (label, tint, effects) in [
            ("anim.group.entrance", GREEN, &EFFECTS[..4]),
            ("anim.group.emphasis", 0xb1812a, &EFFECTS[4..6]),
            ("anim.exit", 0xbb554e, &EFFECTS[6..9]),
            ("anim.path", BLUE, &EFFECTS[9..]),
        ] {
            let tiles =
                gallery(self.palette()).children(effects.iter().map(|&(effect, icon, key)| {
                    let label = t(locale, key);
                    Button::new(effect)
                        .ghost()
                        .w(px(72.))
                        .h(px(54.))
                        .p_0()
                        .rounded(px(2.))
                        .disabled(disabled)
                        .accessibility_label(label)
                        .child(
                            col()
                                .items_center()
                                .gap(px(1.))
                                .child(Icon::new(icon).size(px(28.)).text_color(rgb(tint)))
                                .child(div().text_size(px(10.)).child(label)),
                        )
                        .on_click(cx.listener(move |s, _, w, cx| {
                            if effect == "customPath" {
                                s.begin_motion(None, w, cx);
                                return;
                            }
                            s.inspector = true;
                            s.dispatch(
                                Command::Content {
                                    action: ContentAction::AddAnimation {
                                        effect: effect.into(),
                                    },
                                },
                                w,
                                cx,
                            );
                        }))
                }));
            bar = bar.child(group(t(locale, label), tiles));
        }
        bar.child(group(
            t(locale, "anim.group.advanced"),
            tool("anim-pane", I::PanelRight, t(locale, "anim.pane"), BLUE)
                .disabled(slide.is_none())
                .selected(self.inspector)
                .on_click(cx.listener(|s, _, _, cx| {
                    s.inspector = !s.inspector;
                    cx.notify();
                })),
        ))
    }

    pub(super) fn animation_list(&self, cx: &mut Context<Self>) -> Div {
        let locale = self.locale;
        let Some(slide) = self.current_slide() else {
            return div();
        };
        let selected = self.single_target();
        let mut list = col().gap_3();
        if slide.animations.is_empty() {
            return list.child(t(locale, "anim.hint"));
        }
        let object = |id: ShapeId| {
            let name = slide.shape(id).map(|s| s.name.as_str()).unwrap_or_default();
            format!("#{} {}", id.0, name)
        };
        for (index, a) in slide.animations.iter().enumerate() {
            let name = EFFECTS
                .iter()
                .find(|item| item.0 == a.effect)
                .map(|item| t(locale, item.2))
                .unwrap_or(&a.effect);
            let disabled = slide
                .shapes
                .iter()
                .find(|s| s.id == a.shape)
                .is_none_or(|s| s.locked);
            let timing = |start, trigger| ContentAction::AnimationTiming {
                index,
                start,
                trigger,
                duration_ms: a.duration_ms,
                delay_ms: a.delay_ms,
            };
            let action_button =
                |key: &'static str, label: &'static str, action: ContentAction, blocked: bool| {
                    Button::new((key, index))
                        .ghost()
                        .xsmall()
                        .label(label)
                        .disabled(disabled || blocked)
                        .on_click(cx.listener(move |s, _, w, cx| {
                            s.dispatch(
                                Command::Content {
                                    action: action.clone(),
                                },
                                w,
                                cx,
                            )
                        }))
                };
            let mut starts = row();
            for (key, start) in [
                ("anim.click", AnimStart::OnClick),
                ("anim.with", AnimStart::WithPrevious),
                ("anim.after", AnimStart::AfterPrevious),
            ] {
                starts = starts.child(
                    action_button(key, t(locale, key), timing(start, a.trigger), false)
                        .selected(a.start == start),
                );
            }
            let mut options = row();
            if let Some(shape) = slide.shape(a.shape)
                && joydeck_engine::paragraph_animation_available(a, shape)
            {
                for (key, enabled) in [("anim.as_one", false), ("anim.by_paragraph", true)] {
                    options = options.child(
                        action_button(
                            key,
                            t(locale, key),
                            ContentAction::AnimationByParagraph { index, enabled },
                            false,
                        )
                        .selected((a.text_build == TextBuild::ByParagraph) == enabled),
                    );
                }
            }
            if a.class == AnimClass::Path && a.effect == "customPath" && a.preset_id == Some(0) {
                options = options.child(
                    Button::new(("motion-redraw", index))
                        .ghost()
                        .xsmall()
                        .label(t(locale, "anim.redraw"))
                        .disabled(disabled || selected != Some(a.shape))
                        .on_click(
                            cx.listener(move |s, _, w, cx| s.begin_motion(Some(index), w, cx)),
                        ),
                );
            }
            if a.class == AnimClass::Path {
                for &(_, direction, _) in joydeck_model::motion::PRESETS
                    .iter()
                    .filter(|p| p.0 == a.effect)
                {
                    let key = match direction {
                        "up" => "anim.path_up",
                        "down" => "anim.path_down",
                        "left" => "anim.path_left",
                        "right" => "anim.path_right",
                        "upRight" => "anim.path_up_right",
                        _ => continue,
                    };
                    options = options.child(
                        action_button(
                            key,
                            t(locale, key),
                            ContentAction::MotionDirection {
                                index,
                                direction: direction.into(),
                            },
                            false,
                        )
                        .selected(a.option == direction),
                    );
                }
            }
            let mut controls = row();
            for (key, to) in [
                ("anim.up", index.checked_sub(1)),
                ("anim.down", Some(index + 1)),
            ] {
                let can_move = to
                    .and_then(|i| slide.animations.get(i))
                    .is_some_and(|b| b.trigger == a.trigger);
                controls = controls.child(action_button(
                    key,
                    t(locale, key),
                    ContentAction::MoveAnimation {
                        index,
                        to: to.unwrap_or(index),
                    },
                    !can_move,
                ));
            }
            controls = controls.child(action_button(
                "anim-remove",
                t(locale, "common.delete"),
                ContentAction::RemoveAnimation { index },
                false,
            ));
            let mut triggers = row().child(action_button(
                "anim-bind",
                t(locale, "anim.bind"),
                timing(a.start, selected),
                selected.is_none() || selected == a.trigger,
            ));
            if a.trigger.is_some() {
                triggers = triggers.child(action_button(
                    "anim-unbind",
                    t(locale, "anim.unbind"),
                    timing(a.start, None),
                    false,
                ));
            }
            let form = content_ui::Form::AnimationTiming {
                index,
                start: a.start,
                trigger: a.trigger,
                instant: matches!(a.effect.as_str(), "appear" | "disappear"),
            };
            list = list.child(
                col()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(rgb(self.palette().border))
                    .pb_2()
                    .child(div().truncate().child(format!(
                        "{}. {} · {}",
                        index + 1,
                        name,
                        object(a.shape)
                    )))
                    .child(options)
                    .child(starts)
                    .child(
                        Button::new(("anim-time", index))
                            .xsmall()
                            .label(format!(
                                "{} {} ms · {} {} ms",
                                t(locale, "anim.duration"),
                                a.duration_ms,
                                t(locale, "anim.delay"),
                                a.delay_ms
                            ))
                            .disabled(disabled)
                            .on_click(cx.listener(move |s, _, w, cx| s.content_form(form, w, cx))),
                    )
                    .children(a.trigger.map(|id| {
                        div().truncate().child(format!(
                            "{} · {}",
                            t(locale, "anim.trigger"),
                            object(id)
                        ))
                    }))
                    .child(triggers)
                    .child(controls),
            );
        }
        list
    }
}
