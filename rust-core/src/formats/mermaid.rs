use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, DocFormat, ParsedDocument};

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let html_body = render_preview(&source)?;
    Ok(ParsedDocument {
        format: DocFormat::Mermaid,
        title: filename.to_string(),
        author: None,
        html_body,
        plain_text: source.clone(),
        toc: Vec::new(),
        page_count: 1,
        editable_source: Some(source),
        warnings: Vec::new(),
    })
}

pub fn render_preview(source: &str) -> Result<String, ReaderError> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(ReaderError::InvalidData {
            msg: "Empty Mermaid diagram".into(),
        });
    }
    Ok(format!(
        "<div class=\"mermaid-standalone\"><div class=\"mermaid\">{}</div></div>",
        escape_html(trimmed)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_mermaid_diagram() {
        let doc = parse("flow.mmd", b"sequenceDiagram\nAlice->>Bob: Hi").unwrap();
        assert!(doc.html_body.contains("class=\"mermaid\""));
        assert!(doc.html_body.contains("Alice-&gt;&gt;Bob: Hi"));
    }
}
