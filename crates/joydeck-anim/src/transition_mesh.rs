//! Turn each transition layer into an affine or perspective-correct triangle mesh.

use crate::transition::Layer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshVertex {
    pub pos: [f64; 2],
    pub uv: [f64; 2],
    pub a: f64,
}

const GRID: usize = 8;

type Quad = [[f64; 2]; 4];

struct Projection {
    origin: [f64; 2],
    right: [f64; 2],
    down: [f64; 2],
    weights: [f64; 2],
}

impl Projection {
    fn new([a, b, c, d]: Quad) -> Option<Self> {
        let diagonal = [a[0] - b[0] + c[0] - d[0], a[1] - b[1] + c[1] - d[1]];
        if diagonal.iter().all(|value| value.abs() < 1e-9) {
            return None;
        }
        // Solve for the two independent homogeneous weights using the far corner.
        let edge_x = [b[0] - c[0], b[1] - c[1]];
        let edge_y = [d[0] - c[0], d[1] - c[1]];
        let area = cross(edge_x, edge_y);
        if !area.is_finite() || area.abs() < 1e-12 {
            return None;
        }
        let weights = [
            cross(diagonal, edge_y) / area,
            cross(edge_x, diagonal) / area,
        ];
        let [x, y] = weights;
        let right = [b[0] - a[0] + x * b[0], b[1] - a[1] + x * b[1]];
        let down = [d[0] - a[0] + y * d[0], d[1] - a[1] + y * d[1]];
        right
            .into_iter()
            .chain(down)
            .chain(weights)
            .all(f64::is_finite)
            .then_some(Self {
                origin: a,
                right,
                down,
                weights,
            })
    }

    fn at(&self, [u, v]: [f64; 2]) -> [f64; 2] {
        let weight = self.weights[0] * u + self.weights[1] * v + 1.0;
        let denominator = weight.abs().max(1e-9).copysign(weight);
        std::array::from_fn(|axis| {
            (self.right[axis] * u + self.down[axis] * v + self.origin[axis]) / denominator
        })
    }
}

fn cross(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

fn span(quad: Quad) -> f64 {
    let [first, ..] = quad;
    let ([min_x, min_y], [max_x, max_y]) = quad.iter().fold((first, first), |(min, max), pt| {
        (
            [min[0].min(pt[0]), min[1].min(pt[1])],
            [max[0].max(pt[0]), max[1].max(pt[1])],
        )
    });
    (max_x - min_x).max(max_y - min_y)
}

fn bilinear([a, b, c, d]: [f64; 4], [u, v]: [f64; 2]) -> f64 {
    let top = a + (b - a) * u;
    let bottom = d + (c - d) * u;
    top + (bottom - top) * v
}

pub fn layer_mesh(layer: &Layer) -> (Vec<MeshVertex>, Vec<[u32; 3]>) {
    let opacity = layer.fade.map(|alpha| alpha * layer.alpha);
    let corners = || {
        (0..4).map(|i| MeshVertex {
            pos: layer.quad[i],
            uv: layer.uv[i],
            a: opacity[i],
        })
    };
    if layer.quad[2] == layer.quad[3] && layer.uv[2] == layer.uv[3] {
        return (corners().take(3).collect(), vec![[0, 1, 2]]);
    }
    let Some(projection) = Projection::new(layer.quad) else {
        return (corners().collect(), vec![[0, 1, 2], [0, 2, 3]]);
    };
    let cells = ((span(layer.quad) * (2 * GRID) as f64).ceil() as usize).clamp(1, GRID);
    let stride = cells + 1;
    let uv_x = layer.uv.map(|uv| uv[0]);
    let uv_y = layer.uv.map(|uv| uv[1]);
    let vertices = (0..stride * stride)
        .map(|i| {
            let point = [
                (i % stride) as f64 / cells as f64,
                (i / stride) as f64 / cells as f64,
            ];
            MeshVertex {
                pos: projection.at(point),
                uv: [bilinear(uv_x, point), bilinear(uv_y, point)],
                a: bilinear(opacity, point),
            }
        })
        .collect();
    let triangles = (0..(cells * cells) as u32)
        .flat_map(|cell| {
            let row = cell / cells as u32;
            let a = cell + row;
            let d = a + stride as u32;
            [[a, a + 1, d + 1], [a, d + 1, d]]
        })
        .collect();
    (vertices, triangles)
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
    use crate::transition::{Layer, Source};

    #[test]
    fn rect_is_two_triangles() {
        let (v, t) = layer_mesh(&Layer::full(Source::New, 1.0));
        assert_eq!((v.len(), t.len()), (4, 2));
    }

    #[test]
    fn trapezoid_is_subdivided_projectively() {
        // A card turned about its left edge: the right edge is shorter.
        let q = [[0.0, 0.0], [0.6, 0.2], [0.6, 0.8], [0.0, 1.0]];
        let l = Layer::quad(Source::Old, [0.0, 0.0, 1.0, 1.0], q, 1.0);
        let (v, t) = layer_mesh(&l);
        assert_eq!(v.len(), (GRID + 1) * (GRID + 1));
        assert_eq!(t.len(), GRID * GRID * 2);
        // A small tile in perspective needs no more than a couple of triangles.
        let small = Layer::quad(
            Source::Old,
            [0.0, 0.0, 1.0, 1.0],
            [[0.5, 0.5], [0.52, 0.505], [0.52, 0.515], [0.5, 0.52]],
            1.0,
        );
        assert!(layer_mesh(&small).1.len() <= 2);
        // Corners land on the quad's corners.
        assert_eq!(v[0].pos, q[0]);
        let last = v[v.len() - 1].pos;
        assert!((last[0] - 0.6).abs() < 1e-9 && (last[1] - 0.8).abs() < 1e-9);
        // The texture's middle column sits nearer the far (short) edge than halfway: foreshortening.
        let mid = v[GRID / 2].pos[0];
        assert!(mid > 0.3, "{mid}");
    }

    #[test]
    fn degenerate_quads_do_not_blow_up() {
        let q = [[0.5, 0.5]; 4];
        let l = Layer::quad(Source::Old, [0.0, 0.0, 1.0, 1.0], q, 1.0);
        let (v, _) = layer_mesh(&l);
        assert!(
            v.iter()
                .all(|p| p.pos[0].is_finite() && p.pos[1].is_finite())
        );
    }
}
