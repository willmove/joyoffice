//! Clip chart segments against the visible plot rectangle.

use kurbo::{Point, Rect};

fn axis_interval(start: f64, change: f64, min: f64, max: f64) -> Option<(f64, f64)> {
    if change == 0.0 {
        return (min..=max).contains(&start).then_some((0.0, 1.0));
    }
    let a = (min - start) / change;
    let b = (max - start) / change;
    Some((a.min(b), a.max(b)))
}

pub(super) fn clip_seg(a: Point, b: Point, rect: Rect) -> Option<(Point, Point)> {
    let delta = b - a;
    if !delta.is_finite() {
        return None;
    }
    let x = axis_interval(a.x, delta.x, rect.x0, rect.x1)?;
    let y = axis_interval(a.y, delta.y, rect.y0, rect.y1)?;
    let start = 0.0_f64.max(x.0).max(y.0);
    let end = 1.0_f64.min(x.1).min(y.1);
    if start > end {
        return None;
    }
    let point = |t: f64| -> Point {
        let p = a + delta * t;
        Point::new(p.x.max(rect.x0).min(rect.x1), p.y.max(rect.y0).min(rect.y1))
    };
    Some((point(start), point(end)))
}
