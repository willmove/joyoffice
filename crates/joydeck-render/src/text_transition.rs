//! Word and character transitions built from the glyphs of each endpoint layout.

use std::collections::{BTreeMap, HashMap};

use joydeck_geom::Xfrm;
use joydeck_model::resolve::Ctx;
use joydeck_model::{Shape, ShapeId};
use joydeck_text::{Fields, GlyphRun, Opts, TextLayout};
use kurbo::{Affine, Point, Rect, Vec2};
use vello_cpu::RenderContext;

use crate::{color, draw_glyph, draw_layout, geometry::geometry_at_size, text_transform};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextMorph {
    pub old: ShapeId,
    pub new: ShapeId,
    pub from: Xfrm,
    pub to: Xfrm,
    /// Match individual text cells instead of words.
    pub chars: bool,
    /// Eased progress between the endpoints.
    pub t: f64,
}

#[derive(Clone, Copy)]
struct Glyph<'a> {
    run: &'a GlyphRun,
    id: u32,
    position: Point,
}

struct Token<'a> {
    text: String,
    glyphs: Vec<Glyph<'a>>,
}

struct VisibleText<'a> {
    tokens: Vec<Token<'a>>,
    independent: Vec<Glyph<'a>>,
}

impl VisibleText<'_> {
    fn from_layout(layout: &TextLayout, characters: bool) -> VisibleText<'_> {
        let mut cells = BTreeMap::<(usize, usize), (char, Vec<Glyph<'_>>)>::new();
        let mut independent = Vec::new();
        for run in &layout.runs {
            for (offset, &(id, x, y)) in run.glyphs.iter().enumerate() {
                let glyph = Glyph {
                    run,
                    id,
                    position: Point::new(x, y),
                };
                if let Some(&(cell, ch)) = run.cells.get(offset) {
                    cells
                        .entry((run.para, cell))
                        .or_insert_with(|| (ch, Vec::new()))
                        .1
                        .push(glyph);
                } else {
                    independent.push(glyph);
                }
            }
        }
        let mut tokens: Vec<Token<'_>> = Vec::new();
        let mut previous: Option<(usize, usize)> = None;
        for ((paragraph, cell), (ch, glyphs)) in cells {
            if ch.is_whitespace() {
                previous = None;
                continue;
            }
            let follows =
                previous.is_some_and(|(p, c)| p == paragraph && c.checked_add(1) == Some(cell));
            if !characters
                && follows
                && let Some(token) = tokens.last_mut()
            {
                token.text.push(ch);
                token.glyphs.extend(glyphs);
            } else {
                tokens.push(Token {
                    text: ch.to_string(),
                    glyphs,
                });
            }
            previous = Some((paragraph, cell));
        }
        VisibleText {
            tokens,
            independent,
        }
    }
}

struct Endpoint {
    layout: TextLayout,
    rect: Rect,
    original: Affine,
    moving: Affine,
}

impl Endpoint {
    fn new(
        ctx: &Ctx,
        shape: &Shape,
        fields: &dyn Fields,
        box_at_endpoint: Xfrm,
        moving: Affine,
        view: Affine,
    ) -> Option<Self> {
        let body = shape.text.as_ref().filter(|body| !body.is_empty())?;
        let rect = geometry_at_size(&shape.geom, box_at_endpoint.w, box_at_endpoint.h).text_rect;
        let layout = joydeck_text::layout(
            ctx,
            shape,
            body,
            &Opts {
                rect,
                fields,
                prompt_color: None,
                no_shrink: false,
            },
        );
        Some(Self {
            layout,
            rect,
            original: text_transform(view * box_at_endpoint.affine(), rect, 0.0),
            moving: text_transform(moving, rect, 0.0),
        })
    }
}

fn identical_glyphs(old: &Token<'_>, new: &Token<'_>) -> bool {
    old.glyphs.len() == new.glyphs.len()
        && old.glyphs.iter().zip(&new.glyphs).all(|(a, b)| {
            a.id == b.id
                && a.run.face.id() == b.run.face.id()
                && a.run.size == b.run.size
                && a.run.color == b.run.color
                && a.run.alpha == b.run.alpha
                && a.run.outline == b.run.outline
                && a.run.fake_bold == b.run.fake_bold
                && a.run.fake_italic == b.run.fake_italic
        })
}

fn mix(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn paint_glyphs<'a>(
    ctx: &mut RenderContext,
    glyphs: impl IntoIterator<Item = Glyph<'a>>,
    origin: Point,
    transform: Affine,
    opacity: f64,
) {
    for glyph in glyphs {
        draw_glyph(
            ctx,
            glyph.run,
            glyph.id,
            transform * Affine::translate(glyph.position - origin),
            opacity,
        );
    }
}

struct Motion {
    before: Point,
    after: Point,
    ratio: f64,
}

