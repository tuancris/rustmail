use super::*;
pub const KEYS: &[(u8, i32, &str)] = &[
    (b'C', 10, "Compose"),
    (b'R', 13, "Reply"),
    (b'A', 57, "Reply all"),
    (b'F', 56, "Forward"),
    (b'S', 77, "Star"),
    (b'U', 91, "Read / unread"),
    (b'H', 92, "Snooze"),
    (b'V', 93, "Move"),
    (b'E', 94, "Archive"),
    (b'J', 95, "Next"),
    (b'K', 96, "Previous"),
];
impl Library {
    pub fn letter(&self, key: u8) -> Option<i32> {
        KEYS.iter()
            .find(|(orig, cmd, _)| self.keys.get(cmd).unwrap_or(orig) == &key)
            .map(|v| v.1)
    }
    pub fn bind(&mut self, i: usize, key: u8) -> R<()> {
        let (orig, cmd, _) = KEYS[i];
        let old = *self.keys.get(&cmd).unwrap_or(&orig);
        if !key.is_ascii_uppercase() || key == b'X' {
            return Err("Choose A-W, Y or Z".into());
        }
        if let Some(other) = self.letter(key) {
            self.keys.insert(other, old);
        }
        self.keys.insert(cmd, key);
        Ok(())
    }
    pub fn hint(&self, s: &str, cmd: i32) -> String {
        if let Some(k) = self.keys.get(&cmd) {
            format!(
                "{}     {}",
                s.rsplit_once("  ").map_or(s, |v| v.0.trim()),
                *k as char
            )
        } else {
            s.into()
        }
    }
}
pub fn group(m: &Mail) -> (String, String) {
    (m.owner.clone(), m.thread.clone())
}
#[test]
fn swap_keys() {
    let mut l = Library::default();
    l.bind(0, b'R').unwrap();
    assert_eq!(l.letter(b'R'), Some(10));
    assert_eq!(l.letter(b'C'), Some(13));
    assert!(l.bind(0, b'X').is_err());
    l.labels
        .entry("Project".into())
        .or_default()
        .insert("a\n0\n1".into());
    let mut copy: Library = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(copy.letter(b'R'), Some(10));
    copy.forget("a");
    assert!(copy.labels["Project"].is_empty())
}
