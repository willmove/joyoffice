//! DrawingML chart style roles and cycle palettes, MS-ODRAWXML §2.8.
//! Values calibrated against exported 2-D column, line and pie charts.
use crate::chart_style_parts::{NS_STYLE, ROLES};
use crate::opc::NS_A;
use crate::xml::{A, W};
use joydeck_model::chart::ModernChartStyle;

fn root(id: u32) -> A {
    A::new()
        .a("xmlns:cs", NS_STYLE)
        .a("xmlns:a", NS_A)
        .a("id", id)
}

pub(super) fn palette(design: ModernChartStyle) -> Vec<u8> {
    let mut w = W::new();
    let method = if design.color == 2 {
        "acrossLinear"
    } else {
        "cycle"
    };
    w.open("cs:colorStyle", root(design.color).a("meth", method));
    for accent in design.accents() {
        w.val("a:schemeClr", accent.xml_name());
    }
    if design.color != 2 {
        for (scale, offset) in ModernChartStyle::VARIATIONS {
            w.open0("cs:variation");
            if scale != 100000 {
                w.val("a:lumMod", scale);
            }
            if offset != 0 {
                w.val("a:lumOff", offset);
            }
            w.close("cs:variation");
        }
    }
    w.close("cs:colorStyle");
    w.finish()
}

fn theme(w: &mut W, role: &str, strength: u32) {
    w.open("a:schemeClr", A::new().a("val", role));
    if strength != 100 {
        w.val("a:lumMod", strength * 1000);
        w.val("a:lumOff", (100 - strength) * 1000);
    }
    w.close("a:schemeClr");
}

fn fill(w: &mut W, role: &str, strength: u32) {
    w.open0("a:solidFill");
    theme(w, role, strength);
    w.close("a:solidFill");
}

fn reference(w: &mut W, tag: &str, index: u8, auto: bool) {
    w.open(tag, A::new().a("idx", index));
    if auto {
        w.val("cs:styleClr", "auto");
    }
    w.close(tag);
}

pub(super) fn style(design: ModernChartStyle) -> Vec<u8> {
    let mut w = W::new();
    w.open("cs:chartStyle", root(design.style));
    let emph = design.style == 202;
    for role in ROLES {
        let tag = format!("cs:{role}");
        if role == "dataPointMarkerLayout" {
            w.empty(
                &tag,
                A::new()
                    .o("symbol", (!emph).then_some("circle"))
                    .a("size", if emph { 6 } else { 5 }),
            );
            continue;
        }
        let area = matches!(role, "chartArea" | "plotArea" | "plotArea3D");
        w.open(
            &tag,
            A::new().o(
                "mods",
                area.then_some("allowNoFillOverride allowNoLineOverride"),
            ),
        );
        let point = matches!(role, "dataPoint" | "dataPoint3D" | "dataPointMarker");
        let line = matches!(role, "dataPointLine" | "dataPointWireframe");
        reference(
            &mut w,
            "cs:lnRef",
            0,
            line || matches!(role, "dataPointMarker" | "trendline"),
        );
        let index = !emph && (point || (line && design.style != 251));
        reference(&mut w, "cs:fillRef", u8::from(index), point);
        reference(&mut w, "cs:effectRef", 0, false);
        w.open("cs:fontRef", A::new().a("idx", "minor"));
        match role {
            "categoryAxis" | "valueAxis" | "axisTitle" | "seriesAxis" | "legend" | "title"
            | "trendlineLabel" | "dataTable" => theme(&mut w, "tx1", 65),
            "dataLabel" => theme(&mut w, "tx1", if emph { 50 } else { 75 }),
            "dataLabelCallout" => theme(&mut w, "dk1", 65),
            "downBar" | "upBar" if design.style != 251 => theme(&mut w, "dk1", 100),
            _ => theme(&mut w, if emph { "dk1" } else { "tx1" }, 100),
        }
        w.close("cs:fontRef");
        shape(&mut w, role, design.style);
        text(&mut w, role, design);
        w.close(&tag);
    }
    w.close("cs:chartStyle");
    w.finish()
}

fn text(w: &mut W, role: &str, design: ModernChartStyle) {
    let emph = design.style == 202;
    let size = match role {
        "title" => design.title_size(),
        "axisTitle" if !emph => design.size(10),
        "chartArea" if matches!(design.style, 201 | 227) => design.size(10),
        "categoryAxis" | "dataLabel" | "trendlineLabel" if emph => design.size(8),
        "dataLabel" | "categoryAxis" | "chartArea" | "trendlineLabel" | "seriesAxis"
        | "axisTitle" | "legend" | "dataTable" | "valueAxis" | "dataLabelCallout" => design.size(9),
        _ => return,
    };
    let mut props = A::new().a("sz", size).a("kern", 1200);
    if role == "title" {
        props = props
            .b("b", Some(emph))
            .a("spc", if emph { 120 } else { 0 })
            .a("baseline", 0);
    }
    if emph {
        props = match role {
            "title" => props.a("cap", "all").a("normalizeH", 0),
            "axisTitle" => props.a("cap", "all"),
            "categoryAxis" => props
                .a("cap", "all")
                .a("spc", 120)
                .a("normalizeH", 0)
                .a("baseline", 0),
            "dataLabel" => props
                .a("b", 0)
                .a("i", 0)
                .a("u", "none")
                .a("strike", "noStrike")
                .a("baseline", 0),
            _ => props,
        };
    }
    w.empty("cs:defRPr", props);
    let vertical = role == "dataLabel" && emph;
    if role == "dataLabelCallout" || vertical {
        let pad = if vertical { 19050 } else { 18288 };
        w.open(
            "cs:bodyPr",
            A::new()
                .a("rot", if vertical { -5400000 } else { 0 })
                .a("spcFirstLastPara", 1)
                .a("vertOverflow", "clip")
                .a("horzOverflow", "clip")
                .a("vert", "horz")
                .a("wrap", "square")
                .a("lIns", pad * 2)
                .a("rIns", pad * 2)
                .a("tIns", pad)
                .a("bIns", pad)
                .a("anchor", "ctr")
                .a("anchorCtr", 1),
        );
        w.empty0("a:spAutoFit");
        w.close("cs:bodyPr");
    }
}

