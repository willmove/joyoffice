//! PresentationML sound actions belong to the slide, including every compatibility branch.
use super::{El, Node, PptxError, Slide, error};

pub(super) fn transition(node: &El) -> bool {
    node.is("transition") || (node.is("AlternateContent") && node.find("transition").is_some())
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
        if node.elements().filter(|e| e.is("sndAc")).count() != 1
            || old.elements().count() != 1
            || old.elements().any(|e| match e.local() {
                "endSnd" => e.elements().next().is_some(),
                "stSnd" => {
                    e.elements().count() != 1
                        || e.child("snd")
                            .is_none_or(|snd| snd.elements().next().is_some())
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
