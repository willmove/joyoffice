//! Flowchart syntax only. Separators inside node shapes and quoted labels are data.
use super::{Edge, Graph, MAX_EDGES, MAX_NODES, clean_label, ensure_node};

fn outside(line: &str) -> impl Iterator<Item = (usize, char)> + '_ {
    let mut depth = 0usize;
    let mut quoted = false;
    line.char_indices().filter(move |&(_, ch)| {
        match ch {
            '"' => quoted = !quoted,
            '[' | '(' | '{' if !quoted => depth += 1,
            ']' | ')' | '}' if !quoted => depth = depth.saturating_sub(1),
            _ => return depth == 0 && !quoted,
        }
        false
    })
}

pub(super) fn split_outside(line: &str, delimiter: char) -> impl Iterator<Item = &str> {
    let mut start = 0;
    outside(line)
        .filter_map(move |(at, ch)| (ch == delimiter).then_some(at))
        .chain(std::iter::once(line.len()))
        .map(move |end| {
            let item = &line[start..end];
            start = end + delimiter.len_utf8();
            item
        })
}

fn nodes(graph: &mut Graph, part: &str) -> Option<Vec<usize>> {
    let mut group = Vec::new();
    for spec in split_outside(part, '&') {
        let spec = spec.trim();
        let id = spec.split(['[', '(', '{']).next()?.trim_end();
        if group.len() >= MAX_NODES || id.is_empty() || id.contains(char::is_whitespace) {
            return None;
        }
        group.push(ensure_node(graph, spec)?);
    }
    Some(group)
}

fn next_link(line: &str) -> Option<usize> {
    outside(line).find_map(|(i, c)| {
        let tail = &line[i..];
        (matches!(c, '-' | '=' | '<')
            && ["--", "-.", "==", "<--", "<=="]
                .iter()
                .any(|s| tail.starts_with(s)))
        .then_some(i)
    })
}

/// Consume one operator and its optional label, leaving the next node group.
fn link(tail: &str) -> Option<(&str, &str, &str)> {
    for op in [
        "<-->", "<==>", "-.->", "-->", "==>", "---", "-.-", "===", "--o", "--x",
    ] {
        if let Some(right) = tail.strip_prefix(op) {
            let right = right.trim_start();
            let (label, right) = match right.strip_prefix('|') {
                Some(rest) => rest.split_once('|')?,
                None => ("", right),
            };
            return Some((op, label, right));
        }
    }
    for (first, last) in [("--", "-->"), ("--", "---"), ("-.", " .->"), ("==", "==>")] {
        if let Some(rest) = tail.strip_prefix(first)
            && let Some((label, right)) = rest.split_once(last)
        {
            return Some((last, label, right));
        }
    }
    None
}

pub(super) fn flow_edges(graph: &mut Graph, line: &str) -> Option<()> {
    let (left, mut tail) = line.split_at(next_link(line).unwrap_or(line.len()));
    let mut from = nodes(graph, left)?;
    while !tail.is_empty() {
        let (op, label, rest) = link(tail)?;
        let (right, remaining) = rest.split_at(next_link(rest).unwrap_or(rest.len()));
        let to = nodes(graph, right)?;
        if label.len() > 1024 || graph.edges.len() + from.len() * to.len() > MAX_EDGES {
            return None;
        }
        for &a in &from {
            for &b in &to {
                graph.edges.push(Edge {
                    from: a,
                    to: b,
                    label: clean_label(label),
                    dashed: op.contains('.'),
                    arrow: op.ends_with('>'),
                    both: op.starts_with('<'),
                });
            }
        }
        from = to;
        tail = remaining;
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cycles_keep_separate_ranks_and_a_return_edge() {
        let canvas = super::super::diagram(
            "flowchart LR\n%% comment; skip this too\nA [输入] --> B{通过？} --> C[输出]\nB -->|重试| A",
        ).unwrap();
        assert!(canvas.width > canvas.height);
        assert_eq!(canvas.body.matches("marker-end=").count(), 3);
        assert!(canvas.body.contains("重试"));
    }

    #[test]
    fn chains_share_the_intermediate_nodes_and_preserve_labels() {
        let mut graph = Graph::default();
        assert!(
            flow_edges(
                &mut graph,
                r#"foo["A; B & C --> D"] -->|通过| o & two:::hot -. retry .-> done"#
            )
            .is_some()
        );
        assert_eq!(graph.nodes.len(), 4);
        assert_eq!(graph.nodes[0].label, "A; B & C --> D");
        assert_eq!(graph.nodes[1].id, "o");
        assert_eq!(graph.edges.len(), 4);
        assert_eq!(graph.edges[0].label, "通过");
        assert_eq!(graph.edges[2].label, "retry");
        assert!(graph.edges[2].dashed);
        assert_eq!(graph.edges[0].to, graph.edges[2].from);
        assert!(flow_edges(&mut graph, "done --- last").is_some());
        assert!(!graph.edges[4].arrow);
        assert!(flow_edges(&mut graph, "a -->").is_none());
    }
}
