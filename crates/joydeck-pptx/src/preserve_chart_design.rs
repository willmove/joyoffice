//! Copy-on-write style relationships. Other charts may share either original part.
use super::{Chart, El, Node, PartEdits, PptxError, add_override, content, error, opc};
use crate::modern_chart::Change;
use crate::preserve::append_relationships;

pub(super) fn rewrite(
    change: Change,
    before: &Chart,
    bytes: Option<&[u8]>,
    owner: &str,
    parts: &mut PartEdits<'_>,
    types: &mut El,
) -> Result<Vec<u8>, PptxError> {
    let mut doc = crate::xml::parse(bytes.unwrap_or(
        br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#,
    ))?;
    let root = &mut doc.root;
    let mut expected: Vec<_> = before
        .kept
        .rels
        .iter()
        .filter(|r| change.replaces(&r.rel_type))
        .collect();
    let mut ids = std::collections::HashSet::new();
    for edge in root.children_named("Relationship") {
        let id = edge
            .attr("Id")
            .ok_or_else(|| error("missing relationship ID"))?;
        if !ids.insert(id.to_owned()) {
            return Err(error("ambiguous chart relationships"));
        }
        if let Some(kind) = edge.attr("Type")
            && change.replaces(kind)
        {
            let i = expected
                .iter()
                .position(|r| {
                    r.id == id && r.rel_type == kind && edge.attr("Target") == Some(&r.target)
                })
                .ok_or_else(|| error("unrecognized chart style relationship"))?;
            expected.remove(i);
        }
    }
    if !root.is("Relationships") || !expected.is_empty() {
        return Err(error("chart style relationship missing"));
    }
    root.children.retain(|node| {
        !matches!(node, Node::El(edge)
        if edge.is("Relationship") && edge.attr("Type").is_some_and(|kind| change.replaces(kind)))
    });
    let mut next = 1;
    for (kind, stem, mime, data) in change.additions() {
        let name = content::new_name(parts, &format!("ppt/charts/{stem}.xml"));
        let mut edge = El::default();
        while ids.contains(&format!("rId{next}")) {
            next += 1;
        }
        edge.set_attr("Id", &format!("rId{next}"));
        next += 1;
        edge.set_attr("Type", kind);
        edge.set_attr("Target", &opc::relative(owner, &name));
        append_relationships(root, [edge]);
        add_override(types, &name, mime);
        parts.insert(name, data);
    }
    Ok(doc.into_xml())
}
