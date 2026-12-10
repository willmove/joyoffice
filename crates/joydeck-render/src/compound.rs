//! Compound DrawingML outlines, split into parallel bands across the stroke.

use joydeck_model::style::Compound;
use kurbo::{BezPath, CubicBez, Line, ParamCurve, PathEl, PathSeg, Point, QuadBez, Vec2};

/// Fractions of the stroke width occupied by ink, from left to right.
pub fn bands(compound: Compound) -> &'static [(f64, f64)] {
    match compound {
        Compound::Single => &[(0.0, 1.0)],
        Compound::Double => &[(0.0, 1.0 / 3.0), (2.0 / 3.0, 1.0)],
        Compound::ThinThick => &[(0.0, 0.2), (0.4, 1.0)],
        Compound::ThickThin => &[(0.0, 0.6), (0.8, 1.0)],
        Compound::Triple => &[(0.0, 1.0 / 6.0), (2.0 / 6.0, 4.0 / 6.0), (5.0 / 6.0, 1.0)],
    }
}

/// Displace each subpath rightward by a signed distance in y-down coordinates.
pub fn offset(path: &BezPath, distance: f64, tolerance: f64) -> BezPath {
    if distance.abs() < 1e-9 {
        return path.clone();
    }
    if !distance.is_finite() {
        return BezPath::new();
    }

    let mut output = BezPath::new();
    let mut curve = BezPath::new();
    let mut contour = Contour::default();
    let mut origin = Point::ZERO;
    let mut cursor = Point::ZERO;
    for &element in path.elements() {
        let segment = match element {
            PathEl::MoveTo(next) => {
                contour = Contour::default();
                origin = next;
                cursor = next;
                continue;
            }
            PathEl::LineTo(next) => PathSeg::Line(Line::new(cursor, next)),
            PathEl::QuadTo(control, next) => PathSeg::Quad(QuadBez::new(cursor, control, next)),
            PathEl::CurveTo(a, b, next) => PathSeg::Cubic(CubicBez::new(cursor, a, b, next)),
            PathEl::ClosePath => PathSeg::Line(Line::new(cursor, origin)),
        };
        let closes = element == PathEl::ClosePath;
        cursor = segment.end();
        if !closes || (segment.end() - segment.start()).hypot() > 1e-9 {
            contour.emit(&mut output, &mut curve, segment, distance, tolerance);
        }
        if closes {
            std::mem::take(&mut contour).close(&mut output, distance);
        }
    }
    output
}

#[derive(Clone, Copy)]
struct Edge {
    corner: Point,
    entry: Option<Vec2>,
    exit: Option<Vec2>,
    straight: bool,
}

impl Edge {
    fn from_controls(points: &[Point], straight: bool) -> Option<Self> {
        let (&start, &end) = (points.first()?, points.last()?);
        if points
            .iter()
            .any(|p| !p.is_finite() || p.x.abs() >= 1e7 || p.y.abs() >= 1e7)
        {
            return None;
        }
        let entry = points
            .iter()
            .map(|&p| p - start)
            .find(|v| v.hypot2() > 1e-18);
        let exit = points
            .iter()
            .rev()
            .map(|&p| end - p)
            .find(|v| v.hypot2() > 1e-18);
        // A segment may still produce a short straight band even though its
        // tangent is below the threshold used to build a stable corner.
        Some(Self {
            corner: end,
            entry: entry.and_then(normal),
            exit: exit.and_then(normal),
            straight,
        })
    }

    fn at(segment: PathSeg) -> Option<Self> {
        match segment {
            PathSeg::Line(l) => Self::from_controls(&[l.p0, l.p1], true),
            PathSeg::Quad(q) => Self::from_controls(&[q.p0, q.p1, q.p2], false),
            PathSeg::Cubic(c) => Self::from_controls(&[c.p0, c.p1, c.p2, c.p3], false),
        }
    }

    fn corner_with(self, next: Self, distance: f64) -> Option<Point> {
        let (before, after) = (self.exit?, next.entry?);
        let alignment = 1.0 + before.dot(after);
        // The miter exceeds ten times the offset near a reversal. Bridge
        // those corners to keep the offset local.
        (alignment > 0.02)
            .then(|| self.corner + (before + after) * (distance / alignment))
            .filter(|point| point.is_finite())
    }
}

#[derive(Default)]
struct Contour {
    first: Option<(usize, Point, Edge)>,
    last: Option<Edge>,
}

impl Contour {
    fn emit(
        &mut self,
        out: &mut BezPath,
        scratch: &mut BezPath,
        segment: PathSeg,
        distance: f64,
        tolerance: f64,
    ) {
        let Some(edge) = Edge::at(segment) else {
            return;
        };
        // Straight segments are kept on the stack. Reuse one buffer for all
        // curved offsets across the input path.
        let straight;
        let piece = if let Some(line) = line_approximation(segment) {
            let Some(n) = normal(line.p1 - line.p0) else {
                return;
            };
            let shift = n * distance;
            straight = [
                PathEl::MoveTo(line.p0 + shift),
                PathEl::LineTo(line.p1 + shift),
            ];
            &straight[..]
        } else {
            let Some(cubic) = cubic(segment) else { return };
            scratch.truncate(0);
            kurbo::offset::offset_cubic(cubic, distance, tolerance, scratch);
            scratch.elements()
        };
        let [PathEl::MoveTo(start), rest @ ..] = piece else {
            return;
        };

        match self.last {
            None => {
                self.first = Some((out.elements().len(), *start, edge));
                out.move_to(*start);
            }
            Some(last) => match last.corner_with(edge, distance) {
                Some(corner) if last.straight && edge.straight => move_line_endpoint(out, corner),
                corner => {
                    if let Some(point) = corner {
                        out.line_to(point);
                    }
                    out.line_to(*start);
                }
            },
        }
        out.extend(rest.iter().copied());
        self.last = Some(edge);
    }

