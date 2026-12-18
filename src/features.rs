//! Local library: stars, snoozes, labels, preferences and search syntax.
use super::*;
use serde::{Deserialize, Serialize};

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
pub fn sender(m: &Mail) -> String {
    addresses(&m.from)
        .ok()
        .and_then(|a| a.into_iter().next())
        .unwrap_or_else(|| m.from.trim().into())
        .to_lowercase()
}
pub fn key_for(m: &Mail, f: usize) -> String {
    format!("{}\n{f}\n{}", m.owner, m.id)
}
fn date(s: &str) -> Option<i64> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .ok()?
        .and_hms_opt(0, 0, 0)
        .map(|t| t.and_utc().timestamp())
}
pub fn matches(m: &Mail, q: &str, star: bool) -> bool {
    if q.is_empty() {
        return true;
    }
    let mut parts = Vec::new();
    let mut quoted = false;
    let mut buf = String::new();
    for c in q.chars() {
        if c == '"' {
            quoted = !quoted
        } else if c.is_whitespace() && !quoted {
            if !buf.is_empty() {
                parts.push(std::mem::take(&mut buf))
            }
        } else {
            buf.push(c)
        }
    }
    if !buf.is_empty() {
        parts.push(buf)
    }
    parts.iter().all(|part| {
        let word = part.trim_start_matches('-');
        let (field, v) = word.split_once(':').unwrap_or(("", word));
        let hit = match field {
            "from" | "with" => m.from.to_lowercase().contains(v),
            "account" => m.owner.to_lowercase().contains(v),
            "subject" => m.subject.to_lowercase().contains(v),
            "before" => date(v).is_some_and(|d| m.stamp < d),
            "after" => date(v).is_some_and(|d| m.stamp >= d),
            "is" => match v {
                "read" => !m.unread,
                "unread" => m.unread,
                "starred" => star,
                _ => false,
            },
            "has" if v == "attachment" => m.attached,
            _ => format!("{} {} {}", m.subject, m.from, m.owner)
                .to_lowercase()
                .contains(word),
        };
        hit != part.starts_with('-')
    })
}
/// Fields of the advanced search panel, convertible to and from query syntax.
#[derive(Default, Clone, Debug, PartialEq)]
pub struct Adv {
    pub from: String,
    pub subject: String,
    pub words: String,
    pub without: String,
    /// Index into `WITHIN`.
    pub within: usize,
    pub attachment: bool,
    pub unread: bool,
    pub starred: bool,
}
pub const WITHIN: [(&str, i64); 6] = [
    ("Any time", 0),
    ("1 day", 1),
    ("1 week", 7),
    ("1 month", 31),
    ("6 months", 183),
    ("1 year", 365),
];
fn day_of(stamp: i64) -> String {
    chrono::DateTime::from_timestamp(stamp, 0)
        .map(|d| d.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}
fn quoted(v: &str) -> String {
    if v.chars().any(char::is_whitespace) {
        format!("\"{v}\"")
    } else {
        v.to_string()
    }
}
fn tokens(q: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut inq = false;
    for c in q.chars() {
        if c == '"' {
            inq = !inq;
            buf.push(c)
        } else if c.is_whitespace() && !inq {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf))
            }
        } else {
            buf.push(c)
        }
    }
    if !buf.is_empty() {
        out.push(buf)
    }
    out
}
impl Adv {
    /// Read a query back into panel fields. Unknown operators stay in `words`.
    pub fn parse(q: &str, today: i64) -> Adv {
        let mut a = Adv::default();
        let mut words = vec![];
        let mut without = vec![];
        for t in tokens(q) {
            let lower = t.to_lowercase();
            let (field, v) = lower.split_once(':').unwrap_or(("", ""));
            let raw = t.split_once(':').map_or("", |x| x.1).trim_matches('"');
            match (field, v) {
                ("from", _) if a.from.is_empty() => a.from = raw.into(),
                ("subject", _) if a.subject.is_empty() => a.subject = raw.into(),
                ("has", "attachment") => a.attachment = true,
                ("is", "unread") => a.unread = true,
                ("is", "starred") => a.starred = true,
                ("after", d) if a.within == 0 => {
                    match WITHIN.iter().skip(1).position(|(_, n)| day_of(today - n * 86400) == d) {
                        Some(i) => a.within = i + 1,
                        None => words.push(t.clone()),
                    }
                }
                _ if t.starts_with('-') && t.len() > 1 && !t.contains(':') => without.push(t[1..].trim_matches('"').to_string()),
                _ => words.push(t.clone()),
            }
        }
        a.words = words.join(" ");
        a.without = without.join(" ");
        a
    }
    pub fn query(&self, today: i64) -> String {
        let mut q: Vec<String> = vec![];
        let from = self.from.trim();
        if !from.is_empty() {
            q.push(format!("from:{}", quoted(from)))
        }
        let subject = self.subject.trim();
        if !subject.is_empty() {
            q.push(format!("subject:{}", quoted(subject)))
        }
        q.extend(tokens(&self.words));
        q.extend(tokens(&self.without).into_iter().map(|w| format!("-{}", w.trim_start_matches('-'))));
        if let Some((_, n)) = WITHIN.get(self.within).filter(|w| w.1 > 0) {
            q.push(format!("after:{}", day_of(today - n * 86400)))
        }
        if self.attachment {
            q.push("has:attachment".into())
        }
        if self.unread {
            q.push("is:unread".into())
        }
        if self.starred {
            q.push("is:starred".into())
        }
        q.join(" ")
    }
}
#[test]
fn advanced_search_round_trip() {
    let today = 1_800_000_000;
    let a = Adv {
        from: "GitHub Team".into(),
        subject: "weekly report".into(),
        words: "invoice".into(),
        without: "spam ads".into(),
        within: 2,
        attachment: true,
        unread: true,
        starred: false,
    };
    let q = a.query(today);
    assert_eq!(q, format!("from:\"GitHub Team\" subject:\"weekly report\" invoice -spam -ads after:{} has:attachment is:unread", day_of(today - 7 * 86400)));
    assert_eq!(Adv::parse(&q, today), a);
    let m = Mail { from: "GitHub Team <noreply@github.com>".into(), subject: "Your weekly report invoice".into(), unread: true, attached: true, stamp: today, ..Default::default() };
    assert!(matches(&m, &q.to_lowercase(), false));
    assert_eq!(Adv::parse("account:work before:2020-01-01", today).words, "account:work before:2020-01-01");
    assert_eq!(Adv::default().query(today), "");
}
#[derive(Default, Serialize, Deserialize, Clone)]
pub struct Library {
    #[serde(default)]
    pub language: language::Language,
    #[serde(default)]
    pub full: HashSet<(String, usize)>,
    #[serde(default)]
    pub labels: HashMap<String, HashSet<String>>,
    #[serde(default)]
    pub grouped: bool,
    #[serde(default)]
    pub keys: HashMap<i32, u8>,
    #[serde(skip)]
    pub active: Option<String>,
    #[serde(skip)]
    pub counts: HashMap<(String, String), usize>,
    #[serde(default)]
    pub dark: bool,
    #[serde(default)]
    pub single: bool,
    #[serde(default)]
    pub default_from: String,
    #[serde(default)]
    pub private: bool,
    #[serde(skip)]
    pub categories: HashMap<(String, usize), HashSet<String>>,
    pub stars: HashSet<String>,
    pub snooze: HashMap<String, i64>,
    pub blocked: HashSet<String>,
    pub reminders: HashMap<String, i64>,
    pub headers: Vec<(String, usize, Vec<Mail>)>,
    pub bodies: Vec<(String, String)>,
    pub last: String,
    pub folder: usize,
    #[serde(default)]
    pub block_images: bool,
    #[serde(default)]
    pub exit_on_close: bool,
    #[serde(default)]
    pub compact: bool,
    #[serde(default)]
    pub nav_small: bool,
    #[serde(default)]
    pub quiet_previews: bool,
}
#[test]
fn language_preference_round_trips_and_defaults_for_existing_libraries() {
    use language::Language;
    let mut stored = serde_json::to_value(Library::default()).unwrap();
    stored.as_object_mut().unwrap().remove("language");
    let mut library: Library = serde_json::from_value(stored).unwrap();
    assert_eq!(library.language, Language::En);
    library.language = Language::Vi;
    let saved = serde_json::to_string(&library).unwrap();
    assert_eq!(serde_json::from_str::<Library>(&saved).unwrap().language, Language::Vi);
}

