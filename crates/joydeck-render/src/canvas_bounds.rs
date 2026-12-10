//! Geometry for the editor's off-slide canvas and its raster window.

use joydeck_model::resolve::{self, Ctx};
use joydeck_model::style::{Effects, Line};
use joydeck_model::{Presentation, Shape, ShapeKind};
use kurbo::{Affine, Point, Rect, Size};

use crate::MAX_SIDE;

const MAX_SPILL: f64 = 2_000.0;
const MAX_DEPTH: usize = 32;
pub const TILE: i64 = 256;

fn magnitude(value: f64) -> f64 {
    if value.is_finite() { value.abs() } else { 0.0 }
}

/// Conservative effect padding in the coordinate space of the effect.
pub(crate) fn spill(line: Option<&Line>, effects: Option<&Effects>, w: f64, h: f64) -> f64 {
    let stroke = line
        .filter(|line| line.fill.as_ref().is_some_and(|fill| !fill.is_none()))
        .map_or(0.0, |line| {
            3.0 * magnitude(line.width.unwrap_or(0.75)) + 1.0
        });
    let Some(effects) = effects else {
        return stroke.min(MAX_SPILL);
    };
    let shadow = effects.outer_shadow.as_ref().map_or(0.0, |shadow| {
        let scale = magnitude(shadow.sx).max(magnitude(shadow.sy)).max(1.0);
        magnitude(shadow.dist)
            + magnitude(shadow.blur)
            + (scale - 1.0) * magnitude(w).max(magnitude(h))
    });
    let glow = effects
        .glow
        .as_ref()
        .map_or(0.0, |glow| magnitude(glow.radius));
    let reflection = effects
        .reflection
        .as_ref()
        .map_or(0.0, |reflection| magnitude(h) + magnitude(reflection.dist));
    stroke.max(shadow).max(glow).max(reflection).min(MAX_SPILL)
}

fn ink_bounds(strokes: &[joydeck_model::InkStroke], parent: Affine) -> Option<Rect> {
    strokes
        .iter()
        .flat_map(|stroke| {
            let legacy = joydeck_model::ink_pressure_is_legacy(&stroke.points);
            stroke.points.iter().filter_map(move |&(x, y, pressure)| {
                let point = Point::new(x, y);
                if !point.is_finite() {
                    return None;
                }
                let radius =
                    joydeck_model::ink_sample_width(magnitude(stroke.width), pressure, legacy)
                        .min(MAX_SPILL);
                let footprint =
                    Rect::from_center_size(point, Size::new(2.0 * radius, 2.0 * radius));
                Some(parent.transform_rect_bbox(footprint))
            })
        })
        .filter(|rect| rect.is_finite())
        .reduce(|left, right| left.union(right))
}

fn paint_bounds(ctx: &Ctx, shape: &Shape, parent: Affine, depth: usize) -> Option<Rect> {
    if shape.hidden || depth > MAX_DEPTH || !parent.is_finite() {
        return None;
    }
    let frame = resolve::xfrm(ctx, shape);
    if !frame.is_finite() {
        return None;
    }
    if let ShapeKind::Ink { strokes } = &shape.kind {
        return ink_bounds(strokes, parent);
    }

    let mut covered = (parent * frame.affine())
        .transform_rect_bbox(Rect::from_origin_size(Point::ORIGIN, (frame.w, frame.h)));
    if !covered.is_finite() {
        return None;
    }

    if let ShapeKind::Group { children, child } = &shape.kind {
        let coordinate_space = parent * frame.child_affine(child);
        for member in children {
            if let Some(rect) = paint_bounds(ctx, member, coordinate_space, depth + 1) {
                covered = covered.union(rect);
            }
        }
    }
    let (line, _) = resolve::line(ctx, shape);
    let (effects, _) = resolve::effects(ctx, shape);
    let padding = spill(Some(&line), effects.as_ref(), frame.w, frame.h);
    let bounds = covered.inflate(padding, padding);
    bounds.is_finite().then_some(bounds)
}

fn fitted_page(pres: &Presentation) -> Rect {
    Rect::from_origin_size(
        Point::ORIGIN,
        (pres.slide_size.width, pres.slide_size.height),
    )
}

fn include<'a>(page: Rect, ctx: &Ctx, shapes: impl IntoIterator<Item = &'a Shape>) -> Rect {
    shapes
        .into_iter()
        .filter_map(|shape| paint_bounds(ctx, shape, Affine::IDENTITY, 0))
        .fold(page, |current, next| current.union(next))
}

