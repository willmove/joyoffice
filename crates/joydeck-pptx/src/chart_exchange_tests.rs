use std::sync::Arc;

use joydeck_model::chart::{Chart, ChartType, Series};
use joydeck_model::{Presentation, Shape, ShapeId, ShapeKind, Xfrm, defaults};

use crate::chart_style_parts::{PALETTE_REL, STYLE_REL};
use crate::opc::{Package, Rel};
use crate::xml::{Doc, El};

fn chart_document(chart: Chart) -> Presentation {
    let mut document = defaults::blank_presentation(defaults::WIDE, Default::default(), true);
    let id = document.alloc_id().expect("shape id");
    Arc::make_mut(&mut document.slides[0]).shapes = vec![Shape {
        id: ShapeId(id),
        kind: ShapeKind::Chart(Box::new(chart)),
        xfrm: Some(Xfrm::new(24.0, 24.0, 640.0, 360.0)),
        ..Default::default()
    }];
    document
}

fn only_chart(document: &mut Presentation) -> &mut Chart {
    let ShapeKind::Chart(chart) = &mut Arc::make_mut(&mut document.slides[0]).shapes[0].kind else {
        panic!("chart missing");
    };
    chart
}

fn resolve(archive: &Package, owner: &str, kind: &str) -> Rel {
    archive
        .rels(owner)
        .items
        .into_iter()
        .find(|edge| edge.ty == kind || edge.kind == kind)
        .expect("relationship target")
}

fn sheet(archive: &Package, owner: &str) -> Doc {
    let workbook = resolve(archive, owner, "package");
    let bytes = archive.get(&workbook.target).expect("embedded workbook");
    let zip = joyoffice_opc::ZipArchive::new(bytes, &Default::default()).expect("workbook ZIP");
    let index = zip
        .entries()
        .iter()
        .position(|file| file.name == "xl/worksheets/sheet1.xml")
        .expect("worksheet entry");
    crate::xml::parse(&zip.read(index).expect("worksheet bytes")).expect("worksheet XML")
}

#[test]
fn quick_layout_preserves_workbook_and_accepts_a_combined_style_and_value_edit()
-> Result<(), Box<dyn std::error::Error>> {
    for kind in [ChartType::Column, ChartType::Line, ChartType::Pie] {
        let source = crate::export(&chart_document(Chart::sample(kind)))?;
        let base = crate::import(&source)?;
        let slide = &base.slides[0];
        let bindings = [crate::SlideBinding {
            slide: slide.id,
            source: slide.id,
            shapes: slide.shapes.iter().map(|s| (s.id, s.id)).collect(),
        }];
        let mut changed = base.clone();
        let chart = only_chart(&mut changed);
        let workbook = chart
            .kept
            .parts
            .iter()
            .find(|p| p.name.ends_with(".xlsx"))
            .ok_or("workbook")?
            .bytes
            .clone();
        let expected = if kind == ChartType::Pie { 1 } else { 5 };
        chart.legend = None;
        if kind == ChartType::Pie {
            chart.category_labels = true;
            chart.data_label_percent = true;
        } else {
            chart.data_table = true;
            chart.axis_titles.1 = Some("销售额".into());
        }
        let current = |chart: &Chart| {
            chart
                .quick_layouts()
                .find(|l| l.matches(chart))
                .map(|l| l.number)
        };
        assert_eq!(current(chart), Some(expected));
        let xml = crate::write::chart::retained(chart).ok_or("retain layout")?;
        let read = crate::read::chart::read_chart_xml(&xml).ok_or("retained chart")?;
        assert_eq!(current(&read), Some(expected));
        let output = crate::export_preserving(&source, &base, &changed, &bindings)?;
        let mut reopened = crate::import(&output)?;
        let imported = only_chart(&mut reopened);
        assert_eq!(current(imported), Some(expected));
        assert!(
            imported
                .kept
                .parts
                .iter()
                .any(|part| part.bytes == workbook)
        );
        let chart = only_chart(&mut changed);
        chart.series[0].values[0] = Some(71.);
        chart.style = 42;
        chart.title = Some("季度对比".into());
        let output = crate::export_preserving(&source, &base, &changed, &bindings)?;
        let mut reopened = crate::import(&output)?;
        let imported = only_chart(&mut reopened);
        assert_eq!(current(imported), Some(expected));
        assert_eq!(imported.series[0].values[0], Some(71.));
        assert_eq!(imported.title.as_deref(), Some("季度对比"));
        assert_eq!(imported.style, 42);
    }
    Ok(())
}

