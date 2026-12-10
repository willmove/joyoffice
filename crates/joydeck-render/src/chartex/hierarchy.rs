//! Geometry for the rectangular and polar layouts of a ChartEx hierarchy.

use std::f64::consts::{FRAC_PI_2, TAU};

use joydeck_model::chart::TreeNode;
use kurbo::{Arc, BezPath, Point, Rect};

fn weight(value: f64) -> f64 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

/// Lay out descending weights along the short edge of the free rectangle.
/// A row grows only while its worst aspect ratio improves.
pub(super) fn tiles(values: &[f64], bounds: Rect) -> Vec<Rect> {
    let mut result = vec![Rect::ZERO; values.len()];
    let peak = values.iter().copied().map(weight).fold(0.0, f64::max);
    if peak <= 0.0 || !bounds.area().is_finite() || bounds.width() <= 0.0 || bounds.height() <= 0.0
    {
        return result;
    }

    let mut entries: Vec<_> = values
        .iter()
        .copied()
        .enumerate()
        .filter_map(|(index, value)| {
            let relative = weight(value) / peak;
            (relative > 0.0).then_some((index, relative))
        })
        .collect();
    entries.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let units: f64 = entries.iter().map(|(_, value)| value).sum();
    let scale = bounds.area() / units;
    let mut free = bounds;
    let mut remaining = entries.as_slice();
    while let Some((&(_, first), rest)) = remaining.split_first() {
        let vertical = free.width() >= free.height();
        let (short, long) = if vertical {
            (free.height(), free.width())
        } else {
            (free.width(), free.height())
        };
        if short <= 0.0 || long <= 0.0 {
            break;
        }

        // For a row of area S against an edge of length W, its thickness is
        // S/W. Only the largest and smallest tiles affect the worst ratio.
        let aspect = |sum: f64, smallest: f64| {
            let length_ratio = short / (sum * scale / short);
            (length_ratio * (first / sum)).max((sum / smallest) / length_ratio)
        };
        let mut mass = first;
        let mut quality = aspect(first, first);
        let mut count = 1;
        for &(_, value) in rest {
            let candidate = aspect(mass + value, value);
            if !candidate.is_finite() || candidate > quality {
                break;
            }
            mass += value;
            quality = candidate;
            count += 1;
        }

        let thickness = if count == remaining.len() {
            long
        } else {
            (mass * scale / short).min(long)
        };
        if thickness <= 0.0 {
            break;
        }
        let edge = if vertical {
            free.x0 + thickness
        } else {
            free.y0 + thickness
        };
        let mut start = if vertical { free.y0 } else { free.x0 };
        let limit = if vertical { free.y1 } else { free.x1 };
        let (row, rest) = remaining.split_at(count);
        for (position, &(index, value)) in row.iter().enumerate() {
            let end = if position + 1 == row.len() {
                limit
            } else {
                (start + (value / mass) * short).min(limit)
            };
            result[index] = if vertical {
                Rect::new(free.x0, start, edge, end)
            } else {
                Rect::new(start, free.y0, end, edge)
            };
            start = end;
        }
        if vertical {
            free.x0 = edge;
        } else {
            free.y0 = edge;
        }
        remaining = rest;
    }
    result
}

fn peak(nodes: &[TreeNode]) -> f64 {
    nodes
        .iter()
        .map(|node| {
            if node.children.is_empty() {
                weight(node.value)
            } else {
                peak(&node.children)
            }
        })
        .fold(0.0, f64::max)
}

fn scaled_weight(node: &TreeNode, scale: f64) -> f64 {
    if node.value.is_finite() {
        weight(node.value) / scale
    } else {
        // The sum of finite leaves can overflow even though their relative
        // proportions are valid. Compute that sum in units of the peak leaf.
        node.children
            .iter()
            .map(|child| scaled_weight(child, scale))
            .sum()
    }
}

pub(super) fn tree_tiles(nodes: &[TreeNode], bounds: Rect) -> Vec<Rect> {
    let scale = peak(nodes);
    if scale <= 0.0 {
        return vec![Rect::ZERO; nodes.len()];
    }
    let values: Vec<_> = nodes
        .iter()
        .map(|node| scaled_weight(node, scale))
        .collect();
    tiles(&values, bounds)
}

#[derive(Clone, Copy)]
pub(super) struct Span {
    pub start: f64,
    pub sweep: f64,
}

