//! Markion's offline RaTeX pipeline adapted for JoyWord's paginated scene.
//! Keep supported formulas as native, editable OMML. When extra TeX features
//! are needed, carry the original LaTeX on the drawing for Markdown export.
use super::Inline;
use super::graphics::Budget;

const DISPLAY: &str = "joyoffice:latex:display\n";
const INLINE: &str = "joyoffice:latex:inline\n";

pub(super) fn source(alt: &str, in_table: bool) -> Option<String> {
    let (tex, display) = alt
        .strip_prefix(DISPLAY)
        .map(|s| (s, true))
        .or_else(|| alt.strip_prefix(INLINE).map(|s| (s, false)))?;
    if tex.len() > 16 << 10 || tex.contains('$') || tex.is_empty() {
        return None;
    }
    if in_table {
        return Some(format!(
            "${}$",
            tex.replace('|', "\\|").replace(['\r', '\n'], " ")
        ));
    }
    if display {
        Some(format!("$$\n{tex}\n$$"))
    } else if !tex.contains(['\n', '\r']) {
        Some(format!("${tex}$"))
    } else {
        None
    }
}

pub(super) fn equation(latex: &str, display: bool, budget: &mut Budget) -> Inline {
    // The native equation editor tolerates a missing closing brace while
    // typing. In a document, don't turn an incomplete draft into valid math.
    if !balanced_groups(latex) {
        return Inline::Text(
            latex.to_owned(),
            super::Fmt {
                code: true,
                ..Default::default()
            },
        );
    }
    let nodes = joyword_model::math_latex::parse_latex(latex);
    let linear = joyword_model::math::to_linear(&nodes);
    #[cfg(not(target_arch = "wasm32"))]
    if needs_typesetting(latex, &linear, display) && budget.formulas < 256 && bounded(latex) {
        budget.formulas += 1;
        if let Some(svg) = super::graphics::guarded(|| typeset(latex, display))
            && let Some(mut image) = budget.raster(&svg, true)
        {
            image.alt = format!("{}{latex}", if display { DISPLAY } else { INLINE });
            return Inline::Image(image);
        }
    }
    #[cfg(target_arch = "wasm32")]
    let _ = budget;
    Inline::Equation {
        linear,
        display,
        math: joyword_model::math::Math {
            nodes,
            ..Default::default()
        },
    }
}

fn balanced_groups(tex: &str) -> bool {
    let mut depth = 0usize;
    let mut escaped = false;
    for c in tex.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match c {
            '\\' => escaped = true,
            '{' => depth += 1,
            '}' if depth == 0 => return false,
            '}' => depth -= 1,
            _ => {}
        }
    }
    depth == 0
}

#[cfg(not(target_arch = "wasm32"))]
fn needs_typesetting(tex: &str, linear: &str, display: bool) -> bool {
    // The native parser retains unknown control words verbatim. Some known
    // constructs also need features absent from its matrix/spacing model.
    linear
        .as_bytes()
        .windows(2)
        .any(|c| c[0] == b'\\' && c[1].is_ascii_alphabetic())
        || [
            r"\color",
            r"\textcolor",
            r"\cancel",
            r"\xrightarrow",
            r"\xleftarrow",
            r"\hline",
            r"\hdashline",
            r"\tag",
            r"\substack",
            r"\begin{alignedat",
            r"\begin{gathered",
            r"\begin{smallmatrix",
            r"\begin{array",
            r"\begin{dcases",
            r"\begin{rcases",
        ]
        .iter()
        .any(|p| tex.contains(p))
        || (display
            && (tex.contains(r"\begin{cases}")
                || tex.contains(r"\begin{aligned}")
                || tex.contains(r"\underbrace")
                || tex.contains(r"\overbrace")
                || tex.matches(r"\frac").count() >= 3
                || (tex.contains(r"\begin{") && tex.contains(r"\text{"))))
}

