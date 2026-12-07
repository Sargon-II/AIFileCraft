use crate::error::ReaderError;
use crate::formats::{decode_text_smart, escape_html, DocFormat, ParsedDocument};
use serde_json::Value;

const LARGE_JSON_BYTES: usize = 512 * 1024; // 512 KB threshold for virtualized full-file viewer
const MAX_TREE_NODES: usize = 2500;

pub fn parse(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    let source = decode_text_smart(data);
    let mut warnings = Vec::new();
    let is_large = data.len() > LARGE_JSON_BYTES;

    let (html_body, plain_text) = match serde_json::from_str::<Value>(&source) {
        Ok(value) => {
            if is_large {
                let mb = data.len() as f64 / (1024.0 * 1024.0);
                warnings.push(format!(
                    "Большой JSON ({mb:.1} МБ): открыт в быстром построчном режиме (отображается весь файл целиком)."
                ));
                let full_pretty = serde_json::to_string_pretty(&value).unwrap_or_else(|_| source.clone());
                (String::new(), full_pretty)
            } else {
                let html = render_tree_capped(&value);
                let plain = serde_json::to_string_pretty(&value).unwrap_or_else(|_| source.clone());
                (html, plain)
            }
        }
        Err(e) => {
            warnings.push(format!(
                "Синтаксическая ошибка JSON (строка {}, колонка {}): {}",
                e.line(),
                e.column(),
                e
            ));
            let html = if is_large {
                String::new()
            } else {
                render_broken_json_preview(&source, e.line(), e.column(), &e.to_string())
            };
            (html, source.clone())
        }
    };

    Ok(ParsedDocument {
        format: DocFormat::Json,
        title: filename.to_string(),
        author: None,
        html_body,
        plain_text,
        toc: Vec::new(),
        page_count: 1,
        editable_source: Some(source),
        warnings,
    })
}

pub fn format_json_source(source: &str, pretty: bool) -> Result<String, ReaderError> {
    let value: Value = serde_json::from_str(source).map_err(|e| ReaderError::SyntaxError {
        line: e.line() as u32,
        column: e.column() as u32,
        msg: e.to_string(),
    })?;
    let out = if pretty {
        serde_json::to_string_pretty(&value)
    } else {
        serde_json::to_string(&value)
    };
    out.map_err(|e| ReaderError::InvalidData { msg: e.to_string() })
}

pub fn render_preview(source: &str) -> Result<String, ReaderError> {
    if source.len() > LARGE_JSON_BYTES {
        let value: Value = serde_json::from_str(source).map_err(|e| ReaderError::SyntaxError {
            line: e.line() as u32,
            column: e.column() as u32,
            msg: e.to_string(),
        })?;
        let mb = source.len() as f64 / (1024.0 * 1024.0);
        return Ok(render_large_summary(&value, source, mb));
    }

    match serde_json::from_str::<Value>(source) {
        Ok(value) => Ok(render_tree_capped(&value)),
        Err(e) => Ok(render_broken_json_preview(
            source,
            e.line(),
            e.column(),
            &e.to_string(),
        )),
    }
}

fn render_broken_json_preview(source: &str, err_line: usize, err_col: usize, msg: &str) -> String {
    let mut out = format!(
        "<div class=\"json-warn-banner\"><strong>Ошибка синтаксиса JSON</strong> (строка {err_line}, колонка {err_col}): {}<br/>Файл открыт в режиме просмотра/редактирования.</div><pre class=\"code-view\">",
        escape_html(msg)
    );
    let max_lines = 4000usize;
    for (idx, line) in source.lines().take(max_lines).enumerate() {
        let ln = idx + 1;
        let cls = if ln == err_line { " class=\"err-line\"" } else { "" };
        out.push_str(&format!(
            "<div{cls}><span class=\"ln\">{ln:>4}</span> {}</div>",
            escape_html(line)
        ));
    }
    if source.lines().count() > max_lines {
        out.push_str("<div>... (показаны первые 4000 строк)</div>");
    }
    out.push_str("</pre>");
    out
}

