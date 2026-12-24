use crate::desktop::{Desktop, Pending};
use gpui_kit::{prelude::*, *};
use joysheet_app::geometry::{AxisLine, COL_HEADER, GridLayout, ROW_HEADER, SheetGeometry};
use joysheet_engine::{core::CellRef, model::Sheet};
use serde_json::json;

#[derive(Clone, Copy)]
pub struct ScrollDrag {
    pub horizontal: bool,
    pub offset: f32,
    pub travel: f32,
    pub max: f64,
}
pub struct ScrollAxis {
    pub start: f32,
    pub thumb: f32,
    pub travel: f32,
    pub max: f64,
}
pub fn scroll_axis(viewport: f32, scroll: f64, used: f64, limit: f64) -> ScrollAxis {
    let viewport = viewport.max(1.);
    let extent = used.max(viewport as f64 * 2.).max(scroll + viewport as f64).min(limit).max(viewport as f64);
    let max = (extent - viewport as f64).max(0.);
    let thumb = (viewport as f64 * viewport as f64 / extent).clamp(24f64.min(viewport as f64), viewport as f64) as f32;
    let travel = (viewport - thumb).max(0.);
    ScrollAxis { start: if max > 0. { (scroll / max).clamp(0., 1.) as f32 * travel } else { 0. }, thumb, travel, max }
}
pub fn axes(layout: &joysheet_app::geometry::GridLayout, geo: &joysheet_app::geometry::SheetGeometry) -> (ScrollAxis, ScrollAxis) {
    let end = geo.used_end;
    (
        scroll_axis(
            layout.width - ROW_HEADER,
            layout.scroll_x,
            geo.cols.start(end.col.saturating_add(2).min(joysheet_engine::core::MAX_COLS)) * layout.zoom,
            geo.cols.start(joysheet_engine::core::MAX_COLS) * layout.zoom,
        ),
        scroll_axis(
            layout.height - COL_HEADER,
            layout.scroll_y,
            geo.rows.start(end.row.saturating_add(2).min(joysheet_engine::core::MAX_ROWS)) * layout.zoom,
            geo.rows.start(joysheet_engine::core::MAX_ROWS) * layout.zoom,
        ),
    )
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ResizeAxis {
    Column,
    Row,
}

impl ResizeAxis {
    pub fn cursor(self) -> CursorStyle {
        match self {
            Self::Column => CursorStyle::ResizeColumn,
            Self::Row => CursorStyle::ResizeRow,
        }
    }

    // Hover and mouse-down share the divider pixel and four logical pixels on either side.
    pub fn handles(self, layout: &GridLayout) -> impl Iterator<Item = (AxisLine, Bounds<Pixels>)> {
        let (lines, start, end) = match self {
            Self::Column => (&layout.cols, ROW_HEADER, layout.width),
            Self::Row => (&layout.rows, COL_HEADER, layout.height),
        };
        lines.iter().copied().filter_map(move |line| {
            let edge = line.start + line.size;
            if edge > end {
                return None;
            }
            let low = (edge - 4.5).max(start);
            let high = (edge + 4.5).min(end);
            let area = match self {
                Self::Column => Bounds::new(point(px(low), px(0.)), size(px(high - low), px(COL_HEADER))),
                Self::Row => Bounds::new(point(px(0.), px(low)), size(px(ROW_HEADER), px(high - low))),
            };
            Some((line, area))
        })
    }
}

pub struct DimensionDrag {
    pub axis: ResizeAxis,
    pub index: u32,
    pub origin: f32,
    pub size: f32,
    pub delta: f32,
    pub boundary: f32,
    pub doc: u64,
    pub sheet: usize,
    pub revision: u64,
}

// GPUI 0.3.12 queues the new Windows cursor after dispatch or paint. Request WM_SETCURSOR
// behind that update on transitions, even if the pointer stops moving on the divider.
#[cfg(target_os = "windows")]
pub(crate) fn sync_resize_cursor(
    handle: u64,
    hitboxes: Vec<(Hitbox, CursorStyle)>,
    dragging: Option<CursorStyle>,
    window: &mut Window,
    cx: &mut App,
) {
    let active = window.use_state(cx, |_, _| std::cell::Cell::new(None));
    let sync = move |window: &Window, cx: &mut App| {
        let resize = dragging.or_else(|| hitboxes.iter().find_map(|(h, cursor)| h.is_hovered(window).then_some(*cursor)));
        if active.read(cx).replace(resize) != resize && window.is_window_hovered() {
            cx.defer(move |_| joysheet_platform::windows::refresh_client_cursor(handle));
        }
    };
    sync(window, cx);
    window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Capture {
            sync(window, cx);
        }
    });
}

