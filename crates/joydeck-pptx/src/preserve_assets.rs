//! Import known media relationships for drawings produced by the generator.

use super::{El, PartEdits, PptxError, content, error, links, opc};

pub(super) struct Assets<'a> {
    pictures: content::Pictures<'a>,
}

impl<'a> Assets<'a> {
    pub fn new(original: &'a opc::Package, sounds: std::collections::BTreeSet<String>) -> Self {
        Self {
            pictures: content::Pictures::new(original, sounds),
        }
    }

    pub fn picture(
        &mut self,
        generated: &opc::Package,
        path: &str,
        parts: &mut PartEdits<'_>,
        types: &mut El,
    ) -> Result<String, PptxError> {
        self.pictures.target(generated, path, parts, types, false)
    }

    pub fn rebind(
        &mut self,
        node: &mut El,
        generated: &opc::Package,
        relationships: &mut links::Relationships<'_>,
        parts: &mut PartEdits<'_>,
        types: &mut El,
    ) -> Result<(), PptxError> {
        if node.name == "a:blip" && node.attr("r:link").is_some_and(|id| !id.is_empty()) {
            return Err(error("edited linked resources need .joydeck Save As"));
        }
        if let Some((attribute, kind)) = role(node)
            && let Some(id) = node.attr(attribute)
        {
            let edge = relationships
                .generated
                .get(id)
                .filter(|edge| edge.kind == kind)
                .ok_or_else(|| error("missing generated drawing resource relationship"))?;
            let target = if edge.external {
                if node.is("snd") || !matches!(kind, "audio" | "video") {
                    return Err(error("edited linked resources need .joydeck Save As"));
                }
                edge.target.clone()
            } else {
                self.pictures
                    .target(generated, &edge.target, parts, types, node.is("snd"))?
            };
            node.set_attr(
                attribute,
                &relationships.add_typed(&edge.ty, &target, edge.external),
            );
        }
        for child in node.elements_mut() {
            self.rebind(child, generated, relationships, parts, types)?;
        }
        Ok(())
    }
}

/// Native PowerPoint timing often contains extra unmodelled nodes. For a pure
/// append of new self-triggered clips, keep that entire tree and insert only
/// their independent sequences and media nodes under the existing time root.
pub(super) fn append_clip_timing(
    root: &mut El,
    generated: &El,
    before: &joydeck_model::Slide,
    after: &joydeck_model::Slide,
) -> Result<bool, PptxError> {
    use joydeck_model::{ShapeId, ShapeKind, anim::AnimClass};
    use std::collections::BTreeSet;

    let Some(added) = after.animations.strip_prefix(before.animations.as_slice()) else {
        return Ok(false);
    };
    if added.is_empty()
        || root.children_named("timing").count() != 1
        || root.find("timing") != root.child("timing")
    {
        return Ok(false);
    }
    let mut ids = BTreeSet::new();
    for animation in added {
        let id = animation.shape;
        if animation.class != AnimClass::Media
            || animation.trigger != Some(id)
            || before.shape(id).is_some()
            || !matches!(after.shape(id).map(|s| &s.kind), Some(ShapeKind::Media(_)))
            || !ids.insert(id)
        {
            return Ok(false);
        }
    }
    let Some(timing) = super::child_mut(root, "timing") else {
        return Ok(false);
    };
    let mut clocks = vec![];
    timing.find_all("cTn", &mut clocks);
    let mut last = clocks.iter().filter_map(|e| e.u32("id")).max().unwrap_or(0);
    let Some(target) = super::child_mut(timing, "tnLst")
        .and_then(|nodes| super::child_mut(nodes, "par"))
        .and_then(|par| super::child_mut(par, "cTn"))
        .filter(|clock| clock.attr("nodeType") == Some("tmRoot"))
        .and_then(|root| super::child_mut(root, "childTnLst"))
    else {
        return Ok(false);
    };
    let source = generated
        .path(&["timing", "tnLst", "par", "cTn", "childTnLst"])
        .ok_or_else(|| error("missing generated clip timing"))?;
    fn renumber(node: &mut El, last: &mut u32) -> Result<(), PptxError> {
        if node.is("cTn") {
            *last = last
                .checked_add(1)
                .ok_or_else(|| error("media timing ID space exhausted"))?;
            node.set_attr("id", &last.to_string());
        }
        for child in node.elements_mut() {
            renumber(child, last)?;
        }
        Ok(())
    }
    let mut sequences = ids.clone();
    let mut media = ids;
    for item in source.elements() {
        let (path, expected): (&[&str], _) = match item.local() {
            "seq" => (
                &["cTn", "stCondLst", "cond", "tgtEl", "spTgt"],
                &mut sequences,
            ),
            "video" | "audio" => (&["cMediaNode", "tgtEl", "spTgt"], &mut media),
            _ => continue,
        };
        if let Some(id) = item.path(path).and_then(|e| e.u32("spid"))
            && expected.remove(&ShapeId(id))
        {
            let mut node = item.clone();
            renumber(&mut node, &mut last)?;
            target.children.push(super::Node::El(node));
        }
    }
    if !sequences.is_empty() || !media.is_empty() {
        return Err(error("incomplete generated clip timing"));
    }
    Ok(true)
}

