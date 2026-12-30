//! Edit only the classic chart elements controlled by a quick layout. Keep
//! caches, formulas, rich captions, styles, extensions and relationships intact.
use crate::{
    PptxError,
    opc::{NS_A, NS_C},
    xml::{El, Node, W},
};
use joydeck_model::{Chart, chart::ChartType};

/// Remove the layout delta for the preserving writer's equality check. Changes
/// to existing caption text still go through the normal rich text edit path.
pub(super) fn normalize(current: &mut Chart, original: &Chart) -> bool {
    if current.kind != original.kind
        || current.series.len() != original.series.len()
        || !current.quick_layouts().any(|l| l.matches(current))
    {
        return false;
    }
    let mut changed = false;
    if current.title.is_some() != original.title.is_some() {
        current.title.clone_from(&original.title);
        changed = true;
    }
    macro_rules! restore {
        ($($field:ident),+) => {
            $(if current.$field != original.$field {
                current.$field.clone_from(&original.$field);
                changed = true;
            })+
        };
    }
    restore!(
        legend,
        legend_overlay,
        data_table,
        category_labels,
        data_labels,
        data_label_percent,
        gridlines,
        minor_gridlines,
        y_hidden
    );
    for (now, old) in [
        (&mut current.axis_titles.0, &original.axis_titles.0),
        (&mut current.axis_titles.1, &original.axis_titles.1),
    ] {
        if now.is_some() != old.is_some() {
            now.clone_from(old);
            changed = true;
        }
    }
    for (now, old) in current.series.iter_mut().zip(&original.series) {
        changed |=
            now.data_labels != old.data_labels || now.data_label_percent != old.data_label_percent;
        now.data_labels = old.data_labels;
        now.data_label_percent = old.data_label_percent;
    }
    changed
}

pub(super) fn unsupported(plot: &El) -> bool {
    let mut groups = plot
        .elements()
        .filter(|e| crate::chart_series::kind_from(e).is_some());
    let Some(group) = groups.next() else {
        return true;
    };
    groups.next().is_some()
        || !matches!(group.local(), "pieChart" | "lineChart" | "barChart")
        || group.find("dLbl").is_some()
        || (!group.is("pieChart")
            && (plot.children_named("catAx").count() != 1
                || plot.children_named("valAx").count() != 1))
}

fn ambiguous() -> PptxError {
    PptxError::Write("unsupported or ambiguous quick layout markup; save .joydeck instead".into())
}

fn unique(parent: &El, name: &str) -> Result<bool, PptxError> {
    let mut candidates = parent.elements().filter(|e| e.is(name));
    let Some(child) = candidates.next() else {
        return Ok(false);
    };
    if candidates.next().is_some() || child.prefix() != parent.prefix() {
        return Err(ambiguous());
    }
    Ok(true)
}

fn required<'a>(parent: &'a mut El, name: &str) -> Result<&'a mut El, PptxError> {
    unique(parent, name)?;
    parent
        .elements_mut()
        .find(|e| e.is(name))
        .ok_or_else(ambiguous)
}

/// Insert before the first following element, per CT_Chart / CT_*Ax / CT_DLbls.
fn ensure<'a>(parent: &'a mut El, name: &str, following: &[&str]) -> Result<&'a mut El, PptxError> {
    if !unique(parent, name)? {
        let i = parent
            .children
            .iter()
            .position(
                |n| matches!(n, Node::El(e) if e.is("extLst") || following.contains(&e.local())),
            )
            .unwrap_or(parent.children.len());
        let name = match parent.prefix() {
            "" => name.to_owned(),
            prefix => format!("{prefix}:{name}"),
        };
        parent.children.insert(
            i,
            Node::El(El {
                name,
                ..El::default()
            }),
        );
    }
    required(parent, name)
}

fn value(parent: &mut El, name: &str, val: &str, following: &[&str]) -> Result<(), PptxError> {
    let node = ensure(parent, name, following)?;
    if node.elements().next().is_some() {
        return Err(ambiguous());
    }
    node.set_attr("val", val);
    Ok(())
}

fn flag(enabled: bool) -> &'static str {
    if enabled { "1" } else { "0" }
}

fn remove(parent: &mut El, name: &str) -> Result<(), PptxError> {
    if !unique(parent, name)? {
        return Ok(());
    }
    let node = parent.child(name).ok_or_else(ambiguous)?;
    if node.find("extLst").is_some()
        || node.find("AlternateContent").is_some()
        || node.find("strRef").is_some()
        || node.find("blip").is_some()
        || node.elements().any(|e| {
            !matches!(
                e.local(),
                "tx" | "layout"
                    | "overlay"
                    | "spPr"
                    | "txPr"
                    | "legendPos"
                    | "showHorzBorder"
                    | "showVertBorder"
                    | "showOutline"
                    | "showKeys"
            )
        })
    {
        return Err(ambiguous());
    }
    parent
        .children
        .retain(|n| !matches!(n, Node::El(e) if e.is(name)));
    Ok(())
}

const AXIS_TAIL: &[&str] = &[
    "numFmt",
    "majorTickMark",
    "minorTickMark",
    "tickLblPos",
    "spPr",
    "txPr",
    "crossAx",
];

