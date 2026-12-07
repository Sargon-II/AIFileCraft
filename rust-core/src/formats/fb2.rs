use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, strip_html_tags, DocFormat, ParsedDocument, TocItem};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::collections::HashMap;

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let xml = decode_text_smart(data);
    let mut reader = Reader::from_str(&xml);
    reader.config_mut().trim_text(false);

    let mut title: Option<String> = None;
    let mut author_parts: Vec<String> = Vec::new();
    let mut binaries: HashMap<String, (String, String)> = HashMap::new(); // id -> (mime, b64)
    let mut toc: Vec<TocItem> = Vec::new();

    let mut in_title_info = false;
    let mut in_author = false;
    let mut in_book_title = false;
    let mut in_body = false;
    let mut in_section_title = false;
    let mut section_depth = 0u32;
    let mut section_idx = 0u32;
    let mut pending_sec_title = String::new();

    let mut current_binary_id: Option<String> = None;
    let mut current_binary_mime = String::from("image/jpeg");
    let mut current_binary_data = String::new();

    let mut cur_tag = String::new();
    let mut body_html = String::from("<article class=\"ebook-doc fb2-doc\">");

    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                cur_tag = name.clone();
                match name.as_str() {
                    "title-info" => in_title_info = true,
                    "author" if in_title_info => in_author = true,
                    "book-title" if in_title_info => in_book_title = true,
                    "body" => in_body = true,
                    "section" if in_body => {
                        section_depth += 1;
                        section_idx += 1;
                        body_html.push_str(&format!("<section id=\"fb2-sec-{section_idx}\" class=\"fb2-section\">"));
                    }
                    "title" if in_body => {
                        in_section_title = true;
                        pending_sec_title.clear();
                        let h = (section_depth + 1).clamp(2, 5);
                        body_html.push_str(&format!("<h{h}>"));
                    }
                    "p" if in_body && !in_section_title => body_html.push_str("<p>"),
                    "emphasis" if in_body => body_html.push_str("<em>"),
                    "strong" if in_body => body_html.push_str("<strong>"),
                    "poem" | "cite" | "epigraph" if in_body => body_html.push_str("<blockquote>"),
                    "v" if in_body => body_html.push_str("<div class=\"verse\">"),
                    "binary" => {
                        let mut id = None;
                        let mut ctype = String::from("image/jpeg");
                        for attr in e.attributes().flatten() {
                            let val = String::from_utf8_lossy(&attr.value).into_owned();
                            match attr.key.as_ref() {
                                b"id" => id = Some(val),
                                b"content-type" => ctype = val,
                                _ => {}
                            }
                        }
                        current_binary_id = id;
                        current_binary_mime = ctype;
                        current_binary_data.clear();
                    }
                    "image" if in_body => emit_fb2_image(&e, &mut body_html),
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let name = e.local_name();
                if in_body && name.as_ref() == b"image" {
                    emit_fb2_image(&e, &mut body_html);
                } else if in_body && name.as_ref() == b"empty-line" {
                    body_html.push_str("<br/>");
                }
            }
            Ok(Event::Text(t)) => {
                let text = t.unescape().map(|c| c.into_owned()).unwrap_or_default();
                if current_binary_id.is_some() {
                    current_binary_data.push_str(text.trim());
                } else if in_book_title {
                    title = Some(format!("{}{}", title.unwrap_or_default(), text.trim()));
                } else if in_author
                    && matches!(cur_tag.as_str(), "first-name" | "middle-name" | "last-name")
                {
                    let trimmed = text.trim();
                    if !trimmed.is_empty() {
                        author_parts.push(trimmed.to_string());
                    }
                } else if in_body {
                    if in_section_title {
                        pending_sec_title.push_str(&text);
                    }
                    body_html.push_str(&escape_html(&text));
                }
            }
            Ok(Event::End(e)) => {
                let name = String::from_utf8_lossy(e.local_name().as_ref()).to_string();
                match name.as_str() {
                    "title-info" => in_title_info = false,
                    "author" => in_author = false,
                    "book-title" => in_book_title = false,
                    "body" => in_body = false,
                    "section" if in_body => {
                        section_depth = section_depth.saturating_sub(1);
                        body_html.push_str("</section>");
                    }
                    "title" if in_body && in_section_title => {
                        in_section_title = false;
                        let h = (section_depth + 1).clamp(2, 5);
                        body_html.push_str(&format!("</h{h}>"));
                        let clean = pending_sec_title.trim().to_string();
                        if !clean.is_empty() {
                            toc.push(TocItem {
                                title: clean,
                                anchor: format!("fb2-sec-{section_idx}"),
                                level: section_depth.max(1),
                            });
                        }
                    }
                    "p" if in_body && !in_section_title => body_html.push_str("</p>\n"),
                    "emphasis" if in_body => body_html.push_str("</em>"),
                    "strong" if in_body => body_html.push_str("</strong>"),
                    "poem" | "cite" | "epigraph" if in_body => body_html.push_str("</blockquote>"),
                    "v" if in_body => body_html.push_str("</div>"),
                    "binary" => {
                        if let Some(id) = current_binary_id.take() {
                            let clean_b64: String = current_binary_data
                                .chars()
                                .filter(|c| !c.is_whitespace())
                                .collect();
                            binaries.insert(id, (current_binary_mime.clone(), clean_b64));
                        }
                        current_binary_data.clear();
                    }
                    _ => {}
                }
                cur_tag.clear();
            }
            Ok(Event::Eof) => break,
            Err(e) => {
                return Err(ReaderError::InvalidData {
                    msg: format!("FB2 XML error: {e}"),
                });
            }
            _ => {}
        }
    }

    body_html.push_str("</article>");
    for (id, (mime, b64)) in binaries {
        let placeholder = format!("data-fb2-img=\"{id}\"");
        let replacement = format!("src=\"data:{mime};base64,{b64}\"");
        body_html = body_html.replace(&placeholder, &replacement);
    }

    let plain_text = strip_html_tags(&body_html);
    let author = if author_parts.is_empty() {
        None
    } else {
        Some(author_parts.join(" "))
    };

    let page_count = toc.len().max(1) as u32;
    Ok(ParsedDocument {
        format: DocFormat::Fb2,
        title: title.filter(|s| !s.is_empty()).unwrap_or_else(|| filename.to_string()),
        author,
        html_body: body_html,
        plain_text,
        toc,
        page_count,
        editable_source: None,
        warnings: Vec::new(),
    })
}