#[test]
fn matching_ids_do_not_authorize_custom_or_ambiguous_styles()
-> Result<(), Box<dyn std::error::Error>> {
    use joydeck_model::chart::{ChartDesign, ModernChartStyle};
    let mut chart = Chart::sample(ChartType::Column);
    let design = ModernChartStyle {
        style: 201,
        color: 13,
        compact: false,
    };
    chart.design = ChartDesign::Modern(design);
    let mut doc = crate::import(&crate::export(&chart_document(chart))?)?;
    let chart = only_chart(&mut doc);
    let role = chart
        .kept
        .parts
        .iter_mut()
        .find(|p| p.content_type.ends_with("chartstyle+xml"))
        .ok_or("style")?;
    role.bytes = std::str::from_utf8(&role.bytes)?
        .replace("1197", "1195")
        .replace("1862", "1860")
        .into_bytes();
    assert_eq!(crate::modern_chart::recognized(chart), Some(design));
    let mut duplicate = chart.clone();
    let link = duplicate
        .kept
        .rels
        .iter()
        .find(|e| e.rel_type == STYLE_REL)
        .ok_or("relationship")?
        .clone();
    duplicate.kept.rels.push(link);
    assert!(crate::modern_chart::recognized(&duplicate).is_none());
    let palette = chart
        .kept
        .parts
        .iter_mut()
        .find(|p| p.content_type.ends_with("chartcolorstyle+xml"))
        .ok_or("palette")?;
    palette.bytes = std::str::from_utf8(&palette.bytes)?
        .replace("accent6", "accent3")
        .into_bytes();
    assert!(crate::modern_chart::recognized(chart).is_none());
    assert!(crate::modern_chart::Change::new(chart).is_err());
    Ok(())
}

#[test]
fn modern_layout_materializes_new_roles_when_reopened() -> Result<(), Box<dyn std::error::Error>> {
    use joydeck_model::chart::{ChartDesign, ModernChartStyle};
    let design = ChartDesign::Modern(ModernChartStyle {
        style: 202,
        color: 13,
        compact: false,
    });
    let mut seed = Chart::sample(ChartType::Column);
    seed.design = design;
    let source = crate::export(&chart_document(seed))?;
    let base = crate::import(&source)?;
    let slide = &base.slides[0];
    let bindings = [crate::SlideBinding {
        slide: slide.id,
        source: slide.id,
        shapes: slide.shapes.iter().map(|s| (s.id, s.id)).collect(),
    }];
    for n in [2, 5, 7] {
        let mut edited = base.clone();
        let chart = only_chart(&mut edited);
        assert_eq!(chart.design, design);
        let layout = chart
            .quick_layouts()
            .find(|l| l.number == n)
            .ok_or("missing layout")?;
        chart.title = layout.title.then(|| "收入".to_owned());
        chart.legend = layout.legend.map(str::to_owned);
        chart.data_labels = layout.values;
        chart.axis_titles = (
            layout.axis_titles.0.then(|| "日期".into()),
            layout.axis_titles.1.then(|| "销售额".into()),
        );
        chart.gridlines = layout.gridlines;
        chart.minor_gridlines = layout.minor_gridlines;
        chart.data_table = layout.data_table;
        chart.y_hidden = layout.hide_value_axis;
        assert!(layout.matches(chart));
        for bytes in [
            crate::export(&edited)?,
            crate::export_preserving(&source, &base, &edited, &bindings)?,
        ] {
            let mut reopened = crate::import(&bytes)?;
            let chart = only_chart(&mut reopened);
            assert_eq!(chart.design, design);
            assert!(layout.matches(chart));
            let tree = crate::xml::parse(chart.raw.as_deref().ok_or("missing chart")?.as_bytes())?;
            let plot = tree
                .root
                .path(&["chart", "plotArea"])
                .ok_or("missing plot")?;
            if n == 2 {
                let labels = plot.path(&["barChart", "dLbls"]).ok_or("missing labels")?;
                let body = labels
                    .path(&["txPr", "bodyPr"])
                    .ok_or("missing label properties")?;
                assert_eq!(body.attr("rot"), Some("-5400000"));
                assert_eq!(body.children_named("spAutoFit").count(), 1);
                assert!(labels.child("spPr").is_some());
            } else {
                let title = plot.path(&["valAx", "title"]).ok_or("axis title")?;
                assert!(title.child("spPr").is_some());
                assert_eq!(
                    title.find("defRPr").and_then(|e| e.attr("cap")),
                    Some("all")
                );
                if n == 5 {
                    assert!(
                        plot.path(&["dTable", "txPr", "p", "pPr", "defRPr"])
                            .is_some()
                    );
                } else {
                    assert!(plot.path(&["valAx", "minorGridlines", "spPr"]).is_some());
                }
            }
        }
    }
    Ok(())
}

