//! Native writers materialize the palette inside c:ser/c:dPt. Treat only
//! matching automatic shapes as inherited. Preserve other direct formatting.
use crate::PptxError;
use crate::opc::{NS_A, NS_C};
use crate::xml::{self, El, Node, W};
use joydeck_model::Chart;
use joydeck_model::chart::{ChartType, ModernChartStyle};

fn invalid() -> PptxError {
    PptxError::Write("unsupported modern chart formatting or data range".into())
}

fn shape(d: ModernChartStyle, index: usize) -> Result<El, PptxError> {
    let mut w = W::frag();
    w.open0("c:spPr");
    if d.style == 227 {
        w.raw(r#"<a:ln w="28575" cap="rnd">"#);
    }
    crate::write::dml::solid(&mut w, &d.series(index));
    match d.style {
        227 => w.raw("<a:round/></a:ln>"),
        251 => {
            w.raw(r#"<a:ln w="19050"><a:solidFill><a:schemeClr val="lt1"/></a:solidFill></a:ln>"#)
        }
        _ => w.raw("<a:ln><a:noFill/></a:ln>"),
    }
    w.empty0("a:effectLst");
    w.close("c:spPr");
    Ok(xml::parse(w.s.as_bytes())?.root)
}

fn insert_after(el: &mut El, names: &[&str], child: El) {
    let pos = el
        .children
        .iter()
        .rposition(|n| matches!(n, Node::El(e) if names.contains(&e.local())))
        .map_or(0, |p| p + 1);
    el.children.insert(pos, Node::El(child));
}

fn recolor(
    owner: &mut El,
    index: usize,
    from: Option<ModernChartStyle>,
    to: Option<ModernChartStyle>,
) -> Result<(), PptxError> {
    if owner.children_named("spPr").nth(1).is_some() {
        return Err(invalid());
    }
    if let Some(old) = owner.child("spPr") {
        let Some(from) = from else { return Ok(()) };
        if old != &shape(from, index)? {
            return Ok(());
        }
        owner
            .children
            .retain(|n| !matches!(n, Node::El(e) if e.name == "c:spPr"));
    }
    if let Some(design) = to {
        insert_after(
            owner,
            &["idx", "order", "tx", "bubble3D", "explosion"],
            shape(design, index)?,
        );
    }
    Ok(())
}

fn slices(
    series: &mut El,
    length: usize,
    from: Option<ModernChartStyle>,
    to: Option<ModernChartStyle>,
) -> Result<(), PptxError> {
    let mut seen = std::collections::HashSet::new();
    for point in series.elements_mut().filter(|e| e.name == "c:dPt") {
        let i = point
            .child("idx")
            .and_then(|e| e.u32("val"))
            .ok_or_else(invalid)? as usize;
        if !seen.insert(i) {
            return Err(invalid());
        }
        recolor(point, i, from, to)?;
    }
    if let Some(design) = to {
        let mut additions = Vec::new();
        for i in (0..length).filter(|i| !seen.contains(i)) {
            let mut idx = El {
                name: "c:idx".into(),
                ..El::default()
            };
            idx.set_attr("val", &i.to_string());
            additions.push(Node::El(El {
                name: "c:dPt".into(),
                children: vec![Node::El(idx), Node::El(shape(design, i)?)],
                ..El::default()
            }));
        }
        let pos = series.children.iter().rposition(|n| {
            matches!(n, Node::El(e) if matches!(e.local(), "idx" | "order" | "tx" | "spPr" | "explosion" | "dPt"))
        }).map_or(0, |p| p+1);
        series.children.splice(pos..pos, additions);
    }
    Ok(())
}

fn path<'a>(mut el: &'a mut El, names: &[&str]) -> Option<&'a mut El> {
    for name in names {
        el = el.elements_mut().find(|e| e.name == *name)?;
    }
    Some(el)
}

fn ensure<'a>(parent: &'a mut El, name: &str, after: &[&str]) -> Result<&'a mut El, PptxError> {
    if !parent.elements().any(|e| e.name == name) {
        insert_after(
            parent,
            after,
            El {
                name: name.into(),
                ..El::default()
            },
        );
    }
    path(parent, &[name]).ok_or_else(invalid)
}