pub fn slide_extent(pres: &Presentation, index: usize) -> Rect {
    let page = fitted_page(pres);
    let Some((slide, context)) = pres
        .slides
        .get(index)
        .and_then(|slide| Ctx::for_slide(pres, slide).map(|context| (slide, context)))
    else {
        return page;
    };
    let (layout, master) = resolve::show_master_shapes(slide, context.layout);
    let mut bounds = page;
    if master {
        let master_context = Ctx::for_master(pres, context.master);
        bounds = include(
            bounds,
            &master_context,
            context.master.shapes.iter().filter(|s| s.ph.is_none()),
        );
    }
    if layout && let Some(layout) = context.layout {
        let layout_context = Ctx::for_layout(pres, context.master, layout);
        bounds = include(
            bounds,
            &layout_context,
            layout.shapes.iter().filter(|s| s.ph.is_none()),
        );
    }
    include(bounds, &context, &slide.shapes)
}

pub fn layout_extent(pres: &Presentation, master: usize, layout: Option<usize>) -> Rect {
    let page = fitted_page(pres);
    let Some(master) = pres.masters.get(master) else {
        return page;
    };
    let context = Ctx::for_master(pres, master);
    let Some(layout) = layout.and_then(|i| master.layouts.get(i)) else {
        return include(page, &context, &master.shapes);
    };
    let bounds = if layout.show_master_shapes {
        include(
            page,
            &context,
            master.shapes.iter().filter(|shape| shape.ph.is_none()),
        )
    } else {
        page
    };
    include(
        bounds,
        &Ctx::for_layout(pres, master, layout),
        &layout.shapes,
    )
}

/// An integer raster window relative to the page origin.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Region {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

impl Region {
    pub fn slide(w: u32, h: u32) -> Self {
        Self {
            x: 0,
            y: 0,
            w: w.max(1),
            h: h.max(1),
        }
    }

    fn axes(&self) -> [(i64, i64); 2] {
        let x = i64::from(self.x);
        let y = i64::from(self.y);
        [(x, x + i64::from(self.w)), (y, y + i64::from(self.h))]
    }

    pub fn contains(&self, other: &Self) -> bool {
        self.axes()
            .into_iter()
            .zip(other.axes())
            .all(|((near, far), (other_near, other_far))| near <= other_near && far >= other_far)
    }

    pub fn beyond(&self, slide: (u32, u32)) -> bool {
        *self != Self::slide(slide.0, slide.1)
    }

    pub fn offset(&self) -> (f64, f64) {
        (-f64::from(self.x), -f64::from(self.y))
    }

    pub fn size(&self) -> (u32, u32) {
        (self.w, self.h)
    }
}

fn clip_axis(ink: (f64, f64), view: (i64, i64)) -> Option<(i64, i64)> {
    let (ink_start, ink_end) = ink;
    if !ink_start.is_finite() || !ink_end.is_finite() {
        return None;
    }
    let range = f64::from(i32::MAX) / 2.0;
    let first_tile = view.0.div_euclid(TILE);
    let last_tile = (view.1 + TILE - 1).div_euclid(TILE);
    let near = (ink_start.floor().clamp(-range, range) as i64).max(first_tile * TILE);
    let far = (ink_end.ceil().clamp(-range, range) as i64).min(last_tile * TILE);
    (near < far).then_some((near, far))
}

fn raster_span(ink: (i64, i64), page: u32) -> (i32, u32) {
    let limit = i64::from(MAX_SIDE);
    let page_end = i64::from(page);
    // Give the page priority over off-page pixels when the renderer budget is hit.
    let start = ink.0.min(0).max((page_end - limit).min(0));
    let end = ink.1.max(page_end).min(start + limit);
    (start as i32, (end - start).max(1) as u32)
}

pub fn pasteboard_region(
    slide_px: (u32, u32),
    scale: f64,
    extent: Rect,
    visible: Region,
) -> Region {
    let page = Region::slide(slide_px.0, slide_px.1);
    if !scale.is_finite() || scale <= 0.0 {
        return page;
    }
    let [horizontal, vertical] = visible.axes();
    let Some(horizontal) = clip_axis((extent.x0 * scale, extent.x1 * scale), horizontal) else {
        return page;
    };
    let Some(vertical) = clip_axis((extent.y0 * scale, extent.y1 * scale), vertical) else {
        return page;
    };
    let (x, w) = raster_span(horizontal, page.w);
    let (y, h) = raster_span(vertical, page.h);
    Region { x, y, w, h }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "Test assertions"
)]
mod tests {

