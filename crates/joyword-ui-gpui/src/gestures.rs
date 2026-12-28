//! Draft geometry stays in the view until one command commits on release.
use super::*;
use gpui::{Pixels, Point, fill, point, rgba};
use joyword_shell::authoring::{
    DrawMode, InlineObject, ObjectHit, StoryRef, Wrap, lasso_selection, table_mouse as table,
    table_resize as resize,
};
use joyword_shell::editing::PageRect as Rect;
use serde_json::json;
#[derive(Clone)]
enum Kind {
    Ink {
        mode: DrawMode,
        points: Vec<[f32; 2]>,
        color: u32,
        width: f32,
    },
    InkMove,
    Picture {
        hit: ObjectHit,
        resize: bool,
    },
    Crop {
        hit: ObjectHit,
        crop: [f32; 4],
        edges: (i8, i8),
    },
    TableResize(resize::ResizeTarget),
    TableMove(resize::ResizeTarget),
    TableSelect,
}

pub(super) struct Gesture {
    document: u64,
    revision: u64,
    kind: Kind,
    page: usize,
    end_page: usize,
    start: (f32, f32),
    end: (f32, f32),
    shift: bool,
    ctrl: bool,
}
fn crop_handles(b: Rect) -> [(f32, f32, (i8, i8)); 8] {
    [
        (-1, -1),
        (0, -1),
        (1, -1),
        (-1, 0),
        (1, 0),
        (-1, 1),
        (0, 1),
        (1, 1),
    ]
    .map(|(x, y)| {
        (
            b.x + b.w * (x as f32 + 1.) / 2.,
            b.y + b.h * (y as f32 + 1.) / 2.,
            (x, y),
        )
    })
}
/// Handle deltas are in page coordinates; crop percentages refer to the source image.
fn crop_drag(
    hit: &ObjectHit,
    original: [f32; 4],
    edges: (i8, i8),
    dx: f32,
    dy: f32,
) -> ([f32; 4], Rect) {
    let mut crop = original;
    let full_w = hit.rect.w / (1. - original[0] - original[2]).max(0.05);
    let full_h = hit.rect.h / (1. - original[1] - original[3]).max(0.05);
    let left = if hit.spin.flip_h { 2 } else { 0 };
    let right = 2 - left;
    let top = if hit.spin.flip_v { 3 } else { 1 };
    let bottom = 4 - top;
    for (edge, delta, lo, hi, full) in [
        (edges.0, dx, left, right, full_w),
        (edges.1, dy, top, bottom, full_h),
    ] {
        let (index, opposite, delta) = if edge < 0 {
            (lo, hi, delta)
        } else {
            (hi, lo, -delta)
        };
        if edge != 0 {
            crop[index] =
                (original[index] + delta / full).clamp(0., (0.95 - crop[opposite]).max(0.));
        }
    }
    let frame = Rect::new(
        hit.rect.x + (crop[left] - original[left]) * full_w,
        hit.rect.y + (crop[top] - original[top]) * full_h,
        (full_w * (1. - crop[0] - crop[2])).clamp(1., 4000.),
        (full_h * (1. - crop[1] - crop[3])).clamp(1., 4000.),
    );
    (crop, frame)
}
impl JoyWord {
    pub(super) fn toggle_picture_crop(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.format_ready("picture.crop") {
            return;
        }
        if self
            .canvas
            .reader
            .as_ref()
            .and_then(|r| r.picture_info())
            .is_some_and(|p| {
                p.float["rot"]
                    .as_f64()
                    .is_some_and(|n| n.rem_euclid(360.).abs() > 0.001)
            })
        {
            self.picture_crop_form(w, cx);
            return;
        }
        self.crop_mode = !self.crop_mode;
        self.gesture = None;
        self.dragging = false;
        w.focus(&self.focus, cx);
        cx.notify();
    }
    pub(super) fn on_page(&self, page: usize, p: Point<Pixels>) -> Option<(f32, f32)> {
        let b = self.page_bounds.get(&page)?;
        let s = self.canvas.factor(self.shell.zoom);
        Some((
            f32::from(p.x - b.origin.x) / s,
            f32::from(p.y - b.origin.y) / s,
        ))
    }
    fn page_for(&self, p: Point<Pixels>) -> Option<usize> {
        self.page_bounds
            .iter()
            .find(|(_, b)| p.y >= b.top() && p.y <= b.bottom())
            .map(|(i, _)| *i)
    }
    fn gesture(
        &self,
        page: usize,
        at: (f32, f32),
        kind: Kind,
        mods: gpui::Modifiers,
    ) -> Option<Gesture> {
        let r = self.canvas.reader.as_ref()?;
        Some(Gesture {
            document: r.engine().document_id(),
            revision: r.engine().rev(),
            kind,
            page,
            end_page: page,
            start: at,
            end: at,
            shift: mods.shift,
            ctrl: mods.control,
        })
    }
    pub(super) fn pointer_down(
        &mut self,
        page: usize,
        e: &gpui::MouseDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.canvas.loading || self.confirm_discard || self.replace_confirm.is_some() {
            return;
        }
        w.focus(&self.focus, cx);
        self.gesture = None;
        self.dragging = true;
        let Some((x, y)) = self.on_page(page, e.position) else {
            return;
        };
        let scale = self.canvas.factor(self.shell.zoom);
        let reach = 4. / scale;
        let Some(r) = self.canvas.reader.as_ref() else {
            return;
        };
        let mode = r.engine().view.draw.mode;
        if mode != DrawMode::Select {
            let command = match mode {
                DrawMode::Lasso => "draw.lasso",
                DrawMode::Eraser => "draw.erase",
                _ => "draw.stroke",
            };
            if !self.format_ready(command) {
                self.dragging = false;
                return;
            }
            let moving = mode == DrawMode::Lasso
                && lasso_selection(r.engine()).is_some_and(|selection| {
                    selection.page == page
                        && selection.items.iter().any(|pos| {
                            r.geometry().object(pos, page).is_some_and(|h| {
                                let b = h.bounds();
                                x >= b.x && x <= b.x + b.w && y >= b.y && y <= b.y + b.h
                            })
                        })
                });
            let (color, width) = mode
                .pen()
                .map(|tool| {
                    let p = r.engine().view.draw.settings(tool);
                    (
                        u32::from_str_radix(&p.color.hex(), 16).unwrap_or(0x222222),
                        p.width,
                    )
                })
                .unwrap_or((self.palette().accent, 1.));
            self.gesture = self.gesture(
                page,
                (x, y),
                if moving {
                    Kind::InkMove
                } else {
                    Kind::Ink {
                        mode,
                        points: vec![[x, y]],
                        color,
                        width,
                    }
                },
                e.modifiers,
            );
            cx.notify();
            return;
        }
        // Enter/leave through the engine so the page's section, protection,
        // empty-part cleanup and return selection follow the ribbon commands.
        let editing_hf = r.engine().in_header_footer();
        if e.click_count == 2
            && !e.modifiers.shift
            && !e.modifiers.control
            && !e.modifiers.alt
            && !e.modifiers.platform
            && !self.saving
            && !r.engine().view.read_mode
            && r.engine().math.is_none()
            && !r.is_markdown()
        {
            let command = match r.geometry().header_footer_zone(page, y) {
                Some((Some(story), _)) if story == r.engine().story() => None,
                Some((_, true)) => Some("insert.editHeader"),
                Some((_, false)) => Some("insert.editFooter"),
                None if editing_hf => Some("insert.closeHeader"),
                None => None,
            };
            if let Some(command) = command {
                self.dragging = false;
                if self.format_ready(command) {
                    self.apply_input(w, cx, |r| {
                        r.require_editable_source()?;
                        r.edit_command(command, &json!({"page":page}))?;
                        if let Some(pos) = r.geometry().hit(page, x, y, r.engine().story()) {
                            r.select_positions(pos.clone(), pos)?;
                        }
                        Ok(())
                    });
                }
                return;
            }
        }
        if editing_hf {
            // Body object/table hit tests must not steal a header selection.
            self.mouse_selection(e.position, e.modifiers.shift, e.click_count, w, cx);
            return;
        }
        if e.click_count == 1
            && !e.modifiers.shift
            && !e.modifiers.control
            && !e.modifiers.alt
            && !e.modifiers.platform
            && !self.saving
        {
            if let Some(hit) = r.markdown_hit(page, x, y) {
                w.prevent_default();
                let right = x > hit.rect.x + hit.rect.w * 0.5;
                self.open_markdown_object(hit, right, w, cx);
                return;
            }
            if let Some(pos) = r.markdown_task_at(page, x, y) {
                w.prevent_default();
                self.dragging = false;
                self.apply_input(w, cx, |r| r.toggle_markdown_task(pos));
                return;
            }
        }
        if !e.modifiers.shift
            && !r.engine().view.read_mode
            && (e.click_count == 2 || r.engine().math.is_some())
            && let Some((at, pos)) =
                r.geometry()
                    .equation_hit(page, x, y, joyword_shell::editing::BodyStory)
            && r.geometry().equation_box(&at, page).is_some()
        {
            self.dragging = false;
            self.apply_input(w, cx, |r| r.edit_equation_at(at, pos));
            return;
        }
        if let Some(pic) = r.picture_info()
            && let Some(hit) = r
                .geometry()
                .object(&pic.pos, page)
                .filter(|h| h.page == page)
        {
            let b = hit.bounds();
            if self.crop_mode && hit.spin.deg == 0. {
                for (hx, hy, edges) in crop_handles(b) {
                    if (x - hx).abs() < 9. / scale && (y - hy).abs() < 9. / scale {
                        self.gesture = self.gesture(
                            page,
                            (x, y),
                            Kind::Crop {
                                hit,
                                crop: pic.crop,
                                edges,
                            },
                            e.modifiers,
                        );
                        cx.notify();
                        return;
                    }
                }
            }
            if !self.crop_mode
                && (x - (b.x + b.w)).abs() < 8. / scale
                && (y - (b.y + b.h)).abs() < 8. / scale
            {
                self.gesture = self.gesture(
                    page,
                    (x, y),
                    Kind::Picture { hit, resize: true },
                    e.modifiers,
                );
                return;
            }
        }
        self.crop_mode = false;
        if let Some(hit) = r.geometry().object_at(page, x, y, reach).filter(|h| {
            matches!(
                r.engine()
                    .doc
                    .para_at(&h.pos())
                    .and_then(|p| p.object_at(h.off)),
                Some(InlineObject::Shape { .. } | InlineObject::Graphic { .. })
            )
        }) {
            self.apply_input(w, cx, |r| r.select_object(hit.pos()));
            if let Some(o) = self.canvas.reader.as_ref().and_then(|r| r.object_info()) {
                self.tab = match o["kind"].as_str() {
                    Some("shape") => 14,
                    Some("smartArt") => 15,
                    _ => 16,
                };
            }
            self.dragging = false;
            cx.notify();
            return;
        }
        if let Some(hit) = r.geometry().object_at(page, x, y, reach).filter(|h| {
            matches!(
                r.engine()
                    .doc
                    .para_at(&h.pos())
                    .and_then(|p| p.object_at(h.off)),
                Some(InlineObject::Image { .. })
            )
        }) {
            let pos = hit.pos();
            self.apply_input(w, cx, |r| r.select_object(pos));
            self.tab = 7;
            self.gesture = self.gesture(
                page,
                (x, y),
                Kind::Picture { hit, resize: false },
                e.modifiers,
            );
            return;
        }
        if let Some(mut target) =
            resize::resize_target(r.geometry(), &r.engine().doc, page, x, y, reach)
        {
            if e.click_count >= 2 && matches!(target.edge, resize::Edge::Column(_)) {
                let _ = self.try_edit(
                    "table.fitColumn",
                    &json!({"page":page,"x":x,"y":y,"reach":reach}),
                    w,
                    cx,
                );
                self.dragging = false;
                return;
            }
            target.limit_to_selection(r.engine(), y);
            self.tab = 6;
            self.gesture = self.gesture(page, (x, y), Kind::TableResize(target), e.modifiers);
            cx.notify();
            return;
        }
        if let Some(t) = table::target_at(
            r.geometry(),
            &r.engine().doc,
            StoryRef::Body,
            page,
            x,
            y,
            reach,
        ) {
            let moving = matches!(t.spot, table::Spot::Handle);
            let insertion = matches!(
                t.spot,
                table::Spot::InsertRow(_) | table::Spot::InsertColumn(_)
            );
            let cmd = if insertion {
                "table.insertAt"
            } else {
                "table.selectAt"
            };
            let _ = self.try_edit(
                cmd,
                &json!({"page":page,"x":x,"y":y,"extend":e.modifiers.shift,"reach":reach}),
                w,
                cx,
            );
            self.tab = 6;
            if !insertion {
                self.gesture = self.gesture(
                    page,
                    (x, y),
                    if moving {
                        Kind::TableMove(t.geom)
                    } else {
                        Kind::TableSelect
                    },
                    e.modifiers,
                );
            }
            cx.notify();
            return;
        }
        let was_table = r.table_info().is_some();
        self.mouse_selection(e.position, e.modifiers.shift, e.click_count, w, cx);
        if !was_table
            && self
                .canvas
                .reader
                .as_ref()
                .is_some_and(|r| r.table_info().is_some())
        {
            self.tab = 6;
        }
    }
    pub(super) fn pointer_move(
        &mut self,
        e: &gpui::MouseMoveEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(page) = self.gesture.as_ref().map(|g| g.page) else {
            self.mouse_selection(e.position, true, 1, w, cx);
            return;
        };
        let ink = self.gesture.as_ref().is_some_and(|g| {
            matches!(g.kind, Kind::Ink { .. } | Kind::InkMove | Kind::Crop { .. })
        });
        let end_page = if ink {
            page
        } else {
            self.page_for(e.position).unwrap_or(page)
        };
        let Some(at) = self.on_page(end_page, e.position) else {
            return;
        };
        if let Some(g) = &mut self.gesture {
            g.end_page = end_page;
            g.end = at;
            g.shift = e.modifiers.shift;
            g.ctrl = e.modifiers.control;
            if let Kind::Ink { points, .. } = &mut g.kind {
                push_ink_point(points, [at.0, at.1]);
            }
        }
        if let Some(g) = &self.gesture
            && matches!(g.kind, Kind::TableSelect)
        {
            let args = json!({"page":g.page,"x":g.start.0,"y":g.start.1,"toX":at.0,"toY":at.1,"extend":g.shift,"reach":4./self.canvas.factor(self.shell.zoom)});
            let _ = self.try_edit("table.selectAt", &args, w, cx);
        }
        cx.notify();
    }
    pub(super) fn pointer_up(
        &mut self,
        e: &gpui::MouseUpEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.dragging {
            return;
        }
        self.dragging = false;
        let Some(mut g) = self.gesture.take() else {
            self.paint_brush(w, cx);
            return;
        };
        if self
            .viewport_bounds
            .is_some_and(|b| !b.contains(&e.position))
        {
            cx.notify();
            return;
        }
        if self.canvas.reader.as_ref().is_none_or(|r| {
            r.engine().document_id() != g.document || r.engine().rev() != g.revision
        }) {
            cx.notify();
            return;
        }
        let dx = g.end.0 - g.start.0;
        let dy = g.end.1 - g.start.1;
        let moved = dx.abs() + dy.abs() > 2.;
        let reach = 4. / self.canvas.factor(self.shell.zoom);
        if let Kind::Ink { points, .. } = &mut g.kind
            && let Some((x, y)) = self.on_page(g.page, e.position)
        {
            push_ink_point(points, [x, y]);
        }
        match g.kind {
            Kind::Crop { hit, crop, edges } if moved => {
                let (crop, b) = crop_drag(&hit, crop, edges, dx, dy);
                let _=self.try_edit("picture.crop", &json!({"left":crop[0],"top":crop[1],"right":crop[2],"bottom":crop[3],"width":b.w,"height":b.h}),w,cx);
            }
            Kind::Crop { .. } => {}
            Kind::Ink {
                mode,
                mut points,
                color,
                width,
            } => {
                if self
                    .canvas
                    .reader
                    .as_ref()
                    .is_none_or(|r| r.engine().view.draw.mode != mode)
                {
                    return;
                }
                match mode {
                    DrawMode::Pen(tool) => {
                        if points.len() == 1 {
                            points.push([points[0][0] + 0.1, points[0][1] + 0.1]);
                        }
                        let _=self.try_edit("draw.stroke",&json!({"page":g.page,"points":points,"tool":tool.name(),"color":format!("{color:06X}"),"width":width}),w,cx);
                    }
                    DrawMode::Lasso if points.len() >= 3 => {
                        let _ = self.try_edit(
                            "draw.lasso",
                            &json!({"page":g.page,"points":points}),
                            w,
                            cx,
                        );
                    }
                    DrawMode::Eraser => {
                        let result = self.try_edit(
                            "draw.erase",
                            &json!({"page":g.page,"points":eraser_samples(&points)}),
                            w,
                            cx,
                        );
                        if result.is_err_and(|e| e.contains("no ink stroke there")) {
                            self.shell.notice = None;
                        }
                    }
                    _ => {}
                }
            }
            Kind::InkMove if moved => {
                let _ = self.try_edit("draw.lassoMove", &json!({"dx":dx,"dy":dy}), w, cx);
            }
            Kind::InkMove => {}
            Kind::TableSelect => self.paint_brush(w, cx),
            Kind::TableResize(_) | Kind::TableMove(_) if !moved => {}
            Kind::TableResize(_) => {
                let _=self.try_edit("table.resizeDrag",&json!({"page":g.page,"x":g.start.0,"y":g.start.1,"toX":g.end.0,"toY":g.end.1,"shift":g.shift,"ctrl":g.ctrl,"reach":reach}),w,cx);
            }
            Kind::TableMove(_) => {
                let _=self.try_edit("table.moveDrag",&json!({"page":g.page,"x":g.start.0,"y":g.start.1,"toX":g.end.0,"toY":g.end.1,"reach":reach}),w,cx);
            }
            Kind::Picture { hit, resize } if moved => {
                let args = if resize {
                    let sx = ((hit.bounds().w + dx) / hit.bounds().w.max(1.)).clamp(0.01, 100.);
                    let sy = ((hit.bounds().h + dy) / hit.bounds().h.max(1.)).clamp(0.01, 100.);
                    let factor = sx.max(sy);
                    json!({"width":(hit.rect.w*if g.shift{sx}else{factor}).clamp(1.,4000.),"height":(hit.rect.h*if g.shift{sy}else{factor}).clamp(1.,4000.),"lockAspect":!g.shift})
                } else if hit.wrap == Wrap::Inline {
                    let pos = self.canvas.reader.as_ref().and_then(|r| {
                        r.geometry()
                            .hit(g.end_page, g.end.0, g.end.1, StoryRef::Body)
                    });
                    let Some(pos) = pos else {
                        return;
                    };
                    json!({"to":pos})
                } else {
                    json!({"page":g.end_page,"x":hit.rect.x+dx,"y":hit.rect.y+dy})
                };
                let cmd = if resize {
                    "picture.size"
                } else if g.ctrl {
                    "arrange.copyTo"
                } else {
                    "arrange.bounds"
                };
                let _ = self.try_edit(cmd, &args, w, cx);
            }
            Kind::Picture { .. } => {}
        }
        cx.notify();
    }
    fn paint_brush(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self
            .canvas
            .reader
            .as_ref()
            .is_some_and(|r| r.engine().painter.is_some())
        {
            let _ = self.try_edit("edit.pasteFormat", &json!({}), w, cx);
        }
    }
    pub(super) fn paint_authoring(&self, page: usize, bounds: Bounds<Pixels>, w: &mut Window) {
        let Some(r) = self.canvas.reader.as_ref() else {
            return;
        };
        let scale = self.canvas.factor(self.shell.zoom);
        let convert = |b: Rect| {
            Bounds::new(
                point(
                    bounds.origin.x + px(b.x * scale),
                    bounds.origin.y + px(b.y * scale),
                ),
                size(px(b.w * scale), px(b.h * scale)),
            )
        };
        let line = |b: Rect, w: &mut Window| {
            w.paint_quad(fill(convert(b), rgb(0x315fa8)));
        };
        if r.engine().merge.highlight {
            for rect in r.merge_field_rects(page) {
                w.paint_quad(fill(convert(rect), rgba(0x60606035)));
            }
        }
        let outline = |b: Rect, w: &mut Window| {
            let t = 1.5 / scale;
            for q in [
                Rect::new(b.x, b.y, b.w, t),
                Rect::new(b.x, b.y + b.h - t, b.w, t),
                Rect::new(b.x, b.y, t, b.h),
                Rect::new(b.x + b.w - t, b.y, t, b.h),
            ] {
                line(q, w);
            }
        };
        if let Some(selection) =
            lasso_selection(r.engine()).filter(|s| s.page == page && !r.engine().view.hide_ink)
        {
            for pos in &selection.items {
                if let Some(hit) = r.geometry().object(pos, page) {
                    outline(hit.bounds(), w);
                }
            }
        }
        if let Some(range) = r.engine().cell_range() {
            for (pi, b) in table::cell_rects(r.geometry(), &r.engine().doc, range) {
                if pi == page {
                    w.paint_quad(fill(convert(b), rgba(0x4285f430)));
                }
            }
        }
        if let Some(pic) = r
            .picture_info()
            .and_then(|p| r.geometry().object(&p.pos, page))
            .filter(|h| h.page == page)
        {
            let b = pic.bounds();
            outline(b, w);
            if self.crop_mode && pic.spin.deg == 0. {
                let h = 8. / scale;
                for (x, y, _) in crop_handles(b) {
                    w.paint_quad(fill(
                        convert(Rect::new(x - h / 2., y - h / 2., h, h)),
                        rgb(0x151515),
                    ));
                }
            } else {
                let h = 7. / scale;
                line(Rect::new(b.x + b.w - h / 2., b.y + b.h - h / 2., h, h), w);
            }
        }
        if let Some((tp, _, _)) = r.engine().sel.focus.path.cell() {
            let (a, b) = table::caret_handles(
                r.geometry(),
                &r.engine().doc,
                r.engine().sel.focus.story,
                &tp,
                page,
            );
            for b in [a, b].into_iter().flatten() {
                outline(b, w);
            }
        }
        let Some(g) = &self.gesture else {
            return;
        };
        if page != g.end_page {
            return;
        }
        let (dx, dy) = (g.end.0 - g.start.0, g.end.1 - g.start.1);
        match &g.kind {
            Kind::Crop { hit, crop, edges } => {
                let (_, b) = crop_drag(hit, *crop, *edges, dx, dy);
                let old = hit.rect;
                for q in [
                    Rect::new(old.x, old.y, (b.x - old.x).max(0.), old.h),
                    Rect::new(b.x + b.w, old.y, (old.x + old.w - b.x - b.w).max(0.), old.h),
                    Rect::new(b.x, old.y, b.w, (b.y - old.y).max(0.)),
                    Rect::new(b.x, b.y + b.h, b.w, (old.y + old.h - b.y - b.h).max(0.)),
                ] {
                    w.paint_quad(fill(convert(q), rgba(0x00000060)));
                }
                outline(b, w);
            }
            Kind::Ink {
                mode,
                points,
                color,
                width,
            } => {
                if *mode != DrawMode::Eraser {
                    let alpha = if mode.pen().is_some_and(|t| t.name() == "highlighter") {
                        90
                    } else {
                        255
                    };
                    let mut path = gpui::PathBuilder::stroke(px(width * scale));
                    for (i, [x, y]) in points.iter().enumerate() {
                        let p = point(
                            bounds.origin.x + px(x * scale),
                            bounds.origin.y + px(y * scale),
                        );
                        if i == 0 {
                            path.move_to(p);
                        } else {
                            path.line_to(p);
                        }
                    }
                    if let Ok(path) = path.build() {
                        w.paint_path(path, rgba((color << 8) | alpha));
                    }
                }
            }
            Kind::InkMove => {
                if let Some(selection) = lasso_selection(r.engine()).filter(|s| s.page == page) {
                    for pos in &selection.items {
                        if let Some(hit) = r.geometry().object(pos, page) {
                            let mut b = hit.bounds();
                            b.x += dx;
                            b.y += dy;
                            outline(b, w);
                        }
                    }
                }
            }
            Kind::Picture { hit, resize } => {
                let mut b = hit.bounds();
                if *resize {
                    let sx = ((b.w + dx) / b.w.max(1.)).max(0.01);
                    let sy = ((b.h + dy) / b.h.max(1.)).max(0.01);
                    b.w *= if g.shift { sx } else { sx.max(sy) };
                    b.h *= if g.shift { sy } else { sx.max(sy) };
                } else {
                    b.x += dx;
                    b.y += dy;
                }
                outline(b, w);
            }
            Kind::TableMove(t) => outline(
                Rect::new(
                    t.left() + dx,
                    t.top() + dy,
                    t.right() - t.left(),
                    t.bottom() - t.top(),
                ),
                w,
            ),
            Kind::TableResize(t) => {
                let share = if g.shift {
                    resize::Share::LeftOnly
                } else if g.ctrl {
                    resize::Share::Proportional
                } else {
                    resize::Share::Neighbour
                };
                let plan = t.plan(dx, dy, share);
                let widths = plan.widths.unwrap_or_else(|| t.widths());
                let mut x = t.left() + plan.indent_by.unwrap_or(0.);
                let top = t.top();
                let heights: Vec<f32> = t
                    .rows
                    .iter()
                    .map(|row| {
                        plan.heights
                            .iter()
                            .find(|(i, _)| *i == row.row)
                            .map_or(row.bottom - row.top, |(_, h)| *h)
                    })
                    .collect();
                let height: f32 = heights.iter().sum();
                for width in &widths {
                    line(Rect::new(x, top, 1. / scale, height), w);
                    x += width;
                }
                line(Rect::new(x, top, 1. / scale, height), w);
                let left = t.left() + plan.indent_by.unwrap_or(0.);
                let mut y = top;
                for h in heights {
                    line(Rect::new(left, y, x - left, 1. / scale), w);
                    y += h;
                }
                line(Rect::new(left, y, x - left, 1. / scale), w);
            }
            Kind::TableSelect => {}
        }
    }
}