pub(super) struct Sector<'a> {
    pub node: &'a TreeNode,
    pub branch: usize,
    pub depth: usize,
    pub angle: Span,
}

pub(super) struct Rings<'a> {
    pub levels: usize,
    pub sectors: Vec<Sector<'a>>,
}

pub(super) fn rings(tree: &[TreeNode]) -> Rings<'_> {
    fn arrange<'a>(
        out: &mut Rings<'a>,
        nodes: &'a [TreeNode],
        scale: f64,
        parent: Span,
        depth: usize,
        branch: Option<usize>,
    ) {
        let weights = || nodes.iter().map(|node| scaled_weight(node, scale));
        let total: f64 = weights().sum();
        if total <= 0.0 {
            return;
        }
        let mut before = 0.0;
        for (index, (node, value)) in nodes.iter().zip(weights()).enumerate() {
            if value <= 0.0 {
                continue;
            }
            let end = (before + value).min(total);
            let start = parent.start + parent.sweep * (before / total);
            let sweep = parent.sweep * ((end - before) / total);
            before = end;
            if sweep <= 0.0 {
                continue;
            }
            let angle = Span { start, sweep };
            let branch = branch.unwrap_or(index);
            out.levels = out.levels.max(depth + 1);
            out.sectors.push(Sector {
                node,
                branch,
                depth,
                angle,
            });
            arrange(out, &node.children, scale, angle, depth + 1, Some(branch));
        }
    }
    let mut out = Rings {
        levels: 1,
        sectors: Vec::new(),
    };
    let scale = peak(tree);
    if scale > 0.0 {
        arrange(
            &mut out,
            tree,
            scale,
            Span {
                start: -FRAC_PI_2,
                sweep: TAU,
            },
            0,
            None,
        );
    }
    out
}

fn polar(center: Point, radius: f64, angle: f64) -> Point {
    let (sin, cos) = angle.sin_cos();
    Point::new(center.x + radius * cos, center.y + radius * sin)
}

impl Span {
    pub(super) fn annulus(self, center: Point, inner: f64, outer: f64) -> BezPath {
        let end = self.start + self.sweep;
        let mut path = BezPath::new();
        path.move_to(polar(center, inner, self.start));
        path.line_to(polar(center, outer, self.start));
        path.extend(Arc::new(center, (outer, outer), self.start, self.sweep, 0.0).append_iter(0.1));
        path.line_to(polar(center, inner, end));
        path.extend(Arc::new(center, (inner, inner), end, -self.sweep, 0.0).append_iter(0.1));
        path.close_path();
        path
    }

    pub(super) fn midpoint(self, center: Point, radius: f64) -> Point {
        polar(center, radius, self.start + self.sweep / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enormous_values_preserve_area_and_ignore_invalid_entries() {
        let bounds = Rect::new(10.0, 20.0, 110.0, 80.0);
        let cells = tiles(&[1e308, -1.0, f64::NAN, 1e308, 5e307], bounds);
        for (tile, fraction) in cells.iter().zip([0.4, 0.0, 0.0, 0.4, 0.2]) {
            assert!((tile.area() - bounds.area() * fraction).abs() < 1e-8);
        }
    }

    #[test]
    fn descendant_angles_fill_the_parent_without_crossing_its_boundary() {
        let leaf = |value| TreeNode {
            name: String::new(),
            value,
            leaf: Some(0),
            children: vec![],
        };
        let root = TreeNode {
            name: "group".into(),
            value: f64::INFINITY,
            leaf: None,
            children: vec![leaf(1e308), leaf(1e308)],
        };
        let model = [root, leaf(1e308)];
        let layout = rings(&model);
        assert_eq!(layout.levels, 2);
        assert_eq!(layout.sectors.len(), 4);
        let parent = layout.sectors[0].angle;
        let children = &layout.sectors[1..3];
        assert!((parent.sweep - TAU * (2.0 / 3.0)).abs() < 1e-12);
        assert_eq!(children[0].angle.start, parent.start);
        assert!(
            (children[1].angle.start + children[1].angle.sweep - parent.start - parent.sweep).abs()
                < 1e-12
        );
        assert_eq!(
            (
                children[0].branch,
                children[1].branch,
                layout.sectors[3].branch
            ),
            (0, 0, 1)
        );
    }
}