    use super::*;
    use joydeck_geom::Xfrm;

    fn black() -> joydeck_model::ColorRef {
        joydeck_model::ColorRef::rgb(joydeck_color::Rgba::BLACK)
    }

    fn deck_with(x: f64, y: f64, w: f64, h: f64) -> Presentation {
        let mut p = Presentation::default();
        let sl = std::sync::Arc::make_mut(&mut p.slides[0]);
        sl.shapes.push(Shape {
            id: joydeck_model::ShapeId(900),
            xfrm: Some(Xfrm::new(x, y, w, h)),
            ..Default::default()
        });
        p
    }

    #[test]
    fn a_slide_with_nothing_off_it_extends_no_further_than_the_slide() {
        let p = deck_with(100.0, 100.0, 50.0, 50.0);
        assert_eq!(
            slide_extent(&p, 0),
            Rect::new(0.0, 0.0, p.slide_size.width, p.slide_size.height)
        );
    }

    #[test]
    fn shapes_off_the_slide_grow_the_extent() {
        let p = deck_with(-200.0, 50.0, 100.0, 80.0);
        let e = slide_extent(&p, 0);
        assert!(e.x0 <= -200.0 && e.x0 > -220.0, "{e:?}");
        assert_eq!(e.y0, 0.0);
        assert_eq!(e.x1, p.slide_size.width);
        // Missing slides are just the page.
        assert_eq!(
            slide_extent(&p, 7),
            Rect::new(0.0, 0.0, p.slide_size.width, p.slide_size.height)
        );
    }

    #[test]
    fn hidden_shapes_and_hostile_boxes_do_not_grow_it() {
        let mut p = deck_with(-5000.0, 0.0, 10.0, 10.0);
        std::sync::Arc::make_mut(&mut p.slides[0])
            .shapes
            .last_mut()
            .unwrap()
            .hidden = true;
        let page = Rect::new(0.0, 0.0, p.slide_size.width, p.slide_size.height);
        assert_eq!(slide_extent(&p, 0), page);
        let p = deck_with(f64::NAN, 0.0, 10.0, 10.0);
        assert_eq!(slide_extent(&p, 0), page);
        let p = deck_with(f64::INFINITY, 0.0, 10.0, 10.0);
        assert_eq!(slide_extent(&p, 0), page);
    }

    #[test]
    fn effects_count_towards_the_extent() {
        let mut p = deck_with(10.0, -100.0, 100.0, 50.0);
        let sh = std::sync::Arc::make_mut(&mut p.slides[0])
            .shapes
            .last_mut()
            .unwrap();
        sh.effects = Some(Effects {
            outer_shadow: Some(joydeck_model::style::Shadow {
                color: black(),
                blur: 10.0,
                dist: 20.0,
                dir: 270.0,
                inner: false,
                sx: 1.0,
                sy: 1.0,
                kx: 0.0,
                ky: 0.0,
                align: String::new(),
                rotate_with_shape: false,
            }),
            ..Default::default()
        });
        assert!(slide_extent(&p, 0).y0 <= -130.0);
        assert_eq!(
            spill(
                None,
                Some(&Effects {
                    glow: Some(joydeck_model::style::Glow {
                        color: black(),
                        radius: f64::MAX
                    }),
                    ..Default::default()
                }),
                1.0,
                1.0
            ),
            MAX_SPILL
        );
    }

    #[test]
    fn master_graphics_off_the_slide_count_but_not_master_placeholders() {
        let mut p = Presentation::default();
        let m = std::sync::Arc::make_mut(&mut p.masters[0]);
        m.shapes.push(Shape {
            id: joydeck_model::ShapeId(901),
            xfrm: Some(Xfrm::new(-150.0, 10.0, 100.0, 50.0)),
            ..Default::default()
        });
        assert!(slide_extent(&p, 0).x0 <= -150.0);
        assert!(layout_extent(&p, 0, None).x0 <= -150.0);
        assert!(
            layout_extent(&p, 0, Some(0)).x0 <= -150.0
                || !p.masters[0].layouts[0].show_master_shapes
        );
    }

