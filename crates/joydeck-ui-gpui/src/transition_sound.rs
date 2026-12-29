//! Slide transition audio has its own sound channel, independent of a slide's media objects.
use super::{chrome::col, *};
use crate::l10n::t;
use gpui_kit::component::{Selectable, Sizable, button::ButtonVariants, popover::Popover};
use joydeck_engine::{Command, ContentAction};

impl Viewer {
    pub(super) fn transition_sound_controls(&self, disabled: bool, cx: &mut Context<Self>) -> Div {
        let locale = self.locale;
        let transition = self.current_slide().and_then(|s| s.transition.as_ref());
        let current = transition
            .and_then(|tr| tr.sound)
            .and_then(|id| self.editor.as_ref()?.session.model().media(id));
        let repeat = transition.is_some_and(|t| t.sound_loop);
        let stop = transition.is_some_and(|t| t.stop_sound);
        let label = match current {
            Some(clip) if clip.name.chars().count() > 16 => {
                format!("{}…", clip.name.chars().take(15).collect::<String>())
            }
            Some(clip) => clip.name.clone(),
            None if stop => t(locale, "trans.sound_stop").to_string(),
            None => t(locale, "trans.sound_none").to_string(),
        };
        let view = cx.entity().downgrade();
        let menu = Popover::new("trans-sound-menu")
            .trigger(
                Button::new("trans-sound")
                    .xsmall()
                    .ghost()
                    .h(px(23.))
                    .disabled(disabled)
                    .dropdown_caret(true)
                    .label(label),
            )
            .content(move |_, _, cx| {
                let popup = cx.entity().downgrade();
                col().gap_1().children(
                    [
                        ("trans.sound_none", Some(false)),
                        ("trans.sound_stop", Some(true)),
                        ("trans.sound_pick", None),
                    ]
                    .into_iter()
                    .map(|(key, stop)| {
                        let view = view.clone();
                        let popup = popup.clone();
                        Button::new(key)
                            .ghost()
                            .small()
                            .label(t(locale, key))
                            .on_click(move |_, w, cx| {
                                let _ = popup.update(cx, |p, cx| p.dismiss(w, cx));
                                let _ = view.update(cx, |s, cx| {
                                    if let Some(stop_previous) = stop {
                                        s.dispatch(
                                            Command::Content {
                                                action: ContentAction::ClearTransitionSound {
                                                    stop_previous,
                                                },
                                            },
                                            w,
                                            cx,
                                        );
                                    } else {
                                        s.pick_transition_sound(cx);
                                    }
                                });
                            })
                    }),
                )
            });
        col().child(menu).child(
            Button::new("trans-sound-loop")
                .ghost()
                .xsmall()
                .h(px(23.))
                .disabled(disabled || current.is_none())
                .selected(repeat)
                .label(t(locale, "trans.sound_loop"))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.dispatch(
                        Command::Content {
                            action: ContentAction::TransitionSoundLoop { enabled: !repeat },
                        },
                        w,
                        cx,
                    )
                })),
        )
    }

    fn pick_transition_sound(&mut self, cx: &mut Context<Self>) {
        if self.composing() || self.loading {
            return;
        }
        self.end_inline(cx);
        let Some(e) = self.editor.as_ref() else {
            return;
        };
        let target = (
            self.generation,
            self.page,
            e.session.revision(),
            e.session.selection().clone(),
        );
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(self.t("trans.sound_pick").into()),
        });
        self.dialog_task = Some(cx.spawn(async move |view, cx| {
            let Ok(Ok(Some(paths))) = paths.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let command = cx
                .background_executor()
                .spawn(async move { joydeck_shell::platform::transition_sound_command(&path) })
                .await;
            let _ = view.update(cx, |s, cx| {
                let Some(e) = s.editor.as_ref() else { return };
                if s.loading
                    || s.composing()
                    || (
                        s.generation,
                        s.page,
                        e.session.revision(),
                        e.session.selection(),
                    ) != (target.0, target.1, target.2, &target.3)
                {
                    s.message = s.t("trans.sound_stale").into();
                } else if let Ok(command) = command {
                    if let Some(e) = s.editor.as_mut() {
                        match e.execute(command, cx) {
                            Ok(true) => {
                                s.refresh_pending = true;
                                s.checkpoint(cx);
                            }
                            Ok(false) => {}
                            Err(err) => s.message = err,
                        }
                    }
                } else {
                    s.message = s.t("trans.sound_invalid").into();
                }
                cx.notify();
            });
        }));
    }
}
