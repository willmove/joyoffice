//! Immutable-document presentation runtime; the UI and headless control sample the same state.
use crate::Cancellation;
pub use joydeck_anim::MotionPath;
use joydeck_anim::{ShowAction, ShowState, Timeline};
use joydeck_model::{Presentation, ShapeId};
use serde_json::{Value, json};
use std::sync::Arc;

#[derive(Clone)]
pub struct Player {
    pub model: Arc<Presentation>,
    pub state: ShowState,
    pub paused: bool,
    pub blank: Option<bool>,
    pub elapsed: f64,
    pub slide_elapsed: f64,
    // The Advance After countdown starts when the last effect finishes.
    hold_elapsed: f64,
    pub total: f64,
    pub transition_elapsed: f64,
    pub previous: Option<usize>,
    /// A poster explicitly selected in the audience window on this slide.
    pub media_target: Option<ShapeId>,
    pub serial: u64,
    pub(crate) sound: Option<crate::show_sound::Cue>,
}
impl Player {
    pub fn new(
        model: Arc<Presentation>,
        page: Option<usize>,
        custom: Option<&str>,
    ) -> Result<Self, String> {
        if page.is_some_and(|p| p >= model.slides.len()) {
            return Err("show start page outside document".into());
        }
        let state = if let Some(name) = custom {
            ShowState::play_custom(&model, name).ok_or("custom show missing/empty")?
        } else if let Some(p) = page {
            ShowState::start_at(&model, p)
        } else {
            ShowState::new(&model)
        };
        let sound = crate::show_sound::enter(
            None,
            model
                .slides
                .get(state.slide)
                .and_then(|s| s.transition.as_ref()),
            0,
        );
        Ok(Self {
            sound,
            model,
            state,
            paused: false,
            blank: None,
            elapsed: 0.,
            slide_elapsed: 0.,
            hold_elapsed: 0.,
            total: 0.,
            transition_elapsed: 0.,
            previous: None,
            media_target: None,
            serial: 0,
        })
    }
    fn transition_duration(&self) -> f64 {
        if self.state.backward {
            return 0.;
        }
        self.model
            .slides
            .get(self.state.slide)
            .and_then(|s| s.transition.as_ref())
            .filter(|t| t.kind != "none")
            .map_or(0., |t| f64::from(t.duration_ms.min(60_000)) / 1000.)
    }
    /// Normalized time of the incoming slide transition, while it is active.
    pub fn transition_progress(&self) -> Option<f64> {
        let duration = self.transition_duration();
        (duration > 0. && self.transition_elapsed < duration)
            .then(|| self.transition_elapsed / duration)
    }

    fn changed(&mut self, old: usize, action: ShowAction) {
        if matches!(action, ShowAction::Slide(_)) {
            self.sound = crate::show_sound::enter(
                self.sound,
                self.model.slides[self.state.slide].transition.as_ref(),
                self.serial + 1,
            );
            self.previous = Some(old);
            self.media_target = None;
            self.elapsed = 0.;
            self.slide_elapsed = 0.;
            self.hold_elapsed = 0.;
            self.transition_elapsed = 0.;
        }
        if matches!(
            action,
            ShowAction::PlayStep(_) | ShowAction::FinishStep(_) | ShowAction::StepBack(_)
        ) {
            self.elapsed = 0.;
            self.hold_elapsed = 0.;
        }
        self.serial += 1;
    }
    pub fn navigate(&mut self, action: &str, page: Option<usize>) -> Result<bool, String> {
        let old = self.state.slide;
        let result = match action {
            "next" => self.state.next(&self.model),
            "previous" => self.state.prev(&self.model),
            "goto" => self.state.goto(
                &self.model,
                page.filter(|p| *p < self.model.slides.len())
                    .ok_or("invalid show target")?,
            ),
            "pause" => {
                self.paused = !self.paused;
                self.serial += 1;
                return Ok(false);
            }
            "black" => {
                self.blank = if self.blank == Some(false) {
                    None
                } else {
                    Some(false)
                };
                self.serial += 1;
                return Ok(false);
            }
            "white" => {
                self.blank = if self.blank == Some(true) {
                    None
                } else {
                    Some(true)
                };
                self.serial += 1;
                return Ok(false);
            }
            _ => return Err("unknown show action".into()),
        };
        self.changed(old, result);
        Ok(result == ShowAction::Exit)
    }
    pub fn advance(&mut self, delta: f64) -> Result<(), String> {
        if !delta.is_finite() || !(0.0..=3600.).contains(&delta) {
            return Err("show time delta outside 0..3600 seconds".into());
        }
        if self.paused || self.state.ended {
            return Ok(());
        }
        // Split at each timed step/slide boundary. A delayed UI frame can span
        // several pages. Bound work even for deliberately hostile timings.
        let mut remaining = delta;
        let mut instant_slides = 0;
        for _ in 0..4096 {
            let Some(left) = self.advance_until_boundary(remaining) else {
                return Ok(());
            };
            let old = self.state.slide;
            let action = self.state.next(&self.model);
            self.changed(old, action);
            if self.state.ended {
                return Ok(());
            }
            if left < remaining {
                instant_slides = 0;
            } else if matches!(action, ShowAction::Slide(_)) {
                instant_slides += 1;
                if instant_slides >= self.model.slides.len() {
                    self.paused = true;
                    return Err("zero-duration slide loop paused".into());
                }
            }
            remaining = left;
        }
        self.paused = true;
        Err("show paused: too many timed advances in one tick".into())
    }