    #[test]
    fn the_region_is_the_slide_unless_something_off_it_is_in_view() {
        let slide = (960, 540);
        let page = Region::slide(960, 540);
        let view = Region {
            x: -100,
            y: -50,
            w: 1160,
            h: 640,
        };
        let whole = Rect::new(0.0, 0.0, 960.0, 540.0);
        assert_eq!(pasteboard_region(slide, 1.0, whole, view), page);
        assert!(!pasteboard_region(slide, 1.0, whole, view).beyond(slide));
        // Off to the left, in view: the region reaches it.
        let r = pasteboard_region(slide, 1.0, Rect::new(-80.0, 0.0, 960.0, 540.0), view);
        assert_eq!((r.x, r.y, r.w, r.h), (-80, 0, 1040, 540));
        assert!(r.beyond(slide) && r.contains(&page));
        assert_eq!(r.offset(), (80.0, 0.0));
        // Far off and out of view (the view rounds out to tiles): only what's visible.
        let r = pasteboard_region(slide, 1.0, Rect::new(-5000.0, 0.0, 960.0, 540.0), view);
        assert_eq!(r.x, -256);
        // Wholly out of view: the slide.
        assert_eq!(
            pasteboard_region(
                slide,
                1.0,
                Rect::new(-5000.0, 0.0, -4000.0, 540.0).union(whole),
                Region {
                    x: 0,
                    y: 0,
                    w: 960,
                    h: 540
                }
            ),
            page
        );
        // Scale applies; nonsense falls back to the slide.
        let r = pasteboard_region((480, 270), 0.5, Rect::new(-80.0, 0.0, 960.0, 540.0), view);
        assert_eq!(r.x, -40);
        assert_eq!(pasteboard_region(slide, f64::NAN, whole, view), page);
        assert_eq!(
            pasteboard_region(slide, 1.0, Rect::new(f64::NAN, 0.0, 1.0, 1.0), view),
            page
        );
        // Huge extents are capped.
        let r = pasteboard_region(
            slide,
            1.0,
            Rect::new(-1e12, -1e12, 1e12, 1e12),
            Region {
                x: -1_000_000,
                y: -1_000_000,
                w: 2_000_000,
                h: 2_000_000,
            },
        );
        assert!(r.w <= MAX_SIDE && r.h <= MAX_SIDE);
    }

    #[test]
    fn scrolling_within_a_tile_keeps_the_region() {
        let slide = (2000, 1125);
        let e = Rect::new(-500.0, 0.0, 960.0, 540.0);
        let a = pasteboard_region(
            slide,
            2.0,
            e,
            Region {
                x: -300,
                y: 0,
                w: 1000,
                h: 700,
            },
        );
        let b = pasteboard_region(
            slide,
            2.0,
            e,
            Region {
                x: -290,
                y: 10,
                w: 1000,
                h: 700,
            },
        );
        assert_eq!(a, b);
    }

    #[test]
    fn out_of_frame_rotated_nested_members_extend_the_canvas() {
        let mut p = deck_with(0.0, 0.0, 20.0, 20.0);
        let slide = std::sync::Arc::make_mut(&mut p.slides[0]);
        slide.shapes[0].kind = ShapeKind::Group {
            child: Xfrm::new(0.0, 0.0, 10.0, 10.0),
            children: vec![Shape {
                id: joydeck_model::ShapeId(901),
                xfrm: Some(Xfrm {
                    rot: 90.0,
                    ..Xfrm::new(0.0, 0.0, 10.0, 10.0)
                }),
                kind: ShapeKind::Group {
                    child: Xfrm::new(0.0, 0.0, 10.0, 10.0),
                    children: vec![Shape {
                        id: joydeck_model::ShapeId(902),
                        xfrm: Some(Xfrm::new(-15.0, 40.0, 5.0, 5.0)),
                        ..Default::default()
                    }],
                },
                ..Default::default()
            }],
        };
        let bounds = slide_extent(&p, 0);
        assert!(bounds.x0 <= -70.0 && bounds.y0 <= -30.0, "{bounds:?}");
    }

    #[test]
    fn giant_negative_overscan_still_covers_the_page() {
        let page = Region::slide(960, 540);
        let region = pasteboard_region(
            page.size(),
            1.0,
            Rect::new(-1e6, -1e6, 1e6, 1e6),
            Region {
                x: -1_000_000,
                y: -1_000_000,
                w: 2_000_000,
                h: 2_000_000,
            },
        );
        assert!(region.contains(&page), "{region:?}");
        assert_eq!(region.size(), (MAX_SIDE, MAX_SIDE));
    }
}
