use super::{Fmt, Inline};
use joyword_model::Rgb;

pub(super) fn code_inlines(line: &str, language: Option<&str>) -> Vec<Inline> {
    let language = language.unwrap_or("").to_ascii_lowercase();
    let language = language.as_str();
    if line.is_empty() || matches!(language, "" | "text" | "txt" | "plain" | "plaintext") {
        return vec![Inline::Text(line.to_string(), Fmt::default())];
    }
    let hash_comment = matches!(
        language,
        "py" | "python"
            | "sh"
            | "bash"
            | "shell"
            | "zsh"
            | "yaml"
            | "yml"
            | "toml"
            | "rb"
            | "ruby"
            | "r"
            | "make"
            | "makefile"
            | "cmake"
            | "dockerfile"
            | "perl"
            | "elixir"
    );
    let sql = matches!(language, "sql" | "mysql" | "postgresql" | "sqlite");
    let slash_comment =
        !hash_comment && !sql && !matches!(language, "html" | "xml" | "svg" | "css");
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut at = 0usize;
    while let Some(&byte) = bytes.get(at) {
        let rest = line.get(at..).unwrap_or("");
        if (hash_comment && byte == b'#')
            || (sql && rest.starts_with("--"))
            || (slash_comment && rest.starts_with("//"))
        {
            push(&mut out, rest, Rgb(0x6A, 0x73, 0x7D));
            break;
        }
        if slash_comment && rest.starts_with("/*") {
            let end = rest.find("*/").map_or(rest.len(), |end| end + 2);
            push(
                &mut out,
                rest.get(..end).unwrap_or(rest),
                Rgb(0x6A, 0x73, 0x7D),
            );
            at += end;
            continue;
        }
        if matches!(language, "html" | "xml" | "svg") && rest.starts_with("<!--") {
            let end = rest.find("-->").map_or(rest.len(), |end| end + 3);
            push(
                &mut out,
                rest.get(..end).unwrap_or(rest),
                Rgb(0x6A, 0x73, 0x7D),
            );
            at += end;
            continue;
        }
        if matches!(byte, b'\'' | b'"' | b'`') {
            let quote = byte;
            let mut end = at + 1;
            let mut escaped = false;
            let mut closed = false;
            while let Some(&next) = bytes.get(end) {
                if !escaped && next == quote {
                    end += 1;
                    closed = true;
                    break;
                }
                escaped = next == b'\\' && !escaped;
                end += 1;
            }
            if closed {
                push(
                    &mut out,
                    line.get(at..end).unwrap_or(""),
                    Rgb(0xA3, 0x11, 0x45),
                );
                at = end;
                continue;
            }
        }
        if byte.is_ascii_digit() {
            let mut end = at + 1;
            while bytes.get(end).is_some_and(|b| {
                b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'+' | b'-')
            }) {
                end += 1;
            }
            push(
                &mut out,
                line.get(at..end).unwrap_or(""),
                Rgb(0x6F, 0x42, 0xC1),
            );
            at = end;
            continue;
        }
        if byte == b'_' || byte.is_ascii_alphabetic() || byte >= 0x80 {
            let mut end = at + 1;
            while bytes
                .get(end)
                .is_some_and(|b| *b == b'_' || b.is_ascii_alphanumeric() || *b >= 0x80)
            {
                end += 1;
            }
            let word = line.get(at..end).unwrap_or("");
            let color = if keyword(word, language) {
                Rgb(0x00, 0x5A, 0xB5)
            } else if word.chars().next().is_some_and(char::is_uppercase) {
                Rgb(0x24, 0x7A, 0x7A)
            } else {
                Rgb(0x24, 0x29, 0x2F)
            };
            push(&mut out, word, color);
            at = end;
            continue;
        }
        let ch = rest.chars().next().unwrap_or('\0');
        let end = at + ch.len_utf8();
        push(
            &mut out,
            line.get(at..end).unwrap_or(""),
            Rgb(0x24, 0x29, 0x2F),
        );
        at = end;
    }
    out
}