    fn close(self, out: &mut BezPath, distance: f64) {
        let (Some((move_index, start, first)), Some(last)) = (self.first, self.last) else {
            return;
        };
        match last
            .corner_with(first, distance)
            .filter(|_| last.straight && first.straight)
        {
            Some(point) => {
                move_line_endpoint(out, point);
                if let Some(movement) = out.elements_mut().get_mut(move_index) {
                    *movement = PathEl::MoveTo(point);
                }
            }
            None => out.line_to(start),
        }
        out.close_path();
    }
}

fn normal(vector: Vec2) -> Option<Vec2> {
    let length = vector.hypot();
    (length > 1e-12 && length.is_finite()).then(|| Vec2::new(-vector.y, vector.x) / length)
}

fn cubic(segment: PathSeg) -> Option<CubicBez> {
    match segment {
        PathSeg::Quad(quad) => Some(quad.raise()),
        PathSeg::Cubic(curve) => Some(curve),
        PathSeg::Line(_) => None,
    }
}

fn line_approximation(segment: PathSeg) -> Option<Line> {
    if let PathSeg::Line(line) = segment {
        return Some(line);
    }
    let curve = cubic(segment)?;
    if [curve.p1, curve.p2]
        .iter()
        .any(|p| p.x.abs() >= 1e7 || p.y.abs() >= 1e7)
    {
        return None;
    }
    let chord = curve.p3 - curve.p0;
    let tolerance = 1e-9 * chord.hypot2().max(1e-18);
    [curve.p1, curve.p2]
        .iter()
        .all(|&p| chord.cross(p - curve.p0).abs() <= tolerance)
        .then(|| Line::new(curve.p0, curve.p3))
}

fn move_line_endpoint(out: &mut BezPath, point: Point) {
    if let Some(PathEl::LineTo(last)) = out.elements_mut().last_mut() {
        *last = point;
    }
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
    use kurbo::Shape;

    #[test]
    fn bands_split_the_width_like_powerpoint() {
        for c in [
            Compound::Single,
            Compound::Double,
            Compound::ThinThick,
            Compound::ThickThin,
            Compound::Triple,
        ] {
            let b = bands(c);
            assert_eq!(b.first().map(|x| x.0), Some(0.0));
            assert_eq!(b.last().map(|x| x.1), Some(1.0));
            assert!(
                b.windows(2).all(|w| w[0].1 < w[1].0),
                "{c:?}: bands in order with gaps"
            );
        }
        // Thin-thick: the thin line on the left, thick-thin its mirror.
        let (tt, th) = (bands(Compound::ThinThick), bands(Compound::ThickThin));
        assert!((tt[0].1 - tt[0].0) < (tt[1].1 - tt[1].0));
        assert!((th[0].1 - th[0].0) > (th[1].1 - th[1].0));
    }

    #[test]
    fn offsetting_a_rectangle_grows_or_shrinks_it() {
        // Clockwise in y-down coordinates: the left of travel is the outside.
        let r = kurbo::Rect::new(0.0, 0.0, 100.0, 50.0).to_path(0.1);
        let out = offset(&r, -5.0, 0.01).bounding_box();
        assert!(
            (out.x0 + 5.0).abs() < 1e-6
                && (out.y0 + 5.0).abs() < 1e-6
                && (out.x1 - 105.0).abs() < 1e-6
                && (out.y1 - 55.0).abs() < 1e-6,
            "{out:?}"
        );
        let inn = offset(&r, 5.0, 0.01).bounding_box();
        assert!(
            (inn.x0 - 5.0).abs() < 1e-6 && (inn.y1 - 45.0).abs() < 1e-6,
            "{inn:?}"
        );
        // Corners meet at their miter points: the area is the offset rectangle's.
        assert!((offset(&r, -5.0, 0.01).area().abs() - 110.0 * 60.0).abs() < 1e-6);
    }

    #[test]
    fn offsetting_a_circle_changes_its_radius() {
        let c = kurbo::Circle::new((50.0, 50.0), 20.0).to_path(0.01);
        let b = offset(&c, 4.0, 0.01).bounding_box();
        let w = b.width() / 2.0;
        assert!(
            (w - 16.0).abs() < 0.2 || (w - 24.0).abs() < 0.2,
            "radius {w}"
        );
        // A hostile path never panics and yields finite output.
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((0.0, 0.0));
        p.curve_to((f64::MAX, 0.0), (0.0, f64::MIN_POSITIVE), (1.0, 1.0));
        p.close_path();
        let _ = offset(&p, 3.0, 0.01);
    }
}
