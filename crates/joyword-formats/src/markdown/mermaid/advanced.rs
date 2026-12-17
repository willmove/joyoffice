//! Adapted from Markion's MIT-licensed diagram renderer. See NOTICE-Markion.txt.
//! Split strict parsing from layout to reject oversized graphs before routing.
use super::{MAX_EDGES, MAX_NODES, clean_label, xml};
use mermaid_rs_renderer::{self as mmd, Theme};

const GRID_ROUTING_STEP_LIMIT: usize = 16_000;

pub(super) fn svg(source: &str) -> Option<String> {
    let mut source = source.trim();
    let mut title = None;
    if let Some(rest) = source.strip_prefix("---\n") {
        let (header, body) = rest.split_once("\n---\n")?;
        title = header
            .lines()
            .find_map(|line| line.strip_prefix("title:"))
            .map(clean_label);
        source = body;
    }
    // Only diagram syntax enters the renderer. Ignore scripts, link bindings,
    // JSON init directives, external icons and user-supplied engine settings.
    let mut lines = Vec::new();
    for line in source.lines() {
        let s = line.trim();
        if s.is_empty() || s.starts_with("%%") || s.starts_with("click ") {
            continue;
        }
        if lines.len() >= 512
            || line.len() > 4096
            || line.contains("%%{")
            || line.contains("url(")
            || line.contains("href=")
            || line.contains("@{ img")
        {
            return None;
        }
        lines.push(line);
    }
    let kind = lines
        .first()?
        .split([' ', '\t', ';'])
        .find(|s| !s.is_empty())?
        .to_ascii_lowercase();
    let flow = matches!(kind.as_str(), "flowchart" | "graph");
    if !matches!(
        kind.as_str(),
        "flowchart"
            | "graph"
            | "sequencediagram"
            | "classdiagram"
            | "statediagram"
            | "statediagram-v2"
            | "erdiagram"
            | "pie"
            | "mindmap"
            | "timeline"
            | "journey"
            | "gantt"
            | "gitgraph"
            | "quadrantchart"
            | "xychart-beta"
            | "xychart"
            | "sankey-beta"
            | "sankey"
            | "requirementdiagram"
            | "c4context"
            | "c4container"
            | "c4component"
            | "c4dynamic"
            | "c4deployment"
            | "architecture-beta"
            | "block-beta"
            | "block"
            | "packet-beta"
            | "packet"
            | "kanban"
            | "radar-beta"
            | "treemap-beta"
            | "zenuml"
    ) {
        return None;
    }
    let source = lines.join("\n");
    // Avoid exponential fan-out and enormous grid/span allocations in a single
    // statement. Plain flowcharts also have JoyWord's lightweight local layout.
    if source.len() > 64 << 10
        || source.matches(';').count() > 512
        || source.matches("subgraph").count() > 32
        || source.matches('&').count() > 128
        || source.matches('{').count() > 256
        || source.matches("--").count() > MAX_EDGES
        || (flow
            && lines.iter().any(|line| {
                let line = line.trim_end_matches([' ', ';']);
                line.ends_with("->")
                    || line.ends_with("=>")
                    || line.ends_with('[')
                    || line
                        .rfind('[')
                        .is_some_and(|idx| !line[idx..].contains(']'))
            }))
    {
        return None;
    }
    if matches!(
        kind.as_str(),
        "packet" | "packet-beta" | "block" | "block-beta"
    ) && source
        .split(|c: char| !c.is_ascii_digit())
        .any(|s| s.len() > 4)
    {
        return None;
    }
    let mut graph = mmd::parse_mermaid_strict(&source).ok()?.graph;
    graph.node_links.clear();
    if graph.nodes.len() > MAX_NODES
        || graph.edges.len() > MAX_EDGES
        || graph.subgraphs.len() > 32
        || graph.sequence_participants.len() > 64
        || graph.gantt_tasks.len() > MAX_NODES
        || (flow && graph.nodes.is_empty())
    {
        return None;
    }
    let mut config = mmd::LayoutConfig::default();
    config.flowchart.routing.max_steps = GRID_ROUTING_STEP_LIMIT;
    // Requirement labels are placed at an SVG text baseline, not a top edge.
    config.requirement.label_padding_y = 18.;
    let mut theme = Theme::mermaid_default();
    theme.font_family =
        "Microsoft YaHei, PingFang SC, Noto Sans CJK SC, DejaVu Sans, sans-serif".into();
    if flow {
        config.node_padding_x = 15.;
        config.node_padding_y = 10.;
        config.rank_spacing = 36.;
        config.node_spacing = 34.;
        theme.font_size = 18.;
        theme.edge_label_background = "#ffffff".into();
    }
    let mut layout = mmd::compute_layout(&graph, &theme, &config);
    position_frames(&graph, &mut layout, theme.font_size);
    if matches!(layout.diagram, mmd::layout::DiagramData::Error(_)) {
        return None;
    }
    let size = mmd::measure_svg_dimensions(&layout, &config, None);
    let (w, h) = (size.width, size.height);
    if !(1.0..=16384.0).contains(&w) || !(1.0..=16384.0).contains(&h) {
        return None;
    }
    let raw = mmd::render::render_svg_with_dimensions(&layout, &theme, &config, Some((w, h)));
    let svg = sanitize(&raw)?;
    // Reserve a paper margin to keep arrowheads and outer strokes intact.
    let mut width = w + 16.;
    let mut y = 8.;
    let mut heading = String::new();
    if let Some(title) = title.filter(|s| !s.is_empty()) {
        width = width.max(super::label_width(&title) * 1.5 + 30.);
        heading = format!(
            r##"<text x="{}" y="23" font-size="18" font-family="sans-serif" text-anchor="middle" fill="#17233b">{}</text>"##,
            width / 2.,
            xml(&title)
        );
        y += 32.;
    }
    Some(format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{}">{heading}<g transform="translate({} {y})">{svg}</g></svg>"#,
        h + y + 8.,
        (width - w) / 2.
    ))
}

