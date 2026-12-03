//! Screen-space geometry shared by masking, folding and stage transitions.

use crate::time_curve::smooth;
use crate::transition::{Layer, P, Q, R, Source, corners};

pub(crate) fn ss(x: f64) -> f64 {
    smooth(x)
}

#[cfg(test)]
pub(crate) fn q2(x: f64) -> f64 {
    crate::time_curve::ease(x, 0.5, 0.5, 0.0)
}

pub(crate) fn win(t: f64, start: f64, end: f64) -> f64 {
    if start < end {
        ((t - start) / (end - start)).clamp(0.0, 1.0)
    } else {
        f64::from(t >= end)
    }
}

pub(crate) fn rnd(index: u64) -> f64 {
    // SplitMix64 permutation. The published effects depend on the sequence.
    let seed = index.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let folded = (seed ^ (seed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mixed = (folded ^ (folded >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((mixed ^ (mixed >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

pub(crate) fn offset([left, top, right, bottom]: R, dx: f64, dy: f64) -> R {
    [left + dx, top + dy, right + dx, bottom + dy]
}

pub(crate) fn center([left, top, right, bottom]: R) -> P {
    [(left + right) / 2.0, (top + bottom) / 2.0]
}

/// Clip to the closed half-plane. Emit a point on the boundary only once.
pub(crate) fn clip(polygon: &[P], normal: P, distance: f64) -> Vec<P> {
    let mut result = Vec::with_capacity(polygon.len() + 2);
    let projection = |[x, y]: P| normal[0] * x + normal[1] * y - distance;
    let Some(first) = polygon.first() else {
        return result;
    };
    for (&start, &end) in polygon
        .iter()
        .zip(polygon.iter().skip(1).chain(std::iter::once(first)))
    {
        let before = projection(start);
        let after = projection(end);
        if before <= 0.0 {
            result.push(start);
        }
        if before != 0.0
            && after != 0.0
            && (before < 0.0 && after > 0.0 || before > 0.0 && after < 0.0)
        {
            let at = before / (before - after);
            result.push(std::array::from_fn(|i| start[i] + (end[i] - start[i]) * at));
        }
    }
    result
}

/// Apply the screen mapping once to each polygon vertex and emit an indexed fan.
pub(crate) fn poly_layers(
    source: Source,
    polygon: &[P],
    alpha: f64,
    map: &dyn Fn(P) -> P,
) -> Vec<Layer> {
    let [anchor, previous, rest @ ..] = polygon else {
        return Vec::new();
    };
    let first = map(*anchor);
    let edges = rest
        .iter()
        .scan((*previous, map(*previous)), |last, &texture| {
            let position = map(texture);
            let layer = Layer::tri_uv(
                source,
                [first, last.1, position],
                [*anchor, last.0, texture],
                [1.0; 3],
                alpha,
            );
            *last = (texture, position);
            Some(layer)
        });
    edges.collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct V3 {
    x: f64,
    y: f64,
    z: f64,
}

impl V3 {
    fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub(crate) fn yaw(self, center: Self, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let p = self.sub(center);
        Self::new(p.x * cos - p.z * sin, p.y, p.x * sin + p.z * cos).add(center)
    }

    pub(crate) fn pitch(self, center: Self, degrees: f64) -> Self {
        let (sin, cos) = degrees.to_radians().sin_cos();
        let p = self.sub(center);
        Self::new(p.x, p.y * cos + p.z * sin, -p.y * sin + p.z * cos).add(center)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cam {
    pub a: f64,
    pub d: f64,
}

impl Cam {
    pub(crate) fn rect(self, rect: R) -> [V3; 4] {
        corners(rect).map(|[x, y]| self.unit(x, y))
    }

    pub(crate) fn unit(self, x: f64, y: f64) -> V3 {
        V3::new((x - 0.5) * self.a, y - 0.5, 0.0)
    }

    fn project(self, position: V3) -> P {
        let scale = self.d / (self.d + position.z).max(self.d * 0.02);
        [position.x * scale / self.a + 0.5, position.y * scale + 0.5]
    }
}

fn front_side(corners: Q) -> bool {
    let [a, b, c, d] = corners;
    [(a, b), (b, c), (c, d), (d, a)]
        .into_iter()
        .map(|([x, y], [u, v])| x * v - u * y)
        .sum::<f64>()
        > 0.0
}

pub(crate) fn card(
    cam: &Cam,
    source: Source,
    bounds: R,
    vertices: [V3; 4],
    opacity: f64,
    shading: f64,
    show_back: bool,
) -> Vec<Layer> {
    let corners = vertices.map(|vertex| cam.project(vertex));
    if corners.iter().flatten().any(|point| !point.is_finite())
        || !(show_back || front_side(corners))
    {
        return Vec::new();
    }
    let face = Layer::quad(source, bounds, corners, opacity);
    if shading > 0.001 {
        vec![face, face.shade(shading)]
    } else {
        vec![face]
    }
}
