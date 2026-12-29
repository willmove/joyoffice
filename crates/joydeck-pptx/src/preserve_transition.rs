//! PresentationML sound actions belong to the slide, including every compatibility branch.
use super::{El, Node, PptxError, Slide, error};

pub(super) fn transition(node: &El) -> bool {
    node.is("transition") || (node.is("AlternateContent") && node.find("transition").is_some())
}

/// Keep the original role when matching by bytes on a preserving save. Scan only
/// the source slides that actually reference a sound, not every image or video.
pub(super) fn original_parts(
    pkg: &super::opc::Package,
    ordered: &[(El, String)],
    base: &super::Presentation,
) -> std::collections::BTreeSet<String> {
    let mut sounds = std::collections::BTreeSet::new();
    for ((_, part), slide) in ordered.iter().zip(&base.slides) {
        if slide.transition.as_ref().and_then(|t| t.sound).is_none() {
            continue;
        }
        let Some(doc) = pkg.xml(part) else { continue };
        let rels = pkg.rels(part);
        for tr in doc.root.elements().filter(|e| transition(e)) {
            let mut nodes = vec![];
            tr.find_all("snd", &mut nodes);
            for node in nodes {
                if let Some(edge) = node
                    .attr("r:embed")
                    .and_then(|id| rels.get(id))
                    .filter(|r| !r.external && r.kind == "audio")
                {
                    sounds.insert(super::opc::norm(&edge.target));
                }
            }
        }
    }
    sounds
}

fn unknown_attributes(node: &El, allowed: &[&str]) -> bool {
    node.attrs.iter().any(|(key, _)| {
        !allowed.contains(&key.as_str()) && key != "xmlns" && !key.starts_with("xmlns:")
    })
}

fn patch_action(node: &mut El, action: Option<&El>) -> Result<usize, PptxError> {
    if !node.is("transition") {
        let mut count = 0;
        for branch in node
            .elements_mut()
            .filter(|b| matches!(b.local(), "Choice" | "Fallback"))
        {
            for item in branch.elements_mut().filter(|e| e.is("transition")) {
                count += patch_action(item, action)?;
            }
        }
        return Ok(count);
    }
    if let Some(old) = node.child("sndAc") {
        // Do not silently discard effect extensions on a sound edit.
        if node.children_named("sndAc").count() != 1
            || unknown_attributes(old, &[])
            || old.elements().count() != 1
            || old.elements().any(|e| match e.local() {
                "endSnd" => unknown_attributes(e, &[]) || e.elements().next().is_some(),
                "stSnd" => {
                    unknown_attributes(e, &["loop"])
                        || e.elements().count() != 1
                        || e.child("snd").is_none_or(|snd| {
                            unknown_attributes(snd, &["r:embed", "name", "builtIn"])
                                || snd.elements().next().is_some()
                        })
                }
                _ => true,
            })
        {
            return Err(error(
                "unsupported transition sound markup; save .joydeck instead",
            ));
        }
    }
    node.children
        .retain(|n| !matches!(n,Node::El(e) if e.is("sndAc")));
    if let Some(action) = action {
        let at = node
            .children
            .iter()
            .position(|n| matches!(n,Node::El(e) if e.is("extLst")))
            .unwrap_or(node.children.len());
        node.children.insert(at, Node::El(action.clone()));
    }
    Ok(1)
}

pub(super) fn patch(
    root: &mut El,
    old: &Slide,
    new: &Slide,
    generated: Option<El>,
) -> Result<(), PptxError> {
    if new.transition.is_some() != generated.is_some() {
        return Err(error("generated slide transition missing"));
    }
    let action = generated.as_ref().and_then(|e| e.find("sndAc"));
    let after = new.transition.clone().unwrap_or_default();
    if after.sound.is_some()
        && action
            .and_then(|e| e.path(&["stSnd", "snd"]))
            .and_then(|e| e.attr("r:embed"))
            .is_none()
    {
        return Err(error("transition sound has no embedded relationship"));
    }
    let mut before = old.transition.clone().unwrap_or_default();
    if before.kind == "none" && after.kind == "none" {
        // Transitionless native slides can encode an otherwise inactive speed.
        before.duration_ms = after.duration_ms;
    }
    if root.elements().filter(|e| transition(e)).count() > 1 {
        return Err(error("ambiguous slide transitions"));
    }
    before.sound = after.sound;
    before.sound_loop = after.sound_loop;
    before.stop_sound = after.stop_sound;
    // Editing the sound alone should leave native transition effects, timings and extensions intact.
    if before == after
        && let Some(node) = root.elements_mut().find(|e| transition(e))
    {
        if patch_action(node, action)? == 0 {
            return Err(error("unrecognized transition compatibility branches"));
        }
        return Ok(());
    }
    root.children
        .retain(|node| !matches!(node,Node::El(e) if transition(e)));
    if let Some(node) = generated {
        let at = root
            .children
            .iter()
            .position(|n| matches!(n,Node::El(e) if e.is("timing")||e.is("extLst")))
            .unwrap_or(root.children.len());
        root.children.insert(at, Node::El(node));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn patch_sound_keeps_effects_and_extensions_in_both_branches()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut doc=crate::xml::parse(br#"<mc:AlternateContent xmlns:mc="mc" xmlns:p="p" xmlns:x="x"><mc:Choice Requires="x"><p:transition><x:special/><p:extLst><x:opaque/></p:extLst></p:transition></mc:Choice><mc:Fallback><p:transition><p:fade/></p:transition></mc:Fallback></mc:AlternateContent>"#)?;
        let before = doc.root.clone();
        let sound = crate::xml::parse(br#"<p:sndAc xmlns:p="p"><p:endSnd/></p:sndAc>"#)?;
        assert_eq!(patch_action(&mut doc.root, Some(&sound.root))?, 2);
        let mut refs = Vec::new();
        doc.root.find_all("endSnd", &mut refs);
        assert_eq!(refs.len(), 2);
        assert_eq!(patch_action(&mut doc.root, None)?, 2);
        assert_eq!(doc.root, before);
        Ok(())
    }
    #[test]
    fn reject_unknown_sound_fields() -> Result<(), Box<dyn std::error::Error>> {
        let mut doc=crate::xml::parse(br#"<p:transition xmlns:p="p"><p:sndAc><p:stSnd><p:snd unknown="keep"/></p:stSnd></p:sndAc></p:transition>"#)?;
        assert!(patch_action(&mut doc.root, None).is_err());
        Ok(())
    }
}
