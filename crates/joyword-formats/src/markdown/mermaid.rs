use std::collections::{BTreeMap, VecDeque};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{Arc, OnceLock};

use super::model::Img;
#[cfg(not(target_arch = "wasm32"))]
use super::model::sized_img;

pub(super) const SOURCE_PREFIX: &str = "joyoffice:mermaid\n";
const MAX_SOURCE: usize = 256 << 10;
const MAX_NODES: usize = 256;
const MAX_EDGES: usize = 512;
const PALETTE: [&str; 10] = [
    "#4f81bd", "#9bbb59", "#8064a2", "#f79646", "#2c99a5", "#c0504d", "#7f9db9", "#b6a29a",
    "#77a033", "#d99694",
];

pub(super) fn source_alt(source: &str) -> String {
    format!("{SOURCE_PREFIX}{source}")
}

pub(super) fn render(source: &str) -> Option<Img> {
    if source.trim().is_empty() || source.len() > MAX_SOURCE {
        return None;
    }
    let first = source
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty() && !line.starts_with("%%"))?;
    let keyword = first.split_whitespace().next().unwrap_or("");
    let canvas = match keyword.to_ascii_lowercase().as_str() {
        "flowchart" | "graph" | "statediagram" | "statediagram-v2" | "classdiagram"
        | "erdiagram" | "c4context" | "c4container" | "c4component" | "c4dynamic"
        | "c4deployment" | "architecture-beta" | "block-beta" => graph(source),
        "sequencediagram" => sequence(source),
        "pie" => pie(source),
        "mindmap" => mindmap(source),
        "timeline" => timeline(source),
        "journey" => journey(source),
        "gantt" => gantt(source),
        "gitgraph" => git_graph(source),
        "quadrantchart" => quadrant(source),
        "xychart-beta" => xy_chart(source),
        "sankey-beta" => sankey(source),
        _ => None,
    }?;
    rasterize(canvas)
}

#[derive(Default)]
struct Canvas {
    width: f32,
    height: f32,
    body: String,
}