fn emit_fb2_image(e: &quick_xml::events::BytesStart<'_>, out: &mut String) {
    for attr in e.attributes().flatten() {
        if attr.key.as_ref().ends_with(b"href") {
            let val = String::from_utf8_lossy(&attr.value);
            let id = val.trim_start_matches('#');
            out.push_str(&format!("<img class=\"fb2-img\" data-fb2-img=\"{}\" alt=\"\"/>", escape_html(id)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fb2_metadata_sections_and_russian_text() {
        let fb2 = r#"<?xml version="1.0" encoding="utf-8"?>
<FictionBook xmlns="http://www.gribuser.ru/xml/fictionbook/2.0">
  <description><title-info>
    <author><first-name>Лев</first-name><last-name>Толстой</last-name></author>
    <book-title>Рассказ</book-title>
  </title-info></description>
  <body>
    <section><title><p>Глава 1</p></title><p>Текст с <emphasis>акцентом</emphasis>.</p></section>
  </body>
</FictionBook>"#;
        let doc = parse("story.fb2", fb2.as_bytes()).unwrap();
        assert_eq!(doc.title, "Рассказ");
        assert_eq!(doc.author.as_deref(), Some("Лев Толстой"));
        assert_eq!(doc.toc.len(), 1);
        assert_eq!(doc.toc[0].title, "Глава 1");
        assert!(doc.html_body.contains("<em>акцентом</em>"));
    }
}