// PowerPoint falls back to the classic chart if a role has incomplete
// drawing properties. Preserve direct fills, outlines and effects.
pub(super) fn materialize_drawing(root: &mut El) -> Result<(), PptxError> {
    let frame =
        xml::parse(b"<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln><a:effectLst/></c:spPr>")?.root;
    let guide = xml::parse(br#"<c:spPr><a:ln w="9525" cap="flat" cmpd="sng" algn="ctr"><a:solidFill><a:schemeClr val="tx1"><a:lumMod val="15000"/><a:lumOff val="85000"/></a:schemeClr></a:solidFill><a:round/></a:ln><a:effectLst/></c:spPr>"#)?.root;
    for names in [
        &[][..],
        &["c:chart", "c:title"],
        &["c:chart", "c:legend"],
        &["c:chart", "c:plotArea"],
        &["c:chart", "c:plotArea", "c:catAx"],
        &["c:chart", "c:plotArea", "c:valAx"],
        &["c:chart", "c:plotArea", "c:catAx", "c:majorGridlines"],
        &["c:chart", "c:plotArea", "c:valAx", "c:majorGridlines"],
        &["c:chart", "c:plotArea", "c:valAx", "c:minorGridlines"],
        &["c:chart", "c:plotArea", "c:catAx", "c:title"],
        &["c:chart", "c:plotArea", "c:valAx", "c:title"],
        &["c:chart", "c:plotArea", "c:dTable"],
        &["c:chart", "c:plotArea", "c:lineChart", "c:dLbls"],
        &["c:chart", "c:plotArea", "c:barChart", "c:dLbls"],
        &["c:chart", "c:plotArea", "c:pieChart", "c:dLbls"],
    ] {
        let Some(owner) = path(root, names) else {
            continue;
        };
        let grid = owner.is("majorGridlines") || owner.is("minorGridlines");
        let line = grid || owner.is("catAx") || owner.is("dTable");
        let mut shape = if line { guide.clone() } else { frame.clone() };
        if line && !grid {
            shape.children.insert(0, frame.children[0].clone());
        }
        if let Some(existing) = path(owner, &["c:spPr"]) {
            for prop in shape.elements() {
                if existing.child(prop.local()).is_some()
                    || (prop.is("noFill")
                        && existing.elements().any(|e| e.local().ends_with("Fill")))
                    || (prop.is("effectLst") && existing.child("effectDag").is_some())
                {
                    continue;
                }
                let pos = existing.children.iter().position(|n| {
                    matches!(n, Node::El(e)
                    if matches!(e.local(), "scene3d" | "sp3d" | "extLst")
                    || (!prop.is("effectLst") && matches!(e.local(), "effectLst" | "effectDag"))
                    || (prop.is("noFill") && e.is("ln")))
                });
                existing.children.insert(
                    pos.unwrap_or(existing.children.len()),
                    Node::El(prop.clone()),
                );
            }
        } else {
            let pos = owner.children.iter().position(|n| {
                matches!(n, Node::El(e) if matches!(e.local(),
                "txPr" | "crossAx" | "externalData" | "printSettings" | "userShapes" | "extLst"
                | "dLblPos" | "showLegendKey" | "showVal" | "showCatName" | "showSerName" | "showPercent" | "showBubbleSize" | "separator" | "showLeaderLines" | "leaderLines"))
            });
            owner
                .children
                .insert(pos.unwrap_or(owner.children.len()), Node::El(shape));
        }
    }
    Ok(())
}

// Text roles also need a:bodyPr and a:defRPr, even on a title with
// ordinary rich-text runs. Leave run formatting and existing attributes intact.
pub(super) fn materialize_text(root: &mut El, design: ModernChartStyle) -> Result<(), PptxError> {
    let emph = design.style == 202;
    let fill = xml::parse(br#"<a:solidFill><a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr></a:solidFill>"#)?.root;
    for (names, role) in [
        (&["c:chart", "c:title"][..], "title"),
        (&["c:chart", "c:legend"], "legend"),
        (&["c:chart", "c:plotArea", "c:catAx"], "category"),
        (&["c:chart", "c:plotArea", "c:valAx"], "value"),
        (
            &["c:chart", "c:plotArea", "c:catAx", "c:title"],
            "axis-title",
        ),
        (
            &["c:chart", "c:plotArea", "c:valAx", "c:title"],
            "vertical-title",
        ),
        (&["c:chart", "c:plotArea", "c:dTable"], "table"),
        (
            &["c:chart", "c:plotArea", "c:lineChart", "c:dLbls"],
            "labels",
        ),
        (
            &["c:chart", "c:plotArea", "c:barChart", "c:dLbls"],
            "labels",
        ),
        (
            &["c:chart", "c:plotArea", "c:pieChart", "c:dLbls"],
            "labels",
        ),
    ] {
        let Some(owner) = path(root, names) else {
            continue;
        };
        let title = role == "title";
        let axis_title = matches!(role, "axis-title" | "vertical-title");
        let cap = emph && (title || role == "category" || axis_title);
        let vertical_label = role == "labels" && emph;
        let size = if title {
            design.title_size()
        } else if axis_title {
            design.size(if emph { 9 } else { 10 })
        } else if cap || vertical_label {
            design.size(8)
        } else {
            design.size(9)
        };
        let body = if owner.is("title") && owner.path(&["tx", "rich"]).is_some() {
            path(owner, &["c:tx", "c:rich"]).ok_or_else(invalid)?
        } else {
            let tx = ensure(
                owner,
                "c:txPr",
                &["overlay", "spPr", "tickLblPos", "legendPos", "layout", "tx"],
            )?;
            ensure(tx, "a:bodyPr", &[])?;
            ensure(tx, "a:lstStyle", &["bodyPr"])?;
            tx
        };
        let props = ensure(body, "a:bodyPr", &[])?;
        if vertical_label {
            // A vertical 202 data label needs explicit fitting even when it
            // has no text overrides. Preserve explicit user fit policies.
            if !props
                .elements()
                .any(|e| matches!(e.local(), "noAutofit" | "normAutofit" | "spAutoFit"))
            {
                ensure(props, "a:spAutoFit", &["prstTxWarp"])?;
            }
            for (k, v) in [
                ("horzOverflow", "clip"),
                ("vertOverflow", "clip"),
                ("lIns", "38100"),
                ("rIns", "38100"),
                ("tIns", "19050"),
                ("bIns", "19050"),
            ] {
                if !props.has_attr(k) {
                    props.set_attr(k, v);
                }
            }
        }
        let rot = if vertical_label || role == "vertical-title" {
            "-5400000"
        } else if matches!(role, "category" | "value") {
            "-60000000"
        } else {
            "0"
        };
        for (key, value) in [
            ("rot", rot),
            ("spcFirstLastPara", "1"),
            ("vertOverflow", "ellipsis"),
            ("vert", "horz"),
            ("wrap", "square"),
            ("anchor", "ctr"),
            ("anchorCtr", "1"),
        ] {
            if !props.has_attr(key) {
                props.set_attr(key, value);
            }
        }
        ensure(body, "a:p", &["bodyPr", "lstStyle"])?;
        for p in body.elements_mut().filter(|n| n.name == "a:p") {
            let pr = ensure(p, "a:pPr", &[])?;
            let r = ensure(
                pr,
                "a:defRPr",
                &[
                    "lnSpc",
                    "spcBef",
                    "spcAft",
                    "buNone",
                    "buChar",
                    "buAutoNum",
                    "tabLst",
                ],
            )?;
            for (key, value) in [
                ("sz", size.to_string().as_str()),
                ("b", if title && emph { "1" } else { "0" }),
                ("i", "0"),
                ("u", "none"),
                ("strike", "noStrike"),
                ("kern", "1200"),
                ("baseline", "0"),
            ] {
                if !r.has_attr(key) {
                    r.set_attr(key, value);
                }
            }
            if title && !r.has_attr("spc") {
                r.set_attr("spc", if emph { "120" } else { "0" });
            }
            if cap && !r.has_attr("cap") {
                r.set_attr("cap", "all");
                if !axis_title {
                    r.set_attr("spc", "120");
                    r.set_attr("normalizeH", "0");
                }
            }
            if !r.elements().any(|e| e.local().ends_with("Fill")) {
                let mut color = fill.clone();
                if role == "labels" {
                    let scheme = path(&mut color, &["a:schemeClr"]).ok_or_else(invalid)?;
                    for (tag, val) in [
                        ("a:lumMod", if emph { "50000" } else { "75000" }),
                        ("a:lumOff", if emph { "50000" } else { "25000" }),
                    ] {
                        path(scheme, &[tag])
                            .ok_or_else(invalid)?
                            .set_attr("val", val);
                    }
                }
                insert_after(r, &["ln"], color);
            }
            for (tag, script) in [("a:latin", "lt"), ("a:ea", "ea"), ("a:cs", "cs")] {
                if !r.elements().any(|n| n.name == tag) {
                    let mut font = El {
                        name: tag.into(),
                        ..El::default()
                    };
                    font.set_attr("typeface", &format!("+mn-{script}"));
                    let pos = r.children.iter().position(|n| matches!(n, Node::El(e) if matches!(e.local(),"sym"|"hlinkClick"|"hlinkMouseOver"|"rtl"|"extLst")
                        || (tag=="a:latin" && e.name=="a:ea") || (tag!="a:cs" && e.name=="a:cs")));
                    r.children
                        .insert(pos.unwrap_or(r.children.len()), Node::El(font));
                }
            }
        }
    }
    Ok(())
}

// Limit changes to paragraph defaults synthesized by the source style.
// In particular never touch a:rPr (individual runs), custom colors or extensions.
fn defaults(root: &mut El, from: ModernChartStyle) -> Result<(), PptxError> {
    let frame =
        xml::parse(b"<c:spPr><a:noFill/><a:ln><a:noFill/></a:ln><a:effectLst/></c:spPr>")?.root;
    let color = xml::parse(br#"<a:solidFill><a:schemeClr val="tx1"><a:lumMod val="65000"/><a:lumOff val="35000"/></a:schemeClr></a:solidFill>"#)?.root;
    for names in [&[][..], &["c:chart", "c:plotArea"]] {
        if let Some(owner) = path(root, names) {
            owner
                .children
                .retain(|n| !matches!(n, Node::El(e) if *e == frame));
        }
    }
    for (names, size) in [
        (
            &["c:chart", "c:title", "c:tx", "c:rich"][..],
            from.title_size(),
        ),
        (&["c:chart", "c:title", "c:txPr"], from.title_size()),
        (&["c:chart", "c:legend", "c:txPr"], from.size(9)),
        (
            &["c:chart", "c:plotArea", "c:valAx", "c:txPr"],
            from.size(9),
        ),
        (
            &["c:chart", "c:plotArea", "c:catAx", "c:txPr"],
            from.size(if from.style == 202 { 8 } else { 9 }),
        ),
    ] {
        if let Some(body) = path(root, names)
            && let Some(r) = path(body, &["a:p", "a:pPr", "a:defRPr"])
            && r.u32("sz")
                .is_some_and(|v| v == size || v == super::rounded_size(size))
            && r.child("solidFill") == Some(&color)
        {
            r.children
                .retain(|n| !matches!(n, Node::El(e) if *e == color));
            r.attrs.retain(|(k, v)| {
                !matches!(
                    (k.as_str(), v.as_str()),
                    ("sz", _) | ("b", "0") | ("spc", "0")
                ) && !(from.style == 202
                    && matches!(
                        (k.as_str(), v.as_str()),
                        ("b", "1") | ("cap", "all") | ("spc", "120")
                    ))
            });
        }
    }
    Ok(())
}

pub(super) fn patch(
    root: &mut El,
    chart: &Chart,
    from: Option<ModernChartStyle>,
    to: Option<ModernChartStyle>,
) -> Result<(), PptxError> {
    if root.name != "c:chartSpace"
        || root.attr("xmlns:c") != Some(NS_C)
        || root.attr("xmlns:a") != Some(NS_A)
        || chart.series.len() > 64
        || chart.series.iter().map(|s| s.values.len()).sum::<usize>() > 65536
    {
        return Err(invalid());
    }
    if let Some(old) = from
        && from.map(|d| d.style) != to.map(|d| d.style)
    {
        defaults(root, old)?;
    }
    let group = match chart.kind {
        ChartType::Column => "c:barChart",
        ChartType::Line => "c:lineChart",
        ChartType::Pie => "c:pieChart",
        _ => return Err(invalid()),
    };
    let plot = path(root, &["c:chart", "c:plotArea", group]).ok_or_else(invalid)?;
    if plot.children_named("ser").count() != chart.series.len() {
        return Err(invalid());
    }
    for (i, series) in plot
        .elements_mut()
        .filter(|e| e.name == "c:ser")
        .enumerate()
    {
        if chart.kind == ChartType::Pie {
            slices(series, chart.series[i].values.len(), from, to)?;
        } else {
            recolor(series, i, from, to)?;
        }
    }
    Ok(())
}
