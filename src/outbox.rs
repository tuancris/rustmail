//! Durable drafts. A scheduled job is disarmed on disk BEFORE dispatch so
//! crashes or ambiguous transport errors never trigger an automatic resend.
use super::*;
use crate::features::{now, store};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct CopyMail {
    pub id: u64,
    pub from: String,
    pub fields: [String; 5],
    #[serde(default)]
    pub runs: Vec<format::Run>,
    pub files: Vec<FilePart>,
    pub due: Option<i64>,
    pub review: bool,
}
impl CopyMail {
    pub fn draft(&self) -> R<Draft> {
        let mut d = Draft::parse(&self.fields, &self.files)?;
        d.render_body(&self.runs);
        Ok(d)
    }
    pub fn label(&self, language: language::Language) -> String {
        let state = if self.review {
            language.text("Check Sent before retrying").into()
        } else if let Some(at) = self.due {
            localized!(
                language,
                "Scheduled {}",
                "Hẹn gửi {}",
                crate::app::long_date(at, language)
            )
        } else {
            language.text("Draft").into()
        };
        format!(
            "{state}  ·  {}  ·  {}",
            self.from,
            if self.fields[3].is_empty() {
                language.text("(no subject)").into()
            } else {
                compact(&self.fields[3], 56)
            }
        )
    }
}
impl Draft {
    pub fn render_body(&mut self, runs: &[format::Run]) {
        let mut images = String::new();
        for (i, file) in self.files.iter().enumerate() {
            if file.photo_type().is_some() {
                images += &format!(
                    r#"<div><img src="cid:photo{i}@rustmail" style="max-width:100%;height:auto" alt="Photo"></div>"#
                );
            }
        }
        self.html = if images.is_empty() && runs.is_empty() {
            None
        } else {
            format::html(&self.text, runs).map(|s| s + &images)
        };
    }
    pub fn parse(fields: &[String; 5], files: &[FilePart]) -> R<Self> {
        let mut groups = [
            addresses(&fields[0])?,
            addresses(&fields[1])?,
            addresses(&fields[2])?,
        ];
        let mut seen = HashSet::new();
        for g in &mut groups {
            g.retain(|s| seen.insert(s.to_lowercase()))
        }
        if seen.is_empty() {
            return Err("Enter at least one email address".into());
        }
        if files
            .iter()
            .map(|f| f.size)
            .fold(0usize, usize::saturating_add)
            > LIMIT
        {
            return Err("Attachments exceed 20 MiB".into());
        }
        if files
            .iter()
            .any(|f| matches!(f.source, Source::Unavailable))
        {
            return Err("Remove unsupported attachments before sending".into());
        }
        Ok(Self {
            groups,
            title: fields[3].clone(),
            text: fields[4].clone(),
            html: None,
            files: files.to_vec(),
        })
    }
}
#[derive(Default)]
pub struct Outbox {
    pub saved: Vec<CopyMail>,
    pub editing: u64,
    pub in_flight: Option<u64>,
    pub next_save: i64,
}
impl Outbox {
    fn commit(&mut self, list: Vec<CopyMail>) -> R<()> {
        store("outbox.bin", &list)?;
        self.saved = list;
        Ok(())
    }
    pub fn forget(&mut self, addr: &str) -> R<()> {
        let mut list = self.saved.clone();
        list.retain(|m| m.from != addr);
        self.commit(list)
    }
    pub fn next(&mut self) {
        self.editing = self.saved.iter().map(|v| v.id).max().unwrap_or(0) + 1;
        self.next_save = 0
    }
    pub fn update(&mut self, mail: CopyMail) -> R<()> {
        let mut list = self.saved.clone();
        list.retain(|m| m.id != mail.id);
        list.insert(0, mail);
        self.commit(list)
    }
    pub fn remove(&mut self, id: u64) -> R<()> {
        if !self.saved.iter().any(|m| m.id == id) {
            return Ok(());
        }
        let mut list = self.saved.clone();
        list.retain(|m| m.id != id);
        self.commit(list)
    }
    pub fn claim(&mut self, id: u64) -> R<CopyMail> {
        let mut m = self
            .saved
            .iter()
            .find(|m| m.id == id && m.due.is_some() && !m.review)
            .ok_or("Schedule cancelled")?
            .clone();
        m.due = None;
        m.review = true;
        self.update(m.clone())?;
        Ok(m)
    }
}
#[test]
fn at_most_once() {
    let mut o = Outbox::default();
    o.next();
    let item = CopyMail {
        id: o.editing,
        runs: vec![],
        from: "a@example.org".into(),
        fields: [
            "b@example.org".into(),
            "".into(),
            "".into(),
            "Title".into(),
            "Text".into(),
        ],
        files: vec![],
        due: Some(1),
        review: false,
    };
    o.update(item).unwrap();
    let claimed = o.claim(o.editing).unwrap();
    assert_eq!(claimed.draft().unwrap().text, "Text");
    let raw = serde_json::to_vec(&o.saved).unwrap();
    let mut restored = Outbox {
        saved: serde_json::from_slice(&raw).unwrap(),
        ..Default::default()
    };
    assert!(restored.claim(claimed.id).is_err());
    restored.next();
    assert_ne!(restored.editing, claimed.id);
}