#[derive(Clone, Copy)]
enum Pen {
    Flat,
    Round,
    Plain,
    Join,
    Dash(&'static str),
}

fn stroke(w: &mut W, width: u32, role: &str, strength: u32, pen: Pen) {
    let mut attrs = A::new().o("w", (width > 0).then_some(width));
    attrs = match pen {
        Pen::Flat => attrs.a("cap", "flat").a("cmpd", "sng").a("algn", "ctr"),
        Pen::Round | Pen::Dash(_) => attrs.a("cap", "rnd"),
        _ => attrs,
    };
    w.open("a:ln", attrs);
    fill(w, role, strength);
    match pen {
        Pen::Plain => (),
        Pen::Dash(dash) => w.val("a:prstDash", dash),
        _ => w.empty0("a:round"),
    }
    w.close("a:ln");
}

fn shape(w: &mut W, role: &str, style: u32) {
    use Pen::*;
    let emph = style == 202;
    let pie = style == 251;
    let mut shape = W::frag();
    let s = &mut shape;
    match role {
        "chartArea" => {
            fill(s, if emph { "lt1" } else { "bg1" }, 100);
            stroke(s, 9525, "tx1", 15, Flat);
        }
        "dataLabelCallout" => {
            fill(s, "lt1", 100);
            stroke(s, 0, "dk1", 25, Plain);
        }
        "dataPoint" | "dataPoint3D" if pie => {
            stroke(
                s,
                if role == "dataPoint" { 19050 } else { 25400 },
                "lt1",
                100,
                Plain,
            );
        }
        "dataPoint" | "dataPoint3D" if emph || style == 227 => fill(s, "phClr", 100),
        "dataPointLine" => stroke(s, if emph { 22225 } else { 28575 }, "phClr", 100, Round),
        "dataPointWireframe" => stroke(s, 9525, "phClr", 100, Round),
        "dataPointMarker" => {
            if emph || style == 227 {
                fill(s, "phClr", 100);
            }
            stroke(s, 9525, "phClr", 100, if emph { Join } else { Plain });
        }
        "categoryAxis" | "gridlineMajor" => stroke(s, 9525, "tx1", 15, Flat),
        "valueAxis" if emph => stroke(s, 9525, "dk1", 15, Flat),
        "seriesAxis" if emph => stroke(s, 9525, "tx1", 15, Flat),
        "dataTable" => {
            if !emph {
                s.empty0("a:noFill");
            }
            stroke(s, 9525, "tx1", 15, if emph { Plain } else { Flat });
        }
        "downBar" => {
            fill(s, "dk1", if emph || pie { 75 } else { 65 });
            stroke(
                s,
                9525,
                "tx1",
                if emph { 15 } else { 65 },
                if pie { Flat } else { Plain },
            );
        }
        "upBar" => {
            fill(s, "lt1", 100);
            stroke(
                s,
                9525,
                "tx1",
                if emph || pie { 65 } else { 15 },
                if pie { Flat } else { Plain },
            );
        }
        "gridlineMinor" => stroke(
            s,
            if emph { 0 } else { 9525 },
            "tx1",
            5,
            if emph { Plain } else { Flat },
        ),
        "hiLoLine" => stroke(
            s,
            9525,
            "tx1",
            if emph || pie { 50 } else { 75 },
            if emph { Plain } else { Flat },
        ),
        "dropLine" | "leaderLine" => stroke(s, 9525, "tx1", 35, if emph { Plain } else { Flat }),
        "seriesLine" => stroke(s, 9525, "tx1", 35, if emph { Join } else { Flat }),
        "errorBar" => stroke(s, 9525, "tx1", 65, if emph { Join } else { Flat }),
        "floor" | "wall" if !emph => {
            s.empty0("a:noFill");
            s.open0("a:ln");
            s.empty0("a:noFill");
            s.close("a:ln");
        }
        "trendline" => stroke(
            s,
            19050,
            "phClr",
            100,
            Dash(if emph { "sysDash" } else { "sysDot" }),
        ),
        _ => return,
    }
    w.open0("cs:spPr");
    w.raw(&shape.s);
    w.close("cs:spPr");
}
