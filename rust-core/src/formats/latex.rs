use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, strip_html_tags, DocFormat, ParsedDocument, TocItem};

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let (html_body, toc, title, author) = render_latex(&source);
    let plain_text = strip_html_tags(&html_body);
    Ok(ParsedDocument {
        format: DocFormat::Latex,
        title: title.unwrap_or_else(|| filename.to_string()),
        author,
        html_body,
        plain_text,
        toc,
        page_count: 1,
        editable_source: Some(source),
        warnings: Vec::new(),
    })
}

pub fn render_preview(source: &str) -> String {
    render_latex(source).0
}

fn extract_braced_arg(s: &str, cmd: &str) -> Option<String> {
    let pos = s.find(cmd)?;
    let rest = &s[pos + cmd.len()..];
    let rest = rest.trim_start();
    if !rest.starts_with('{') {
        return None;
    }
    let mut depth = 0usize;
    let mut out = String::new();
    for ch in rest.chars() {
        match ch {
            '{' => {
                if depth > 0 {
                    out.push(ch);
                }
                depth += 1;
            }
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(out);
                }
                out.push(ch);
            }
            _ if depth > 0 => out.push(ch),
            _ => {}
        }
    }
    None
}

fn replace_inline_macros(input: &str) -> String {
    let mut s = input.to_string();
    for (cmd, open, close) in [
        ("\\textbf{", "<strong>", "</strong>"),
        ("\\textit{", "<em>", "</em>"),
        ("\\emph{", "<em>", "</em>"),
        ("\\texttt{", "<code>", "</code>"),
        ("\\underline{", "<u>", "</u>"),
    ] {
        while let Some(start) = s.find(cmd) {
            let after = &s[start + cmd.len()..];
            let mut depth = 1usize;
            let mut end_rel = None;
            for (idx, ch) in after.char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end_rel = Some(idx);
                            break;
                        }
                    }
                    _ => {}
                }
            }
            let Some(end) = end_rel else { break };
            let inner = after[..end].to_string();
            let full_end = start + cmd.len() + end + 1;
            s.replace_range(start..full_end, &format!("{open}{inner}{close}"));
        }
    }
    s
}

