//! Closed contours for DrawingML gradient sampling and 3D outlines.

use kurbo::{BezPath, PathEl, Point};

const FLATTEN_TOLERANCE: f64 = 0.25;
const POINT_LIMIT: usize = 100_000;
pub(super) const MIN_POLY_EDGES: usize = 8;

#[derive(Default)]
struct Contour {
    points: Vec<Point>,
    over_limit: bool,
}

impl Contour {
    fn add(&mut self, point: Point) {
        if self.over_limit {
            return;
        }
        if self.points.len() + 1 < POINT_LIMIT {
            self.points.push(point);
        } else {
            self.points.clear();
            self.over_limit = true;
        }
    }

    fn close(&mut self) {
        if let Some(&first) = self.points.first() {
            self.add(first);
        }
    }

    fn finish(&mut self, output: &mut Vec<Vec<Point>>) {
        if let [first, .., last] = self.points.as_slice()
            && (*first - *last).hypot() > 1e-9
        {
            self.add(*first);
        }
        if self.points.len() > 2 {
            output.push(std::mem::take(&mut self.points));
        } else {
            self.points.clear();
        }
        self.over_limit = false;
    }
}

/// Flatten the outline once. Preserve ring order and cap each ring while
/// collecting points so oversized contours cannot allocate without bound.
pub(super) fn closed_rings(path: &BezPath) -> Vec<Vec<Point>> {
    let mut output = Vec::new();
    let mut contour = Contour::default();
    kurbo::flatten(path.iter(), FLATTEN_TOLERANCE, |element| match element {
        PathEl::MoveTo(point) => {
            contour.finish(&mut output);
            contour.add(point);
        }
        PathEl::LineTo(point) => contour.add(point),
        PathEl::ClosePath => contour.close(),
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
    });
    contour.finish(&mut output);
    output
}

/// Orientation of a closed ring in drawing coordinates (positive is clockwise).
pub(super) fn clockwise(ring: &[Point]) -> bool {
    ring.windows(2)
        .map(|pair| pair[0].x * pair[1].y - pair[1].x * pair[0].y)
        .sum::<f64>()
        > 0.0
}

fn edges(rings: &[Vec<Point>]) -> usize {
    rings.iter().map(|ring| ring.len().saturating_sub(1)).sum()
}

/// Bound the number of ray intersections using pixel tolerance first, then
/// uniformly thin the remaining contours in place. Preserve closing points.
pub(super) fn fit_budget(
    mut rings: Vec<Vec<Point>>,
    pixel_tolerance: f64,
    edge_limit: usize,
) -> Vec<Vec<Point>> {
    if edges(&rings) <= edge_limit {
        return rings;
    }
    let tolerance = if pixel_tolerance.is_finite() {
        pixel_tolerance.max(0.0)
    } else {
        0.0
    };
    for ring in &mut rings {
        keep_terminal(ring, |points| {
            let mut previous = None::<Point>;
            points.retain(|&point| {
                let keep = previous.is_none_or(|last| (point - last).hypot() >= tolerance);
                if keep {
                    previous = Some(point);
                }
                keep
            });
        });
    }
    rings.retain(|ring| ring.len() > 2);

    let count = edges(&rings);
    if count <= edge_limit {
        return rings;
    }
    let stride = count.div_ceil(edge_limit.max(1)).max(2);
    for ring in &mut rings {
        let local_stride = stride.min((ring.len() - 1) / MIN_POLY_EDGES).max(1);
        if local_stride > 1 {
            keep_terminal(ring, |points| {
                let mut position = 0;
                points.retain(|_| {
                    let keep = position % local_stride == 0;
                    position += 1;
                    keep
                });
            });
        }
    }
    if edges(&rings) > edge_limit {
        rings.sort_by_key(|ring| std::cmp::Reverse(ring.len()));
        let mut used = 0_usize;
        rings.retain(|ring| {
            used = used.saturating_add(ring.len() - 1);
            used <= edge_limit
        });
    }
    rings
}

fn keep_terminal(points: &mut Vec<Point>, discard: impl FnOnce(&mut Vec<Point>)) {
    let terminal = points.last().copied();
    discard(points);
    if let Some(point) = terminal
        && points.last().is_some_and(|&last| last != point)
    {
        points.push(point);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oversized_ring_does_not_discard_the_following_contour() {
        let mut path = BezPath::new();
        path.move_to((0.0, 0.0));
        for i in 1..POINT_LIMIT {
            path.line_to((i as f64, 0.0));
        }
        path.close_path();
        path.move_to((3.0, 4.0));
        path.line_to((6.0, 4.0));
        path.line_to((5.0, 6.0));
        let result = closed_rings(&path);
        assert_eq!(
            result.as_slice(),
            &[vec![
                Point::new(3.0, 4.0),
                Point::new(6.0, 4.0),
                Point::new(5.0, 6.0),
                Point::new(3.0, 4.0)
            ]]
        );
    }

    #[test]
    fn thinning_keeps_the_closing_vertex_of_each_retained_ring() {
        let rings: Vec<_> = [0.0, 20.0]
            .into_iter()
            .flat_map(|offset| {
                let mut path = BezPath::new();
                path.move_to((offset, 0.0));
                for i in 0..96 {
                    path.line_to((offset + f64::from(i % 13), f64::from(i) / 96.0));
                }
                path.close_path();
                closed_rings(&path)
            })
            .collect();
        let simplified = fit_budget(rings, 0.1, 32);
        assert_eq!(simplified.len(), 2);
        assert!(edges(&simplified) <= 32);
        assert!(simplified.iter().all(|ring| ring.first() == ring.last()));
        assert_eq!(simplified[0][0], Point::ZERO);
        assert_eq!(simplified[1][0], Point::new(20.0, 0.0));
    }
}