fn scrolled_drag_target(sheet: &Sheet, geometry: &SheetGeometry, layout: &GridLayout, x: f32, y: f32) -> Option<((f64, f64), Option<CellRef>)> {
    if layout.width <= ROW_HEADER + 2. || layout.height <= COL_HEADER + 2. {
        return None;
    }
    let speed = |position, start, end, step: f64| {
        if end <= start {
            0.
        } else if position < start + 16. {
            -step
        } else if position > end - 16. {
            step
        } else {
            0.
        }
    };
    let dx = speed(x, ROW_HEADER, layout.width, 12.);
    let dy = speed(y, COL_HEADER, layout.height, 16.);
    if dx == 0. && dy == 0. {
        return None;
    }
    let next = GridLayout::new(sheet, geometry, layout.scroll_x + dx, layout.scroll_y + dy, layout.width, layout.height);
    let scroll = (next.scroll_x, next.scroll_y);
    if scroll == (layout.scroll_x, layout.scroll_y) {
        return None;
    }
    let hit = next.hit(x.clamp(ROW_HEADER + 1., next.width - 1.), y.clamp(COL_HEADER + 1., next.height - 1.));
    Some((scroll, hit))
}

impl Desktop {
    pub(crate) fn grid_input_blocked(&self) -> bool {
        self.validation_prompt.is_some() || self.confirm_close || self.trust_request.is_some() || self.palette_open || self.preview.is_some()
    }