fn render_latex(source: &str) -> (String, Vec<TocItem>, Option<String>, Option<String>) {
    let title = extract_braced_arg(source, "\\title");
    let author = extract_braced_arg(source, "\\author");

    // Strip preamble if \begin{document} exists
    let body = if let Some(pos) = source.find("\\begin{document}") {
        let rest = &source[pos + "\\begin{document}".len()..];
        rest.split("\\end{document}").next().unwrap_or(rest)
    } else {
        source
    };

    let mut html = String::from("<article class=\"latex-doc\">");
    if let Some(ref t) = title {
        html.push_str(&format!("<h1 class=\"latex-title\">{}</h1>", escape_html(t)));
    }
    if let Some(ref a) = author {
        html.push_str(&format!("<p class=\"latex-author\">{}</p>", escape_html(a)));
    }

    let mut toc = Vec::new();
    let mut heading_idx = 0u32;
    let mut in_math_env = false;
    let mut in_list: Option<&str> = None;
    let mut para_buf = String::new();

    let flush_para = |buf: &mut String, out: &mut String| {
        let trimmed = buf.trim();
        if !trimmed.is_empty() {
            let escaped = escape_html(trimmed);
            let formatted = replace_inline_macros(&escaped);
            out.push_str(&format!("<p>{formatted}</p>\n"));
        }
        buf.clear();
    };

    for raw_line in body.lines() {
        let line_no_comment = match raw_line.find('%') {
            Some(idx) if idx == 0 || raw_line.as_bytes()[idx - 1] != b'\\' => &raw_line[..idx],
            _ => raw_line,
        };
        let trimmed = line_no_comment.trim();

        if trimmed.starts_with("\\maketitle") || trimmed.starts_with("\\tableofcontents") {
            continue;
        }

        // Preserve math environments verbatim for KaTeX auto-render
        if trimmed.starts_with("\\begin{equation")
            || trimmed.starts_with("\\begin{align")
            || trimmed.starts_with("\\begin{gather")
            || trimmed.starts_with("$$")
            || trimmed.starts_with("\\[")
        {
            flush_para(&mut para_buf, &mut html);
            if trimmed.starts_with("\\begin{") {
                in_math_env = true;
            }
            html.push_str("<div class=\"math-block\">");
            html.push_str(&escape_html(trimmed));
            if !in_math_env && (trimmed.ends_with("$$") && trimmed.len() > 2 || trimmed.ends_with("\\]")) {
                html.push_str("</div>\n");
            } else if !in_math_env {
                in_math_env = true;
                html.push('\n');
            } else {
                html.push('\n');
            }
            continue;
        }

        if in_math_env {
            html.push_str(&escape_html(trimmed));
            html.push('\n');
            if trimmed.starts_with("\\end{equation")
                || trimmed.starts_with("\\end{align")
                || trimmed.starts_with("\\end{gather")
                || trimmed.ends_with("$$")
                || trimmed.ends_with("\\]")
            {
                in_math_env = false;
                html.push_str("</div>\n");
            }
            continue;
        }

        if trimmed.starts_with("\\begin{itemize}") {
            flush_para(&mut para_buf, &mut html);
            in_list = Some("ul");
            html.push_str("<ul>\n");
            continue;
        }
        if trimmed.starts_with("\\begin{enumerate}") {
            flush_para(&mut para_buf, &mut html);
            in_list = Some("ol");
            html.push_str("<ol>\n");
            continue;
        }
        if trimmed.starts_with("\\end{itemize}") || trimmed.starts_with("\\end{enumerate}") {
            flush_para(&mut para_buf, &mut html);
            if let Some(tag) = in_list.take() {
                html.push_str(&format!("</{tag}>\n"));
            }
            continue;
        }
        if let Some(item_rest) = trimmed.strip_prefix("\\item") {
            flush_para(&mut para_buf, &mut html);
            let formatted = replace_inline_macros(&escape_html(item_rest.trim()));
            html.push_str(&format!("<li>{formatted}</li>\n"));
            continue;
        }

        let heading = extract_braced_arg(trimmed, "\\section*")
            .or_else(|| extract_braced_arg(trimmed, "\\section"))
            .map(|t| (2u32, t))
            .or_else(|| {
                extract_braced_arg(trimmed, "\\subsection*")
                    .or_else(|| extract_braced_arg(trimmed, "\\subsection"))
                    .map(|t| (3u32, t))
            })
            .or_else(|| {
                extract_braced_arg(trimmed, "\\subsubsection")
                    .map(|t| (4u32, t))
            });

        if let Some((lvl, h_title)) = heading {
            flush_para(&mut para_buf, &mut html);
            heading_idx += 1;
            let anchor = format!("tex-h-{heading_idx}");
            toc.push(TocItem {
                title: h_title.clone(),
                anchor: anchor.clone(),
                level: lvl,
            });
            html.push_str(&format!(
                "<h{lvl} id=\"{anchor}\">{}</h{lvl}>\n",
                escape_html(&h_title)
            ));
            continue;
        }

        if trimmed.is_empty() {
            flush_para(&mut para_buf, &mut html);
        } else {
            if !para_buf.is_empty() {
                para_buf.push(' ');
            }
            para_buf.push_str(trimmed);
        }
    }

    flush_para(&mut para_buf, &mut html);
    if let Some(tag) = in_list.take() {
        html.push_str(&format!("</{tag}>\n"));
    }
    html.push_str("</article>");
    (html, toc, title, author)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_latex_sections_and_math() {
        let tex = r#"
\documentclass{article}
\title{Теория поля}
\author{А. Иванов}
\begin{document}
\section{Введение}
Пусть задана энергия $\int_0^1 x^2 dx$.
\begin{itemize}
\item Первый \textbf{пункт}
\end{itemize}
\end{document}
"#;
        let doc = parse("paper.tex", tex.as_bytes()).unwrap();
        assert_eq!(doc.title, "Теория поля");
        assert_eq!(doc.author.as_deref(), Some("А. Иванов"));
        assert_eq!(doc.toc.len(), 1);
        assert!(doc.html_body.contains("<strong>пункт</strong>"));
        assert!(doc.html_body.contains("$\\int_0^1 x^2 dx$"));
    }
}
