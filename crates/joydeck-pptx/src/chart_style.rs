//! Classic DrawingML chart style and the paired Office 2010 representation.
//! MS-ODRAWXML §2.7.3.5 requires the fallback value to be the choice minus 100.

use crate::PptxError;
use crate::opc::{NS_C, NS_MC};
use crate::xml::{A, El, Node, W};
use joydeck_model::{Chart, ColorRef, SchemeSlot};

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
    let style = match style {
        101..=148 => style - 100, // An older .joydeck reader stored the c14 choice directly.
        _ => style.clamp(1, 48),
    };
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

pub(super) fn wps_chart_id(extension: &El) -> bool {
    extension
        .attr("uri")
        .is_some_and(|uri| uri.eq_ignore_ascii_case("{0b15fc19-7d7d-44ad-8c2d-2c3a37ce22c3}"))
        && extension.elements().count() == 1
        && extension.child("chartProps").is_some_and(|props| {
            props.attr("xmlns") == Some("https://web.wps.cn/et/2018/main")
                && props.has_attr("chartId")
                && props.elements().next().is_none()
        })
}

fn wps_default(root: &El, style: u32) -> Option<SchemeSlot> {
    let list = root.path(&["chart", "extLst"])?;
    if root.child("spPr").is_some() || !list.children_named("ext").any(wps_chart_id) {
        return None;
    }
    Some(if matches!(style, 41..=48) {
        SchemeSlot::Lt1
    } else {
        SchemeSlot::Tx1
    })
}

/// WPS serializes the implicit text color in defRPr. Treat its plain theme
/// role as automatic so a change of chart background also updates the canvas.
pub(super) fn read_label_defaults(root: &El, chart: &mut Chart) {
    if let Some(slot) = wps_default(root, chart.style)
        && chart.text_color == Some(ColorRef::scheme(slot))
    {
        chart.text_color = None;
    }
}

/// Only change the default run properties of known chart labels. Keep actual
/// text runs, custom colors, transformed colors and extensions untouched.
fn update_labels(root: &mut El, style: u32) {
    let old = root
        .child("style")
        .or_else(|| root.path(&["AlternateContent", "Fallback", "style"]))
        .and_then(|e| e.u32("val"))
        .unwrap_or(2);
    let (Some(from), Some(to)) = (wps_default(root, old), wps_default(root, style)) else {
        return;
    };
    if from == to {
        return;
    }
    fn update(node: &mut El, path: &[&str], from: &str, to: &str) {
        if let Some((name, rest)) = path.split_first() {
            for child in node.elements_mut().filter(|e| e.is(name)) {
                update(child, rest, from, to);
            }
        } else if node.attr("val") == Some(from) && node.elements().next().is_none() {
            node.set_attr("val", to);
        }
    }
    for labels in [
        &["txPr"][..],
        &["chart", "title", "tx", "rich"],
        &["chart", "title", "txPr"],
        &["chart", "legend", "txPr"],
        &["chart", "plotArea", "valAx", "txPr"],
        &["chart", "plotArea", "catAx", "txPr"],
        &["chart", "plotArea", "dateAx", "txPr"],
    ] {
        let path = [labels, &["p", "pPr", "defRPr", "solidFill", "schemeClr"]].concat();
        update(root, &path, from.xml_name(), to.xml_name());
    }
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
    update_labels(root, style);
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
