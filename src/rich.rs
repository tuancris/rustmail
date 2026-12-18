//! Adapter for Nimbra's MIT-licensed code detector. No clipboard or logging.
pub struct Block {
    pub text: String,
    pub quote: usize,
    pub spans: Vec<Span>,
}
pub struct Span {
    pub range: std::ops::Range<usize>,
    pub link: Option<String>,
}
pub fn from_text(lines: Vec<String>) -> Vec<Block> {
    lines
        .into_iter()
        .map(|text| {
            let mut spans = vec![];
            let mut offset = 0;
            for token in text.split_inclusive(char::is_whitespace) {
                if ["http://", "https://", "www."]
                    .iter()
                    .any(|p| token.starts_with(p))
                {
                    spans.push(Span {
                        range: offset..offset + token.len(),
                        link: Some(String::new()),
                    });
                }
                offset += token.len()
            }
            Block {
                quote: usize::from(text.trim_start().starts_with('>')),
                text,
                spans,
            }
        })
        .collect()
}
pub fn detect(subject: &str, text: &str) -> Option<String> {
    let lines = text
        .lines()
        .take_while(|l| !l.starts_with("----- Original message"))
        .scan(0, |len, l| {
            if *len > 6000 {
                return None;
            }
            *len += l.len() + 1;
            Some(l.chars().take(6000).collect())
        })
        .collect();
    crate::codes::code(subject, &from_text(lines))
}