    /// Consume up to the next automatic action, returning any spare time.
    fn advance_until_boundary(&mut self, delta: f64) -> Option<f64> {
        let duration = self.transition_duration();
        let transition_left = (duration - self.transition_elapsed).max(0.);
        let timeline = ShowState::timeline(&self.model, self.state.slide);
        // Rebase the trigger clock on entry. It must exclude time on other pages.
        self.state.tick(&timeline, self.total);
        let trigger_left = self.state.remaining_trigger_seconds(&timeline);
        let after_transition = (delta - transition_left).max(0.);
        let after_main = self.advance_main(&timeline, after_transition);
        if trigger_left > 0. {
            self.hold_elapsed = 0.;
        }
        // Triggers run alongside the main sequence. Only time after both can count towards hold.
        let available = after_main.min((delta - trigger_left).max(0.));
        let mut leftover = None;
        if !self.state.playing && delta >= transition_left.max(trigger_left) {
            self.hold_elapsed += available;
            if let Some(after) = self.state.advance_after(&self.model)
                && self.hold_elapsed + 1e-9 >= after
            {
                leftover = Some((self.hold_elapsed - after).clamp(0., available));
                self.hold_elapsed = after;
            }
        }
        let used = delta - leftover.unwrap_or_default();
        self.total += used;
        self.slide_elapsed += used;
        self.transition_elapsed += used;
        self.state.tick(&timeline, self.total);
        leftover
    }