fn push(out: &mut Vec<Inline>, text: &str, color: Rgb) {
    if text.is_empty() {
        return;
    }
    let fmt = Fmt {
        code: true,
        color: Some(color),
        ..Default::default()
    };
    if let Some(Inline::Text(previous, previous_fmt)) = out.last_mut()
        && *previous_fmt == fmt
    {
        previous.push_str(text);
        return;
    }
    out.push(Inline::Text(text.to_string(), fmt));
}

fn keyword(word: &str, _language: &str) -> bool {
    const COMMON: &[&str] = &[
        "if",
        "else",
        "for",
        "while",
        "loop",
        "match",
        "switch",
        "case",
        "default",
        "break",
        "continue",
        "return",
        "in",
        "of",
        "new",
        "delete",
        "class",
        "struct",
        "enum",
        "interface",
        "extends",
        "implements",
        "trait",
        "type",
        "namespace",
        "package",
        "import",
        "from",
        "use",
        "using",
        "pub",
        "public",
        "private",
        "protected",
        "internal",
        "static",
        "const",
        "let",
        "var",
        "val",
        "mut",
        "fn",
        "function",
        "func",
        "def",
        "async",
        "await",
        "yield",
        "try",
        "catch",
        "finally",
        "throw",
        "throws",
        "except",
        "raise",
        "with",
        "as",
        "where",
        "impl",
        "self",
        "Self",
        "this",
        "super",
        "true",
        "false",
        "null",
        "None",
        "Some",
        "nil",
        "undefined",
        "void",
        "bool",
        "boolean",
        "char",
        "string",
        "String",
        "int",
        "float",
        "double",
        "number",
        "usize",
        "isize",
        "u8",
        "u16",
        "u32",
        "u64",
        "i8",
        "i16",
        "i32",
        "i64",
        "f32",
        "f64",
        "and",
        "or",
        "not",
        "is",
        "lambda",
        "pass",
        "global",
        "nonlocal",
        "export",
        "module",
        "require",
        "include",
        "template",
        "typename",
        "virtual",
        "override",
        "final",
        "unsafe",
        "move",
        "ref",
        "dyn",
        "crate",
        "mod",
        "do",
        "then",
        "end",
        "begin",
        "select",
        "insert",
        "update",
        "create",
        "alter",
        "drop",
        "table",
        "view",
        "index",
        "join",
        "left",
        "right",
        "inner",
        "outer",
        "group",
        "order",
        "by",
        "having",
        "limit",
        "offset",
        "values",
        "into",
        "distinct",
        "union",
        "all",
        "exists",
        "primary",
        "foreign",
        "key",
        "references",
        "cascade",
        "commit",
        "rollback",
    ];
    let lower = word.to_ascii_lowercase();
    COMMON.contains(&lower.as_str())
}

/// Reuse the importer's token colours when editing one native code paragraph.
/// Never overwrite user-applied rich formatting or unbounded pasted lines.
pub fn code_runs(p: &joyword_model::Paragraph) -> Option<Vec<joyword_model::Run>> {
    use joyword_model::{CharProps, Run};
    let lang = p.props.style.as_deref()?.strip_prefix("CodeLang-")?;
    if p.len() > 64 * 1024
        || !p.objects.is_empty()
        || p.runs.iter().any(|r| {
            r.props
                != (CharProps {
                    color: r.props.color,
                    ..Default::default()
                })
        })
    {
        return None;
    }
    let mut runs: Vec<Run> = Vec::new();
    let mut offset = 0;
    for item in code_inlines(&p.text, Some(lang)) {
        let Inline::Text(text, fmt) = item else {
            return None;
        };
        if text.is_empty() {
            continue;
        }
        if !p.text.get(offset..)?.starts_with(&text) {
            return None;
        }
        offset += text.len();
        let props = CharProps {
            color: fmt.color.map(joyword_model::TextColor::Rgb),
            ..Default::default()
        };
        if let Some(last) = runs.last_mut()
            && last.props == props
        {
            last.len += text.len();
        } else {
            runs.push(Run {
                len: text.len(),
                props,
            });
        }
    }
    (offset == p.len() && runs != p.runs).then_some(runs)
}