fn transform_unpaired(motions: &[Motion], a: &Endpoint, b: &Endpoint, t: f64) -> (Affine, Affine) {
    if motions.is_empty() {
        return (a.moving, b.moving);
    }
    let count = motions.len() as f64;
    let scale = motions.iter().map(|motion| motion.ratio).sum::<f64>() / count;
    let shift = motions.iter().fold(Vec2::ZERO, |total, motion| {
        total + (motion.after.to_vec2() - motion.before.to_vec2() * scale)
    }) / count;
    if !scale.is_finite() || scale <= 0.0 || !shift.is_finite() {
        return (a.moving, b.moving);
    }
    (
        Affine::translate(shift * t) * Affine::scale(mix(1.0, scale, t)) * a.original,
        Affine::translate(-shift * ((1.0 - t) / scale))
            * Affine::scale((1.0 - t) / scale + t)
            * b.original,
    )
}

pub(crate) fn draw(
    ctx: &mut RenderContext,
    (ca, a, fa): (&Ctx, &Shape, &dyn Fields),
    (cb, b, fb): (&Ctx, &Shape, &dyn Fields),
    m: &TextMorph,
    now: Xfrm,
    view: Affine,
) {
    let t = if m.t.is_finite() {
        m.t.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let moving = view * now.affine();
    let old = Endpoint::new(ca, a, fa, m.from, moving, view);
    let new = Endpoint::new(cb, b, fb, m.to, moving, view);
    let (old, new) = match (old, new) {
        (Some(old), Some(new)) if old.layout.rotation == 0.0 && new.layout.rotation == 0.0 => {
            (old, new)
        }
        (old, new) => {
            for (endpoint, opacity) in [(old, 1.0 - t), (new, t)] {
                if let Some(endpoint) = endpoint
                    && opacity > 0.001
                {
                    ctx.push_layer(None, None, Some(opacity as f32), None, None);
                    draw_layout(ctx, &endpoint.layout, endpoint.rect, moving);
                    ctx.pop_layer();
                }
            }
            return;
        }
    };
    let before = VisibleText::from_layout(&old.layout, m.chars);
    let after = VisibleText::from_layout(&new.layout, m.chars);
    let mut by_text = HashMap::<&str, Vec<usize>>::new();
    for (index, token) in before.tokens.iter().enumerate().rev() {
        by_text.entry(&token.text).or_default().push(index);
    }
    let mut used = vec![false; before.tokens.len()];
    let mut new_unpaired = Vec::new();
    let mut motions = Vec::new();
    let c = old.moving.as_coeffs();
    let local = Affine::new([c[0], c[1], c[2], c[3], 0.0, 0.0]);
    for next in &after.tokens {
        let pair = by_text
            .get_mut(next.text.as_str())
            .and_then(Vec::pop)
            .and_then(|index| Some((index, before.tokens.get(index)?)));
        let Some((index, previous)) = pair else {
            new_unpaired.extend(next.glyphs.iter().copied());
            continue;
        };
        let (Some(a), Some(b)) = (previous.glyphs.first(), next.glyphs.first()) else {
            continue;
        };
        used[index] = true;
        let raw_ratio = b.run.size / a.run.size;
        let ratio = if raw_ratio.is_finite() && a.run.size > 0.0 && b.run.size > 0.0 {
            raw_ratio
        } else {
            1.0
        };
        let start = old.original * a.position;
        let end = new.original * b.position;
        motions.push(Motion {
            before: start,
            after: end,
            ratio,
        });
        let travel = Affine::translate(start.lerp(end, t).to_vec2()) * local;
        let same = identical_glyphs(previous, next);
        paint_glyphs(
            ctx,
            previous.glyphs.iter().copied(),
            a.position,
            travel * Affine::scale(mix(1.0, ratio, t)),
            if same { 1.0 } else { 1.0 - t },
        );
        if !same {
            paint_glyphs(
                ctx,
                next.glyphs.iter().copied(),
                b.position,
                travel * Affine::scale(mix(1.0 / ratio, 1.0, t)),
                t,
            );
        }
    }
    let (place_old, place_new) = transform_unpaired(&motions, &old, &new, t);
    let old_unpaired = before
        .tokens
        .iter()
        .zip(used)
        .filter(|(_, matched)| !matched)
        .flat_map(|(token, _)| token.glyphs.iter().copied())
        .chain(before.independent);
    paint_glyphs(ctx, old_unpaired, Point::ZERO, place_old, 1.0 - t);
    paint_glyphs(
        ctx,
        new_unpaired.into_iter().chain(after.independent),
        Point::ZERO,
        place_new,
        t,
    );
    for (endpoint, opacity, placement) in [(old, 1.0 - t, place_old), (new, t, place_new)] {
        for deco in &endpoint.layout.decos {
            ctx.set_transform(placement);
            ctx.set_paint(color(deco.color, opacity));
            crate::fill_deco(ctx, deco);
        }
    }
}

#[cfg(test)]
pub(crate) fn token_keys(layout: &TextLayout, characters: bool) -> Vec<String> {
    VisibleText::from_layout(layout, characters)
        .tokens
        .into_iter()
        .map(|token| token.text)
        .collect()
}

#[cfg(test)]
pub(crate) fn word_styles_match(first: &TextLayout, second: &TextLayout) -> bool {
    let old = VisibleText::from_layout(first, false);
    let new = VisibleText::from_layout(second, false);
    old.tokens
        .first()
        .zip(new.tokens.first())
        .is_some_and(|(a, b)| identical_glyphs(a, b))
}
