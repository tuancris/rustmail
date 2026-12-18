//! Message bodies as received from a server. HTML stays as source text and is
//! rendered natively by `html`; plain text is converted to safe HTML on display.
use super::*;

#[derive(Clone, Debug)]
pub enum Body {
    Message(Box<Body>, Details),
    Text(String),
    Formatted(Rich),
}
#[derive(Clone, Debug)]
pub struct Rich {
    pub source: Arc<str>,
}
impl From<&str> for Body {
    fn from(s: &str) -> Self {
        Self::Text(s.into())
    }
}
impl Body {
    pub fn len(&self) -> usize {
        match self {
            Self::Message(b, d) => {
                b.len()
                    + d.files
                        .iter()
                        .map(|f| {
                            if matches!(f.source, Source::Bytes(_)) {
                                f.size
                            } else {
                                f.name.len()
                            }
                        })
                        .sum::<usize>()
            }
            Self::Text(t) => t.len(),
            Self::Formatted(t) => t.source.len(),
        }
    }
    pub fn html(s: &str) -> Self {
        if s.len() > 6_000_000 {
            return Self::Text("This HTML message exceeds the native reader limit.".into());
        }
        Self::Formatted(Rich { source: s.into() })
    }
    pub fn inner(&self) -> &Body {
        match self {
            Self::Message(b, _) => b.inner(),
            b => b,
        }
    }
    pub fn details(&self) -> Option<&Details> {
        match self {
            Self::Message(_, d) => Some(d),
            _ => None,
        }
    }
    /// HTML source ready for the native renderer.
    pub fn source(&self) -> Arc<str> {
        match self.inner() {
            Self::Formatted(r) => r.source.clone(),
            Self::Text(t) => html::from_text(t).into(),
            Self::Message(..) => unreachable!(),
        }
    }
    pub fn plain(&self) -> String {
        match self.inner() {
            Self::Formatted(r) => html::to_text(&r.source),
            Self::Text(t) => t.clone(),
            Self::Message(..) => unreachable!(),
        }
    }
}
#[test]
fn bodies() {
    let b = Body::Message(
        Box::new(Body::html("<p>Hello <b>world</b></p>")),
        Details::default(),
    );
    assert_eq!(b.plain(), "Hello world");
    assert!(b.source().contains("<b>world"));
    let t = Body::from("Line <1>");
    assert!(t.source().contains("Line &lt;1&gt;"));
}