    fn advance_main(&mut self, timeline: &Timeline, available: f64) -> f64 {
        if !self.state.playing {
            return available;
        }
        self.hold_elapsed = 0.;
        self.elapsed += available;
        for _ in 0..128 {
            let duration = timeline.step_duration(self.state.step);
            if self.elapsed < duration {
                break;
            }
            self.elapsed -= duration;
            self.state.step_done(&self.model);
            if !timeline.step_is_auto(self.state.step) {
                return std::mem::take(&mut self.elapsed);
            }
            self.state.next(&self.model);
        }
        0.
    }
    pub fn status(&self) -> Value {
        json!({"page":self.state.slide+1,"step":self.state.step,"playing":self.state.playing,"ended":self.state.ended,"paused":self.paused,"blank":self.blank,"elapsed_seconds":self.elapsed,"slide_seconds":self.slide_elapsed,"total_seconds":self.total,"order":self.state.visit(&self.model).iter().map(|p|p+1).collect::<Vec<_>>(),"previous":self.previous.map(|p|p+1),"serial":self.serial})
    }
    pub fn animated(&self) -> bool {
        self.state.playing
            || self.state.trigger_playing()
            || self.transition_elapsed < self.transition_duration()
    }
    pub fn frame_key(&self) -> (u64, usize, usize, u64) {
        (
            self.serial,
            self.state.slide,
            self.state.step,
            if self.animated() {
                (self.total * 1000.) as u64
            } else {
                0
            },
        )
    }
    pub fn click(&mut self, x: f64, y: f64) -> Result<Option<String>, String> {
        self.click_with_media(x, y).map(|(url, _)| url)
    }
    /// Reuse visibility, z-order and animation trigger handling for poster clicks.
    pub fn click_with_media(&mut self, x: f64, y: f64) -> Result<(Option<String>, bool), String> {
        if !x.is_finite() || !y.is_finite() {
            return Err("invalid pointer".into());
        }
        let placed = joydeck_render::place_slide(&self.model, self.state.slide);
        let tl = ShowState::timeline(&self.model, self.state.slide);
        let text_hits: std::collections::BTreeMap<_, _> = placed
            .links
            .into_iter()
            .filter(|link| link.text && link.rect.contains((x, y)))
            .map(|link| (link.shape, link.link.action))
            .collect();
        let shapes = placed
            .shapes
            .into_iter()
            .map(|s| joydeck_anim::HitShape {
                id: s.id,
                parent: s.parent,
                is_group: s.is_group,
                link: text_hits
                    .get(&s.id)
                    .cloned()
                    .or_else(|| s.link.map(|l| l.action)),
                under_pointer: s.rect.contains((x, y)) || text_hits.contains_key(&s.id),
            })
            .collect::<Vec<_>>();
        let old = self.state.slide;
        let visible = |id| self.state.anim_state(&tl, id, self.elapsed).visible;
        let visibility = shapes
            .iter()
            .map(|s| (s.id, visible(s.id)))
            .collect::<std::collections::BTreeMap<_, _>>();
        let action = self.state.click(
            &self.model,
            &tl,
            &shapes,
            &|id| visibility.get(&id).copied().unwrap_or(true),
            self.total,
            self.previous,
        );
        match action {
            joydeck_anim::Click::Show(a) => self.changed(old, a),
            joydeck_anim::Click::Open(url) => return Ok((Some(url), false)),
            joydeck_anim::Click::Media(id)
                if self.blank.is_none()
                    && self.model.slides[old].shapes.iter().any(|s| {
                        s.id == id && matches!(s.kind, joydeck_model::ShapeKind::Media(_))
                    }) =>
            {
                self.media_target = Some(id);
                self.serial += 1;
                return Ok((None, true));
            }
            joydeck_anim::Click::Animated => {
                self.hold_elapsed = 0.;
                self.serial += 1;
            }
            _ => self.serial += 1,
        }
        Ok((None, false))
    }
    pub fn frame(
        &self,
        scale: f64,
        cancel: &Cancellation,
    ) -> Result<joydeck_render::Image, String> {
        let target = crate::show_render::RenderTarget::new(
            self.model.slide_size.width,
            self.model.slide_size.height,
            scale,
        )?;
        let (w, h) = (f64::from(target.width), f64::from(target.height));
        cancel.check()?;
        if self.state.ended || self.blank.is_some() {
            return Ok(joydeck_render::Image {
                width: w as u32,
                height: h as u32,
                pixels: if self.blank == Some(true) {
                    vec![255; (w * h * 4.) as usize]
                } else {
                    [0, 0, 0, 255].repeat((w * h) as usize)
                },
            });
        }
        let image = self.with_render_options(scale, |opts| {
            if let Some(progress) = self.transition_progress() {
                joydeck_render::render_transition_between(
                    &self.model,
                    self.state.slide,
                    self.previous,
                    progress,
                    opts,
                )
            } else {
                joydeck_render::render_slide(&self.model, self.state.slide, opts)
            }
        })?;
        cancel.check()?;
        if image.pixels.is_empty() {
            return Err("show raster failed".into());
        }
        Ok(image)
    }
    /// Render a static preview of any slide (e.g. Presenter View's "Next Slide" thumbnail).
    pub fn preview_slide(
        &self,
        page: usize,
        scale: f64,
        cancel: &Cancellation,
    ) -> Result<joydeck_render::Image, String> {
        if page >= self.model.slides.len() {
            return Err("preview slide out of range".into());
        }
        let _ = crate::show_render::RenderTarget::new(
            self.model.slide_size.width,
            self.model.slide_size.height,
            scale,
        )?;
        cancel.check()?;
        let _guard = crate::document::RENDER_LOCK
            .lock()
            .map_err(|_| "show renderer lock poisoned")?;
        let panics = joydeck_render::panics_caught();
        let opts = joydeck_render::RenderOpts {
            scale,
            threads: 0,
            ..Default::default()
        };
        let image = joydeck_render::render_slide(&self.model, page, &opts);
        if joydeck_render::panics_caught() != panics {
            return Err("preview rasterization failed".into());
        }
        cancel.check()?;
        if image.pixels.is_empty() {
            return Err("preview raster failed".into());
        }
        Ok(image)
    }
    pub(crate) fn with_render_options<T>(
        &self,
        scale: f64,
        render: impl FnOnce(&joydeck_render::RenderOpts<'_>) -> T,
    ) -> Result<T, String> {
        let _guard = crate::document::RENDER_LOCK
            .lock()
            .map_err(|_| "show renderer lock poisoned")?;
        let panics = joydeck_render::panics_caught();
        let tl = ShowState::timeline(&self.model, self.state.slide);
        let triggers = self.state.trigger_plays();
        let stamps = self.state.trigger_stamps();
        let f = |id| self.shape_state(&tl, id, &triggers, &stamps);
        let gif_times = self.model.slides[self.state.slide]
            .shapes
            .iter()
            .map(|s| (s.id, self.slide_elapsed))
            .collect::<Vec<_>>();
        let opts = joydeck_render::RenderOpts {
            scale,
            state: Some(&f),
            gif_times: &gif_times,
            threads: 0,
            ..Default::default()
        };
        let result = render(&opts);
        if joydeck_render::panics_caught() != panics {
            return Err("show rasterization failed".into());
        }
        Ok(result)
    }

    fn shape_state(
        &self,
        tl: &Timeline,
        id: ShapeId,
        triggers: &[joydeck_anim::TriggerPlay],
        stamps: &[joydeck_anim::StepStamp],
    ) -> joydeck_render::ShapeState {
        let sample = |paragraph| {
            tl.state_ordered(
                id,
                paragraph,
                self.state.step,
                self.elapsed,
                triggers,
                stamps,
            )
        };
        let s = sample(None);
        joydeck_render::ShapeState {
            visible: s.visible,
            opacity: s.opacity,
            offset: (s.offset_x, s.offset_y).into(),
            scale: (s.scale_x, s.scale_y),
            rotate: s.rotate,
            clip: s.clip,
            tint: s.tint,
            paras: tl
                .paragraph_targets(id)
                .into_iter()
                .map(|p| {
                    let s = sample(Some(p));
                    (
                        p,
                        joydeck_render::ParaState {
                            visible: s.visible,
                            opacity: s.opacity,
                            offset: (s.offset_x, s.offset_y).into(),
                        },
                    )
                })
                .collect(),
        }
    }
}
