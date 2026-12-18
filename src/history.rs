//! Opt-in backfill. Nothing is marked read by background jobs.
use super::*;
use std::hash::{Hash, Hasher};
type Scope = (String, usize);
fn hash(s: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}
fn filename(addr: &str, k: &str) -> String {
    format!("history-{}-{}.bin", hash(addr), hash(k))
}
pub fn clear(addr: Option<&str>) -> R<()> {
    if cfg!(test) {
        return Ok(());
    }
    let prefix = addr.map_or("history-".into(), |a| format!("history-{}-", hash(a)));
    for f in fs::read_dir(root())? {
        let f = f?;
        let s = f.file_name();
        let s = s.to_string_lossy();
        if s.starts_with(&prefix)
            && s.len() == 45
            && s.ends_with(".bin")
            && s[8..]
                .trim_end_matches(".bin")
                .split('-')
                .all(|k| k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit()))
            && f.file_type()?.is_file()
        {
            fs::remove_file(f.path())?
        }
    }
    Ok(())
}
pub fn cached(addr: &str, key: &str) -> Option<Body> {
    if cfg!(test) {
        return None;
    }
    let path = root().join(filename(addr, key));
    let raw = crypt(fs::read(path).ok()?, false).ok()?;
    let (saved, html, text): (String, bool, String) = serde_json::from_slice(&raw).ok()?;
    if saved != key {
        return None;
    }
    Some(if html {
        Body::html(&text)
    } else {
        Body::Text(text)
    })
}
fn snapshot(b: &Body) -> R<(bool, &str)> {
    match b {
        Body::Message(inner, _) => snapshot(inner),
        Body::Text(t) if !t.is_empty() && t.len() <= 4_000_000 => Ok((false, t)),
        Body::Formatted(t) if !t.source.is_empty() => Ok((true, &t.source)),
        _ => Err("Body too large or unavailable".into()),
    }
}
pub fn save_body(a: &Account, f: usize, m: &Mail) -> R<()> {
    let k = key_for(m, f);
    if f != 2 && cached(&a.addr, &k).is_some() {
        return Ok(());
    }
    let ResultData::Body(body) = a.exec(f, Job::Peek(m.id.clone()))? else {
        return Err("Missing body".into());
    };
    let (html, t) = snapshot(&body)?;
    features::store(&filename(&a.addr, &k), &(&k, html, t))
}
pub fn merge(old: &[Mail], fresh: &mut Vec<Mail>, limit: usize) {
    if fresh.len() < limit {
        return;
    }
    let ids: HashSet<_> = fresh.iter().map(|m| m.id.clone()).collect();
    let valid = fresh
        .first()
        .and_then(|m| m.id.split_once(':'))
        .map(|(v, _)| v.to_string());
    let Some(pos) = old.iter().rposition(|m| ids.contains(&m.id)) else {
        return;
    };
    fresh.extend(
        old[pos + 1..]
            .iter()
            .filter(|m| {
                !ids.contains(&m.id) && valid.as_deref() == m.id.split_once(':').map(|v| v.0)
            })
            .cloned(),
    )
}
pub fn backfill(a: &Account, f: usize, tx: &Sender<Event>, stop: &AtomicBool) -> R<Vec<Mail>> {
    let mut result = vec![];
    let mut offset = 0;
    let mut seen = HashSet::new();
    loop {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let response = if !a.host.is_empty() {
            ews::exec(a, f, Job::List(200), offset, true)?
        } else {
            a.page(f, Job::List(200), offset)?
        };
        let (rows, next) = match response {
            ResultData::HistoryPage(v, next) => (v, next),
            ResultData::List(v) => {
                let next = (v.len() == 200).then_some(offset + v.len());
                (v, next)
            }
            _ => return Err("Invalid history response".into()),
        };
        let prev = result.len();
        let n = rows.len();
        if let Some(more) = next {
            offset = more
        }
        if offset > 500_000 {
            return Err("History page limit reached".into());
        }
        result.extend(rows.into_iter().filter(|m| seen.insert(m.id.clone())));
        if n > 0 && result.len() == prev {
            return Err("Repeated history page".into());
        }
        if result.len() > 100_000 {
            return Err("Folder exceeds 100,000 messages".into());
        }
        let _ = tx.send(Event::Progress(format!(
            "{} · {} headers",
            FOLDERS[f],
            result.len()
        )));
        if next.is_none() {
            break;
        }
    }
    result.sort_by_key(|m| std::cmp::Reverse(m.stamp));
    Ok(result)
}
#[test]
fn merge_history() {
    let rows = |ids: &[&str]| {
        ids.iter()
            .enumerate()
            .map(|(i, id)| Mail {
                id: id.to_string(),
                stamp: 100 - i as i64,
                ..Default::default()
            })
            .collect::<Vec<_>>()
    };
    let old = rows(&["1:3", "1:2", "1:1"]);
    let mut fresh = rows(&["1:4", "1:3"]);
    merge(&old, &mut fresh, 2);
    assert_eq!(fresh.len(), 4);
    let mut reset = rows(&["2:2", "2:1"]);
    merge(&old, &mut reset, 2);
    assert_eq!(reset.len(), 2);
    assert_eq!(filename("a", "../id").len(), 45);
}