impl Canvas {
    fn new(width: f32, height: f32) -> Canvas {
        Canvas {
            width: width.max(80.0),
            height: height.max(60.0),
            body: String::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: &str, stroke: &str, radius: f32) {
        self.body.push_str(&format!(
            "<rect x=\"{x:.2}\" y=\"{y:.2}\" width=\"{w:.2}\" height=\"{h:.2}\" rx=\"{radius:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.4\"/>"
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, color: &str, dashed: bool, arrow: bool) {
        self.body.push_str(&format!(
            "<line x1=\"{x1:.2}\" y1=\"{y1:.2}\" x2=\"{x2:.2}\" y2=\"{y2:.2}\" stroke=\"{color}\" stroke-width=\"1.6\"{}{}/>" ,
            if dashed { " stroke-dasharray=\"6 4\"" } else { "" },
            if arrow { " marker-end=\"url(#arrow)\"" } else { "" }
        ));
    }

    fn path(&mut self, d: &str, fill: &str, stroke: &str) {
        self.body.push_str(&format!(
            "<path d=\"{d}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.3\" stroke-linejoin=\"round\"/>"
        ));
    }

    fn circle(&mut self, x: f32, y: f32, r: f32, fill: &str, stroke: &str) {
        self.body.push_str(&format!(
            "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.3\"/>"
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn text_at(
        &mut self,
        x: f32,
        y: f32,
        text: &str,
        size: f32,
        color: &str,
        anchor: &str,
        bold: bool,
    ) {
        let lines = text_lines(text, 32);
        let start = y - (lines.len().saturating_sub(1) as f32) * size * 0.58;
        self.body.push_str(&format!(
            "<text x=\"{x:.2}\" y=\"{start:.2}\" fill=\"{color}\" font-size=\"{size:.2}\" font-family=\"Arial,PingFang SC,Microsoft YaHei,Noto Sans CJK SC,sans-serif\" text-anchor=\"{anchor}\" dominant-baseline=\"middle\"{}>",
            if bold { " font-weight=\"600\"" } else { "" }
        ));
        for (index, line) in lines.iter().enumerate() {
            self.body.push_str(&format!(
                "<tspan x=\"{x:.2}\" dy=\"{}\">{}</tspan>",
                if index == 0 {
                    "0".into()
                } else {
                    format!("{:.2}", size * 1.2)
                },
                xml(line)
            ));
        }
        self.body.push_str("</text>");
    }

    fn text(&mut self, x: f32, y: f32, text: &str) {
        self.text_at(x, y, text, 14.0, "#25324a", "middle", false);
    }

    fn title(&mut self, title: &str) {
        self.text_at(
            self.width / 2.0,
            25.0,
            title,
            19.0,
            "#17233b",
            "middle",
            true,
        );
    }

    fn finish(self) -> (String, u32, u32) {
        let scale = (2400.0 / self.width).min(2400.0 / self.height).min(1.0);
        let width = (self.width * scale).max(1.0);
        let height = (self.height * scale).max(1.0);
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width:.2}\" height=\"{height:.2}\" viewBox=\"0 0 {:.2} {:.2}\"><defs><marker id=\"arrow\" viewBox=\"0 0 10 10\" refX=\"9\" refY=\"5\" markerWidth=\"7\" markerHeight=\"7\" orient=\"auto-start-reverse\"><path d=\"M 0 0 L 10 5 L 0 10 z\" fill=\"#58708f\"/></marker></defs><rect width=\"100%\" height=\"100%\" fill=\"white\"/>{}</svg>",
            self.width, self.height, self.body
        );
        (svg, width.ceil() as u32, height.ceil() as u32)
    }
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn clean_label(text: &str) -> String {
    text.trim()
        .trim_matches('"')
        .replace("<br/>", "\n")
        .replace("<br>", "\n")
        .replace("<br />", "\n")
        .replace("\\n", "\n")
}

fn text_lines(text: &str, max: usize) -> Vec<String> {
    let mut out = Vec::new();
    for source in clean_label(text).lines().take(8) {
        let mut line = String::new();
        let mut width = 0usize;
        for ch in source.chars() {
            let n = if ch.is_ascii() { 1 } else { 2 };
            if width + n > max && !line.is_empty() {
                out.push(line);
                line = String::new();
                width = 0;
            }
            line.push(ch);
            width += n;
        }
        out.push(line);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn label_width(text: &str) -> f32 {
    text_lines(text, 32)
        .iter()
        .map(|line| {
            line.chars()
                .map(|c| if c.is_ascii() { 7.5 } else { 14.0 })
                .sum::<f32>()
        })
        .fold(30.0, f32::max)
}

#[cfg(not(target_arch = "wasm32"))]
fn rasterize(canvas: Canvas) -> Option<Img> {
    let (svg, width, height) = canvas.finish();
    if width == 0 || height == 0 || width > 2400 || height > 2400 {
        return None;
    }
    static FONTS: OnceLock<Arc<resvg::usvg::fontdb::Database>> = OnceLock::new();
    let fonts = FONTS.get_or_init(|| {
        let mut fonts = resvg::usvg::fontdb::Database::new();
        fonts.load_system_fonts();
        fonts.set_sans_serif_family(if cfg!(target_os = "windows") {
            "Microsoft YaHei"
        } else if cfg!(target_os = "macos") {
            "PingFang SC"
        } else {
            "sans-serif"
        });
        Arc::new(fonts)
    });
    let options = resvg::usvg::Options {
        fontdb: fonts.clone(),
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(&svg, &options).ok()?;
    let scale = 2u32;
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(width.checked_mul(scale)?, height.checked_mul(scale)?)?;
    pixmap.fill(resvg::tiny_skia::Color::WHITE);
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale as f32, scale as f32),
        &mut pixmap.as_mut(),
    );
    let mut rgba = pixmap.take();
    for pixel in rgba.as_chunks_mut::<4>().0 {
        let alpha = u32::from(pixel[3]);
        if alpha > 0 && alpha < 255 {
            for channel in pixel.iter_mut().take(3) {
                *channel = ((u32::from(*channel) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        }
    }
    let image = image::RgbaImage::from_raw(width * scale, height * scale, rgba)?;
    let mut bytes = Vec::new();
    image
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .ok()?;
    Some(sized_img(
        Arc::new(bytes),
        "png",
        Some((width as f32 * 0.75, height as f32 * 0.75)),
        None,
        None,
        "Mermaid diagram",
    ))
}

#[cfg(target_arch = "wasm32")]
fn rasterize(_canvas: Canvas) -> Option<Img> {
    None
}

#[derive(Clone, Copy, Default, PartialEq)]
enum NodeShape {
    #[default]
    Rect,
    Round,
    Ellipse,
    Diamond,
}

#[derive(Default)]
struct Node {
    id: String,
    label: String,
    shape: NodeShape,
    details: Vec<String>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

struct Edge {
    from: usize,
    to: usize,
    label: String,
    dashed: bool,
}

#[derive(Default)]
struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    horizontal: bool,
    reverse: bool,
}

fn ensure_node(graph: &mut Graph, spec: &str) -> Option<usize> {
    let (id, label, shape) = node_spec(spec)?;
    if let Some(index) = graph.nodes.iter().position(|node| node.id == id) {
        let node = graph.nodes.get_mut(index)?;
        if !label.is_empty() && node.label == node.id {
            node.label = label;
            node.shape = shape;
        }
        return Some(index);
    }
    if graph.nodes.len() >= MAX_NODES {
        return None;
    }
    graph.nodes.push(Node {
        label: if label.is_empty() { id.clone() } else { label },
        id,
        shape,
        ..Default::default()
    });
    Some(graph.nodes.len() - 1)
}

fn node_spec(spec: &str) -> Option<(String, String, NodeShape)> {
    let spec = spec.trim().trim_end_matches(';').trim();
    if spec.is_empty() {
        return None;
    }
    let split = spec.find(['[', '(', '{']);
    let (id, suffix) = split.map_or((spec, ""), |at| (&spec[..at], &spec[at..]));
    let id = id
        .trim()
        .trim_matches(['|', 'o', '}', '{', '<', '>'])
        .trim_matches('"')
        .to_string();
    if id.is_empty() || id.len() > 1024 {
        return None;
    }
    let (label, shape) = if suffix.starts_with("((") && suffix.ends_with("))") {
        (&suffix[2..suffix.len() - 2], NodeShape::Ellipse)
    } else if suffix.starts_with("{{") && suffix.ends_with("}}") {
        (&suffix[2..suffix.len() - 2], NodeShape::Diamond)
    } else if suffix.starts_with('[') && suffix.ends_with(']') {
        (&suffix[1..suffix.len() - 1], NodeShape::Rect)
    } else if suffix.starts_with('(') && suffix.ends_with(')') {
        (&suffix[1..suffix.len() - 1], NodeShape::Round)
    } else if suffix.starts_with('{') && suffix.ends_with('}') {
        (&suffix[1..suffix.len() - 1], NodeShape::Diamond)
    } else {
        (id.as_str(), NodeShape::Rect)
    };
    let label = if suffix.is_empty() {
        id.clone()
    } else {
        clean_label(label.trim_matches('"'))
    };
    Some((id, label, shape))
}

fn split_edge(line: &str) -> Option<(&str, &str, &str)> {
    const OPS: [&str; 18] = [
        "<==>", "<-->", "-.->", "<|--", "<|..", "||--o{", "}o--o{", "==>", "-->", "---", "--o",
        "--x", "*--", "o--", "..>", "--", "->", "=>",
    ];
    let mut found: Option<(usize, &str)> = None;
    for op in OPS {
        if let Some(at) = line.find(op)
            && found
                .is_none_or(|(best, current)| at < best || (at == best && op.len() > current.len()))
        {
            found = Some((at, op));
        }
    }
    let (at, op) = found?;
    let left = line.get(..at)?.trim();
    let right = line.get(at + op.len()..)?.trim();
    (!left.is_empty() && !right.is_empty()).then_some((left, op, right))
}

fn add_edge(graph: &mut Graph, left: &str, op: &str, right: &str) -> Option<()> {
    let (right, label) = if let Some(rest) = right.strip_prefix('|') {
        let end = rest.find('|')?;
        (&rest[end + 1..], &rest[..end])
    } else {
        (right, "")
    };
    let right = if let Some((next, _, _)) = split_edge(right) {
        next
    } else {
        right
    };
    let from = ensure_node(graph, left)?;
    let to = ensure_node(graph, right)?;
    if graph.edges.len() < MAX_EDGES {
        graph.edges.push(Edge {
            from,
            to,
            label: clean_label(label),
            dashed: op.contains('.'),
        });
    }
    Some(())
}

fn graph(source: &str) -> Option<Canvas> {
    let mut graph = Graph::default();
    let lower = source.to_ascii_lowercase();
    let class_like = lower.contains("classdiagram") || lower.contains("erdiagram");
    let mut detail_node: Option<usize> = None;
    for raw in source.lines().take(4096) {
        for part in raw.split(';') {
            let line = part.trim();
            if line.is_empty()
                || line.starts_with("%%")
                || line.starts_with("classDef ")
                || line.starts_with("linkStyle ")
                || line.starts_with("style ")
                || line.starts_with("click ")
                || line.starts_with("accTitle")
                || line.starts_with("accDescr")
            {
                continue;
            }
            let keyword = line
                .split_whitespace()
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            if matches!(
                keyword.as_str(),
                "flowchart"
                    | "graph"
                    | "statediagram"
                    | "statediagram-v2"
                    | "classdiagram"
                    | "erdiagram"
            ) {
                let direction = line
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("")
                    .to_ascii_uppercase();
                graph.horizontal = matches!(direction.as_str(), "LR" | "RL");
                graph.reverse = matches!(direction.as_str(), "RL" | "BT");
                continue;
            }
            if keyword.starts_with("c4")
                || matches!(keyword.as_str(), "architecture-beta" | "block-beta")
            {
                continue;
            }
            if line == "end" || line.starts_with("subgraph ") || line.starts_with("direction ") {
                if line.to_ascii_uppercase().contains("LR") {
                    graph.horizontal = true;
                }
                continue;
            }
            if let Some(current) = detail_node {
                if line.starts_with('}') {
                    detail_node = None;
                } else if let Some(node) = graph.nodes.get_mut(current)
                    && node.details.len() < 32
                {
                    node.details.push(line.trim_matches('{').trim().to_string());
                }
                continue;
            }
            if class_like && line.ends_with('{') {
                let name = line.trim_end_matches('{').trim();
                detail_node = ensure_node(&mut graph, name);
                continue;
            }
            if let Some(rest) = line.strip_prefix("class ") {
                ensure_node(&mut graph, rest.split_whitespace().next().unwrap_or(rest));
                continue;
            }
            if let Some(rest) = line.strip_prefix("state ") {
                if let Some((label, id)) = rest.split_once(" as ") {
                    ensure_node(
                        &mut graph,
                        &format!("{}[{}]", id.trim(), label.trim_matches('"')),
                    );
                }
                continue;
            }
            if class_like
                && let Some((left, detail)) = line.split_once(" : ")
                && split_edge(line).is_none()
            {
                if let Some(index) = ensure_node(&mut graph, left)
                    && let Some(node) = graph.nodes.get_mut(index)
                    && node.details.len() < 32
                {
                    node.details.push(detail.trim().to_string());
                }
                continue;
            }
            if let Some((left, label, right)) = line.split_once(" -- ").and_then(|(left, rest)| {
                rest.split_once(" --> ")
                    .map(|(label, right)| (left, label, right))
            }) {
                let from = ensure_node(&mut graph, left);
                let to = ensure_node(&mut graph, right);
                if let (Some(from), Some(to)) = (from, to) {
                    graph.edges.push(Edge {
                        from,
                        to,
                        label: clean_label(label),
                        dashed: false,
                    });
                }
                continue;
            }
            if let Some((left, op, right)) = split_edge(line) {
                add_edge(&mut graph, left, op, right);
                let mut rest = right;
                for _ in 0..64 {
                    let Some((next_left, next_op, next_right)) = split_edge(rest) else {
                        break;
                    };
                    let actual_left = next_left;
                    add_edge(&mut graph, actual_left, next_op, next_right);
                    rest = next_right;
                }
                continue;
            }
            for call in [
                "Person",
                "Person_Ext",
                "System",
                "System_Ext",
                "Container",
                "Component",
                "SystemDb",
            ] {
                if let Some(rest) = line
                    .strip_prefix(call)
                    .and_then(|v| v.strip_prefix('('))
                    .and_then(|v| v.strip_suffix(')'))
                {
                    let mut args = rest.splitn(3, ',');
                    let id = args.next().unwrap_or("").trim();
                    let label = args.next().unwrap_or(id).trim().trim_matches('"');
                    ensure_node(&mut graph, &format!("{id}[{label}]"));
                    break;
                }
            }
            if !class_like && !line.contains(' ') {
                ensure_node(&mut graph, line);
            }
        }
    }
    layout_graph(graph)
}

fn layout_graph(mut graph: Graph) -> Option<Canvas> {
    if graph.nodes.is_empty() {
        return None;
    }
    for node in &mut graph.nodes {
        let detail_h = if node.details.is_empty() {
            0.0
        } else {
            node.details.len() as f32 * 18.0 + 12.0
        };
        node.w = (label_width(&node.label) + 30.0).clamp(84.0, 260.0);
        if !node.details.is_empty() {
            node.w = node
                .details
                .iter()
                .map(|s| label_width(s) + 24.0)
                .fold(node.w, f32::max)
                .min(280.0);
        }
        node.h = (text_lines(&node.label, 32).len() as f32 * 18.0 + 24.0).max(52.0) + detail_h;
    }
    let count = graph.nodes.len();
    let mut indegree = vec![0usize; count];
    for edge in &graph.edges {
        if edge.from != edge.to && edge.to < count {
            indegree[edge.to] = indegree[edge.to].saturating_add(1);
        }
    }
    let mut rank = vec![0usize; count];
    let mut queue: VecDeque<usize> = (0..count).filter(|&i| indegree[i] == 0).collect();
    let mut placed = vec![false; count];
    let mut work = 0usize;
    while let Some(from) = queue.pop_front() {
        work = work.saturating_add(1);
        if work > count.saturating_add(MAX_EDGES) || placed[from] {
            break;
        }
        placed[from] = true;
        for edge in graph.edges.iter().filter(|edge| edge.from == from) {
            if edge.to == from || edge.to >= count {
                continue;
            }
            rank[edge.to] = rank[edge.to].max(rank[from].saturating_add(1)).min(count);
            indegree[edge.to] = indegree[edge.to].saturating_sub(1);
            if indegree[edge.to] == 0 {
                queue.push_back(edge.to);
            }
        }
    }
    let cyclic_rank = rank
        .iter()
        .enumerate()
        .filter(|(index, _)| placed[*index])
        .map(|(_, rank)| rank.saturating_add(1))
        .max()
        .unwrap_or(0);
    for index in 0..count {
        if !placed[index] {
            rank[index] = cyclic_rank;
        }
    }
    let mut ranks: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for (index, &rank) in rank.iter().enumerate() {
        ranks.entry(rank).or_default().push(index);
    }
    let gap = 42.0;
    let rank_gap = 92.0;
    let mut main_total = 0.0f32;
    let mut cross_extent = 0.0f32;
    for indices in ranks.values() {
        let main = indices
            .iter()
            .map(|&i| {
                if graph.horizontal {
                    graph.nodes[i].w
                } else {
                    graph.nodes[i].h
                }
            })
            .fold(0.0, f32::max);
        let cross = indices
            .iter()
            .map(|&i| {
                if graph.horizontal {
                    graph.nodes[i].h
                } else {
                    graph.nodes[i].w
                }
            })
            .sum::<f32>()
            + gap * indices.len().saturating_sub(1) as f32;
        main_total += main;
        cross_extent = cross_extent.max(cross);
    }
    let total_main = main_total + rank_gap * ranks.len().saturating_sub(1) as f32;
    let (width, height) = if graph.horizontal {
        (total_main + 80.0, cross_extent + 80.0)
    } else {
        (cross_extent + 80.0, total_main + 80.0)
    };
    let mut main_at = 40.0;
    for indices in ranks.values() {
        let cross_total = indices
            .iter()
            .map(|&i| {
                if graph.horizontal {
                    graph.nodes[i].h
                } else {
                    graph.nodes[i].w
                }
            })
            .sum::<f32>()
            + gap * indices.len().saturating_sub(1) as f32;
        let mut cross_at = ((if graph.horizontal { height } else { width }) - cross_total) / 2.0;
        let rank_main = indices
            .iter()
            .map(|&i| {
                if graph.horizontal {
                    graph.nodes[i].w
                } else {
                    graph.nodes[i].h
                }
            })
            .fold(0.0, f32::max);
        for &index in indices {
            let (w, h) = (graph.nodes[index].w, graph.nodes[index].h);
            let (mut x, mut y) = if graph.horizontal {
                (main_at, cross_at)
            } else {
                (cross_at, main_at)
            };
            if graph.reverse {
                if graph.horizontal {
                    x = width - x - w;
                } else {
                    y = height - y - h;
                }
            }
            let node = &mut graph.nodes[index];
            node.x = x;
            node.y = y;
            if graph.horizontal {
                cross_at += h + gap;
            } else {
                cross_at += w + gap;
            }
        }
        main_at += rank_main + rank_gap;
    }
    let mut canvas = Canvas::new(width, height);
    for edge in &graph.edges {
        let (Some(from), Some(to)) = (graph.nodes.get(edge.from), graph.nodes.get(edge.to)) else {
            continue;
        };
        let (x1, y1) = (from.x + from.w / 2.0, from.y + from.h / 2.0);
        let (x2, y2) = (to.x + to.w / 2.0, to.y + to.h / 2.0);
        let start = boundary(x1, y1, x2, y2, from.w / 2.0, from.h / 2.0);
        let end = boundary(x2, y2, x1, y1, to.w / 2.0 + 5.0, to.h / 2.0 + 5.0);
        canvas.line(start.0, start.1, end.0, end.1, "#58708f", edge.dashed, true);
        if !edge.label.is_empty() {
            let (x, y) = ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0);
            let w = label_width(&edge.label) + 12.0;
            canvas.rect(x - w / 2.0, y - 12.0, w, 24.0, "#ffffff", "#ffffff", 3.0);
            canvas.text(x, y, &edge.label);
        }
    }
    for (index, node) in graph.nodes.iter().enumerate() {
        let fill = PALETTE[index % PALETTE.len()];
        let light = mix_with_white(fill);
        match node.shape {
            NodeShape::Diamond => {
                let d = format!(
                    "M {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} L {:.2} {:.2} Z",
                    node.x + node.w / 2.0,
                    node.y,
                    node.x + node.w,
                    node.y + node.h / 2.0,
                    node.x + node.w / 2.0,
                    node.y + node.h,
                    node.x,
                    node.y + node.h / 2.0
                );
                canvas.path(&d, &light, fill);
            }
            NodeShape::Ellipse => {
                canvas.body.push_str(&format!("<ellipse cx=\"{:.2}\" cy=\"{:.2}\" rx=\"{:.2}\" ry=\"{:.2}\" fill=\"{light}\" stroke=\"{fill}\" stroke-width=\"1.5\"/>", node.x + node.w / 2.0, node.y + node.h / 2.0, node.w / 2.0, node.h / 2.0));
            }
            NodeShape::Round => {
                canvas.rect(node.x, node.y, node.w, node.h, &light, fill, node.h / 2.0)
            }
            NodeShape::Rect => canvas.rect(node.x, node.y, node.w, node.h, &light, fill, 7.0),
        }
        let title_h = node.h
            - if node.details.is_empty() {
                0.0
            } else {
                node.details.len() as f32 * 18.0 + 12.0
            };
        canvas.text_at(
            node.x + node.w / 2.0,
            node.y + title_h / 2.0,
            &node.label,
            14.0,
            "#20304a",
            "middle",
            true,
        );
        if !node.details.is_empty() {
            canvas.line(
                node.x,
                node.y + title_h,
                node.x + node.w,
                node.y + title_h,
                fill,
                false,
                false,
            );
            for (row, detail) in node.details.iter().enumerate() {
                canvas.text_at(
                    node.x + 10.0,
                    node.y + title_h + 14.0 + row as f32 * 18.0,
                    detail,
                    12.0,
                    "#34435c",
                    "start",
                    false,
                );
            }
        }
    }
    Some(canvas)
}

fn boundary(x: f32, y: f32, tx: f32, ty: f32, hw: f32, hh: f32) -> (f32, f32) {
    let (dx, dy) = (tx - x, ty - y);
    if dx == 0.0 && dy == 0.0 {
        return (x, y);
    }
    let sx = if dx == 0.0 {
        f32::INFINITY
    } else {
        hw / dx.abs()
    };
    let sy = if dy == 0.0 {
        f32::INFINITY
    } else {
        hh / dy.abs()
    };
    let scale = sx.min(sy);
    (x + dx * scale, y + dy * scale)
}

fn mix_with_white(hex: &str) -> String {
    let value = u32::from_str_radix(hex.trim_start_matches('#'), 16).unwrap_or(0x4f81bd);
    let channel = |shift: u32| (((value >> shift) & 255) * 20 / 100 + 204).min(255);
    format!("#{:02x}{:02x}{:02x}", channel(16), channel(8), channel(0))
}

fn sequence(source: &str) -> Option<Canvas> {
    enum Row {
        Message(usize, usize, String, bool),
        Note(String),
        Band(String),
    }
    let mut participants: Vec<(String, String)> = Vec::new();
    let mut rows = Vec::new();
    let participant = |id: &str,
                       alias: Option<&str>,
                       participants: &mut Vec<(String, String)>|
     -> Option<usize> {
        let id = id.trim();
        if id.is_empty() || participants.len() >= 64 {
            return None;
        }
        if let Some(index) = participants.iter().position(|(name, _)| name == id) {
            if let Some(alias) = alias {
                participants[index].1 = clean_label(alias);
            }
            return Some(index);
        }
        participants.push((id.to_string(), clean_label(alias.unwrap_or(id))));
        Some(participants.len() - 1)
    };
    for raw in source.lines().take(4096) {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("%%") || line.eq_ignore_ascii_case("sequencediagram")
        {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if lower.starts_with("participant ") || lower.starts_with("actor ") {
            let rest = line
                .split_once(char::is_whitespace)
                .map(|v| v.1)
                .unwrap_or("")
                .trim();
            let (id, alias) = rest
                .split_once(" as ")
                .map_or((rest, None), |(a, b)| (a.trim(), Some(b.trim())));
            participant(id, alias, &mut participants);
            continue;
        }
        if lower.starts_with("note ") {
            let text = line.split_once(':').map(|v| v.1).unwrap_or(line).trim();
            rows.push(Row::Note(clean_label(text)));
            continue;
        }
        if [
            "loop ",
            "alt ",
            "opt ",
            "par ",
            "critical ",
            "rect ",
            "else ",
        ]
        .iter()
        .any(|p| lower.starts_with(p))
        {
            rows.push(Row::Band(clean_label(line)));
            continue;
        }
        if lower == "end"
            || lower.starts_with("activate ")
            || lower.starts_with("deactivate ")
            || lower == "autonumber"
        {
            continue;
        }
        let Some((actors, text)) = line.split_once(':') else {
            continue;
        };
        let mut found = None;
        for op in ["-->>", "->>", "--x", "-x", "--)", "-)", "-->", "->"] {
            if let Some(at) = actors.find(op) {
                found = Some((at, op));
                break;
            }
        }
        let Some((at, op)) = found else { continue };
        let from = actors.get(..at)?.trim();
        let to = actors
            .get(at + op.len()..)?
            .trim()
            .trim_start_matches(['+', '-']);
        let from = participant(from, None, &mut participants)?;
        let to = participant(to, None, &mut participants)?;
        rows.push(Row::Message(
            from,
            to,
            clean_label(text),
            op.starts_with("--"),
        ));
        if rows.len() >= 1024 {
            break;
        }
    }
    if participants.is_empty() || rows.is_empty() {
        return None;
    }
    let lane = 170.0;
    let width = (participants.len() as f32 * lane + 60.0).max(360.0);
    let height = 130.0
        + rows
            .iter()
            .map(|row| match row {
                Row::Message(..) => 48.0,
                Row::Note(_) => 62.0,
                Row::Band(_) => 38.0,
            })
            .sum::<f32>()
        + 60.0;
    let mut canvas = Canvas::new(width, height);
    let x = |index: usize| 30.0 + lane * index as f32 + lane / 2.0;
    let top = 45.0;
    let bottom = height - 35.0;
    for index in 0..participants.len() {
        canvas.line(
            x(index),
            top + 30.0,
            x(index),
            bottom,
            "#9caabe",
            true,
            false,
        );
    }
    let mut y = top + 58.0;
    for row in rows {
        match row {
            Row::Message(from, to, text, dashed) => {
                canvas.text_at(
                    (x(from) + x(to)) / 2.0,
                    y - 8.0,
                    &text,
                    13.0,
                    "#25324a",
                    "middle",
                    false,
                );
                canvas.line(x(from), y + 10.0, x(to), y + 10.0, "#58708f", dashed, true);
                if from == to {
                    canvas.path(
                        &format!("M {:.2} {:.2} c 55 -18 55 32 0 18", x(from), y + 8.0),
                        "none",
                        "#58708f",
                    );
                }
                y += 48.0;
            }
            Row::Note(text) => {
                canvas.rect(
                    35.0,
                    y - 20.0,
                    width - 70.0,
                    44.0,
                    "#fff5cc",
                    "#c6a646",
                    5.0,
                );
                canvas.text(width / 2.0, y + 2.0, &text);
                y += 62.0;
            }
            Row::Band(text) => {
                canvas.rect(
                    28.0,
                    y - 12.0,
                    width - 56.0,
                    28.0,
                    "#edf2f8",
                    "#c5d1e1",
                    3.0,
                );
                canvas.text_at(40.0, y + 2.0, &text, 12.0, "#4b6180", "start", true);
                y += 38.0;
            }
        }
    }
    for (index, (_, label)) in participants.iter().enumerate() {
        let color = PALETTE[index % PALETTE.len()];
        canvas.rect(
            x(index) - 65.0,
            top - 22.0,
            130.0,
            52.0,
            &mix_with_white(color),
            color,
            7.0,
        );
        canvas.text_at(x(index), top + 4.0, label, 14.0, "#20304a", "middle", true);
        canvas.rect(
            x(index) - 65.0,
            bottom - 2.0,
            130.0,
            42.0,
            &mix_with_white(color),
            color,
            7.0,
        );
        canvas.text(x(index), bottom + 19.0, label);
    }
    Some(canvas)
}

fn pie(source: &str) -> Option<Canvas> {
    let mut title = "Pie chart".to_string();
    let mut values = Vec::new();
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("title ") {
            title = clean_label(rest);
        } else if let Some((label, value)) = line.split_once(':')
            && !line.eq_ignore_ascii_case("pie")
            && let Ok(value) = value.trim().parse::<f32>()
            && value.is_finite()
            && value > 0.0
            && values.len() < 128
        {
            values.push((clean_label(label), value));
        }
    }
    let total: f32 = values.iter().map(|v| v.1).sum();
    if values.is_empty() || total <= 0.0 {
        return None;
    }
    let height = 190.0 + values.len() as f32 * 25.0;
    let mut canvas = Canvas::new(620.0, height.max(390.0));
    canvas.title(&title);
    let (cx, cy, radius) = (220.0, 205.0, 125.0);
    let mut angle = -std::f32::consts::FRAC_PI_2;
    for (index, (label, value)) in values.iter().enumerate() {
        let sweep = value / total * std::f32::consts::TAU;
        let next = angle + sweep;
        let (x1, y1) = (cx + radius * angle.cos(), cy + radius * angle.sin());
        let (x2, y2) = (cx + radius * next.cos(), cy + radius * next.sin());
        let d = if values.len() == 1 {
            format!(
                "M {cx} {cy} m -{radius} 0 a {radius} {radius} 0 1 0 {} 0 a {radius} {radius} 0 1 0 -{} 0",
                radius * 2.0,
                radius * 2.0
            )
        } else {
            format!(
                "M {cx:.2} {cy:.2} L {x1:.2} {y1:.2} A {radius} {radius} 0 {} 1 {x2:.2} {y2:.2} Z",
                if sweep > std::f32::consts::PI { 1 } else { 0 }
            )
        };
        canvas.path(&d, PALETTE[index % PALETTE.len()], "#ffffff");
        angle = next;
        let y = 95.0 + index as f32 * 25.0;
        canvas.rect(
            410.0,
            y - 8.0,
            15.0,
            15.0,
            PALETTE[index % PALETTE.len()],
            PALETTE[index % PALETTE.len()],
            2.0,
        );
        canvas.text_at(
            435.0,
            y,
            &format!("{} — {:.1}%", label, value / total * 100.0),
            13.0,
            "#34435c",
            "start",
            false,
        );
    }
    Some(canvas)
}

fn mindmap(source: &str) -> Option<Canvas> {
    let mut graph = Graph {
        horizontal: true,
        ..Default::default()
    };
    let mut stack: Vec<(usize, usize)> = Vec::new();
    for raw in source.lines().take(1024) {
        let line = raw.trim();
        if line.is_empty() || line.eq_ignore_ascii_case("mindmap") || line.starts_with("%%") {
            continue;
        }
        let indent = raw.len() - raw.trim_start().len();
        let index = ensure_node(&mut graph, line);
        let Some(index) = index else { continue };
        while stack.last().is_some_and(|(level, _)| *level >= indent) {
            stack.pop();
        }
        if let Some((_, parent)) = stack.last().copied()
            && graph.edges.len() < MAX_EDGES
        {
            graph.edges.push(Edge {
                from: parent,
                to: index,
                label: String::new(),
                dashed: false,
            });
        }
        stack.push((indent, index));
    }
    layout_graph(graph)
}

fn timeline(source: &str) -> Option<Canvas> {
    let mut title = "Timeline".to_string();
    let mut events = Vec::new();
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("title ") {
            title = clean_label(rest);
        } else if let Some((period, event)) = line.split_once(':') {
            events.push((clean_label(period), clean_label(event)));
        } else if !line.is_empty()
            && !line.eq_ignore_ascii_case("timeline")
            && !line.starts_with("section ")
            && let Some(last) = events.last_mut()
        {
            last.1.push_str(&format!(" · {}", clean_label(line)));
        }
        if events.len() >= 128 {
            break;
        }
    }
    if events.is_empty() {
        return None;
    }
    let height = 100.0 + events.len() as f32 * 64.0;
    let mut canvas = Canvas::new(760.0, height);
    canvas.title(&title);
    canvas.line(190.0, 70.0, 190.0, height - 30.0, "#9aacc3", false, false);
    for (index, (period, event)) in events.iter().enumerate() {
        let y = 80.0 + index as f32 * 64.0;
        canvas.circle(190.0, y, 7.0, PALETTE[index % PALETTE.len()], "#ffffff");
        canvas.text_at(170.0, y, period, 13.0, "#425675", "end", true);
        canvas.rect(220.0, y - 22.0, 500.0, 44.0, "#f3f6fb", "#c8d3e2", 6.0);
        canvas.text_at(236.0, y, event, 13.0, "#25324a", "start", false);
    }
    Some(canvas)
}

fn journey(source: &str) -> Option<Canvas> {
    let mut title = "User journey".to_string();
    let mut section = String::new();
    let mut tasks = Vec::new();
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("title ") {
            title = clean_label(rest);
        } else if let Some(rest) = line.strip_prefix("section ") {
            section = clean_label(rest);
        } else if let Some((task, rest)) = line.split_once(':') {
            let score = rest
                .split(':')
                .next()
                .and_then(|v| v.trim().parse::<i32>().ok())
                .unwrap_or(3)
                .clamp(1, 5);
            tasks.push((format!("{section} · {}", clean_label(task)), score));
        }
        if tasks.len() >= 64 {
            break;
        }
    }
    if tasks.is_empty() {
        return None;
    }
    let width = (tasks.len() as f32 * 155.0 + 50.0).max(480.0);
    let mut canvas = Canvas::new(width, 300.0);
    canvas.title(&title);
    for (index, (task, score)) in tasks.iter().enumerate() {
        let x = 35.0 + index as f32 * 155.0;
        let color = PALETTE[index % PALETTE.len()];
        canvas.rect(x, 70.0, 140.0, 165.0, &mix_with_white(color), color, 8.0);
        canvas.text_at(x + 70.0, 112.0, task, 13.0, "#25324a", "middle", true);
        canvas.text_at(
            x + 70.0,
            180.0,
            &format!("{}/5", score),
            24.0,
            color,
            "middle",
            true,
        );
        for dot in 0..5 {
            canvas.circle(
                x + 40.0 + dot as f32 * 15.0,
                215.0,
                5.0,
                if dot < *score { color } else { "#d7dee8" },
                "none",
            );
        }
    }
    Some(canvas)
}

fn gantt(source: &str) -> Option<Canvas> {
    let mut title = "Gantt chart".to_string();
    let mut section = String::new();
    let mut tasks = Vec::new();
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("title ") {
            title = clean_label(rest);
        } else if let Some(rest) = line.strip_prefix("section ") {
            section = clean_label(rest);
        } else if let Some((task, spec)) = line.split_once(':') {
            if matches!(
                task.to_ascii_lowercase().as_str(),
                "dateformat" | "axisformat" | "excludes" | "tickinterval"
            ) {
                continue;
            }
            let duration = spec
                .split(',')
                .rev()
                .find_map(|v| v.trim().trim_end_matches('d').trim().parse::<f32>().ok())
                .filter(|v| v.is_finite() && *v > 0.0)
                .unwrap_or(1.0)
                .min(365.0);
            let done = spec.contains("done");
            tasks.push((format!("{section} · {}", clean_label(task)), duration, done));
        }
        if tasks.len() >= 128 {
            break;
        }
    }
    if tasks.is_empty() {
        return None;
    }
    let total: f32 = tasks.iter().map(|v| v.1).sum();
    let mut canvas = Canvas::new(850.0, 110.0 + tasks.len() as f32 * 42.0);
    canvas.title(&title);
    let mut start = 0.0;
    for (index, (task, duration, done)) in tasks.iter().enumerate() {
        let y = 75.0 + index as f32 * 42.0;
        canvas.text_at(250.0, y + 12.0, task, 12.0, "#34435c", "end", false);
        let x = 280.0 + start / total * 530.0;
        let w = (duration / total * 530.0).max(4.0);
        canvas.rect(
            x,
            y,
            w,
            24.0,
            if *done {
                "#9bbb59"
            } else {
                PALETTE[index % PALETTE.len()]
            },
            "#ffffff",
            4.0,
        );
        start += duration;
    }
    Some(canvas)
}

fn git_graph(source: &str) -> Option<Canvas> {
    let mut commits = Vec::new();
    let mut branch = "main".to_string();
    let mut lanes = vec!["main".to_string()];
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("branch ") {
            branch = rest
                .split_whitespace()
                .next()
                .unwrap_or("branch")
                .to_string();
            if !lanes.contains(&branch) && lanes.len() < 16 {
                lanes.push(branch.clone());
            }
        } else if let Some(rest) = line
            .strip_prefix("checkout ")
            .or_else(|| line.strip_prefix("switch "))
        {
            branch = rest.trim().to_string();
        } else if line.starts_with("commit") {
            let id = line
                .split("id:")
                .nth(1)
                .map(|v| v.trim().trim_matches('"'))
                .unwrap_or("");
            commits.push((branch.clone(), id.to_string(), false));
        } else if line.starts_with("merge ") {
            let from = line.split_whitespace().nth(1).unwrap_or("");
            commits.push((branch.clone(), format!("merge {from}"), true));
        }
        if commits.len() >= 128 {
            break;
        }
    }
    if commits.is_empty() {
        return None;
    }
    let width = 170.0 + lanes.len() as f32 * 120.0;
    let height = 90.0 + commits.len() as f32 * 64.0;
    let mut canvas = Canvas::new(width, height);
    canvas.title("Git graph");
    for (index, lane) in lanes.iter().enumerate() {
        let x = 120.0 + index as f32 * 120.0;
        canvas.text_at(x, 58.0, lane, 13.0, "#425675", "middle", true);
        canvas.line(x, 75.0, x, height - 25.0, "#d2dbe7", false, false);
    }
    for (index, (branch, id, merge)) in commits.iter().enumerate() {
        let lane = lanes.iter().position(|v| v == branch).unwrap_or(0);
        let x = 120.0 + lane as f32 * 120.0;
        let y = 95.0 + index as f32 * 64.0;
        canvas.circle(
            x,
            y,
            if *merge { 10.0 } else { 8.0 },
            PALETTE[lane % PALETTE.len()],
            "#ffffff",
        );
        canvas.text_at(
            x + 18.0,
            y,
            if id.is_empty() { "commit" } else { id },
            12.0,
            "#34435c",
            "start",
            false,
        );
    }
    Some(canvas)
}

fn quadrant(source: &str) -> Option<Canvas> {
    let mut title = "Quadrant chart".to_string();
    let mut points = Vec::new();
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("title ") {
            title = clean_label(rest);
        } else if let Some((label, rest)) = line.split_once(':') {
            let nums: Vec<f32> = rest
                .trim()
                .trim_matches(['[', ']'])
                .split(',')
                .filter_map(|v| v.trim().parse().ok())
                .collect();
            if nums.len() >= 2 {
                points.push((
                    clean_label(label),
                    nums[0].clamp(0.0, 1.0),
                    nums[1].clamp(0.0, 1.0),
                ));
            }
        }
        if points.len() >= 128 {
            break;
        }
    }
    if points.is_empty() {
        return None;
    }
    let mut canvas = Canvas::new(660.0, 600.0);
    canvas.title(&title);
    canvas.rect(80.0, 65.0, 500.0, 460.0, "#f8fafc", "#9aacc3", 2.0);
    canvas.line(330.0, 65.0, 330.0, 525.0, "#c1ccda", true, false);
    canvas.line(80.0, 295.0, 580.0, 295.0, "#c1ccda", true, false);
    for (index, (label, x, y)) in points.iter().enumerate() {
        let px = 80.0 + x * 500.0;
        let py = 525.0 - y * 460.0;
        canvas.circle(px, py, 7.0, PALETTE[index % PALETTE.len()], "#ffffff");
        canvas.text_at(px + 11.0, py - 8.0, label, 12.0, "#34435c", "start", false);
    }
    Some(canvas)
}

fn xy_chart(source: &str) -> Option<Canvas> {
    let mut title = "Chart".to_string();
    let mut series = Vec::new();
    for line in source.lines().map(str::trim) {
        if let Some(rest) = line.strip_prefix("title ") {
            title = clean_label(rest.trim_matches('"'));
        } else if let Some(rest) = line
            .strip_prefix("bar ")
            .or_else(|| line.strip_prefix("line "))
        {
            let values: Vec<f32> = rest
                .trim()
                .trim_matches(['[', ']'])
                .split(',')
                .filter_map(|v| v.trim().parse().ok())
                .filter(|v: &f32| v.is_finite())
                .collect();
            if !values.is_empty() {
                series.push(values);
            }
        }
        if series.len() >= 16 {
            break;
        }
    }
    if series.is_empty() {
        return None;
    }
    let max = series
        .iter()
        .flatten()
        .copied()
        .fold(0.0f32, f32::max)
        .max(1.0);
    let count = series.iter().map(Vec::len).max().unwrap_or(1);
    let mut canvas = Canvas::new(760.0, 480.0);
    canvas.title(&title);
    canvas.line(70.0, 390.0, 710.0, 390.0, "#9aacc3", false, false);
    canvas.line(70.0, 70.0, 70.0, 390.0, "#9aacc3", false, false);
    for (s, values) in series.iter().enumerate() {
        let color = PALETTE[s % PALETTE.len()];
        let mut previous = None;
        for (i, value) in values.iter().enumerate() {
            let x = 90.0 + i as f32 * (600.0 / count.max(1) as f32);
            let h = value / max * 290.0;
            if s == 0 {
                canvas.rect(
                    x,
                    390.0 - h,
                    (540.0 / count.max(1) as f32 / series.len() as f32).max(4.0),
                    h,
                    color,
                    color,
                    2.0,
                );
            } else {
                canvas.circle(x + 15.0, 390.0 - h, 4.0, color, color);
                if let Some((px, py)) = previous {
                    canvas.line(px, py, x + 15.0, 390.0 - h, color, false, false);
                }
                previous = Some((x + 15.0, 390.0 - h));
            }
        }
    }
    Some(canvas)
}

fn sankey(source: &str) -> Option<Canvas> {
    let mut graph = Graph {
        horizontal: true,
        ..Default::default()
    };
    for line in source.lines().skip(1).take(512) {
        let mut fields = line.trim().split(',');
        let (Some(from), Some(to), Some(value)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if value
            .trim()
            .parse::<f32>()
            .ok()
            .is_some_and(|v| v.is_finite() && v > 0.0)
        {
            let from = ensure_node(&mut graph, from);
            let to = ensure_node(&mut graph, to);
            if let (Some(from), Some(to)) = (from, to) {
                graph.edges.push(Edge {
                    from,
                    to,
                    label: value.trim().to_string(),
                    dashed: false,
                });
            }
        }
    }
    layout_graph(graph)
}
