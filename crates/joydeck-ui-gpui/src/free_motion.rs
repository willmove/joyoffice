//! Keep pointer samples in slide fractions until one document command commits the path.
use super::chrome::{RIBBON_HEIGHT, row};
use super::ribbon_tabs::RibbonTab;
use super::*;
use joydeck_engine::{Command, ContentAction};
use joydeck_model::motion::MAX_CUSTOM_POINTS;

#[cfg(test)]
#[path = "free_motion_tests.rs"]
mod tests;

pub(super) struct Draft {
    generation: u64,
    revision: u64,
    page: usize,
    shape: ShapeId,
    replace: Option<usize>,
    origin: [f64; 2],
    points: Vec<[f64; 2]>,
    dragging: bool,
    hover: Option<[f64; 2]>,
}

impl Draft {
    fn position(&self, at: Point<Pixels>, bounds: Bounds<Pixels>) -> Option<[f64; 2]> {
        if !bounds.contains(&at) || bounds.size.width <= px(0.) || bounds.size.height <= px(0.) {
            return None;
        }
        let delta = at - bounds.origin;
        let x = f64::from(delta.x / bounds.size.width) - self.origin[0];
        let y = f64::from(delta.y / bounds.size.height) - self.origin[1];
        Some([x, y])
    }

    fn sample(&mut self, at: Point<Pixels>, bounds: Bounds<Pixels>, spacing: f64) {
        self.hover = self.position(at, bounds);
        let (Some(p), Some(last)) = (self.hover, self.points.last()) else {
            return;
        };
        let dx = (p[0] - last[0]) * f64::from(f32::from(bounds.size.width));
        let dy = (p[1] - last[1]) * f64::from(f32::from(bounds.size.height));
        if self.points.len() < MAX_CUSTOM_POINTS && dx.hypot(dy) >= spacing {
            self.points.push(p);
        }
    }
}

impl Viewer {
    fn motion_origin(&self) -> Option<[f64; 2]> {
        let size = self.editor.as_ref()?.session.model().slide_size;
        let c = self.selected_bounds()?.center();
        let origin = [c.x / size.width, c.y / size.height];
        origin
            .iter()
            .all(|v| (-1.0..=2.0).contains(v))
            .then_some(origin)
    }

    pub(super) fn begin_motion(
        &mut self,
        replace: Option<usize>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.composing() || self.loading || self.benchmark.is_some() {
            return;
        }
        self.end_inline(cx);
        let (Some(shape), Some(origin), Some(e)) =
            (self.single_target(), self.motion_origin(), &self.editor)
        else {
            return;
        };
        self.motion_draft = Some(Draft {
            generation: self.generation,
            revision: e.session.revision(),
            page: self.page,
            shape,
            replace,
            origin,
            points: vec![[0., 0.]],
            dragging: false,
            hover: None,
        });
        self.painter = None;
        self.drag = None;
        self.focus.focus(w, cx);
        self.ribbon_scroll.set_offset(point(px(0.), px(0.)));
        self.message = self.t("anim.draw_hint").into();
        cx.notify();
    }

    pub(super) fn cancel_motion(&mut self, cx: &mut Context<Self>) {
        self.motion_draft = None;
        self.message = self.t("msg.gesture_cancelled").into();
        cx.notify();
    }

    pub(super) fn validate_motion(&mut self, cx: &mut Context<Self>) {
        if let Some(d) = &self.motion_draft
            && (self.generation != d.generation
                || self.page != d.page
                || self.sorter
                || self.loading
                || self.backstage_visible()
                || self.ribbon != RibbonTab::Animations
                || self.single_target() != Some(d.shape)
                || self
                    .editor
                    .as_ref()
                    .is_none_or(|e| e.session.revision() != d.revision))
        {
            self.cancel_motion(cx);
        }
    }

    fn remove_point(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.motion_draft
            && d.points.len() > 1
        {
            d.points.pop();
            d.hover = None;
            self.focus.focus(w, cx);
            cx.notify();
        }
    }

    fn finish_motion(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.validate_motion(cx);
        let Some(d) = &self.motion_draft else { return };
        if d.points.len() < 2 {
            return;
        }
        let points = d.points.clone();
        let action = match d.replace {
            Some(index) => ContentAction::RedrawMotionPath { index, points },
            None => ContentAction::AddMotionPath { points },
        };
        match self.try_dispatch(Command::Content { action }, w, cx) {
            Ok(_) => {
                self.motion_draft = None;
                self.inspector = true;
                self.message = self.t("msg.ready").into();
            }
            Err(error) => self.message = error,
        }
        self.focus.focus(w, cx);
        cx.notify();
    }

