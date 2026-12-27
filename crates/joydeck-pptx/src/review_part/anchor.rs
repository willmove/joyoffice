//! [MS-PPTX] CT_Comment and [MS-ODRAWXML] CT_DrawingElementMonikerList.
//! The model carries one top-level drawing target per thread.
use super::{A, El, HashMap, PptxError, Shape, ShapeId, W};
use crate::read::shapes::IdCtx;
use joydeck_model::ShapeKind;

pub(super) const DRAWING: &str = "http://schemas.microsoft.com/office/drawing/2013/main/command";
pub(super) const POWERPOINT: &str =
    "http://schemas.microsoft.com/office/powerpoint/2013/main/command";

type Index = HashMap<ShapeId, Option<&'static str>>;

pub(super) fn index(shapes: &[Shape]) -> Index {
    let mut targets = Index::new();
    for shape in shapes {
        let name = match &shape.kind {
            ShapeKind::Shape => Some("ac:spMk"),
            ShapeKind::Connector { .. } => Some("ac:cxnSpMk"),
            ShapeKind::Picture { .. } | ShapeKind::Media(_) => Some("ac:picMk"),
            ShapeKind::Table(_) | ShapeKind::Chart(_) => Some("ac:graphicFrameMk"),
            ShapeKind::Group { .. } if shape.diagram.is_none() => Some("ac:grpSpMk"),
            _ => None,
        };
        targets
            .entry(shape.id)
            .and_modify(|v| *v = None)
            .or_insert(name);
    }
    targets
}

pub(super) fn write(
    xml: &mut W,
    shape: Option<ShapeId>,
    slide_id: usize,
    ids: &HashMap<ShapeId, u32>,
    targets: &Index,
) -> Result<(), PptxError> {
    let list = if shape.is_some() {
        "ac:deMkLst"
    } else {
        "pc:sldMkLst"
    };
    xml.open0(list);
    xml.empty0("pc:docMk");
    xml.empty("pc:sldMk", A::new().a("sldId", slide_id));
    if let Some(id) = shape {
        let Some((tag, file_id)) = targets.get(&id).copied().flatten().zip(ids.get(&id)) else {
            return Err(PptxError::Unsupported(
                "missing, ambiguous or unsupported comment anchor; save .joydeck instead".into(),
            ));
        };
        xml.empty(tag, A::new().a("id", file_id));
    }
    xml.close(list);
    Ok(())
}

fn in_namespace(el: &El, ancestors: &[&El], namespace: &str) -> bool {
    let name = match el.prefix() {
        "" => "xmlns".to_string(),
        prefix => format!("xmlns:{prefix}"),
    };
    std::iter::once(el)
        .chain(ancestors.iter().copied())
        .find_map(|node| {
            node.attrs
                .iter()
                .find(|(k, _)| k == &name)
                .map(|(_, v)| v.as_str())
        })
        == Some(namespace)
}

pub(super) fn read(
    root: &El,
    comment: &El,
    list: &El,
    slide_id: u32,
    ids: &IdCtx,
    targets: &Index,
) -> Option<ShapeId> {
    // A group path, text range or foreign slide must never attach to an
    // unrelated local shape just because both use the same numeric id.
    let mut nodes = list.elements();
    let doc = nodes.next()?;
    let slide = nodes.next()?;
    let drawing = nodes.next()?;
    let ancestors = [list, comment, root];
    if nodes.next().is_some()
        || !doc.is("docMk")
        || !slide.is("sldMk")
        || slide.u32("sldId") != Some(slide_id)
        || !in_namespace(list, &[comment, root], DRAWING)
        || !in_namespace(doc, &ancestors, POWERPOINT)
        || !in_namespace(slide, &ancestors, POWERPOINT)
        || !in_namespace(drawing, &ancestors, DRAWING)
    {
        return None;
    }
    let id = ids.lookup(drawing.u32("id")?)?;
    let tag = targets.get(&id).copied().flatten()?;
    drawing.is(tag.strip_prefix("ac:")?).then_some(id)
}
