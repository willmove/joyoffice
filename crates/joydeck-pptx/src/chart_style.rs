//! Classic DrawingML chart style and the paired Office 2010 representation.
//! MS-ODRAWXML §2.7.3.5 requires the fallback value to be the choice minus 100.

use crate::PptxError;
use crate::opc::{NS_C, NS_MC};
use crate::xml::{A, El, Node, W};

const NS_C14: &str = "http://schemas.microsoft.com/office/drawing/2007/8/2/chart";

fn namespace<'a>(element: &'a El, parents: &[&'a El]) -> Option<&'a str> {
    let declaration = match element.prefix() {
        "" => "xmlns".to_owned(),
        prefix => format!("xmlns:{prefix}"),
    };
    std::iter::once(element)
        .chain(parents.iter().copied())
        .find_map(|node| node.attrs.iter().find(|(key, _)| key == &declaration))
        .map(|(_, value)| value.as_str())
}

/// The importer has already chosen the supported compatibility branch.
pub(super) fn read(root: &El) -> u32 {
    let Some(style) = root.child("style") else {
        return 2;
    };
    match (namespace(style, &[root]), style.u32("val")) {
        (Some(NS_C14), Some(n @ 101..=148)) => n - 100,
        (Some(NS_C) | None, Some(n @ 1..=48)) => n,
        _ => 2,
    }
}

pub(super) fn write(xml: &mut W, style: u32) {
    let style = style.clamp(1, 48);
    xml.open("mc:AlternateContent", A::new().a("xmlns:mc", NS_MC));
    xml.open(
        "mc:Choice",
        A::new().a("Requires", "c14").a("xmlns:c14", NS_C14),
    );
    xml.val("c14:style", 100 + style);
    xml.close("mc:Choice");
    xml.open("mc:Fallback", A::new().a("xmlns:c", NS_C));
    xml.val("c:style", style);
    xml.close("mc:Fallback");
    xml.close("mc:AlternateContent");
}

fn invalid() -> PptxError {
    PptxError::Write("ambiguous chart style markup; save .joydeck instead".into())
}

fn is_style(element: &El) -> bool {
    element.is("style")
        || (element.is("AlternateContent")
            && element
                .elements()
                .any(|branch| branch.child("style").is_some()))
}

fn check_pair(root: &El, pair: &El) -> Result<(), PptxError> {
    if namespace(pair, &[root]) != Some(NS_MC) || pair.elements().count() != 2 {
        return Err(invalid());
    }
    for (name, ns) in [("Choice", NS_C14), ("Fallback", NS_C)] {
        let branch = pair.child(name).ok_or_else(invalid)?;
        let style = branch.child("style").ok_or_else(invalid)?;
        if namespace(branch, &[pair, root]) != Some(NS_MC)
            || branch.elements().count() != 1
            || namespace(style, &[branch, pair, root]) != Some(ns)
            || (name == "Choice" && branch.attr("Requires") != Some(style.prefix()))
        {
            return Err(invalid());
        }
    }
    Ok(())
}

/// Keep every node outside the style binding, including other AlternateContent,
/// extensions, direct formatting, series caches and workbook references.
pub(super) fn patch(root: &mut El, style: u32) -> Result<(), PptxError> {
    if !(1..=48).contains(&style) || !root.is("chartSpace") || namespace(root, &[]) != Some(NS_C) {
        return Err(invalid());
    }
    if root.elements().filter(|e| is_style(e)).take(2).count() > 1 {
        return Err(invalid());
    }
    let existing = root.elements().find(|e| is_style(e));
    if let Some(element) = existing {
        if element.is("AlternateContent") {
            check_pair(root, element)?;
            let pair = root
                .elements_mut()
                .find(|e| is_style(e))
                .ok_or_else(invalid)?;
            for branch in pair.elements_mut() {
                let value = if branch.is("Choice") {
                    100 + style
                } else {
                    style
                };
                let node = branch
                    .elements_mut()
                    .find(|e| e.is("style"))
                    .ok_or_else(invalid)?;
                node.set_attr("val", &value.to_string());
            }
            return Ok(());
        }
        if namespace(element, &[root]) != Some(NS_C) {
            return Err(invalid());
        }
    }
    let mut xml = W::frag();
    write(&mut xml, style);
    let mut pair = crate::xml::parse(xml.s.as_bytes())?.root;
    if let Some(old) = root.elements_mut().find(|e| e.is("style")) {
        // Move the old element into the fallback with all its attributes.
        old.set_attr("val", &style.to_string());
        let fallback = pair
            .elements_mut()
            .find(|e| e.is("Fallback"))
            .ok_or_else(invalid)?;
        fallback.children = vec![Node::El(std::mem::take(old))];
        *old = pair;
    } else {
        // CT_ChartSpace places style after roundedCorners and before clrMapOvr.
        let pos = root.children.iter().position(|n| {
            matches!(n, Node::El(e) if !matches!(e.local(), "date1904" | "lang" | "roundedCorners"))
        }).ok_or_else(invalid)?;
        root.children.insert(pos, Node::El(pair));
    }
    Ok(())
}