#[test]
fn modern_chart_parts_render_all_roles_and_survive_relocation()
-> Result<(), Box<dyn std::error::Error>> {
    use joydeck_model::chart::{ChartDesign, ModernChartStyle};
    let custom = joydeck_model::Fill::solid(joydeck_model::ColorRef::rgb(
        joydeck_model::Rgba::rgb(22, 43, 120),
    ));
    for kind in [ChartType::Column, ChartType::Line, ChartType::Pie] {
        for &style in ModernChartStyle::styles(kind) {
            for color in ModernChartStyle::PALETTES {
                let mut source = Chart::sample(kind);
                source.title = Some("Revenue".into());
                let design = ModernChartStyle {
                    style,
                    color,
                    compact: false,
                };
                source.design = ChartDesign::Modern(design);
                if kind == ChartType::Column {
                    source.series[1].fill = Some(custom.clone());
                }
                let bytes = crate::export(&chart_document(source.clone()))?;
                let pkg = Package::open(&bytes)?;
                let owner = "ppt/charts/chart1.xml";
                let original = pkg.xml(owner).ok_or("chart")?.root;
                let pr = original
                    .path(&["chart", "title", "tx", "rich", "p", "pPr", "defRPr"])
                    .ok_or("title defaults")?;
                assert_eq!(pr.u32("sz"), Some(design.title_size()));
                assert_eq!(
                    pr.child("latin").and_then(|e| e.attr("typeface")),
                    Some("+mn-lt")
                );
                let style_path = resolve(&pkg, owner, STYLE_REL).target;
                let style_xml = pkg.xml(&style_path).ok_or("style")?.root;
                assert_eq!(style_xml.u32("id"), Some(style));
                assert_eq!(style_xml.elements().count(), 31);
                assert_eq!(
                    style_xml
                        .path(&["dataPoint", "fillRef", "styleClr"])
                        .and_then(|e| e.attr("val")),
                    Some("auto")
                );
                let color_path = resolve(&pkg, owner, PALETTE_REL).target;
                let palette = pkg.xml(&color_path).ok_or("palette")?.root;
                assert_eq!(palette.u32("id"), Some(color));
                assert_eq!(palette.children_named("variation").count(), 9);
                assert_eq!(
                    palette.child("schemeClr").and_then(|e| e.attr("val")),
                    Some(if color == 13 { "accent6" } else { "accent1" })
                );
                let mut reopened = crate::import(&bytes)?;
                let chart = only_chart(&mut reopened);
                assert_eq!(chart.design, source.design);
                assert_eq!(chart.series[0].values, source.series[0].values);
                assert!(chart.series[0].point_fills.is_empty());
                if kind == ChartType::Column {
                    assert_eq!(chart.series[1].fill.as_ref(), Some(&custom));
                }
                let mut relocated = crate::import(&crate::export(&reopened)?)?;
                let after = only_chart(&mut relocated);
                assert_eq!(after.design, source.design);
                assert_eq!(after.series[0].values, source.series[0].values);
                assert_eq!(
                    after
                        .kept
                        .rels
                        .iter()
                        .filter(|r| r.rel_type == STYLE_REL || r.rel_type == PALETTE_REL)
                        .count(),
                    2
                );
            }
        }
    }
    Ok(())
}