/// An over-note belongs to the gap before its next message. The backend
/// includes that gap in both adjacent frames, which can put a nested alt
/// label on top of the enclosing loop. Anchor frame headers to messages.
fn position_frames(graph: &mmd::ir::Graph, layout: &mut mmd::Layout, font: f32) {
    let mmd::layout::DiagramData::Sequence(seq) = &mut layout.diagram else {
        return;
    };
    let mut spans: Vec<_> = graph
        .sequence_frames
        .iter()
        .filter(|f| f.start_idx < f.end_idx && f.start_idx < layout.edges.len())
        .collect();
    spans.sort_by_key(|f| (f.start_idx, std::cmp::Reverse(f.end_idx)));
    if seq.frames.len() != spans.len() {
        return;
    }
    for (i, (span, frame)) in spans.iter().zip(&mut seq.frames).enumerate() {
        let Some(&(_, message_y)) = layout.edges[span.start_idx].points.first() else {
            continue;
        };
        let before = spans[i + 1..]
            .iter()
            .take_while(|s| s.start_idx == span.start_idx)
            .count();
        let inside = spans[..i]
            .iter()
            .filter(|s| s.end_idx >= span.end_idx)
            .count();
        let y = (message_y - font * 3.9 - before as f32 * (frame.label_box.3 + 8.)).max(0.);
        let shift = y - frame.y;
        if shift > 0. || before > 0 {
            // Leave the divider labels and the bottom edge at their original messages.
            for section in &mut frame.section_labels {
                if section.y < frame.y + frame.label_box.3 + 4. {
                    section.y += shift;
                }
            }
            frame.y = y;
            frame.height -= shift;
            frame.label_box.1 += shift;
            frame.label.y += shift;
        }
        if inside == 0
            && spans[i + 1..]
                .iter()
                .any(|child| child.end_idx <= span.end_idx)
        {
            let pad = 8_f32
                .min(frame.x.max(0.))
                .min((layout.width - frame.x - frame.width).max(0.));
            frame.x -= pad;
            frame.width += 2. * pad;
            frame.label_box.0 -= pad;
            frame.label.x -= pad;
            frame.height += 6.;
        }
    }
}

fn sanitize(raw: &str) -> Option<String> {
    if raw.len() > 4 << 20 {
        return None;
    }
    let mut out = Vec::new();
    svg_hush::Filter::new()
        .filter(std::io::Cursor::new(raw.as_bytes()), &mut out)
        .ok()?;
    let svg = String::from_utf8(out).ok()?;
    // svg-hush may emit an XML declaration. Only embed the actual SVG root.
    let svg = svg.get(svg.find("<svg")?..)?;
    if !svg.contains("</svg>")
        || [
            "<a ",
            "<a>",
            "<script",
            "<image",
            "<foreignObject",
            "<animate",
            "<set ",
            "<set>",
        ]
        .iter()
        .any(|tag| svg.contains(tag))
    {
        return None;
    }
    Some(svg.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_diagrams_keep_lanes_styles_and_control_frames() {
        for (input, labels) in [
            (
                "flowchart LR\nsubgraph Input[采集]\nA[接收] --> B[校验]\nend\nB --> C[保存]\nclassDef done fill:#efffff\nclass C done",
                ["采集", "校验", "保存"],
            ),
            (
                "sequenceDiagram\nparticipant A as 用户\nparticipant B as 服务\nloop 每次\nA->>B: 打开\nNote over B: 检查\nalt 成功\nB-->>A: 完成\nelse 失败\nB-->>A: 错误\nend\nend",
                ["检查", "完成", "失败"],
            ),
            (
                "classDiagram\nclass Order {\n  +String id\n  +submit()\n}\nOrder --> User",
                ["Order", "submit", "User"],
            ),
        ] {
            let out = svg(input).unwrap_or_else(|| panic!("{input}"));
            for label in labels {
                assert!(out.contains(label), "{label} missing from {input}");
            }
        }
    }
    #[test]
    fn nested_frame_header_clears_previous_note_and_loop() {
        let input = "sequenceDiagram\nloop Sampling\nA->>B: read\nNote over B: update\nalt high\nB->>C: alert\nelse ok\nB-->>A: next\nend\nend";
        let graph = mmd::parse_mermaid_strict(input).unwrap().graph;
        let theme = Theme::mermaid_default();
        let mut layout = mmd::compute_layout(&graph, &theme, &mmd::LayoutConfig::default());
        position_frames(&graph, &mut layout, theme.font_size);
        let mmd::layout::DiagramData::Sequence(seq) = layout.diagram else {
            panic!("expected sequence");
        };
        assert!(seq.frames[1].y > seq.frames[0].y + seq.frames[0].label_box.3);
        assert!(seq.frames[1].y >= seq.notes[0].y + seq.notes[0].height);
    }

    #[test]
    fn disallow_active_content_and_large_graphs() {
        let svg_data = svg("flowchart LR\nA --> B\nclick A \"https://example.invalid/\"").unwrap();
        assert!(!svg_data.contains("example.invalid"));
        assert!(svg("flowchart LR\nsubgraph Foo\nA --> B").is_none());
        assert!(svg("flowchart LR\nA -->").is_none());
        assert!(svg(&format!("flowchart LR\n{}", "A --> B\n".repeat(600))).is_none());
        assert!(svg("pie\n\"X\" : 1\n\"Y\" : 2").is_some());
    }
}
