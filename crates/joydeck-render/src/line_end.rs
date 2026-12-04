//! DrawingML line-end decorations in the same coordinate space as the stroke.

use joydeck_color::Rgba;
use joydeck_model::resolve::Ctx;
use joydeck_model::style::{Fill, Line, LineCap, LineEnd};
use kurbo::{Affine, BezPath, Cap, Ellipse, Join, PathEl, Point, Shape, Stroke, Vec2};
use vello_cpu::RenderContext;

use crate::line_style::stroke_brush;

#[derive(Clone, Copy)]
enum EndShape {
    Triangle,
    Stealth,
    Oval,
    Diamond,
    Open,
    Other,
}

#[derive(Clone, Copy)]
struct Decoration {
    shape: EndShape,
    breadth: f64,
    reach: f64,
}

fn multiplier(size: &str) -> f64 {
    match size {
        "sm" => 2.0,
        "lg" => 5.0,
        _ => 3.0,
    }
}

impl Decoration {
    fn read(end: &LineEnd) -> Option<Self> {
        let shape = match end.kind.as_str() {
            "none" => return None,
            "triangle" => EndShape::Triangle,
            "stealth" => EndShape::Stealth,
            "oval" => EndShape::Oval,
            "diamond" => EndShape::Diamond,
            "arrow" => EndShape::Open,
            _ => EndShape::Other,
        };
        Some(Self {
            shape,
            breadth: multiplier(&end.w),
            reach: multiplier(&end.len),
        })
    }

    // PowerPoint's smallest line-end scale is based on a two-point stroke.
    fn dimensions(self, weight: f64) -> (f64, f64) {
        let scale = weight.max(2.0);
        (self.breadth * scale, self.reach * scale)
    }

    fn trim(self, weight: f64, square_extension: f64) -> f64 {
        let (breadth, reach) = self.dimensions(weight);
        let inset = match self.shape {
            EndShape::Triangle => reach,
            EndShape::Stealth => {
                // The line ends where the notch can cover its full width.
                (reach * (0.6 + 0.4 * weight / breadth.max(1e-9))).min(reach)
            }
            EndShape::Open => chevron_inset(breadth, reach, weight.max(0.75)),
            EndShape::Diamond | EndShape::Oval | EndShape::Other => return 0.0,
        };
        inset + square_extension
    }

    fn path(self, tip: Point, axis: Vec2, weight: f64) -> (BezPath, Option<Stroke>) {
        let (width, length) = self.dimensions(weight);
        let normal = Vec2::new(-axis.y, axis.x);
        let shoulder = tip - axis * length;
        let left = shoulder + normal * width / 2.0;
        let right = shoulder - normal * width / 2.0;

        let points = match self.shape {
            EndShape::Oval => {
                let oval = Ellipse::new(tip, (length / 2.0, width / 2.0), axis.y.atan2(axis.x));
                return (oval.to_path(0.05), None);
            }
            EndShape::Open => {
                let leg = weight.max(0.75);
                let inset = axis * chevron_inset(width, length, leg);
                let path = [left - inset, tip - inset, right - inset]
                    .into_iter()
                    .enumerate()
                    .map(|(i, point)| {
                        if i == 0 {
                            PathEl::MoveTo(point)
                        } else {
                            PathEl::LineTo(point)
                        }
                    })
                    .collect();
                let pen = Stroke::new(leg)
                    .with_join(Join::Miter)
                    .with_miter_limit(100.0)
                    .with_caps(Cap::Round);
                return (path, Some(pen));
            }
            EndShape::Diamond => [
                tip + axis * length / 2.0,
                tip + normal * width / 2.0,
                tip - axis * length / 2.0,
                tip - normal * width / 2.0,
            ],
            EndShape::Stealth => [tip, left, tip - axis * length * 0.6, right],
            EndShape::Triangle | EndShape::Other => [tip, left, right, tip],
        };
        let mut path = BezPath::new();
        path.move_to(points[0]);
        path.line_to(points[1]);
        path.line_to(points[2]);
        if matches!(self.shape, EndShape::Diamond | EndShape::Stealth) {
            path.line_to(points[3]);
        }
        path.close_path();
        (path, None)
    }
}