fn role(node: &El) -> Option<(&'static str, &'static str)> {
    match node.name.as_str() {
        "a:blip" => Some(("r:embed", "image")),
        "a:videoFile" => Some(("r:link", "video")),
        "a:audioFile" => Some(("r:link", "audio")),
        "p:snd" => Some(("r:embed", "audio")),
        "p14:media" => Some(("r:embed", "media")),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use joydeck_model::{ShapeId, ShapeKind};

    #[test]
    fn copied_video_reuses_source_payload_for_both_relationship_roles()
    -> Result<(), Box<dyn std::error::Error>> {
        let source = include_bytes!("../../../tests/fixtures/joydeck/r6-r7/delivery-media.pptx");
        let base = crate::import(source)?;
        let (page, source_shape) = base
            .slides
            .iter()
            .enumerate()
            .find_map(|(page, slide)| {
                slide
                    .shapes
                    .iter()
                    .find(|shape| matches!(shape.kind, ShapeKind::Media(_)))
                    .map(|shape| (page, shape))
            })
            .ok_or("fixture media missing")?;
        let mut current = base.clone();
        let mut copy = source_shape.clone();
        copy.id = ShapeId(current.alloc_id().ok_or("shape id exhausted")?);
        let copied_id = copy.id;
        Arc::make_mut(&mut current.slides[page]).shapes.push(copy);
        let bindings: Vec<_> = base
            .slides
            .iter()
            .map(|slide| crate::SlideBinding {
                slide: slide.id,
                source: slide.id,
                shapes: slide
                    .shapes
                    .iter()
                    .map(|shape| (shape.id, shape.id))
                    .collect(),
            })
            .collect();
        let output = crate::export_preserving(source, &base, &current, &bindings)?;
        let imported = crate::import(&output)?;
        let original = imported.slides[page]
            .shapes
            .iter()
            .find(|shape| shape.id == source_shape.id)
            .ok_or("first video missing")?;
        let duplicate = imported.slides[page]
            .shapes
            .iter()
            .find(|shape| shape.id == copied_id)
            .ok_or("copied video missing")?;
        let (ShapeKind::Media(original), ShapeKind::Media(duplicate)) =
            (&original.kind, &duplicate.kind)
        else {
            return Err("preserved drawing is no longer media".into());
        };
        assert_eq!(duplicate.media, original.media);
        assert_eq!(duplicate.poster, original.poster);
        assert_eq!(duplicate.crop, original.crop);
        let archive = crate::opc::Package::open(&output)?;
        let part = format!("ppt/slides/slide{}.xml", page + 1);
        let slide = archive.xml(&part).ok_or("modified slide missing")?;
        let mut videos = Vec::new();
        slide.root.find_all("videoFile", &mut videos);
        let mut embedded = Vec::new();
        slide.root.find_all("media", &mut embedded);
        let rels = archive.rels(&part);
        let legacy = videos
            .last()
            .and_then(|node| node.attr("r:link"))
            .and_then(|id| rels.get(id))
            .ok_or("legacy media relationship missing")?;
        let modern = embedded
            .last()
            .and_then(|node| node.attr("r:embed"))
            .and_then(|id| rels.get(id))
            .ok_or("modern media relationship missing")?;
        assert_eq!(legacy.kind, "video");
        assert_eq!(modern.ty, crate::opc::RT_MEDIA);
        assert_eq!(legacy.target, modern.target);
        assert!(
            archive
                .get(&legacy.target)
                .is_some_and(|data| !data.is_empty())
        );
        Ok(())
    }
}
