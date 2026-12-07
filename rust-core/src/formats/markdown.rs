use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, strip_html_tags, DocFormat, ParsedDocument, TocItem};
use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let (html_body, toc, title) = render_markdown_with_toc(&source);
    let plain_text = strip_html_tags(&html_body);
    Ok(ParsedDocument {
        format: DocFormat::Markdown,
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
    render_markdown_with_toc(source).0
}

fn render_markdown_with_toc(source: &str) -> (String, Vec<TocItem>, Option<String>) {
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_FOOTNOTES);
    opts.insert(Options::ENABLE_STRIKETHROUGH);
    opts.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(source, opts);
    let mut events: Vec<Event> = Vec::new();
    let mut toc: Vec<TocItem> = Vec::new();
    let mut first_h1: Option<String> = None;

    let mut in_mermaid = false;
    let mut mermaid_buf = String::new();
    let mut heading_level: Option<u32> = None;
    let mut heading_text = String::new();
    let mut heading_idx = 0u32;

    for ev in parser {
        match ev {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(ref lang)))
                if lang.trim().eq_ignore_ascii_case("mermaid") =>
            {
                in_mermaid = true;
                mermaid_buf.clear();
            }
            Event::End(TagEnd::CodeBlock) if in_mermaid => {
                in_mermaid = false;
                let escaped = escape_html(mermaid_buf.trim());
                events.push(Event::Html(
                    format!("<div class=\"mermaid-wrap\"><div class=\"mermaid\">{escaped}</div></div>\n")
                        .into(),
                ));
            }
            Event::Text(ref t) if in_mermaid => {
                mermaid_buf.push_str(t);
            }
            Event::Start(Tag::Heading { level, .. }) => {
                let lvl = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                heading_level = Some(lvl);
                heading_text.clear();
                events.push(ev);
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some(lvl) = heading_level.take() {
                    heading_idx += 1;
                    let anchor = format!("md-h-{heading_idx}");
                    let clean_title = heading_text.trim().to_string();
                    if lvl == 1 && first_h1.is_none() && !clean_title.is_empty() {
                        first_h1 = Some(clean_title.clone());
                    }
                    if !clean_title.is_empty() {
                        toc.push(TocItem {
                            title: clean_title,
                            anchor: anchor.clone(),
                            level: lvl,
                        });
                    }
                    // Insert anchor marker right before closing heading tag
                    events.push(Event::Html(format!("<span id=\"{anchor}\"></span>").into()));
                }
                events.push(ev);
            }
            Event::Text(ref t) if heading_level.is_some() => {
                heading_text.push_str(t);
                events.push(ev);
            }
            Event::Code(ref c) if heading_level.is_some() => {
                heading_text.push_str(c);
                events.push(ev);
            }
            other => events.push(other),
        }
    }

    let mut html_out = String::new();
    pulldown_cmark::html::push_html(&mut html_out, events.into_iter());
    (format!("<article class=\"md-doc\">{html_out}</article>"), toc, first_h1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_tables_mermaid_and_math() {
        let md = "# Заголовок\n\nФормула $E = mc^2$.\n\n```mermaid\ngraph TD\nA-->B\n```\n";
        let doc = parse("note.md", md.as_bytes()).unwrap();
        assert_eq!(doc.title, "Заголовок");
        assert!(doc.html_body.contains("class=\"mermaid\""));
        assert!(doc.html_body.contains("$E = mc^2$"));
        assert_eq!(doc.toc.len(), 1);
    }
}