#[cfg(not(target_arch = "wasm32"))]
fn bounded(tex: &str) -> bool {
    if tex.len() > 16 << 10
        || tex.contains('$')
        || tex.matches('\\').count() > 512
        || tex.matches('&').count() > 512
        || tex.matches(r"\begin").count() > 24
    {
        return false;
    }
    let mut depth = 0usize;
    for ch in tex.chars() {
        match ch {
            '{' | '[' => depth += 1,
            '}' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
        if depth > 32 {
            return false;
        }
    }
    // No user macro expansion, embedded HTML, links or I/O primitives.
    for tail in tex.split('\\').skip(1) {
        let cmd = tail
            .split(|ch: char| !ch.is_ascii_alphabetic())
            .next()
            .unwrap_or("");
        if matches!(
            cmd,
            "input"
                | "include"
                | "includegraphics"
                | "href"
                | "url"
                | "htmlClass"
                | "htmlId"
                | "htmlStyle"
                | "htmlData"
                | "def"
                | "gdef"
                | "edef"
                | "xdef"
                | "newcommand"
                | "renewcommand"
                | "providecommand"
                | "let"
                | "futurelet"
                | "expandafter"
                | "csname"
                | "write"
                | "read"
                | "require"
        ) {
            return false;
        }
    }
    true
}

#[cfg(not(target_arch = "wasm32"))]
fn typeset(latex: &str, display: bool) -> Option<String> {
    use ratex_layout::{LayoutOptions, layout, to_display_list};
    use ratex_svg::{SvgOptions, render_to_svg};
    use ratex_types::math_style::MathStyle;
    let ast = ratex_parser::parse(latex).ok()?;
    let style = if display {
        MathStyle::Display
    } else {
        MathStyle::Text
    };
    let options = LayoutOptions::default().with_style(style);
    let list = to_display_list(&layout(&ast, &options));
    let font_size: f64 = if display { 13.5 } else { 11.0 };
    if !(0.0..=16384.0).contains(&(list.width * font_size))
        || !(0.0..=16384.0).contains(&((list.height + list.depth) * font_size))
    {
        return None;
    }
    let svg = render_to_svg(
        &list,
        &SvgOptions {
            font_size,
            padding: if display { 2. } else { 0.5 },
            stroke_width: (font_size / 26.).max(0.5),
            embed_glyphs: false,
            font_dir: String::new(),
        },
    );
    if svg.len() > 8 << 20
        || !svg.starts_with("<svg")
        || !(svg.contains("<text") || svg.contains("<path"))
    {
        return None;
    }
    let lower = svg.to_ascii_lowercase();
    if [
        "<script",
        "<foreignobject",
        "<image",
        "href=",
        "url(",
        "javascript:",
        "file:",
        " onload",
        " onclick",
        " onerror",
    ]
    .iter()
    .any(|s| lower.contains(s))
    {
        return None;
    }
    Some(svg)
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn advanced_math_preserves_both_sources() {
        let display = r"s_t = \begin{cases}x_1 & \text{首个读数} \\ \alpha x_t+(1-\alpha)s_{t-1}&\text{后续读数}\end{cases}";
        let inline = r"\color{blue}{x^2}";
        let md = format!("正文 ${inline}$ 和 $x^2$。\n\n$$\n{display}\n$$");
        let doc = crate::markdown::import(&md);
        let result = crate::markdown::export(&doc);
        assert_eq!(doc.media.len(), 2, "{result}");
        assert!(
            result.contains(inline) && result.contains(display),
            "{result}"
        );
        assert!(!result.contains("joyoffice:") && !result.contains("image.png"));
        assert_eq!(crate::markdown::import(&result).media.len(), 2);
    }
    #[test]
    fn aligned_source_retains_indentation_in_drawing() {
        let source = "\\begin{aligned}\ns &= a+b \\\\\n    &= c\n\\end{aligned}";
        let doc = crate::markdown::import(source);
        assert_eq!(doc.media.len(), 1);
        assert!(crate::markdown::export(&doc).contains(source));
    }

    #[test]
    fn incomplete_formulas_are_visible_while_editing() {
        let tex = r"\frac{unclosed}{formula";
        assert!(matches!(equation(tex,true,&mut Default::default()),Inline::Text(t,_) if t==tex));
        assert!(balanced_groups(r"\left\{x\in\mathbb{R}\right."));
        assert!(!balanced_groups(r"x}"));
    }

    #[test]
    fn math_limits_keep_the_native_fallback() {
        assert!(!bounded(&format!("{}x{}", "{".repeat(80), "}".repeat(80))));
        for hostile in [
            r"\def\x{\x}\x",
            r"\href{file:///path}{X}",
            r"\includegraphics{example}",
        ] {
            assert!(!bounded(hostile));
        }
        let mut budget = Budget::default();
        budget.formulas = 256;
        assert!(matches!(
            equation(r"\color{red}{x}", true, &mut budget),
            Inline::Equation { .. }
        ));
        assert!(matches!(
            equation(r"\frac{1}{2}", true, &mut Budget::default()),
            Inline::Equation { .. }
        ));
        assert!(typeset(r"\notacommand{x}", true).is_none());
    }
    #[test]
    fn display_variants_typeset_with_katex_fonts() {
        for example in [
            r"\begin{aligned}a&=b+c\\d&=e+f\end{aligned}",
            r"\left[\begin{array}{c|c}a&b\\\hline c&d\end{array}\right]",
            r"\underbrace{1+\dots+1}_{n}",
            r"\frac{1}{1+\frac{1}{1+\frac{1}{x}}}",
        ] {
            let rendered = equation(example, true, &mut Default::default());
            assert!(
                matches!(rendered, Inline::Image(ref image) if image.w > 8. && image.h > 4.),
                "{example}"
            );
        }
    }
}
