//! Redrawing a native custom path does not require regenerating the timing tree.
use super::{El, Slide, child_mut, find_mut};
use crate::animation_xml;
use joydeck_model::AnimClass;

/// Restrict in-place replacement to one unambiguous motion-only change. If
/// geometry, target or behavior metadata cannot be accounted for, the normal
/// canonical-timing guard decides whether regeneration is safe.
pub(super) fn redraw(root: &mut El, before: &Slide, after: &Slide) -> bool {
    if before.animations.len() != after.animations.len()
        || root.children_named("timing").count() != 1
        || root.find("timing") != root.child("timing")
    {
        return false;
    }
    let mut changed = before
        .animations
        .iter()
        .zip(&after.animations)
        .filter(|(a, b)| a != b);
    let Some((old, new)) = changed.next() else {
        return false;
    };
    let (Some(from), Some(to)) = (old.path.as_deref(), new.path.as_deref()) else {
        return false;
    };
    if changed.next().is_some()
        || old.class != AnimClass::Path
        || old.effect != "customPath"
        || old.preset_id != Some(0)
        || old.paragraph.is_some()
        || from == to
    {
        return false;
    }
    let mut expected = old.clone();
    expected.path.clone_from(&new.path);
    if &expected != new {
        return false;
    }
    let Some(timing) = child_mut(root, "timing") else {
        return false;
    };
    let mut paths = vec![];
    timing.find_all("animMotion", &mut paths);
    let [motion] = paths.as_slice() else {
        return false;
    };
    if motion.name != "p:animMotion"
        || !motion.attrs.iter().any(|(k, v)| k == "path" && v == from)
        || motion.attr("ptsTypes").is_some_and(|s| !s.is_empty())
        || motion
            .path(&["cBhvr", "tgtEl", "spTgt"])
            .and_then(|n| n.u32("spid"))
            != Some(old.shape.0)
        || !animation_xml::effects(timing).iter().any(|e| {
            animation_xml::custom_motion(e.clock).is_some_and(|p| std::ptr::eq(p, *motion))
        })
    {
        return false;
    }
    let Some(path) = find_mut(timing, "animMotion") else {
        return false;
    };
    path.set_attr("path", to);
    true
}