    pub fn begin_dimension_drag(&mut self, x: f32, y: f32, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.draft.is_some() {
            return false;
        }
        let (axis, origin) = if y < COL_HEADER && x >= ROW_HEADER {
            (ResizeAxis::Column, x)
        } else if x < ROW_HEADER && y >= COL_HEADER {
            (ResizeAxis::Row, y)
        } else {
            return false;
        };
        let Some((line, _)) = axis.handles(&self.layout).find(|(_, area)| area.contains(&point(px(x), px(y)))) else { return false };
        let Some(v) = self.view() else { return false };
        self.resize_drag = Some(DimensionDrag {
            axis,
            index: line.index,
            origin,
            size: line.size / self.layout.zoom as f32,
            delta: 0.,
            boundary: line.start + line.size,
            doc: v.doc,
            sheet: v.sheet,
            revision: v.revision,
        });
        self.focus_grid(window, cx);
        cx.notify();
        true
    }
    pub fn finish_dimension_drag(&mut self, cx: &mut Context<Self>) {
        let Some(d) = self.resize_drag.take() else { return };
        cx.notify();
        if d.delta.abs() < 1. || !self.view().is_some_and(|v| v.doc == d.doc && v.sheet == d.sheet) {
            return;
        }
        let pixels = (d.size + d.delta / self.layout.zoom as f32).clamp(8., if d.axis == ResizeAxis::Column { 1800. } else { 546. });
        let (id, p) = if d.axis == ResizeAxis::Column {
            let name = joysheet_engine::core::col_to_letters(d.index);
            ("home.columnWidth", json!({"cols":format!("{name}:{name}"),"width":pixels}))
        } else {
            ("home.rowHeight", json!({"rows":format!("{0}:{0}",d.index+1),"height":pixels}))
        };
        match self.engine.submit_guarded(id, p, self.target(), Some(d.revision)) {
            Ok(ticket) => self.pending.push(Pending { ticket, after: Default::default(), commit: false, clipboard: false }),
            Err(e) => self.alert(e),
        }
    }
    pub fn auto_scroll_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.grid_input_blocked() {
            self.edge_drag = None;
            return;
        }
        if self.drag_anchor.is_none() && self.reference_pick.is_none() {
            self.edge_drag = None;
            return;
        }
        let Some((x, y)) = self.edge_drag else { return };
        let Some(sheet) = self.view().and_then(|view| view.sheet()) else { return };
        let Some(geometry) = self.geometry.as_ref() else { return };
        // The next target must come from the same scroll position that will be painted.
        let Some((scroll, hit)) = scrolled_drag_target(sheet, geometry, &self.layout, x, y) else { return };
        self.scroll = scroll;
        if let Some(cell) = hit {
            self.update_grid_drag_target(cell, window, cx);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resize_hit(layout: &GridLayout, x: f32, y: f32) -> Option<(CursorStyle, u32)> {
        [ResizeAxis::Column, ResizeAxis::Row]
            .into_iter()
            .find_map(|axis| axis.handles(layout).find(|(_, area)| area.contains(&point(px(x), px(y)))).map(|(line, _)| (axis.cursor(), line.index)))
    }

    #[::core::prelude::v1::test]
    fn resize_cursors_follow_frozen_and_scrolled_header_dividers() {
        let mut sheet = Sheet::new("Headers");
        sheet.freeze = Some((1, 1));
        sheet.zoom = 125;
        let geometry = SheetGeometry::new(&sheet);
        let layout = GridLayout::new(&sheet, &geometry, 23., 6., 600., 300.);
        let hit = |x, y| resize_hit(&layout, x, y);
        let col = ROW_HEADER + (geometry.cols.start(2) * layout.zoom - layout.scroll_x) as f32;
        let row = COL_HEADER + (geometry.rows.start(2) * layout.zoom - layout.scroll_y) as f32;
        for (x, y, index) in [(ROW_HEADER + layout.frozen_width, COL_HEADER + layout.frozen_height, 0), (col, row, 1)] {
            for offset in [-4., 0., 4.] {
                assert_eq!(hit(x + offset, COL_HEADER / 2.), Some((CursorStyle::ResizeColumn, index)));
                assert_eq!(hit(ROW_HEADER / 2., y + offset), Some((CursorStyle::ResizeRow, index)));
            }
            assert_eq!(hit(x + 5., COL_HEADER / 2.), None);
            assert_eq!(hit(ROW_HEADER / 2., y + 5.), None);
            assert_eq!(hit(x, COL_HEADER), None);
            assert_eq!(hit(ROW_HEADER, y), None);
        }
    }

    #[::core::prelude::v1::test]
    fn resize_handles_exclude_the_corner_and_scrollbars() {
        let sheet = Sheet::new("Clipped");
        let geometry = SheetGeometry::new(&sheet);
        let width = geometry.cols.start(1) as f32;
        let height = geometry.rows.start(1) as f32;
        let layout =
            GridLayout::new(&sheet, &geometry, f64::from(width - 2.), f64::from(height - 2.), ROW_HEADER + width + 4., COL_HEADER + height + 4.);
        let hit = |x, y| resize_hit(&layout, x, y);
        assert_eq!(hit(ROW_HEADER - 1., COL_HEADER - 1.), None);
        assert_eq!(hit(ROW_HEADER + 2., 12.), Some((CursorStyle::ResizeColumn, 0)));
        assert_eq!(hit(12., COL_HEADER + 2.), Some((CursorStyle::ResizeRow, 0)));
        assert_eq!(hit(layout.width - 2., 12.), Some((CursorStyle::ResizeColumn, 1)));
        assert_eq!(hit(12., layout.height - 2.), Some((CursorStyle::ResizeRow, 1)));
        assert_eq!(hit(layout.width, 12.), None);
        assert_eq!(hit(12., layout.height), None);
    }

    #[::core::prelude::v1::test]
    fn stationary_edge_drag_advances_the_target_in_the_scrolled_pane() -> Result<(), &'static str> {
        let mut sheet = Sheet::new("Frozen");
        sheet.freeze = Some((1, 1));
        sheet.zoom = 125;
        let geometry = SheetGeometry::new(&sheet);
        let (width, height) = (300., 180.);
        let mut layout = GridLayout::new(&sheet, &geometry, 0., 0., width, height);
        let initial = layout.hit(width - 1., height - 1.).ok_or("initial cell missing")?;
        let mut endpoint = initial;
        for _ in 0..8 {
            let (scroll, hit) = scrolled_drag_target(&sheet, &geometry, &layout, width + 8., height + 8.).ok_or("drag did not scroll")?;
            layout = GridLayout::new(&sheet, &geometry, scroll.0, scroll.1, width, height);
            endpoint = hit.ok_or("scrolled cell missing")?;
            assert_eq!(layout.hit(width - 1., height - 1.), Some(endpoint));
            assert_eq!(layout.hit(ROW_HEADER + 4., COL_HEADER + 4.), Some(CellRef::new(0, 0)));
        }
        assert!(endpoint.row > initial.row);
        assert!(endpoint.col > initial.col);
        let tiny = GridLayout::new(&sheet, &geometry, 0., 0., ROW_HEADER + 1., height);
        assert!(scrolled_drag_target(&sheet, &geometry, &tiny, width, height).is_none());
        Ok(())
    }
}
