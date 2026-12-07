use crate::error::ReaderError;
use crate::formats::{decode_text_smart, DocFormat, ParsedDocument};
use quick_xml::Reader;

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let html_body = render_preview(&source)?;
    Ok(ParsedDocument {
        format: DocFormat::Svg,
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
    let mut reader = Reader::from_str(source);
    reader.config_mut().trim_text(true);
    let mut found_svg = false;
    loop {
        match reader.read_event() {
            Ok(quick_xml::events::Event::Start(e)) | Ok(quick_xml::events::Event::Empty(e)) => {
                if e.local_name().as_ref().eq_ignore_ascii_case(b"svg") {
                    found_svg = true;
                }
            }
            Ok(quick_xml::events::Event::Eof) => break,
            Err(e) => {
                return Err(ReaderError::InvalidData {
                    msg: format!("Invalid SVG XML: {e}"),
                });
            }
            _ => {}
        }
    }
    if !found_svg {
        return Err(ReaderError::InvalidData {
            msg: "No <svg> root element found".into(),
        });
    }

    // Extract starting from <svg so XML prolog / DOCTYPE don't break inline HTML embedding
    let lower = source.to_ascii_lowercase();
    let svg_only = if let Some(idx) = lower.find("<svg") {
        &source[idx..]
    } else {
        source
    };
    let sanitized = strip_scripts(svg_only);
    let normalized = ensure_responsive_svg(&sanitized);
    Ok(format!("<div class=\"svg-stage\">{normalized}</div>"))
}

fn ensure_responsive_svg(svg: &str) -> String {
    let Some(gt) = svg.find('>') else {
        return svg.to_string();
    };
    let open_tag = &svg[..gt];
    let lower = open_tag.to_ascii_lowercase();
    if lower.contains("viewbox") {
        return svg.to_string();
    }
    let w = extract_attr_num(open_tag, "width");
    let h = extract_attr_num(open_tag, "height");
    if let (Some(wv), Some(hv)) = (w, h) {
        if wv > 0.0 && hv > 0.0 {
            let mut out = String::with_capacity(svg.len() + 32);
            out.push_str(open_tag);
            out.push_str(&format!(" viewBox=\"0 0 {wv} {hv}\""));
            out.push_str(&svg[gt..]);
            return out;
        }
    }
    svg.to_string()
}

fn extract_attr_num(tag: &str, name: &str) -> Option<f32> {
    let lower = tag.to_ascii_lowercase();
    let pat = format!("{name}=");
    let pos = lower.find(&pat)?;
    let rest = tag[pos + pat.len()..].trim_start();
    let quote = rest.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let inner = rest[1..].split(quote).next()?;
    let num_str: String = inner
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    num_str.parse::<f32>().ok()
}

fn strip_scripts(svg: &str) -> String {
    let mut out = svg.to_string();
    loop {
        let lower = out.to_ascii_lowercase();
        let Some(start) = lower.find("<script") else { break };
        if let Some(end_rel) = lower[start..].find("</script>") {
            out.replace_range(start..start + end_rel + 9, "");
        } else {
            out.truncate(start);
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_strips_script_and_adds_viewbox_if_missing() {
        let raw = r#"<?xml version="1.0"?><svg width="100px" height="80px"><script>alert(1)</script><circle cx="50" cy="40" r="30"/></svg>"#;
        let doc = parse("a.svg", raw.as_bytes()).unwrap();
        assert!(!doc.html_body.contains("<script"));
        assert!(!doc.html_body.contains("<?xml"));
        assert!(doc.html_body.contains("viewBox=\"0 0 100 80\""));
    }
}
