//! Per-object outline alignment for the renderer's Morph frames.

use std::collections::HashMap;

use joydeck_geom::Xfrm;
use joydeck_geom::morph::{Fade, GeometryMorph};
use joydeck_geom::preset::Geometry;
use joydeck_model::{Geom, Shape, ShapeId};
use kurbo::Vec2;

use crate::geometry::geometry_at_size;

#[derive(Clone, Debug, PartialEq)]
pub struct PathMorph {
    pub id: ShapeId,
    pub from: Geom,
    pub from_box: Xfrm,
    pub to_box: Xfrm,
    /// Eased progress through the transition.
    pub t: f64,
}

#[derive(Debug)]
struct Endpoint {
    outline: Geom,
    size: (f64, f64),
}

#[derive(Debug)]
struct Alignment {
    endpoints: [Endpoint; 2],
    morph: GeometryMorph,
    seen: bool,
}

impl Alignment {
    fn new(first: (&Geom, (f64, f64)), last: (&Geom, (f64, f64))) -> Self {
        let (_, (first_width, first_height)) = first;
        let (_, (last_width, last_height)) = last;
        let morph = GeometryMorph::new(
            &geometry_at_size(first.0, first_width, first_height),
            &geometry_at_size(last.0, last_width, last_height),
        );
        Self {
            endpoints: [first, last].map(|(outline, size)| Endpoint {
                outline: outline.clone(),
                size,
            }),
            morph,
            seen: false,
        }
    }

    fn for_frame(&mut self, from: (&Geom, (f64, f64)), to: (&Geom, (f64, f64))) {
        let same =
            [from, to]
                .into_iter()
                .zip(&self.endpoints)
                .all(|((outline, size), endpoint)| {
                    outline == &endpoint.outline && size == endpoint.size
                });
        if !same {
            *self = Self::new(from, to);
        }
        self.seen = true;
    }
}

#[derive(Debug, Default)]
pub(crate) struct Cache {
    alignments: HashMap<ShapeId, Alignment>,
}

impl Cache {
    pub(crate) fn geometry(
        &mut self,
        frame: &PathMorph,
        target: &Shape,
        width: f64,
        height: f64,
    ) -> (Geometry, Vec<Fade>) {
        let from = (&frame.from, (frame.from_box.w, frame.from_box.h));
        let to = (&target.geom, (frame.to_box.w, frame.to_box.h));
        let entry = self
            .alignments
            .entry(frame.id)
            .or_insert_with(|| Alignment::new(from, to));
        entry.for_frame(from, to);
        let scale = |(w, h)| Vec2::new(axis_scale(width, w), axis_scale(height, h));
        entry.morph.at(frame.t, scale(from.1), scale(to.1))
    }

    /// Keep the preceding frame's alignments. A different document or an edit can
    /// reuse a shape ID, so every access also checks the two endpoint descriptions.
    pub(crate) fn sweep(&mut self) {
        self.alignments
            .retain(|_, value| std::mem::take(&mut value.seen));
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.alignments.len()
    }
}

fn axis_scale(current: f64, endpoint: f64) -> f64 {
    if endpoint.abs() <= 1e-9 || !endpoint.is_finite() {
        return 1.0;
    }
    let ratio = current / endpoint;
    if ratio.is_finite() { ratio } else { 1.0 }
}