pub fn store<T: Serialize>(name: &str, t: &T) -> R<()> {
    if cfg!(test) {
        return Ok(());
    }
    let path = root().join(name);
    let tmp = path.with_extension("tmp");
    let data = crypt(serde_json::to_vec(t)?, true)?;
    fs::write(&tmp, data)?;
    fs::rename(tmp, path)?;
    Ok(())
}
pub fn read<T: serde::de::DeserializeOwned + Default>(name: &str) -> R<T> {
    let p = root().join(name);
    if cfg!(test) || !p.exists() {
        return Ok(T::default());
    }
    Ok(serde_json::from_slice(&crypt(fs::read(p)?, false)?)?)
}
impl Library {
    pub fn blocked(&self, m: &Mail) -> bool {
        if self.blocked.is_empty() {
            return false;
        }
        self.blocked
            .contains(&format!("{}\n{}", m.owner, sender(m)))
    }
    pub fn visible(&self, m: &Mail, f: usize, view: usize, q: &str) -> bool {
        if view == 0 && self.snooze.is_empty() && self.blocked.is_empty() && q.is_empty() {
            return true;
        }
        let k = key_for(m, f);
        let sleeping = self.snooze.contains_key(&k);
        let star = self.stars.contains(&k);
        let blocked = self.blocked(m);
        let show = match view {
            1 => star,
            2 => sleeping,
            3 => self.reminders.contains_key(&k),
            4 => blocked,
            5 => m.attached,
            6..=10 => {
                !blocked
                    && !sleeping
                    && self
                        .categories
                        .get(&(m.owner.clone(), view))
                        .is_some_and(|ids| ids.contains(&m.id))
            }
            _ => f != 0 || (!sleeping && !blocked),
        };
        show && matches(m, q, star)
    }
    pub fn forget(&mut self, addr: &str) {
        let prefix = format!("{addr}\n");
        if self.default_from == addr {
            self.default_from.clear()
        }
        self.categories.retain(|(a, _), _| a != addr);
        for ids in self.labels.values_mut() {
            ids.retain(|k| !k.starts_with(&prefix))
        }
        self.stars.retain(|k| !k.starts_with(&prefix));
        self.blocked.retain(|k| !k.starts_with(&prefix));
        self.snooze.retain(|k, _| !k.starts_with(&prefix));
        self.reminders.retain(|k, _| !k.starts_with(&prefix));
        self.full.retain(|(a, _)| a != addr);
        self.headers.retain(|(a, _, _)| a != addr);
        self.bodies.retain(|(k, _)| !k.starts_with(&prefix));
        if self.last == addr {
            self.last.clear()
        }
    }
    pub fn cache(&mut self, key: String, text: String) {
        if self.private {
            return;
        }
        self.bodies.retain(|(k, _)| *k != key);
        if text.len() <= 128 * 1024 {
            self.bodies.insert(0, (key, text));
            self.bodies.truncate(40)
        }
    }
}
pub const VIEWS: [&str; 11] = [
    "All mail",
    "Starred",
    "Snoozed",
    "Reminders",
    "Blocked",
    "Attachments",
    "Primary",
    "Updates",
    "Promotions",
    "Social",
    "Forums",
];
pub const DELAYS: [(&str, i64); 6] = [
    ("Later today · 3 hours", 10800),
    ("In 1 hour", 3600),
    ("Tomorrow · 24 hours", 86400),
    ("In 2 days", 172800),
    ("Next week", 604800),
    ("In 10 minutes", 600),
];
#[test]
fn search_and_views() {
    let m = Mail {
        owner: "first@example.org".into(),
        from: "Alex <alex@example.org>".into(),
        subject: "Weekly report".into(),
        unread: true,
        attached: true,
        stamp: 1800000000,
        id: "123".into(),
        ..Default::default()
    };
    let mut l = Library::default();
    let key = key_for(&m, 0);
    l.stars.insert(key.clone());
    assert!(l.visible(&m,0,1,"subject:\"weekly report\" from:alex account:first -is:read after:2025-03-01 has:attachment"));
    assert!(!l.visible(&m, 1, 1, ""));
    assert!(!l.visible(&m, 0, 0, "before:2025-01-01"));
    l.snooze.insert(key, now() + 10);
    assert!(!l.visible(&m, 0, 0, ""));
    assert!(l.visible(&m, 0, 2, ""));
    l.blocked.insert(format!("{}\n{}", m.owner, sender(&m)));
    assert!(l.blocked(&m));
    assert!(!l.blocked(&Mail {
        owner: "other".into(),
        ..m.clone()
    }));
    l.forget(&m.owner);
    assert!(l.stars.is_empty() && l.snooze.is_empty() && l.blocked.is_empty());
}
