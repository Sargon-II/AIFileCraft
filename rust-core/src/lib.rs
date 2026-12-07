mod error;
mod formats;
mod imaging;
mod search;

pub use error::ReaderError;
pub use formats::{DocFormat, ParsedDocument, TocItem};
pub use imaging::{ColumnRegion, CropBox};
pub use search::SearchMatch;

uniffi::setup_scaffolding!();

#[uniffi::export]
pub fn detect_format(filename: String, header_bytes: Vec<u8>) -> DocFormat {
    formats::detect::detect_format(&filename, &header_bytes)
}

#[uniffi::export]
pub fn parse_document(filename: String, data: Vec<u8>) -> Result<ParsedDocument, ReaderError> {
    parse_document_with_encoding(filename, data, None)
}

#[uniffi::export]
pub fn parse_document_with_encoding(
    filename: String,
    data: Vec<u8>,
    encoding_override: Option<String>,
) -> Result<ParsedDocument, ReaderError> {
    let header_len = data.len().min(1024);
    let fmt = formats::detect::detect_format(&filename, &data[..header_len]);
    if let Some(enc) = encoding_override.as_deref() {
        let decoded = formats::decode_text_with_override(&data, Some(enc));
        let utf8_bytes = decoded.as_bytes();
        return match fmt {
            DocFormat::Markdown | DocFormat::Skill => {
                let mut doc = formats::markdown::parse(&filename, utf8_bytes)?;
                doc.format = fmt;
                Ok(doc)
            }
            DocFormat::Json => formats::json_fmt::parse(&filename, utf8_bytes),
            DocFormat::Latex => formats::latex::parse(&filename, utf8_bytes),
            DocFormat::Mermaid => formats::mermaid::parse(&filename, utf8_bytes),
            DocFormat::Svg => formats::svg::parse(&filename, utf8_bytes),
            DocFormat::Html => formats::html::parse(&filename, utf8_bytes),
            DocFormat::Abc => formats::abc::parse(&filename, utf8_bytes),
            DocFormat::Tsx | DocFormat::Py | DocFormat::Xml | DocFormat::Yaml | DocFormat::Txt => {
                formats::code::parse(&filename, utf8_bytes, fmt)
            }
            DocFormat::Fb2 => formats::fb2::parse(&filename, utf8_bytes),
            _ => parse_document(filename, data),
        };
    }
    match fmt {
        DocFormat::Pdf => formats::pdf::parse(&filename, &data),
        DocFormat::Djvu => formats::djvu::parse(&filename, &data),
        DocFormat::Epub => formats::epub::parse(&filename, &data),
        DocFormat::Mobi => formats::mobi::parse(&filename, &data),
        DocFormat::Fb2 => formats::fb2::parse(&filename, &data),
        DocFormat::Markdown => formats::markdown::parse(&filename, &data),
        DocFormat::Json => formats::json_fmt::parse(&filename, &data),
        DocFormat::Latex => formats::latex::parse(&filename, &data),
        DocFormat::Mermaid => formats::mermaid::parse(&filename, &data),
        DocFormat::Svg => formats::svg::parse(&filename, &data),
        DocFormat::Html => formats::html::parse(&filename, &data),
        DocFormat::Abc => formats::abc::parse(&filename, &data),
        DocFormat::Skill => parse_skill(&filename, &data),
        DocFormat::Tsx | DocFormat::Py | DocFormat::Xml | DocFormat::Yaml | DocFormat::Txt => {
            formats::code::parse(&filename, &data, fmt)
        }
        DocFormat::Unknown => Err(ReaderError::UnsupportedFormat {
            msg: format!("Could not detect format for '{filename}'"),
        }),
    }
}

fn parse_skill(filename: &str, data: &[u8]) -> Result<ParsedDocument, ReaderError> {
    if data.starts_with(b"PK\x03\x04") {
        let cursor = std::io::Cursor::new(data);
        if let Ok(mut zip) = zip::ZipArchive::new(cursor) {
            let mut combined = String::new();
            for i in 0..zip.len() {
                if let Ok(mut entry) = zip.by_index(i) {
                    let name = entry.name().to_string();
                    if name.ends_with(".md") || name.ends_with(".skill") || name.ends_with(".txt") {
                        let mut buf = Vec::new();
                        if std::io::Read::read_to_end(&mut entry, &mut buf).is_ok() {
                            if !combined.is_empty() {
                                combined.push_str("\n\n---\n\n");
                            }
                            combined.push_str(&formats::decode_text_smart(&buf));
                        }
                    }
                }
            }
            if !combined.is_empty() {
                let mut doc = formats::markdown::parse(filename, combined.as_bytes())?;
                doc.format = DocFormat::Skill;
                return Ok(doc);
            }
        }
    }
    let mut doc = formats::markdown::parse(filename, data)?;
    doc.format = DocFormat::Skill;
    Ok(doc)
}

#[uniffi::export]
pub fn render_editable_preview(format: DocFormat, source: String) -> Result<String, ReaderError> {
    match format {
        DocFormat::Markdown => Ok(formats::markdown::render_preview(&source)),
        DocFormat::Json => formats::json_fmt::render_preview(&source),
        DocFormat::Latex => Ok(formats::latex::render_preview(&source)),
        DocFormat::Mermaid => formats::mermaid::render_preview(&source),
        DocFormat::Svg => formats::svg::render_preview(&source),
        DocFormat::Html => Ok(formats::html::render_preview(&source)),
        DocFormat::Abc => formats::abc::render_preview(&source),
        DocFormat::Skill => Ok(formats::markdown::render_preview(&source)),
        DocFormat::Tsx | DocFormat::Py | DocFormat::Xml | DocFormat::Yaml | DocFormat::Txt => {
            Ok(formats::code::render_preview(&source, format))
        }
        _ => Err(ReaderError::UnsupportedFormat {
            msg: "Format is read-only".into(),
        }),
    }
}

#[uniffi::export]
pub fn format_json_source(source: String, pretty: bool) -> Result<String, ReaderError> {
    formats::json_fmt::format_json_source(&source, pretty)
}

#[uniffi::export]
pub fn search_text(plain_text: String, query: String, max_results: u32) -> Vec<SearchMatch> {
    search::search_plain_text(&plain_text, &query, 0, max_results)
}

#[uniffi::export]
pub fn search_pdf_bytes(data: Vec<u8>, query: String, max_results: u32) -> Vec<SearchMatch> {
    formats::pdf::search_pdf_bytes(&data, &query, max_results)
}

#[uniffi::export]
pub fn compute_auto_crop(rgba: Vec<u8>, width: u32, height: u32, white_threshold: u8) -> CropBox {
    imaging::compute_auto_crop(&rgba, width, height, white_threshold)
}

#[uniffi::export]
pub fn detect_columns(rgba: Vec<u8>, width: u32, height: u32) -> Vec<ColumnRegion> {
    imaging::detect_columns(&rgba, width, height)
}

#[uniffi::export]
pub fn invert_rgba_night_mode(rgba: Vec<u8>) -> Vec<u8> {
    imaging::invert_rgba_night_mode(&rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editable_preview_roundtrip_all_five_formats() {
        assert!(render_editable_preview(DocFormat::Markdown, "# Hi".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Json, "{\"a\":1}".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Latex, "$x^2$".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Mermaid, "graph TD\nA-->B".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Svg, "<svg><rect/></svg>".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Html, "<h1>Hi</h1>".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Abc, "X:1\nT:Test\nK:C\nCDE|".into()).is_ok());
        assert!(render_editable_preview(DocFormat::Pdf, "x".into()).is_err());
    }
}
