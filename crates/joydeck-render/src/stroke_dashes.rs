//! Dash support on open paths. Kurbo paints the dash bodies.

use kurbo::{BezPath, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Vec2};

#[derive(Default)]
struct OpenRun {
    first: Option<PathSeg>,
    last: Option<PathSeg>,
    length: f64,
    closed: bool,
}

impl OpenRun {
    fn append(&mut self, segment: PathSeg) {
        if self.first.is_none() {
            self.first = Some(segment);
        }
        self.last = Some(segment);
        self.length += segment.arclen(1e-3);
    }

    fn append_caps(&self, output: &mut BezPath, pattern: &[f64], period: f64, width: f64) {
        let (Some(first), Some(last)) = (self.first, self.last) else {
            return;
        };
        if self.closed {
            return;
        }
        if let Some(direction) = direction(first, 1e-3, 0.0) {
            cap(output, first.start(), direction, width);
        }
        if self.length.is_finite() && period > 0.0 {
            let phase = self.length % period;
            // At the period boundary there is no dash extending out of the path.
            if phase > period * 1e-6 {
                let mut remaining = phase;
                let inside = pattern.iter().position(|&length| {
                    if remaining <= length {
                        true
                    } else {
                        remaining -= length;
                        false
                    }
                });
                if inside.is_some_and(|index| index.is_multiple_of(2))
                    && let Some(direction) = direction(last, 1.0 - 1e-3, 1.0)
                {
                    cap(output, last.end(), direction, width);
                }
            }
        }
    }
}

fn direction(segment: PathSeg, a: f64, b: f64) -> Option<Vec2> {
    let tangent = segment.eval(b) - segment.eval(a);
    let tangent = if tangent.hypot() > 1e-9 {
        tangent
    } else {
        segment.end() - segment.start()
    };
    (tangent.hypot() > 1e-9).then(|| tangent.normalize())
}

fn cap(path: &mut BezPath, endpoint: Point, tangent: Vec2, width: f64) {
    let normal = Vec2::new(-tangent.y, tangent.x) * (width / 2.0);
    let outside = tangent * (width / 2.0);
    path.move_to(endpoint + normal);
    path.line_to(endpoint + normal + outside);
    path.line_to(endpoint - normal + outside);
    path.line_to(endpoint - normal);
    path.close_path();
}

pub(super) fn square_dash_ends(path: &BezPath, pattern: &[f64], width: f64) -> BezPath {
    let period = pattern.iter().sum();
    let mut caps = BezPath::new();
    let mut run = OpenRun::default();
    let mut start = Point::ZERO;
    let mut point = Point::ZERO;
    for &element in path.elements() {
        let segment = match element {
            PathEl::MoveTo(next) => {
                run.append_caps(&mut caps, pattern, period, width);
                run = OpenRun::default();
                start = next;
                point = next;
                continue;
            }
            PathEl::LineTo(next) => PathSeg::Line(kurbo::Line::new(point, next)),
            PathEl::QuadTo(a, next) => PathSeg::Quad(kurbo::QuadBez::new(point, a, next)),
            PathEl::CurveTo(a, b, next) => PathSeg::Cubic(kurbo::CubicBez::new(point, a, b, next)),
            PathEl::ClosePath => {
                run.closed = true;
                point = start;
                continue;
            }
        };
        point = segment.end();
        run.append(segment);
    }
    run.append_caps(&mut caps, pattern, period, width);
    caps
}
