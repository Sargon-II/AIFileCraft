#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SearchMatch {
    pub index: u32,
    pub page_or_section: u32,
    pub snippet: String,
    pub char_offset: u32,
}

/// Case-insensitive Unicode search returning context snippets around each match.
pub fn search_plain_text(
    plain_text: &str,
    query: &str,
    page_or_section: u32,
    max_results: u32,
) -> Vec<SearchMatch> {
    let query_trimmed = query.trim();
    if query_trimmed.is_empty() || plain_text.is_empty() || max_results == 0 {
        return Vec::new();
    }

    let needle = query_trimmed.to_lowercase();
    let mut results = Vec::new();
    let chars: Vec<(usize, char)> = plain_text.char_indices().collect();
    if chars.is_empty() {
        return results;
    }

    // Build a lowercase string along with mapping back to char indices in original text.
    let mut lower = String::with_capacity(plain_text.len());
    let mut byte_to_char_idx: Vec<usize> = Vec::with_capacity(plain_text.len());
    for (ci, &(_, ch)) in chars.iter().enumerate() {
        for lc in ch.to_lowercase() {
            let mut buf = [0u8; 4];
            let s = lc.encode_utf8(&mut buf);
            lower.push_str(s);
            for _ in 0..s.len() {
                byte_to_char_idx.push(ci);
            }
        }
    }

    let mut search_from = 0usize;
    let needle_len = needle.len();
    while let Some(rel_pos) = lower[search_from..].find(&needle) {
        let abs_byte = search_from + rel_pos;
        let start_ci = byte_to_char_idx[abs_byte];
        let end_byte = (abs_byte + needle_len).min(byte_to_char_idx.len() - 1);
        let end_ci = byte_to_char_idx[end_byte] + 1;

        let snip_start_ci = start_ci.saturating_sub(36);
        let snip_end_ci = (end_ci + 48).min(chars.len());
        let b_start = chars[snip_start_ci].0;
        let b_end = if snip_end_ci < chars.len() {
            chars[snip_end_ci].0
        } else {
            plain_text.len()
        };

        let raw_slice = plain_text[b_start..b_end]
            .replace(['\r', '\n', '\t'], " ")
            .trim()
            .to_string();
        let prefix = if snip_start_ci > 0 { "..." } else { "" };
        let suffix = if snip_end_ci < chars.len() { "..." } else { "" };

        results.push(SearchMatch {
            index: results.len() as u32,
            page_or_section,
            snippet: format!("{prefix}{raw_slice}{suffix}"),
            char_offset: start_ci as u32,
        });

        if results.len() >= max_results as usize {
            break;
        }
        search_from = abs_byte + needle_len.max(1);
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_handles_unicode_and_snippets() {
        let text = "В начале было слово. Алгоритм Rust работает быстро и точно в читаемом тексте.";
        let hits = search_plain_text(text, "алгоритм rust", 2, 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].page_or_section, 2);
        assert!(hits[0].snippet.contains("Алгоритм Rust"));
    }
}