fn caption(parent: &mut El, text: &Option<String>, model: &Chart) -> Result<(), PptxError> {
    let Some(text) = text else {
        return remove(parent, "title");
    };
    if !unique(parent, "title")? {
        let mut xml = W::frag();
        crate::write::chart::title(&mut xml, text, model);
        let mut title = crate::xml::parse(xml.s.as_bytes())?.root;
        title.set_attr("xmlns:c", NS_C);
        title.set_attr("xmlns:a", NS_A);
        let following = if parent.is("chart") {
            &[
                "autoTitleDeleted",
                "pivotFmts",
                "view3D",
                "floor",
                "sideWall",
                "backWall",
                "plotArea",
            ][..]
        } else {
            AXIS_TAIL
        };
        let slot = ensure(parent, "title", following)?;
        title.name.clone_from(&slot.name);
        *slot = title;
    }
    Ok(())
}

const TABLE: &[&str] = &[
    "showHorzBorder",
    "showVertBorder",
    "showOutline",
    "showKeys",
];

pub(super) fn write_table(xml: &mut W) {
    xml.open0("c:dTable");
    for name in TABLE {
        xml.val(&format!("c:{name}"), 1);
    }
    xml.close("c:dTable");
}

fn axes(plot: &mut El, model: &Chart) -> Result<(), PptxError> {
    caption(required(plot, "catAx")?, &model.axis_titles.0, model)?;
    let y = required(plot, "valAx")?;
    value(y, "delete", flag(model.y_hidden), &["axPos"])?;
    if !model.y_hidden && y.child_val("tickLblPos") == Some("none") {
        required(y, "tickLblPos")?.set_attr("val", "nextTo");
    }
    for (name, visible) in [
        ("majorGridlines", model.gridlines),
        ("minorGridlines", model.minor_gridlines),
    ] {
        if !visible {
            remove(y, name)?;
            continue;
        }
        let tail = &[
            "minorGridlines",
            "title",
            "numFmt",
            "majorTickMark",
            "minorTickMark",
            "tickLblPos",
            "spPr",
            "txPr",
            "crossAx",
        ];
        let grid = ensure(y, name, tail)?;
        if grid.path(&["spPr", "ln", "noFill"]).is_some() {
            remove(required(required(grid, "spPr")?, "ln")?, "noFill")?;
        }
    }
    caption(y, &model.axis_titles.1, model)?;
    if model.data_table {
        let table = ensure(plot, "dTable", &["spPr"])?;
        for (i, name) in TABLE.iter().enumerate() {
            value(
                table,
                name,
                "1",
                &[&TABLE[i + 1..], &["spPr", "txPr"]].concat(),
            )?;
        }
    } else {
        remove(plot, "dTable")?;
    }
    Ok(())
}

fn labels(node: &mut El, model: &Chart) -> Result<(), PptxError> {
    if node.child("dLbl").is_some() || node.child("AlternateContent").is_some() {
        return Err(ambiguous());
    }
    remove(node, "delete")?;
    let flags = [
        "showLegendKey",
        "showVal",
        "showCatName",
        "showSerName",
        "showPercent",
        "showBubbleSize",
        "separator",
        "showLeaderLines",
        "leaderLines",
    ];
    for (i, enabled) in [
        false,
        model.data_labels,
        model.category_labels,
        false,
        model.data_label_percent,
        false,
    ]
    .into_iter()
    .enumerate()
    {
        value(node, flags[i], flag(enabled), &flags[i + 1..])?;
    }
    Ok(())
}

pub(super) fn patch(root: &mut El, model: &Chart) -> Result<(), PptxError> {
    let chart = required(root, "chart")?;
    caption(chart, &model.title, model)?;
    value(
        chart,
        "autoTitleDeleted",
        flag(model.title.is_none()),
        &[
            "pivotFmts",
            "view3D",
            "floor",
            "sideWall",
            "backWall",
            "plotArea",
        ],
    )?;
    if let Some(pos) = &model.legend {
        let legend = ensure(
            chart,
            "legend",
            &["plotVisOnly", "dispBlanksAs", "showDLblsOverMax"],
        )?;
        value(
            legend,
            "legendPos",
            pos,
            &["legendEntry", "layout", "overlay", "spPr", "txPr"],
        )?;
        value(legend, "overlay", "0", &["spPr", "txPr"])?;
    } else {
        remove(chart, "legend")?;
    }
    let plot = required(chart, "plotArea")?;
    let family = match model.kind {
        ChartType::Column => "barChart",
        ChartType::Line | ChartType::LineMarkers => "lineChart",
        ChartType::Pie => "pieChart",
        _ => return Err(ambiguous()),
    };
    let group = required(plot, family)?;
    if group.children_named("ser").count() != model.series.len() {
        return Err(ambiguous());
    }
    if model.data_labels
        || model.data_label_percent
        || model.category_labels
        || group.child("dLbls").is_some()
    {
        labels(
            ensure(
                group,
                "dLbls",
                &[
                    "gapWidth",
                    "overlap",
                    "serLines",
                    "dropLines",
                    "hiLowLines",
                    "upDownBars",
                    "marker",
                    "smooth",
                    "firstSliceAng",
                    "axId",
                ],
            )?,
            model,
        )?;
    }
    for series in group.elements_mut().filter(|e| e.is("ser")) {
        if series.child("dLbls").is_some() {
            labels(required(series, "dLbls")?, model)?;
        }
    }
    if model.kind != ChartType::Pie {
        axes(plot, model)?;
    }
    Ok(())
}
