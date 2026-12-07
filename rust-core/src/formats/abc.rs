use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, DocFormat, ParsedDocument, TocItem};

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let (html_body, toc, title, author, warnings) = render_abc_with_meta(&source)?;

    let page_count = toc.len().max(1) as u32;
    Ok(ParsedDocument {
        format: DocFormat::Abc,
        title: title.unwrap_or_else(|| filename.to_string()),
        author,
        html_body,
        plain_text: source.clone(),
        toc,
        page_count,
        editable_source: Some(source),
        warnings,
    })
}

pub fn render_preview(source: &str) -> Result<String, ReaderError> {
    render_abc_with_meta(source).map(|(html, _, _, _, _)| html)
}

fn render_abc_with_meta(
    source: &str,
) -> Result<(String, Vec<TocItem>, Option<String>, Option<String>, Vec<String>), ReaderError> {
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(ReaderError::InvalidData {
            msg: "Empty ABC notation file".into(),
        });
    }

    let mut tunes: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut first_title: Option<String> = None;
    let mut first_composer: Option<String> = None;
    let mut has_key = false;

    for line in source.lines() {
        let t = line.trim_start();
        if t.starts_with("X:") && !current.trim().is_empty() {
            tunes.push(current.trim().to_string());
            current.clear();
        }
        if let Some(rest) = t.strip_prefix("T:") {
            let val = rest.trim();
            if first_title.is_none() && !val.is_empty() {
                first_title = Some(val.to_string());
            }
        } else if let Some(rest) = t.strip_prefix("C:") {
            let val = rest.trim();
            if first_composer.is_none() && !val.is_empty() {
                first_composer = Some(val.to_string());
            }
        } else if t.starts_with("K:") {
            has_key = true;
        }
        current.push_str(line);
        current.push('\n');
    }
    if !current.trim().is_empty() {
        tunes.push(current.trim().to_string());
    }

    let mut warnings = Vec::new();
    if !has_key {
        warnings.push("Отсутствует заголовок тональности K: (например, K:C)".into());
    }

    let mut toc = Vec::new();
    let mut html = String::from("<article class=\"abc-doc\">");
    for (idx, tune) in tunes.iter().enumerate() {
        let tune_title = tune
            .lines()
            .find_map(|l| l.trim_start().strip_prefix("T:").map(|s| s.trim().to_string()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Пьеса {}", idx + 1));
        let anchor = format!("abc-tune-{}", idx + 1);
        toc.push(TocItem {
            title: tune_title.clone(),
            anchor: anchor.clone(),
            level: 1,
        });
        html.push_str(&format!(
            "<section id=\"{anchor}\" class=\"abc-tune-card\">\
             <div class=\"abc-render\" data-abc=\"{}\"></div>\
             <details class=\"abc-raw-toggle\"><summary>ABC-разметка</summary><pre><code>{}</code></pre></details>\
             </section>",
            escape_html(tune),
            escape_html(tune),
        ));
    }
    html.push_str("</article>");

    Ok((html, toc, first_title, first_composer, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multi_tune_abc_and_extracts_metadata() {
        let abc = "X:1\nT:Мелодия Эвтерпы\nC:Традиционная\nM:4/4\nK:G\nGABc d2 B2|\n\nX:2\nT:Танец\nM:3/4\nK:C\nC2 E2 G2|\n";
        let doc = parse("tunes.abc", abc.as_bytes()).unwrap();
        assert_eq!(doc.title, "Мелодия Эвтерпы");
        assert_eq!(doc.author.as_deref(), Some("Традиционная"));
        assert_eq!(doc.toc.len(), 2);
        assert!(doc.html_body.contains("class=\"abc-render\""));
        assert!(doc.warnings.is_empty());
    }
}
