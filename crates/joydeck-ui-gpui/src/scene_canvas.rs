//! Adapted from JoyOffice apps/joydeck/src/scene_canvas.rs (MIT, pinned in source-map).
//! Uses the current DeckCraft model's display list; no legacy parallel document model.
use gpui_kit::*;
use joydeck_render::scene::{Geometry, Scene};
use std::{collections::BTreeMap, sync::Arc, time::Instant};

const BUDGET: usize = 64 << 20;
#[derive(Default, serde::Serialize)]
pub(super) struct Stats {
    pub frames: u64,
    pub tessellations: u64,
    pub texture_preparations: u64,
    pub texture_bytes: u64,
    pub atlas_removals: u64,
    pub cache_bytes: usize,
    pub draw_micros: u64,
    pub errors: u64,
}
type PaintPath = (Path, [u8; 4]);

// GPUI hides its curve storage. Charge a conservative bound before allocating:
// one closing line per contour and at most three xy-monotone pieces per quadratic.
// Subdivide cubics ourselves to keep the previous 0.1 logical pixel tolerance
// and bound their output too. The charge is independent of the translation.
fn build_paths(
    g: &Geometry,
    scale: f32,
    origin: Point<Pixels>,
) -> Result<(Vec<PaintPath>, usize), String> {
    use kurbo::PathEl::*;
    if !scale.is_finite() || scale <= 0.0 {
        return Err("invalid GPUI scene scale".into());
    }
    let mut remaining = BUDGET;
    let mut charge = |n| -> Result<(), String> {
        remaining = remaining
            .checked_sub(n)
            .ok_or("GPUI object exceeds 64 MiB cache budget")?;
        Ok(())
    };
    charge(g.bitmap.as_ref().map_or(0, |b| b.pixels.len()))?;
    charge(
        g.paths
            .len()
            .saturating_mul(size_of::<PaintPath>() + 2 * size_of::<usize>()),
    )?;
    let mut paths = Vec::with_capacity(g.paths.len());
    let point_of = |p: kurbo::Point| point(px(p.x as f32 * scale), px(p.y as f32 * scale));
    for p in &g.paths {
        let fill_rule = if p.even_odd {
            FillRule::EvenOdd
        } else {
            FillRule::NonZero
        };
        let mut builder =
            PathBuilder::fill().with_style(PathStyle::Fill(FillOptions { fill_rule }));
        builder.translate(origin);
        let mut current = kurbo::Point::ORIGIN;
        let mut start = current;
        for el in p.path.iter() {
            if !el.is_finite() {
                return Err("non-finite scene path".into());
            }
            current = match el {
                MoveTo(to) => {
                    charge(size_of::<PathCurve>())?;
                    builder.move_to(point_of(to));
                    start = to;
                    to
                }
                LineTo(to) => {
                    charge(size_of::<PathCurve>())?;
                    builder.line_to(point_of(to));
                    to
                }
                QuadTo(ctrl, to) => {
                    charge(3 * size_of::<PathCurve>())?;
                    builder.curve_to(point_of(to), point_of(ctrl));
                    to
                }
                CurveTo(a, b, to) => {
                    let cubic = kurbo::CubicBez::new(current, a, b, to);
                    for (_, _, quad) in cubic.to_quads(0.1 / f64::from(scale)) {
                        charge(3 * size_of::<PathCurve>())?;
                        builder.curve_to(point_of(quad.p2), point_of(quad.p1));
                    }
                    to
                }
                ClosePath => {
                    builder.close();
                    start
                }
            };
        }
        paths.push((builder.build().map_err(|e| e.to_string())?, p.color));
    }
    Ok((paths, BUDGET - remaining))
}

