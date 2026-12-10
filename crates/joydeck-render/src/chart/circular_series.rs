//! Circular series geometry shared by pie slices and radial spokes.

use std::f64::consts::{FRAC_PI_2, TAU};

use kurbo::{Arc, BezPath, Point};

pub(crate) struct RadialAxes {
    center: Point,
    directions: Vec<(f64, f64)>,
}

impl RadialAxes {
    pub(crate) fn new(center: Point, count: usize) -> Self {
        let directions = (0..count).map(|i| angle(i, count).sin_cos()).collect();
        Self { center, directions }
    }

    pub(crate) fn point(&self, radius: f64, index: usize, fraction: f64) -> Point {
        let Some(&(sin, cos)) = self.directions.get(index) else {
            return self.center;
        };
        Point::new(
            self.center.x + radius * fraction * cos,
            self.center.y + radius * fraction * sin,
        )
    }
}

fn angle(index: usize, count: usize) -> f64 {
    -FRAC_PI_2 + TAU * index as f64 / count.max(1) as f64
}

pub(super) struct Slice {
    pub index: usize,
    pub value: f64,
    angle: f64,
    sweep: f64,
}

impl Slice {
    pub(super) fn path(&self, center: Point, radius: f64) -> BezPath {
        let mut path = BezPath::new();
        let arc = Arc::new(center, (radius, radius), self.angle, self.sweep, 0.0);
        path.move_to(center);
        path.line_to(offset(center, radius, self.angle));
        path.extend(arc.append_iter(0.1));
        path.close_path();
        path
    }

    pub(super) fn label_anchor(&self, center: Point, radius: f64) -> Point {
        offset(center, radius * 0.65, self.angle + self.sweep / 2.0)
    }
}

fn offset(center: Point, radius: f64, angle: f64) -> Point {
    Point::new(
        center.x + radius * angle.cos(),
        center.y + radius * angle.sin(),
    )
}

pub(super) fn slices(values: &[Option<f64>]) -> (f64, impl Iterator<Item = Slice> + '_) {
    let amount = |value: &Option<f64>| {
        value
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or_default()
    };
    let total = values.iter().map(amount).sum::<f64>();
    let slices = values
        .iter()
        .enumerate()
        .scan(-FRAC_PI_2, move |start, (index, point)| {
            if !total.is_finite() || total <= 0.0 {
                return None;
            }
            let value = amount(point);
            let sweep = value / total * TAU;
            let slice = Slice {
                index,
                value,
                angle: *start,
                sweep,
            };
            *start += sweep;
            Some(slice)
        });
    (total, slices)
}