fn push_ink_point(points: &mut Vec<[f32; 2]>, point: [f32; 2]) {
    if !point.iter().all(|v| v.is_finite())
        || points
            .last()
            .is_some_and(|p| (p[0] - point[0]).hypot(p[1] - point[1]) < 0.4)
    {
        return;
    }
    if points.len() >= 5000 {
        *points = points.iter().step_by(2).copied().collect();
    }
    points.push(point);
}

/// Uniform page-space sampling catches strokes crossed between pointer events.
fn eraser_samples(points: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let Some(first) = points.first() else {
        return Vec::new();
    };
    let length: f32 = points
        .windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .sum();
    let step = (length / 510.).max(2.);
    let mut out = vec![*first];
    let mut until = step;
    for pair in points.windows(2) {
        let [mut a, b] = [pair[0], pair[1]];
        let mut distance = (b[0] - a[0]).hypot(b[1] - a[1]);
        while distance >= until && out.len() < 511 {
            let t = until / distance;
            a = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            out.push(a);
            distance -= until;
            until = step;
        }
        until = (until - distance).max(0.01);
    }
    if let Some(last) = points.last() {
        out.push(*last);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext};
    use joyword_shell::{
        authoring::{Pos, image_bytes},
        reader::Reader,
    };
    use std::sync::atomic::AtomicBool;

    #[test]
    fn crop_handles_respect_source_edges_flips_restore_and_minimum_visible_area() {
        let sample = Reader::from_bytes(
            "sample",
            include_bytes!("../../../assets/samples/mixed-media.docx"),
            &AtomicBool::new(false),
        )
        .unwrap();
        let bytes = sample
            .engine()
            .doc
            .media
            .values()
            .find_map(|b| image_bytes(b).ok())
            .unwrap();
        let mut r = Reader::blank(&AtomicBool::new(false)).unwrap();
        r.execute("insert.picture", &bytes).unwrap();
        r.select_object(Pos::body(0, 0)).unwrap();
        let info = r.picture_info().unwrap();
        let mut hit = r.geometry().object(&info.pos, 0).unwrap();
        hit.rect.w = 200.;
        hit.rect.h = 100.;
        let (crop, frame) = crop_drag(&hit, [0.; 4], (1, 0), -50., 0.);
        assert_eq!(crop, [0., 0., 0.25, 0.]);
        assert_eq!(frame.w, 150.);
        hit.spin.flip_h = true;
        let (crop, frame) = crop_drag(&hit, [0.; 4], (-1, 0), 50., 0.);
        assert_eq!(crop, [0., 0., 0.25, 0.]);
        assert_eq!(frame.x, hit.rect.x + 50.);
        hit.rect = frame;
        let (restored, frame) = crop_drag(&hit, crop, (-1, 0), -50., 0.);
        assert_eq!(restored, [0.; 4]);
        assert_eq!(frame.w, 200.);
        let (crop, frame) = crop_drag(&hit, [0.; 4], (1, 1), -10000., -10000.);
        assert!(crop[0] + crop[2] <= 0.95 && crop[1] + crop[3] <= 0.95);
        assert!(frame.w >= 1. && frame.h >= 1.);
    }

    #[test]
    fn eraser_sampling_follows_segments_and_respects_the_point_budget() {
        let samples = eraser_samples(&[[0., 0.], [100., 0.], [100., 100.]]);
        assert!(
            samples
                .iter()
                .any(|p| (p[0] - 50.).abs() < 1. && p[1] == 0.)
        );
        assert!(
            samples
                .iter()
                .any(|p| p[0] == 100. && (p[1] - 50.).abs() < 1.)
        );
        assert_eq!(samples.last(), Some(&[100., 100.]));
        let long = eraser_samples(&[[0., 0.], [10000., 0.], [10000., 10000.]]);
        assert!(long.len() <= 512);
        assert_eq!(long.last(), Some(&[10000., 10000.]));
    }

    #[gpui::test]
    fn header_footer_clicks_never_redirect_typing_to_the_body(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(JoyWord::new);
        view.update(cx, |v, cx| {
            let mut r = Reader::blank(&AtomicBool::new(false)).unwrap();
            r.edit_command("document.setText", &json!({"text":"Body"}))
                .unwrap();
            r.edit_command("insert.editHeader", &json!({})).unwrap();
            r.edit_command("text.insert", &json!({"text":"Header"}))
                .unwrap();
            let doc = r.engine().document_id();
            v.canvas.reader = Some(r);
            v.install_input(doc, cx);
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        view.update_in(cx, |v, w, cx| {
            let r = v.canvas.reader.as_ref().unwrap();
            let header = r.engine().story();
            let page = &r.geometry().pages[0];
            let scale = v.canvas.factor(v.shell.zoom);
            let bounds = v.page_bounds[&0];
            let at = |y: f32| {
                point(
                    bounds.origin.x + px(page.body.x * scale),
                    bounds.origin.y + px(y * scale),
                )
            };
            let head = at(page.body.y * 0.5);
            let body = at(page.body.y + 6.);
            let foot = at((page.h + page.body.bottom()) * 0.5);
            let click = |v: &mut JoyWord,
                         position,
                         click_count,
                         w: &mut Window,
                         cx: &mut Context<JoyWord>| {
                v.pointer_down(
                    0,
                    &MouseDownEvent {
                        position,
                        click_count,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
            };
            click(v, head, 1, w, cx);
            let r = v.canvas.reader.as_mut().unwrap();
            assert_eq!(r.engine().story(), header);
            assert_eq!(r.engine().sel.focus.off, 0);
            r.replace_text(None, "7").unwrap();
            assert_eq!(r.engine().doc.plain_text(header), "7Header");
            assert!(r.scene().options.display.dim_body);
            click(v, body, 1, w, cx);
            assert_eq!(v.canvas.reader.as_ref().unwrap().engine().story(), header);
            click(v, foot, 2, w, cx);
            let r = v.canvas.reader.as_mut().unwrap();
            assert!(r.engine().in_header_footer());
            let footer = r.engine().story();
            assert_ne!(footer, header);
            r.replace_text(None, "Footer").unwrap();
            click(v, body, 2, w, cx);
            let r = v.canvas.reader.as_ref().unwrap();
            assert_eq!(r.engine().story(), StoryRef::Body);
            assert_eq!(r.engine().doc.plain_text(StoryRef::Body), "Body");
            assert_eq!(r.engine().doc.plain_text(footer), "Footer");
            assert!(!r.scene().options.display.dim_body);
            click(v, head, 2, w, cx);
            assert_eq!(v.canvas.reader.as_ref().unwrap().engine().story(), header);
        });
    }

    #[gpui::test]
    fn picture_drag_is_draft_until_release_cancel_and_stale_guard(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(JoyWord::new);
        view.update(cx, |v, cx| {
            let sample = Reader::from_bytes(
                "sample",
                include_bytes!("../../../assets/samples/mixed-media.docx"),
                &AtomicBool::new(false),
            )
            .unwrap();
            let bytes = sample
                .engine()
                .doc
                .media
                .values()
                .find_map(|b| image_bytes(b).ok())
                .unwrap();
            let mut r = Reader::blank(&AtomicBool::new(false)).unwrap();
            r.execute("insert.picture", &bytes).unwrap();
            r.select_object(Pos::body(0, 0)).unwrap();
            r.execute(
                "picture.size",
                &json!({"width":100.,"height":80.,"lockAspect":false}),
            )
            .unwrap();
            let doc = r.engine().document_id();
            v.canvas.reader = Some(r);
            v.install_input(doc, cx);
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let (start, end, depth) = view.read_with(cx, |v, _| {
            let r = v.canvas.reader.as_ref().unwrap();
            let hit = r.geometry().object(&Pos::body(0, 0), 0).unwrap().bounds();
            let b = v.page_bounds[&0];
            let scale = v.canvas.factor(v.shell.zoom);
            let p = point(
                b.origin.x + px((hit.x + hit.w) * scale),
                b.origin.y + px((hit.y + hit.h) * scale),
            );
            (
                p,
                point(p.x + px(20. * scale), p.y + px(16. * scale)),
                r.engine().undo_depth(),
            )
        });
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.pointer_down(
                    0,
                    &MouseDownEvent {
                        position: start,
                        click_count: 1,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                assert!(v.gesture.is_some());
                v.pointer_move(
                    &MouseMoveEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                let r = v.canvas.reader.as_ref().unwrap();
                assert_eq!(r.engine().undo_depth(), depth);
                assert_eq!(r.picture_info().unwrap().width, 100.);
            })
        });
        cx.simulate_keystrokes("escape");
        view.read_with(cx, |v, _| {
            assert!(v.gesture.is_none());
            assert_eq!(
                v.canvas
                    .reader
                    .as_ref()
                    .unwrap()
                    .picture_info()
                    .unwrap()
                    .width,
                100.
            );
        });
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.pointer_down(
                    0,
                    &MouseDownEvent {
                        position: start,
                        click_count: 1,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                v.pointer_move(
                    &MouseMoveEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                v.pointer_up(
                    &MouseUpEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                let r = v.canvas.reader.as_ref().unwrap();
                assert_eq!(r.engine().undo_depth(), depth + 1);
                assert!((r.picture_info().unwrap().width - 120.).abs() < 0.01);
                assert!((r.picture_info().unwrap().height - 96.).abs() < 0.01);
                v.run_format("edit.undo", &json!({}), w, cx);
                assert_eq!(
                    v.canvas
                        .reader
                        .as_ref()
                        .unwrap()
                        .picture_info()
                        .unwrap()
                        .width,
                    100.
                );
                v.pointer_down(
                    0,
                    &MouseDownEvent {
                        position: start,
                        click_count: 1,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                v.pointer_move(
                    &MouseMoveEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                // An independent version change invalidates a pending mouse edit.
                v.canvas
                    .reader
                    .as_mut()
                    .unwrap()
                    .execute("picture.size", &json!({"width":90.}))
                    .unwrap();
                v.pointer_up(
                    &MouseUpEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                assert_eq!(
                    v.canvas
                        .reader
                        .as_ref()
                        .unwrap()
                        .picture_info()
                        .unwrap()
                        .width,
                    90.
                );
            })
        });
    }
    #[gpui::test]
    fn table_border_drag_one_history_step_and_undo(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(JoyWord::new);
        view.update(cx, |v, cx| {
            let mut r = Reader::blank(&AtomicBool::new(false)).unwrap();
            r.execute("insert.table", &json!({"rows":2,"cols":2}))
                .unwrap();
            let doc = r.engine().document_id();
            v.canvas.reader = Some(r);
            v.install_input(doc, cx);
        });
        cx.update(|w, cx| w.draw(cx).clear(cx));
        let (start, end, old, depth) = view.read_with(cx, |v, _| {
            let r = v.canvas.reader.as_ref().unwrap();
            let caret = r.geometry().caret(&r.engine().sel.focus).unwrap();
            let target = (1..600)
                .find_map(|x| {
                    resize::resize_target(
                        r.geometry(),
                        &r.engine().doc,
                        0,
                        x as f32,
                        caret.top + caret.height / 2.,
                        1.,
                    )
                    .filter(|t| t.edge == resize::Edge::Column(1))
                })
                .unwrap();
            let x = target.cols[1];
            let y = caret.top + caret.height / 2.;
            let b = v.page_bounds[&0];
            let scale = v.canvas.factor(v.shell.zoom);
            let p = point(b.origin.x + px(x * scale), b.origin.y + px(y * scale));
            (
                p,
                point(p.x + px(20. * scale), p.y),
                r.engine()
                    .doc
                    .table(StoryRef::Body, &joyword_shell::authoring::DocPath(vec![0]))
                    .unwrap()
                    .grid
                    .clone(),
                r.engine().undo_depth(),
            )
        });
        cx.update(|w, cx| {
            view.update(cx, |v, cx| {
                v.pointer_down(
                    0,
                    &MouseDownEvent {
                        position: start,
                        click_count: 1,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                assert!(matches!(
                    v.gesture.as_ref().map(|g| &g.kind),
                    Some(Kind::TableResize(_))
                ));
                v.pointer_move(
                    &MouseMoveEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                assert_eq!(
                    v.canvas.reader.as_ref().unwrap().engine().undo_depth(),
                    depth
                );
                v.pointer_up(
                    &MouseUpEvent {
                        position: end,
                        ..Default::default()
                    },
                    w,
                    cx,
                );
                let r = v.canvas.reader.as_ref().unwrap();
                assert_eq!(r.engine().undo_depth(), depth + 1);
                assert_ne!(
                    r.engine()
                        .doc
                        .table(StoryRef::Body, &joyword_shell::authoring::DocPath(vec![0]))
                        .unwrap()
                        .grid,
                    old
                );
                v.run_format("edit.undo", &json!({}), w, cx);
                assert_eq!(
                    v.canvas
                        .reader
                        .as_ref()
                        .unwrap()
                        .engine()
                        .doc
                        .table(StoryRef::Body, &joyword_shell::authoring::DocPath(vec![0]))
                        .unwrap()
                        .grid,
                    old
                );
            })
        });
    }
}