fn render_large_summary(value: &Value, source: &str, mb: f64) -> String {
    let mut out = format!(
        "<div class=\"json-warn-banner\"><strong>Большой JSON ({mb:.1} МБ)</strong> — показаны ключи верхнего уровня и фрагмент текста для плавной работы без вылетов.</div>"
    );
    out.push_str("<div class=\"json-tree\">");
    match value {
        Value::Object(map) => {
            out.push_str(&format!("<p><strong>Объект</strong>: {} ключей</p><ul>", map.len()));
            for (k, v) in map.iter().take(200) {
                let summary = match v {
                    Value::Array(a) => format!("Array[{}]", a.len()),
                    Value::Object(o) => format!("Object{{{}}}", o.len()),
                    Value::String(s) => format!("String({} chars)", s.chars().count()),
                    Value::Number(n) => n.to_string(),
                    Value::Bool(b) => b.to_string(),
                    Value::Null => "null".to_string(),
                };
                out.push_str(&format!(
                    "<li><span class=\"j-key\">\"{}\"</span>: <span class=\"j-brace\">{}</span></li>",
                    escape_html(k),
                    escape_html(&summary)
                ));
            }
            if map.len() > 200 {
                out.push_str(&format!("<li>... и ещё {} ключей</li>", map.len() - 200));
            }
            out.push_str("</ul>");
        }
        Value::Array(arr) => {
            out.push_str(&format!("<p><strong>Массив</strong>: {} элементов</p>", arr.len()));
            for (i, item) in arr.iter().take(50).enumerate() {
                let mut count = 0usize;
                render_node(item, Some(&i.to_string()), &mut out, 1, &mut count, 80);
            }
        }
        _ => {}
    }
    let preview_end = source
        .char_indices()
        .take_while(|(i, _)| *i < 16_384)
        .last()
        .map(|(i, c)| i + c.len_utf8())
        .unwrap_or(0);
    out.push_str("<h4>Начало файла (первые 16 КБ)</h4><pre class=\"code-view\">");
    out.push_str(&escape_html(&source[..preview_end]));
    out.push_str("</pre></div>");
    out
}

fn render_tree_capped(value: &Value) -> String {
    let mut out = String::from("<div class=\"json-tree\">");
    let mut node_count = 0usize;
    render_node(value, None, &mut out, 0, &mut node_count, MAX_TREE_NODES);
    if node_count >= MAX_TREE_NODES {
        out.push_str("<div class=\"json-warn-banner\">Показаны первые 2500 узлов JSON для быстрой отрисовки.</div>");
    }
    out.push_str("</div>");
    out
}

fn render_node(
    val: &Value,
    key: Option<&str>,
    out: &mut String,
    depth: usize,
    node_count: &mut usize,
    limit: usize,
) {
    if *node_count >= limit {
        return;
    }
    *node_count += 1;

    let key_html = match key {
        Some(k) => format!("<span class=\"j-key\">\"{}\"</span>: ", escape_html(k)),
        None => String::new(),
    };

    match val {
        Value::Null => {
            out.push_str(&format!("<div class=\"j-leaf\">{key_html}<span class=\"j-null\">null</span></div>"));
        }
        Value::Bool(b) => {
            out.push_str(&format!("<div class=\"j-leaf\">{key_html}<span class=\"j-bool\">{b}</span></div>"));
        }
        Value::Number(n) => {
            out.push_str(&format!("<div class=\"j-leaf\">{key_html}<span class=\"j-num\">{n}</span></div>"));
        }
        Value::String(s) => {
            let truncated = if s.chars().count() > 500 {
                let short: String = s.chars().take(500).collect();
                format!("{short}...")
            } else {
                s.clone()
            };
            out.push_str(&format!(
                "<div class=\"j-leaf\">{key_html}<span class=\"j-str\">\"{}\"</span></div>",
                escape_html(&truncated)
            ));
        }
        Value::Array(arr) => {
            let open_attr = if depth < 2 { " open" } else { "" };
            out.push_str(&format!(
                "<details{open_attr}><summary>{key_html}<span class=\"j-brace\">[{}]</span></summary><div class=\"j-children\">",
                arr.len()
            ));
            for (i, item) in arr.iter().enumerate() {
                if *node_count >= limit {
                    out.push_str("<div class=\"j-leaf\">...</div>");
                    break;
                }
                render_node(item, Some(&i.to_string()), out, depth + 1, node_count, limit);
            }
            out.push_str("</div></details>");
        }
        Value::Object(map) => {
            let open_attr = if depth < 2 { " open" } else { "" };
            out.push_str(&format!(
                "<details{open_attr}><summary>{key_html}<span class=\"j-brace\">{{{}}}</span></summary><div class=\"j-children\">",
                map.len()
            ));
            for (k, v) in map {
                if *node_count >= limit {
                    out.push_str("<div class=\"j-leaf\">...</div>");
                    break;
                }
                render_node(v, Some(k), out, depth + 1, node_count, limit);
            }
            out.push_str("</div></details>");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn broken_llm_json_opens_with_warning_instead_of_failing() {
        let broken = "{\n  \"a\": 1,\n  \"b\": \n}";
        let doc = parse("llm.json", broken.as_bytes()).unwrap();
        assert!(!doc.warnings.is_empty());
        assert!(doc.warnings[0].contains("строка 4"));
        assert!(doc.html_body.contains("json-warn-banner"));
        assert_eq!(doc.editable_source.as_deref(), Some(broken));

        assert!(format_json_source(broken, true).is_err());
    }

    #[test]
    fn large_json_uses_summary_mode() {
        let big = format!("{{\"items\":[{}]}}", vec!["1"; 600_000].join(","));
        assert!(big.len() > LARGE_JSON_BYTES);
        let doc = parse("big.json", big.as_bytes()).unwrap();
        assert!(!doc.warnings.is_empty());
        assert!(doc.warnings[0].contains("Большой JSON"));
        assert!(doc.plain_text.contains("\"items\""));
        assert!(doc.html_body.is_empty());
    }
}