struct Entry {
    _geometry: Arc<Geometry>,
    origin: Point<Pixels>,
    paths: Vec<PaintPath>,
    image: Option<Arc<RenderImage>>,
    bytes: usize,
    tick: u64,
}
#[derive(Default)]
pub(super) struct GpuCache {
    entries: BTreeMap<usize, Entry>,
    retired: Vec<Arc<RenderImage>>,
    scale: (u32, u32),
    tick: u64,
    pub stats: Stats,
}
impl GpuCache {
    pub fn clear(&mut self, w: &mut Window) {
        for (_, entry) in std::mem::take(&mut self.entries) {
            if let Some(image) = entry.image {
                self.retired.push(image);
            }
        }
        self.stats.cache_bytes = 0;
        self.release(w);
    }
    fn release(&mut self, w: &mut Window) {
        for image in self.retired.drain(..) {
            let _ = w.drop_image(image);
            self.stats.atlas_removals += 1;
        }
    }
    fn prepare(
        &mut self,
        g: &Arc<Geometry>,
        scale: f32,
        origin: Point<Pixels>,
    ) -> Result<usize, String> {
        let key = Arc::as_ptr(g) as usize;
        if let Some(e) = self.entries.get_mut(&key) {
            // GPUI 0.3 paths share immutable curves. Rebuild only when the logical
            // origin changes. Zoom / DPI changes invalidate the whole cache in paint.
            if e.origin != origin && !e.paths.is_empty() {
                let (paths, bytes) = build_paths(g, scale, origin)?;
                debug_assert_eq!(bytes, e.bytes);
                self.stats.tessellations += paths.len() as u64;
                e.paths = paths;
                e.origin = origin;
            }
            e.tick = self.tick;
            return Ok(key);
        }
        let (paths, bytes) = build_paths(g, scale, origin)?;
        self.stats.tessellations += paths.len() as u64;
        let image = if let Some(bitmap) = &g.bitmap {
            let mut bgra = bitmap.to_straight();
            for p in bgra.as_chunks_mut::<4>().0 {
                p.swap(0, 2);
            }
            let pixels = image::RgbaImage::from_raw(bitmap.width, bitmap.height, bgra)
                .ok_or("invalid scene pixels")?;
            self.stats.texture_preparations += 1;
            self.stats.texture_bytes += bitmap.pixels.len() as u64;
            Some(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        } else {
            None
        };
        while self.stats.cache_bytes.saturating_add(bytes) > BUDGET {
            let Some(key) = self
                .entries
                .iter()
                .min_by_key(|(_, e)| e.tick)
                .map(|(k, _)| *k)
            else {
                break;
            };
            if let Some(e) = self.entries.remove(&key) {
                self.stats.cache_bytes = self.stats.cache_bytes.saturating_sub(e.bytes);
                if let Some(image) = e.image {
                    self.retired.push(image);
                }
            }
        }
        self.stats.cache_bytes += bytes;
        self.entries.insert(
            key,
            Entry {
                _geometry: g.clone(),
                origin,
                paths,
                image,
                bytes,
                tick: self.tick,
            },
        );
        Ok(key)
    }
    pub fn paint(
        &mut self,
        scene: &Scene,
        bounds: Bounds<Pixels>,
        scale: f32,
        moved: &[joydeck_model::ShapeId],
        delta: Point<Pixels>,
        w: &mut Window,
    ) -> Result<(), String> {
        let stamp = (scale.to_bits(), w.scale_factor().to_bits());
        if stamp != self.scale {
            self.clear(w);
            self.scale = stamp;
        }
        self.tick += 1;
        self.release(w);
        let start = Instant::now();
        let result = w.with_content_mask(Some(ContentMask { bounds }), |w| {
            for node in &scene.nodes {
                let origin = bounds.origin
                    + point(
                        px(node.origin.x as f32 * scale),
                        px(node.origin.y as f32 * scale),
                    )
                    + if node.id.is_some_and(|id| moved.contains(&id)) {
                        delta
                    } else {
                        point(px(0.), px(0.))
                    };
                let key = self.prepare(&node.geometry, scale, origin)?;
                let e = &self.entries[&key];
                for (path, c) in &e.paths {
                    w.paint_path(path.clone(), rgba(u32::from_be_bytes(*c)));
                }
                if let Some(image) = &e.image {
                    let r = node.geometry.bounds;
                    let target = Bounds::new(
                        origin + point(px(r.x0 as f32 * scale), px(r.y0 as f32 * scale)),
                        size(px(r.width() as f32 * scale), px(r.height() as f32 * scale)),
                    );
                    w.paint_image(
                        target,
                        target,
                        Corners::all(px(0.)),
                        image.clone(),
                        0,
                        false,
                    )
                    .map_err(|e| e.to_string())?;
                }
            }
            Ok(())
        });
        self.release(w);
        self.stats.frames += 1;
        self.stats.draw_micros = start.elapsed().as_micros() as u64;
        if result.is_err() {
            self.stats.errors += 1;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::{BUDGET, Geometry, GpuCache, PathCurve, build_paths, point, px};
    use joydeck_render::scene::Path;
    use kurbo::{BezPath, Rect};
    use std::sync::Arc;

    fn geometry() -> Geometry {
        let mut path = BezPath::new();
        path.move_to((0., 0.));
        path.line_to((20., 0.));
        path.quad_to((25., 5.), (20., 10.));
        path.curve_to((18., 30.), (2., -10.), (0., 10.));
        path.close_path();
        Geometry {
            paths: [false, true]
                .map(|even_odd| Path {
                    path: path.clone(),
                    even_odd,
                    color: [255; 4],
                })
                .into(),
            glyphs: vec![],
            bitmap: None,
            bounds: Rect::new(0., 0., 25., 30.),
            fallback: None,
            bytes: 0,
        }
    }

    #[test]
    fn immutable_curves_are_reused_until_the_object_moves() -> Result<(), String> {
        let g = Arc::new(geometry());
        let mut cache = GpuCache::default();
        let origin = point(px(1.), px(2.));
        let key = cache.prepare(&g, 1., origin)?;
        let bytes = cache.stats.cache_bytes;
        assert!(bytes > 2 * 4 * size_of::<PathCurve>() && bytes <= BUDGET);
        assert_eq!(cache.prepare(&g, 1., origin)?, key);
        assert_eq!(cache.stats.tessellations, 2);
        let moved = point(px(30.), px(-12.));
        assert_eq!(cache.prepare(&g, 1., moved)?, key);
        assert_eq!(cache.entries[&key].origin, moved);
        assert_eq!(cache.stats.tessellations, 4);
        assert_eq!(cache.stats.cache_bytes, bytes);
        assert!(build_paths(&g, 8., moved)?.1 > bytes);
        Ok(())
    }

    #[test]
    fn invalid_curves_and_scales_never_enter_the_cache() {
        let mut g = geometry();
        assert!(build_paths(&g, f32::NAN, Default::default()).is_err());
        g.paths[0].path.move_to((f64::INFINITY, 0.));
        let mut cache = GpuCache::default();
        assert!(cache.prepare(&Arc::new(g), 1., Default::default()).is_err());
        assert!(cache.entries.is_empty());
        assert_eq!(cache.stats.cache_bytes, 0);
    }
}
