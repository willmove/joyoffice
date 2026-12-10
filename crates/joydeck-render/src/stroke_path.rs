//! Cut the exposed line body back where its end decoration joins.

use kurbo::{
    BezPath, CubicBez, Line, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, QuadBez,
};

const ARC_PRECISION: f64 = 0.001;

pub(crate) fn trim_ends(path: &BezPath, start: f64, end: f64) -> BezPath {
    let elements = path.elements();
    let mut output = BezPath::new();
    let mut buffer = Vec::new();
    let mut from = 0;

    // Move commands delimit independent subpaths. Crop the leading or trailing
    // run only if that run is open; interior and closed paths keep their geometry.
    let boundaries = elements
        .iter()
        .enumerate()
        .filter_map(|(i, command)| (i != 0 && matches!(command, PathEl::MoveTo(_))).then_some(i))
        .chain(std::iter::once(elements.len()));
    for to in boundaries {
        let mut pen = Point::ZERO;
        let mut origin = pen;
        let mut closed = false;
        buffer.clear();
        for command in &elements[from..to] {
            let segment = match *command {
                PathEl::MoveTo(p) => {
                    origin = p;
                    pen = p;
                    continue;
                }
                PathEl::ClosePath => {
                    pen = origin;
                    closed = true;
                    continue;
                }
                PathEl::LineTo(p) => PathSeg::Line(Line::new(pen, p)),
                PathEl::QuadTo(h, p) => PathSeg::Quad(QuadBez::new(pen, h, p)),
                PathEl::CurveTo(h, j, p) => PathSeg::Cubic(CubicBez::new(pen, h, j, p)),
            };
            pen = segment.end();
            buffer.push(segment);
        }

        let lo = if from == 0 && !closed {
            crop(buffer.iter_mut(), start, false)
        } else {
            0
        };
        let trim_back = if to == elements.len() && !closed {
            crop(buffer[lo..].iter_mut().rev(), end, true)
        } else {
            0
        };
        let body = &buffer[lo..buffer.len() - trim_back];
        from = to;
        if let Some(first) = body.first() {
            output.move_to(first.start());
            output.extend(body.iter().map(|segment| match *segment {
                PathSeg::Line(x) => PathEl::LineTo(x.p1),
                PathSeg::Quad(x) => PathEl::QuadTo(x.p1, x.p2),
                PathSeg::Cubic(x) => PathEl::CurveTo(x.p1, x.p2, x.p3),
            }));
            if closed {
                output.close_path();
            }
        }
    }
    output
}

/// Return the number of fully consumed segments and cut the first intersected segment.
fn crop<'a>(
    segments: impl Iterator<Item = &'a mut PathSeg>,
    mut distance: f64,
    from_back: bool,
) -> usize {
    if distance <= 0.0 || distance.is_nan() {
        return 0;
    }
    let mut consumed = 0;
    for segment in segments {
        let length = segment.arclen(ARC_PRECISION);
        if length > distance {
            *segment = if from_back {
                segment.subsegment(0.0..segment.inv_arclen(length - distance, ARC_PRECISION))
            } else {
                segment.subsegment(segment.inv_arclen(distance, ARC_PRECISION)..1.0)
            };
            return consumed;
        }
        distance -= length;
        consumed += 1;
    }
    consumed
}
