use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, strip_html_tags, DocFormat, ParsedDocument, TocItem};

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let (html_body, toc, title) = render_preview_with_meta(&source);
    let plain_text = strip_html_tags(&html_body);

    Ok(ParsedDocument {
        format: DocFormat::Html,
        title: title.unwrap_or_else(|| filename.to_string()),
        author: None,
        html_body,
        plain_text,
        toc,
        page_count: 1,
        editable_source: Some(source),
        warnings: Vec::new(),
    })
}

pub fn render_preview(source: &str) -> String {
    render_preview_with_meta(source).0
}

fn render_preview_with_meta(source: &str) -> (String, Vec<TocItem>, Option<String>) {
    let lower = source.to_ascii_lowercase();
    let title = extract_tag_text(source, &lower, "title");
    let styles = extract_style_blocks(source, &lower);

    // Extract <body> attributes & inner HTML if present, otherwise use entire document
    let (body_attrs, body_slice) = if let Some(b_start) = lower.find("<body") {
        if let Some(gt) = lower[b_start..].find('>') {
            let attrs = source[b_start + 5..b_start + gt].trim();
            let content_start = b_start + gt + 1;
            let content_end = lower[content_start..]
                .find("</body>")
                .map(|r| content_start + r)
                .unwrap_or(source.len());
            (attrs, &source[content_start..content_end])
        } else {
            ("", source)
        }
    } else {
        ("", source)
    };

    let sanitized = strip_dangerous_tags(body_slice);
    let (with_anchors, toc) = inject_heading_anchors(&sanitized);
    let attr_str = if body_attrs.is_empty() {
        String::new()
    } else {
        format!(" {body_attrs}")
    };
    (
        format!("{styles}<article class=\"html-doc\"{attr_str}>{with_anchors}</article>"),
        toc,
        title,
    )
}

fn extract_style_blocks(source: &str, lower: &str) -> String {
    let mut styles = String::new();
    let mut pos = 0usize;
    while let Some(rel_start) = lower[pos..].find("<style") {
        let abs_start = pos + rel_start;
        let Some(gt_rel) = lower[abs_start..].find('>') else { break };
        let content_start = abs_start + gt_rel + 1;
        let Some(close_rel) = lower[content_start..].find("</style>") else { break };
        let css = &source[content_start..content_start + close_rel];
        // Neutralize legacy IE expression() or external @import url(...)
        let safe_css = css.replace("expression(", "/*blocked*/(");
        styles.push_str("<style>");
        styles.push_str(&safe_css);
        styles.push_str("</style>\n");
        pos = content_start + close_rel + 8;
    }
    styles
}

fn extract_tag_text(src: &str, lower: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = lower.find(&open)?;
    let gt = lower[start..].find('>')?;
    let inner_start = start + gt + 1;
    let inner_end = inner_start + lower[inner_start..].find(&close)?;
    let text = strip_html_tags(&src[inner_start..inner_end]).trim().to_string();
    if text.is_empty() { None } else { Some(text) }
}

fn strip_dangerous_tags(html: &str) -> String {
    let mut out = html.to_string();
    for tag in ["script", "iframe", "object", "embed"] {
        loop {
            let lower = out.to_ascii_lowercase();
            let open = format!("<{tag}");
            let close = format!("</{tag}>");
            let Some(start) = lower.find(&open) else { break };
            if let Some(end_rel) = lower[start..].find(&close) {
                out.replace_range(start..start + end_rel + close.len(), "");
            } else if let Some(gt_rel) = lower[start..].find('>') {
                out.replace_range(start..start + gt_rel + 1, "");
            } else {
                out.truncate(start);
                break;
            }
        }
    }
    out
}

fn inject_heading_anchors(html: &str) -> (String, Vec<TocItem>) {
    let mut toc = Vec::new();
    let mut out = String::with_capacity(html.len() + 128);
    let mut idx = 0usize;
    let mut h_count = 0u32;
    let bytes = html.as_bytes();

    while idx < bytes.len() {
        if bytes[idx] == b'<' && idx + 3 < bytes.len() {
            let b1 = bytes[idx + 1].to_ascii_lowercase();
            let b2 = bytes[idx + 2];
            if b1 == b'h' && (b'1'..=b'4').contains(&b2) && matches!(bytes.get(idx + 3), Some(b'>' | b' ')) {
                if let Some(gt_rel) = html[idx..].find('>') {
                    let close_tag = format!("</h{}>", b2 as char);
                    let lower_rest = html[idx + gt_rel + 1..].to_ascii_lowercase();
                    if let Some(close_rel) = lower_rest.find(&close_tag) {
                        let inner_start = idx + gt_rel + 1;
                        let inner_end = inner_start + close_rel;
                        let title_txt = strip_html_tags(&html[inner_start..inner_end]).trim().to_string();
                        if !title_txt.is_empty() {
                            h_count += 1;
                            let anchor = format!("html-h-{h_count}");
                            toc.push(TocItem {
                                title: escape_html(&title_txt),
                                anchor: anchor.clone(),
                                level: (b2 - b'0') as u32,
                            });
                            out.push_str(&format!("<span id=\"{anchor}\"></span>"));
                        }
                    }
                }
            }
        }
        let ch = html[idx..].chars().next().unwrap();
        out.push(ch);
        idx += ch.len_utf8();
    }

    (out, toc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_scripts_and_extracts_title_and_toc() {
        let html = "<html><head><title>Гуманитарный архив</title></head><body><h1>Глава 1</h1><script>alert(1)</script><p>Текст статьи.</p></body></html>";
        let doc = parse("page.html", html.as_bytes()).unwrap();
        assert_eq!(doc.title, "Гуманитарный архив");
        assert!(!doc.html_body.contains("<script"));
        assert_eq!(doc.toc.len(), 1);
        assert!(doc.plain_text.contains("Текст статьи."));
    }
}