#[test]
fn quick_layout_keeps_foreign_markup_and_refuses_per_point_overrides()
-> Result<(), Box<dyn std::error::Error>> {
    let base = Chart::sample(ChartType::Column);
    let xml = String::from_utf8(crate::write::chart::build(&base, None))?;
    let extension =
        r#"<c:extLst><c:ext uri="urn:future"><z:x xmlns:z="urn:test"/></c:ext></c:extLst>"#;
    let xml = xml.replace("</c:chart>", &format!("{extension}</c:chart>"));
    let mut root = crate::xml::parse(xml.as_bytes())?.root;
    let mut model = base;
    model.legend = Some("t".into());
    model.data_labels = true;
    model.y_hidden = true;
    model.gridlines = false;
    crate::chart_layout::patch(&mut root, &model)?;
    assert!(root.to_xml().contains(extension));
    let custom = root
        .to_xml()
        .replace("<c:dLbls>", r#"<c:dLbls><c:dLbl><c:idx val="0"/></c:dLbl>"#);
    let read = crate::read::chart::read_chart_xml(custom.as_bytes()).ok_or("custom chart")?;
    assert_eq!(read.quick_layouts().count(), 0);
    let mut custom = crate::xml::parse(custom.as_bytes())?.root;
    assert!(crate::chart_layout::patch(&mut custom, &model).is_err());
    let hidden = xml.replace("</c:legend>", &format!("{extension}</c:legend>"));
    let mut hidden = crate::xml::parse(hidden.as_bytes())?.root;
    model.legend = None;
    assert!(crate::chart_layout::patch(&mut hidden, &model).is_err());
    Ok(())
}

#[test]
fn classic_styles_use_paired_office_values_and_preserve_data()
-> Result<(), Box<dyn std::error::Error>> {
    let mut source = Chart::sample(ChartType::Column);
    for style in 1..=48 {
        source.style = style;
        let xml = crate::write::chart::build(&source, None);
        let node = crate::xml::parse(&xml)?.root;
        let pair = node.child("AlternateContent").ok_or("paired style")?;
        let value = |key| pair.path(&[key, "style"]).and_then(|e| e.u32("val"));
        assert_eq!(value("Choice"), Some(style + 100));
        assert_eq!(value("Fallback"), Some(style));
        let back = crate::read::chart::read_chart_xml(&xml).ok_or("chart")?;
        assert_eq!(back.style, style);
        assert_eq!(back.series[0].values, source.series[0].values);
    }

    let bytes = crate::export(&chart_document(source))?;
    let mut ingested = crate::import(&bytes)?;
    let chart = only_chart(&mut ingested);
    let workbook = chart
        .kept
        .parts
        .iter()
        .find(|p| p.name.ends_with(".xlsx"))
        .ok_or("workbook")?
        .bytes
        .clone();
    chart.style = 3;
    let retained = crate::write::chart::retained(chart).ok_or("style-only edit keeps the chart")?;
    assert_eq!(
        crate::read::chart::read_chart_xml(&retained)
            .ok_or("styled chart")?
            .style,
        3
    );
    let output = crate::export(&ingested)?;
    let mut reopening = crate::import(&output)?;
    let back = only_chart(&mut reopening);
    assert_eq!(back.style, 3);
    assert!(back.kept.parts.iter().any(|p| p.bytes == workbook));
    Ok(())
}

#[test]
fn classic_style_edits_preserve_aliases_and_reject_ambiguous_markup()
-> Result<(), Box<dyn std::error::Error>> {
    let xml = format!(
        r#"<z:chartSpace xmlns:z="{}"><z:style val="2" xmlns:u="urn:unknown" u:note="keep"/><z:chart/></z:chartSpace>"#,
        crate::opc::NS_C
    );
    let mut root = crate::xml::parse(xml.as_bytes())?.root;
    crate::chart_style::patch(&mut root, 42)?;
    let pair = root.child("AlternateContent").ok_or("pair")?;
    let fallback = pair.path(&["Fallback", "style"]).ok_or("fallback")?;
    assert_eq!(fallback.attr("u:note"), Some("keep"));
    assert_eq!(fallback.u32("val"), Some(42));
    let mut duplicate = root.clone();
    duplicate.children.push(crate::xml::Node::El(pair.clone()));
    assert!(crate::chart_style::patch(&mut duplicate, 3).is_err());
    let mut future = crate::xml::parse(
        root.to_xml()
            .replace("2007/8/2/chart", "2028/future")
            .as_bytes(),
    )?
    .root;
    assert!(crate::chart_style::patch(&mut future, 3).is_err());
    Ok(())
}

#[test]
fn wps_automatic_chart_text_changes_with_the_background_only()
-> Result<(), Box<dyn std::error::Error>> {
    let base = Chart::sample(ChartType::Column);
    let xml = String::from_utf8(crate::write::chart::build(&base, None))?;
    let wps = r#"<c:extLst><c:ext uri="{0b15fc19-7d7d-44ad-8c2d-2c3a37ce22c3}"><chartProps xmlns="https://web.wps.cn/et/2018/main" chartId="test"/></c:ext></c:extLst>"#;
    let auto = r#"<a:pPr><a:defRPr><a:solidFill><a:schemeClr val="tx1"/></a:solidFill></a:defRPr></a:pPr>"#;
    let run = r#"<a:rPr><a:solidFill><a:schemeClr val="tx1"/></a:solidFill></a:rPr>"#;
    let custom = r#"<a:schemeClr val="tx1"><a:tint val="90000"/></a:schemeClr>"#;
    let xml = xml.replace("</c:chart>", &format!("{wps}</c:chart>"))
        .replace("<a:p><a:r>", &format!("<a:p>{auto}<a:r>{run}"))
        .replace("</c:valAx>", &format!("<c:txPr><a:p>{auto}</a:p></c:txPr></c:valAx>"))
        .replace("</c:catAx>", &format!("<c:txPr><a:p><a:pPr><a:defRPr><a:solidFill>{custom}</a:solidFill></a:defRPr></a:pPr></a:p></c:txPr></c:catAx>"));
    let imported = crate::read::chart::read_chart_xml(xml.as_bytes()).ok_or("WPS chart")?;
    assert_eq!(imported.text_color, None);
    let mut root = crate::xml::parse(xml.as_bytes())?.root;
    crate::chart_style::patch(&mut root, 42)?;
    let output = root.to_xml();
    assert_eq!(output.matches(r#"<a:schemeClr val="lt1"/>"#).count(), 2);
    assert!(output.contains(run));
    assert!(output.contains(custom));
    assert!(output.contains(wps));
    let reopened = crate::read::chart::read_chart_xml(output.as_bytes()).ok_or("styled chart")?;
    assert_eq!(reopened.text_color, None);
    assert_eq!(reopened.style, 42);
    crate::chart_style::patch(&mut root, 3)?;
    assert_eq!(root.to_xml().matches(auto).count(), 2);
    Ok(())
}

#[test]
fn preserving_extended_value_keeps_chart_sidecars_and_workbook_ranges()
-> Result<(), crate::PptxError> {
    let mut chart = Chart::sample(ChartType::Treemap);
    chart.series[0].values[0] = Some(7.0);
    let source = crate::export(&chart_document(chart))?;
    let base = crate::import(&source)?;
    let slide = &base.slides[0];
    let bindings = [crate::SlideBinding {
        slide: slide.id,
        source: slide.id,
        shapes: slide
            .shapes
            .iter()
            .map(|shape| (shape.id, shape.id))
            .collect(),
    }];
    let mut changed = base.clone();
    only_chart(&mut changed).series[0].values[0] = Some(31.0);
    let output = crate::export_preserving(&source, &base, &changed, &bindings)?;
    let archive = Package::open(&output)?;
    let original = Package::open(&source)?;
    let owner = "ppt/slides/slide1.xml";
    let original_chart = resolve(&original, owner, "chartEx");
    let rewritten = archive
        .rels(owner)
        .all_of("chartEx")
        .map(|edge| edge.target.clone())
        .find(|target| *target != original_chart.target);
    assert!(rewritten.is_some());
    if let Some(rewritten) = rewritten {
        assert_eq!(
            archive.get(&original_chart.target),
            original.get(&original_chart.target)
        );
        assert_eq!(
            resolve(&archive, &rewritten, STYLE_REL).target,
            resolve(&original, &original_chart.target, STYLE_REL).target
        );
        let cell = archive.xml(&rewritten).and_then(|doc| {
            let formula = doc.root.find("numDim")?.child("f")?.text();
            let (_, range) = formula.rsplit_once('!')?;
            Some(range.split(':').next()?.replace('$', ""))
        });
        assert!(cell.is_some());
        let workbook = sheet(&archive, &rewritten);
        assert_eq!(
            workbook.root.find("sheetData").and_then(|data| {
                let mut cells = Vec::new();
                data.find_all("c", &mut cells);
                cells
                    .into_iter()
                    .find(|node| node.attr("r") == cell.as_deref())
                    .and_then(|cell| cell.child("v"))
                    .map(El::text)
            }),
            Some("31".into())
        );
    }
    let mut reopened = crate::import(&output)?;
    assert_eq!(only_chart(&mut reopened).series[0].values[0], Some(31.0));
    Ok(())
}

#[test]
fn rebuilt_classic_combo_preserves_series_order_and_secondary_axis() {
    let series = |name: &str, kind, secondary_axis| Series {
        name: name.into(),
        kind: Some(kind),
        secondary_axis,
        values: vec![Some(1.0), None, Some(3.0)],
        ..Series::default()
    };
    let chart = Chart {
        kind: ChartType::Combo,
        categories: vec!["A".into(), "B".into(), "C".into()],
        series: vec![
            series("Primary A", ChartType::Column, false),
            series("Secondary", ChartType::Line, true),
            series("Primary B", ChartType::Column, false),
        ],
        y_min: Some(0.0),
        y_major: Some(1.0),
        y2_min: Some(0.0),
        y2_max: Some(30.0),
        y2_major: Some(5.0),
        y2_format: Some("0.0".into()),
        y2_hidden: true,
        ..Chart::default()
    };
    let written = crate::export(&chart_document(chart.clone())).expect("write PPTX");
    let mut reopened = crate::import(&written).expect("reopen PPTX");
    let result = only_chart(&mut reopened);
    assert_eq!(result.kind, ChartType::Combo);
    assert_eq!(
        result
            .series
            .iter()
            .map(|item| item.name.as_str())
            .collect::<Vec<_>>(),
        ["Primary A", "Secondary", "Primary B"]
    );
    assert_eq!(
        result
            .series
            .iter()
            .map(|item| item.secondary_axis)
            .collect::<Vec<_>>(),
        [false, true, false]
    );
    assert_eq!(result.y_major, chart.y_major);
    assert_eq!(result.y2_min, chart.y2_min);
    assert_eq!(result.y2_max, chart.y2_max);
    assert_eq!(result.y2_major, chart.y2_major);
    assert_eq!(result.y2_format, chart.y2_format);
    assert!(result.y2_hidden);
    assert_eq!(result.series[1].values, chart.series[1].values);
}

#[test]
fn regenerated_bubble_caches_reference_distinct_workbook_columns() {
    let series = |name: &str, x, y, size| Series {
        name: name.into(),
        values: vec![Some(y), Some(y + 1.0)],
        x_values: vec![Some(x), Some(x + 1.0)],
        sizes: vec![Some(size), None],
        ..Series::default()
    };
    let chart = Chart {
        kind: ChartType::Bubble,
        series: vec![
            series("First", 21.0, 10.0, 4.0),
            series("Second", 41.0, 20.0, 8.0),
        ],
        ..Chart::default()
    };
    let pptx = crate::export(&chart_document(chart)).expect("write PPTX with XY data");
    let package = Package::open(&pptx).expect("open ZIP");
    let name = "ppt/charts/chart1.xml";
    let chart = package.xml(name).expect("chart XML");
    let data = sheet(&package, name);
    let cells = data.root.child("sheetData").expect("sheet data");
    let value_at = |address: &str| {
        cells
            .children_named("row")
            .flat_map(|row| row.children_named("c"))
            .find(|cell| cell.attr("r") == Some(address))
            .and_then(|cell| cell.child("v"))
            .map(El::text)
    };
    let plot = chart
        .root
        .path(&["chart", "plotArea", "bubbleChart"])
        .expect("bubble plot");
    let range = |series: &El, field: &str| {
        series
            .path(&[field, "numRef", "f"])
            .expect("workbook reference")
            .text()
    };
    for (series, (columns, values)) in plot.children_named("ser").zip([
        (["C", "B", "D"], ["21", "10", "4"]),
        (["F", "E", "G"], ["41", "20", "8"]),
    ]) {
        for ((field, column), value) in ["xVal", "yVal", "bubbleSize"]
            .into_iter()
            .zip(columns)
            .zip(values)
        {
            assert_eq!(
                range(series, field),
                format!("Sheet1!${column}$2:${column}$3")
            );
            assert_eq!(value_at(&format!("{column}2")).as_deref(), Some(value));
        }
    }
    assert!(value_at("D3").is_none());
    assert!(value_at("G3").is_none());
}

#[test]
fn treemap_style_closure_and_workbook_are_written_together() {
    let mut chart = Chart::sample(ChartType::Treemap);
    chart.series[0].values[1] = None;
    let original = crate::export(&chart_document(chart)).expect("new tree");
    let archive = Package::open(&original).expect("original zip");
    let name = "ppt/charts/chartEx1.xml";
    let style = |package: &Package, ty| {
        let rel = resolve(package, name, ty);
        package.get(&rel.target).expect("style bytes").to_vec()
    };
    let mut model = crate::import(&original).expect("open tree");
    let chart = only_chart(&mut model);
    assert_eq!(chart.series[0].values[1], None);
    chart.series[0].values[0] = Some(95.0);
    let revised = crate::export(&model).expect("edit tree");
    let reloaded = Package::open(&revised).expect("rebuilt package");
    for ty in [STYLE_REL, PALETTE_REL] {
        assert_eq!(style(&archive, ty), style(&reloaded, ty));
    }
    let sheet = sheet(&reloaded, name);
    assert!(sheet.root.find("sheetData").is_some());
    let chart_part = reloaded.xml(name).expect("rebuilt chart");
    let workbook = resolve(&reloaded, name, "package");
    assert_eq!(
        chart_part
            .root
            .path(&["chartData", "externalData"])
            .and_then(|node| node.attr("r:id")),
        Some(workbook.id.as_str())
    );
    let mut reopened = crate::import(&revised).expect("reopen tree");
    assert_eq!(only_chart(&mut reopened).series[0].values[0], Some(95.0));
}

#[test]
fn office_binning_and_pareto_axis_use_value_attributes() {
    let mut model = Chart::sample(ChartType::Histogram);
    model.bin_count = Some(4);
    model.binning = joydeck_model::chart::Binning {
        left_closed: true,
        underflow: Some(joydeck_model::chart::BinCutoff::Number(1.5)),
        overflow: Some(joydeck_model::chart::BinCutoff::Auto),
    };
    let name = "ppt/charts/chartEx1.xml";
    let bytes = crate::export(&chart_document(model.clone())).expect("histogram");
    let package = Package::open(&bytes).expect("histogram package");
    let doc = package.xml(name).expect("histogram chart");
    assert_eq!(
        doc.root.find("binCount").and_then(|node| node.u32("val")),
        Some(4)
    );

    let binning = doc.root.find("binning");
    assert_eq!(
        binning.and_then(|node| node.attr("intervalClosed")),
        Some("l")
    );
    assert_eq!(binning.and_then(|node| node.attr("underflow")), Some("1.5"));
    assert_eq!(binning.and_then(|node| node.attr("overflow")), Some("auto"));
    let mut reopened = crate::import(&bytes).expect("reopen histogram");
    assert_eq!(only_chart(&mut reopened).binning, model.binning);

    model.kind = ChartType::Pareto;
    model.bin_count = None;
    model.bin_size = Some(8.0);
    let bytes = crate::export(&chart_document(model)).expect("Pareto");
    let package = Package::open(&bytes).expect("Pareto package");
    let doc = package.xml(name).expect("Pareto chart");
    assert_eq!(
        doc.root.find("binSize").and_then(|node| node.f64("val")),
        Some(8.0)
    );
    assert_eq!(
        doc.root.find("axisId").and_then(|node| node.u32("val")),
        Some(2)
    );
    let mut reopened = crate::import(&bytes).expect("reopen Pareto");
    assert_eq!(only_chart(&mut reopened).bin_size, Some(8.0));
}