    pub(super) fn motion_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        if !self.focus.is_focused(w) {
            return;
        }
        match e.keystroke.key.as_str() {
            "escape" => self.cancel_motion(cx),
            "enter" => self.finish_motion(w, cx),
            "backspace" => self.remove_point(w, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    pub(super) fn motion_down(
        &mut self,
        e: &MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.validate_motion(cx);
        let Some(d) = &mut self.motion_draft else {
            return;
        };
        d.dragging = true;
        d.sample(e.position, self.canvas_bounds, 1.);
        self.focus.focus(w, cx);
        if e.click_count >= 2 {
            self.finish_motion(w, cx);
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(super) fn motion_move(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(d) = &mut self.motion_draft else {
            return;
        };
        d.dragging &= e.dragging();
        if d.dragging {
            d.sample(e.position, self.canvas_bounds, 4.);
            cx.stop_propagation();
        } else {
            let next = d.position(e.position, self.canvas_bounds);
            if next == d.hover {
                return;
            }
            d.hover = next;
        }
        cx.notify();
    }

    pub(super) fn motion_up(&mut self, e: &MouseUpEvent, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.motion_draft
            && d.dragging
        {
            d.dragging = false;
            d.sample(e.position, self.canvas_bounds, 1.);
            cx.stop_propagation();
            cx.notify();
        }
    }

    pub(super) fn motion_ribbon(&self, cx: &mut Context<Self>) -> Div {
        let n = self.motion_draft.as_ref().map_or(0, |d| d.points.len());
        let hint = if n >= MAX_CUSTOM_POINTS {
            "anim.limit"
        } else {
            "anim.draw_hint"
        };
        row()
            .h(px(RIBBON_HEIGHT))
            .items_center()
            .gap_2()
            .px_3()
            .child(
                Button::new("motion-finish")
                    .label(self.t("anim.finish"))
                    .disabled(n < 2)
                    .on_click(cx.listener(|s, _, w, cx| s.finish_motion(w, cx))),
            )
            .child(
                Button::new("motion-remove")
                    .label(self.t("anim.remove_last"))
                    .disabled(n < 2)
                    .on_click(cx.listener(|s, _, w, cx| s.remove_point(w, cx))),
            )
            .child(
                Button::new("motion-cancel")
                    .label(self.t("anim.cancel"))
                    .on_click(cx.listener(|s, _, _, cx| s.cancel_motion(cx))),
            )
            .child(div().text_size(px(12.)).child(self.t(hint)))
    }

    pub(super) fn paint_motion(&self, bounds: Bounds<Pixels>, w: &mut Window) {
        if self.ribbon != RibbonTab::Animations || self.drag.is_some() {
            return;
        }
        if let Some(d) = &self.motion_draft {
            let hover = d.hover.filter(|_| d.points.len() < MAX_CUSTOM_POINTS);
            draw(bounds, d.origin, &d.points, hover, w);
            return;
        }
        let Some(id) = self.single_target() else {
            return;
        };
        let Some(path) = self
            .current_slide()
            .and_then(|s| {
                s.animations
                    .iter()
                    .rev()
                    .find(|a| a.shape == id && a.effect == "customPath")
            })
            .and_then(|a| a.path.as_deref())
        else {
            return;
        };
        if path.len() > 16384 {
            return;
        }
        let Some(origin) = self.motion_origin() else {
            return;
        };
        let path = joydeck_shell::show::MotionPath::parse(path);
        if path.points.len() > MAX_CUSTOM_POINTS
            || path
                .points
                .iter()
                .any(|&(x, y)| !(-2.0..=2.0).contains(&x) || !(-2.0..=2.0).contains(&y))
        {
            return;
        }
        let points: Vec<_> = path.points.into_iter().map(|(x, y)| [x, y]).collect();
        draw(bounds, origin, &points, None, w);
    }
}

fn draw(
    bounds: Bounds<Pixels>,
    origin: [f64; 2],
    points: &[[f64; 2]],
    hover: Option<[f64; 2]>,
    w: &mut Window,
) {
    let pos = |p: [f64; 2]| {
        bounds.origin
            + point(
                bounds.size.width * (origin[0] + p[0]) as f32,
                bounds.size.height * (origin[1] + p[1]) as f32,
            )
    };
    let Some(&start) = points.first() else { return };
    let mut path = PathBuilder::stroke(px(2.));
    path.move_to(pos(start));
    for &p in &points[1..] {
        path.line_to(pos(p));
    }
    if points.len() > 1
        && let Ok(path) = path.build()
    {
        w.paint_path(path, rgb(0x1b66c9));
    }
    let end = points.last().copied().unwrap_or(start);
    if let Some(p) = hover
        && p != end
    {
        let mut preview = PathBuilder::stroke(px(1.));
        preview.move_to(pos(end));
        preview.line_to(pos(p));
        if let Ok(path) = preview.build() {
            w.paint_path(path, rgb(0x7288a5));
        }
    }
    let mut marker = |p, color, radius| {
        let r = px(radius);
        let rect = Bounds::new(pos(p) - point(r, r), size(r * 2., r * 2.));
        w.paint_quad(fill(rect, rgb(color)));
    };
    marker(start, 0x139652, 5.);
    if points.len() > 1 {
        marker(end, 0xd43a2e, 3.5);
    }
}
