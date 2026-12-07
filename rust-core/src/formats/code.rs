use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, DocFormat, ParsedDocument, TocItem};
use quick_xml::Reader;

pub fn parse(filename: &str, data: &[u8], format: DocFormat) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let (html_body, toc, warnings) = render_with_meta(&source, format);

    Ok(ParsedDocument {
        format,
        title: filename.to_string(),
        author: None,
        html_body,
        plain_text: source.clone(),
        toc,
        page_count: 1,
        editable_source: Some(source),
        warnings,
    })
}

pub fn render_preview(source: &str, format: DocFormat) -> String {
    render_with_meta(source, format).0
}

fn render_with_meta(source: &str, format: DocFormat) -> (String, Vec<TocItem>, Vec<String>) {
    let mut warnings = Vec::new();
    match format {
        DocFormat::Txt => {
            let mut out = String::from("<article class=\"txt-doc\">");
            for para in source.split("\n\n") {
                let p = para.trim();
                if !p.is_empty() {
                    out.push_str(&format!("<p>{}</p>\n", escape_html(p).replace('\n', "<br/>")));
                }
            }
            out.push_str("</article>");
            return (out, Vec::new(), warnings);
        }
        DocFormat::Xml => {
            let mut reader = Reader::from_str(source);
            loop {
                match reader.read_event() {
                    Ok(quick_xml::events::Event::Eof) => break,
                    Err(e) => {
                        warnings.push(format!("Предупреждение XML: {e}"));
                        break;
                    }
                    _ => {}
                }
            }
        }
        DocFormat::Yaml => {
            if source.lines().any(|l| l.starts_with('\t')) {
                warnings.push("Предупреждение YAML: в отступах обнаружена табуляция (рекомендуются пробелы).".into());
            }
        }
        _ => {}
    }

    let keywords: &[&str] = match format {
        DocFormat::Py => &[
            "def", "class", "import", "from", "as", "return", "if", "elif", "else",
            "for", "while", "in", "try", "except", "finally", "with", "async", "await",
            "yield", "lambda", "pass", "break", "continue", "True", "False", "None",
        ],
        DocFormat::Tsx => &[
            "import", "export", "from", "default", "function", "const", "let", "var",
            "type", "interface", "class", "extends", "implements", "return", "if", "else",
            "for", "while", "switch", "case", "async", "await", "try", "catch", "true",
            "false", "null", "undefined", "React",
        ],
        DocFormat::Yaml => &["true", "false", "null", "yes", "no"],
        _ => &[],
    };

    let mut toc = Vec::new();
    let mut out = String::from("<pre class=\"code-view\">");

    for (idx, line) in source.lines().take(12_000).enumerate() {
        let ln = idx + 1;
        let trimmed = line.trim_start();
        let is_toc_anchor = (format == DocFormat::Py && (trimmed.starts_with("def ") || trimmed.starts_with("class ")))
            || (format == DocFormat::Tsx
                && (trimmed.starts_with("export ")
                    || trimmed.starts_with("function ")
                    || trimmed.starts_with("interface ")
                    || trimmed.starts_with("class ")))
            || (format == DocFormat::Yaml && !line.starts_with(' ') && trimmed.contains(':') && !trimmed.starts_with('#'));

        if is_toc_anchor {
            let anchor = format!("code-ln-{ln}");
            let label: String = trimmed.chars().take(48).collect();
            toc.push(TocItem {
                title: label,
                anchor: anchor.clone(),
                level: 1,
            });
            out.push_str(&format!("<div id=\"{anchor}\">"));
        } else {
            out.push_str("<div>");
        }
        out.push_str(&format!("<span class=\"ln\">{ln:>4}</span> "));
        out.push_str(&highlight_line(line, keywords, format));
        out.push_str("</div>\n");
    }
    out.push_str("</pre>");
    (out, toc, warnings)
}

fn highlight_line(line: &str, keywords: &[&str], format: DocFormat) -> String {
    if format == DocFormat::Xml {
        return escape_html(line);
    }

    let comment_marker = match format {
        DocFormat::Py | DocFormat::Yaml => "#",
        DocFormat::Tsx => "//",
        _ => "",
    };

    let (code_part, comment_part) = if !comment_marker.is_empty() {
        if let Some(pos) = find_comment_outside_quotes(line, comment_marker) {
            (&line[..pos], Some(&line[pos..]))
        } else {
            (line, None)
        }
    } else {
        (line, None)
    };

    let mut out = String::with_capacity(line.len() + 32);
    let chars: Vec<char> = code_part.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '"' || ch == '\'' || ch == '`' {
            let quote = ch;
            let start = i;
            i += 1;
            while i < chars.len() {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    i += 2;
                    continue;
                }
                if chars[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            out.push_str(&format!("<span class=\"c-str\">{}</span>", escape_html(&s)));
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if keywords.contains(&word.as_str()) {
                out.push_str(&format!("<span class=\"c-kw\">{}</span>", escape_html(&word)));
            } else {
                out.push_str(&escape_html(&word));
            }
            continue;
        }
        if ch.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '.') {
                i += 1;
            }
            let num: String = chars[start..i].iter().collect();
            out.push_str(&format!("<span class=\"c-num\">{}</span>", escape_html(&num)));
            continue;
        }
        out.push_str(&escape_html(&ch.to_string()));
        i += 1;
    }

    if let Some(c) = comment_part {
        out.push_str(&format!("<span class=\"c-com\">{}</span>", escape_html(c)));
    }
    out
}

fn find_comment_outside_quotes(line: &str, marker: &str) -> Option<usize> {
    let mut in_q: Option<char> = None;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if let Some(q) = in_q {
            if ch == q {
                in_q = None;
            }
        } else if ch == '"' || ch == '\'' || ch == '`' {
            in_q = Some(ch);
        } else if line[idx..].starts_with(marker) {
            return Some(idx);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_python_tsx_yaml_xml_and_txt() {
        let py = "def hello(name):\n    return f'hi {name}' # greet\n";
        let doc = parse("app.py", py.as_bytes(), DocFormat::Py).unwrap();
        assert_eq!(doc.toc.len(), 1);
        assert!(doc.html_body.contains("class=\"c-kw\">def</span>"));

        let yml = "name: skill\nenabled: true # ok\n";
        let ydoc = parse("cfg.yaml", yml.as_bytes(), DocFormat::Yaml).unwrap();
        assert!(ydoc.warnings.is_empty());
        assert!(ydoc.html_body.contains("class=\"c-kw\">true</span>"));

        let txt = "Привет, мир!\n\nВторой абзац.";
        let tdoc = parse("note.txt", txt.as_bytes(), DocFormat::Txt).unwrap();
        assert!(tdoc.html_body.contains("<p>Привет, мир!</p>"));
    }
}