/// Align the outside of the chevron's miter, rather than its centre, to the line end.
fn chevron_inset(breadth: f64, reach: f64, stroke: f64) -> f64 {
    let half = breadth / 2.0;
    (stroke * half.hypot(reach) / (2.0 * half)).min(reach)
}

/// Take the first useful tangent in drawing coordinates. A Bézier may start
/// with one or more coincident control handles.
fn endpoint(mut points: impl Iterator<Item = Point>) -> Option<(Point, Point)> {
    let tip = points.next()?;
    let adjacent = points.next()?;
    let tangent = std::iter::once(adjacent)
        .chain(points)
        .find(|p| (*p - tip).hypot() > 1e-6)
        .unwrap_or(adjacent);
    Some((tip, tangent))
}

#[derive(Default)]
pub(crate) struct LineEnds {
    start: Option<Decoration>,
    finish: Option<Decoration>,
}

impl LineEnds {
    pub(crate) fn from_style(line: &Line) -> Self {
        Self {
            start: line.head.as_ref().and_then(Decoration::read),
            finish: line.tail.as_ref().and_then(Decoration::read),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.start.is_none() && self.finish.is_none()
    }

    pub(crate) fn trims(&self, weight: f64, cap: Option<LineCap>) -> (f64, f64) {
        let extension = if cap == Some(LineCap::Square) {
            weight / 2.0
        } else {
            0.0
        };
        let trim = |end: Option<Decoration>| end.map_or(0.0, |end| end.trim(weight, extension));
        (trim(self.start), trim(self.finish))
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw(
        &self,
        canvas: &mut RenderContext,
        context: &Ctx,
        fill: Option<&Fill>,
        theme: Option<Rgba>,
        path: &BezPath,
        to_stroke_space: Affine,
        to_device: Affine,
        weight: f64,
    ) {
        if self.is_empty() {
            return;
        }
        let points = || {
            path.elements().iter().flat_map(|el| {
                let vertices = match *el {
                    PathEl::MoveTo(p) | PathEl::LineTo(p) => [Some(p), None, None],
                    PathEl::QuadTo(h, p) => [Some(h), Some(p), None],
                    PathEl::CurveTo(h, j, p) => [Some(h), Some(j), Some(p)],
                    PathEl::ClosePath => [None; 3],
                };
                vertices.into_iter().flatten()
            })
        };
        let shapes = [
            (self.start, endpoint(points())),
            (self.finish, endpoint(points().rev())),
        ];
        let reference = match fill {
            Some(Fill::Gradient(g))
                if !g.stops.is_empty() && to_stroke_space != Affine::IDENTITY =>
            {
                std::borrow::Cow::Owned(to_stroke_space * path.clone())
            }
            _ => std::borrow::Cow::Borrowed(path),
        };
        let brush = stroke_brush(context, fill, theme, &reference, weight, 1.0);

        for (decoration, position) in shapes {
            let (Some(decoration), Some((tip, handle))) = (decoration, position) else {
                continue;
            };
            let tip = to_stroke_space * tip;
            let direction = (tip - to_stroke_space * handle).normalize();
            if !direction.is_finite() {
                continue;
            }
            let (outline, open_pen) = decoration.path(tip, direction, weight);
            canvas.set_transform(to_device);
            canvas.set_paint(brush.clone());
            if let Some(pen) = open_pen {
                canvas.set_stroke(pen);
                canvas.stroke_path(&outline);
            } else {
                canvas.fill_path(&outline);
            }
        }
    }
}

#[cfg(test)]
pub(crate) fn head_size(end: &LineEnd, weight: f64) -> (f64, f64) {
    Decoration::read(end).map_or((0.0, 0.0), |head| head.dimensions(weight))
}
