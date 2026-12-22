use super::*;
use mailparse::MailHeaderMap;
use std::{net::TcpStream, time::Duration};
pub type R<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(Clone, serde::Serialize, serde::Deserialize, Default)]
pub struct Account {
    #[serde(default)]
    pub jmap: String,
    pub addr: String,
    pub host: String,
    #[serde(default)]
    pub imap: String,
    #[serde(default)]
    pub smtp: String,
    pub user: String,
    pub pass: String,
    pub client: String,
    pub alerts: bool,
    #[serde(default)]
    pub signature: String,
}
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Mail {
    pub owner: String,
    pub id: String,
    pub from: String,
    pub subject: String,
    pub date: String,
    pub stamp: i64,
    pub unread: bool,
    pub attached: bool,
    #[serde(default)]
    pub thread: String,
}
#[derive(Clone)]
pub enum Job {
    List(usize),
    Category(usize, u32),
    Read(String),
    Peek(String),
    Prefetch(String),
    Trash(String),
    Purge(String),
    Seen(String, bool),
    ImapSeen(Vec<String>, bool),
    Move(String, usize),
    Send(Draft),
    Save(FilePart, PathBuf),
}
pub enum ResultData {
    HistoryPage(Vec<Mail>, Option<usize>),
    List(Vec<Mail>),
    Category(usize, HashSet<String>),
    Body(Body),
    Saved,
    Done,
}
fn token(c: &str, params: &[(&str, &str)]) -> R<serde_json::Value> {
    let mut p = params.to_vec();
    p.push(("client_id", c));
    Ok(
        ureq::post("https://login.microsoftonline.com/common/oauth2/v2.0/token")
            .send_form(&p)?
            .into_json()?,
    )
}
pub fn enroll(a: &mut Account, tx: &std::sync::mpsc::Sender<Event>) -> R<()> {
    let v:serde_json::Value=ureq::post("https://login.microsoftonline.com/common/oauth2/v2.0/devicecode").send_form(&[("client_id",&a.client),("scope","offline_access https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send")])?.into_json()?;
    tx.send(Event::Code(
        v["user_code"].as_str().ok_or("Missing code")?.to_string(),
    ))
    .ok();
    for _ in 0..140 {
        std::thread::sleep(Duration::from_secs(v["interval"].as_u64().unwrap_or(5)));
        match token(
            &a.client,
            &[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                (
                    "device_code",
                    v["device_code"].as_str().ok_or("Missing device code")?,
                ),
            ],
        ) {
            Ok(r) => {
                a.pass = r["refresh_token"]
                    .as_str()
                    .ok_or("Missing refresh token")?
                    .into();
                return Ok(());
            }
            Err(e) => {
                if let Some(ureq::Error::Status(_, r)) = e.downcast_ref::<ureq::Error>() {
                    if r.status() == 400 {
                        continue;
                    }
                }
                return Err(e);
            }
        }
    }
    Err("Microsoft sign-in expired".into())
}
struct Auth(String);
impl imap::Authenticator for Auth {
    type Response = String;
    fn process(&self, _: &[u8]) -> String {
        self.0.clone()
    }
}
type Session = imap::Session<native_tls::TlsStream<TcpStream>>;
type Pool = std::sync::Mutex<HashMap<String, Vec<(Session, std::time::Instant)>>>;
fn pool() -> &'static Pool {
    static P: std::sync::OnceLock<Pool> = std::sync::OnceLock::new();
    P.get_or_init(Default::default)
}
type Boxes = std::sync::Mutex<HashMap<String, ([String; 6], std::time::Instant)>>;
fn boxes() -> &'static Boxes {
    static B: std::sync::OnceLock<Boxes> = std::sync::OnceLock::new();
    B.get_or_init(Default::default)
}
/// Drop pooled IMAP connections, e.g. after an account is removed.
pub fn forget_sessions(addr: &str) {
    if let Ok(mut p) = pool().lock() {
        p.remove(addr);
    }
    if let Ok(mut b) = boxes().lock() {
        b.remove(addr);
    }
}
impl Account {
    /// Reuse a recent authenticated IMAP connection when one is available.
    fn session(&self) -> R<(Session, bool)> {
        loop {
            let pooled = pool()
                .lock()
                .ok()
                .and_then(|mut p| p.get_mut(&self.addr).and_then(Vec::pop));
            let Some((mut s, at)) = pooled else { break };
            let idle = at.elapsed().as_secs();
            if idle > 240 {
                let _ = s.logout();
                continue;
            }
            if idle < 20 || s.noop().is_ok() {
                return Ok((s, true));
            }
        }
        Ok((self.connect()?, false))
    }
    fn release(&self, s: Session) {
        if let Ok(mut p) = pool().lock() {
            let v = p.entry(self.addr.clone()).or_default();
            if v.len() < 3 {
                v.push((s, std::time::Instant::now()))
            }
        }
    }
    pub fn gmail(&self) -> bool {
        self.jmap.is_empty()
            && self.host.is_empty()
            && self.client.is_empty()
            && self.imap.is_empty()
    }
    fn secret(&self) -> R<String> {
        if self.client.is_empty() {
            return Ok(self.pass.clone());
        }
        Ok(token(
            &self.client,
            &[
                ("grant_type", "refresh_token"),
                ("refresh_token", &self.pass),
            ],
        )?["access_token"]
            .as_str()
            .ok_or("No access token")?
            .into())
    }
    fn connect(&self) -> R<Session> {
        let h = if !self.imap.is_empty() {
            self.imap.as_str()
        } else if self.client.is_empty() {
            "imap.gmail.com"
        } else {
            "outlook.office365.com"
        };
        let c = imap::connect((h, 993), h, &native_tls::TlsConnector::new()?)?;
        Ok(if self.client.is_empty() {
            c.login(
                if self.imap.is_empty() {
                    &self.addr
                } else {
                    &self.user
                },
                &self.pass,
            )
        } else {
            c.authenticate(
                "XOAUTH2",
                &Auth(format!(
                    "user={}\x01auth=Bearer {}\x01\x01",
                    self.addr,
                    self.secret()?
                )),
            )
        }
        .map_err(|_| "IMAP login failed. Check credentials or provider access.")?)
    }
    pub fn watch(
        &self,
        tx: std::sync::mpsc::Sender<Event>,
        stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    ) {
        let run = || !stop.load(std::sync::atomic::Ordering::Relaxed);
        while run() {
            if !self.host.is_empty() {
                let _ = crate::ews::stream(self, &tx, &run);
            }
            if self.host.is_empty() && self.jmap.is_empty() {
                if let Ok(mut s) = self.connect() {
                    if s.examine("INBOX").is_ok() {
                        while run() {
                            match s
                                .idle()
                                .and_then(|h| h.wait_with_timeout(Duration::from_secs(180)))
                            {
                                Ok(_) => {
                                    if !run() || tx.send(Event::Wake(self.addr.clone())).is_err() {
                                        return;
                                    }
                                    std::thread::sleep(Duration::from_secs(2))
                                }
                                Err(_) => break,
                            }
                        }
                    }
                }
            }
            for _ in 0..30 {
                if !run() {
                    return;
                }
                std::thread::sleep(Duration::from_secs(1))
            }
            if tx.send(Event::Wake(self.addr.clone())).is_err() {
                return;
            }
        }
    }
    pub fn exec(&self, f: usize, j: Job) -> R<ResultData> {
        self.page(f, j, 0)
    }
    pub fn page(&self, f: usize, j: Job, offset: usize) -> R<ResultData> {
        if matches!(j, Job::Purge(_)) && f != 4 {
            return Err("Permanent deletion requires Trash".into());
        }
        if let Job::Save(file, path) = &j {
            return file.save(self, path);
        }
        let prefetch = matches!(j, Job::Prefetch(_));
        let peek = matches!(j, Job::Peek(_));
        let j = match j {
            Job::Peek(id) | Job::Prefetch(id) => Job::Read(id),
            j => j,
        };
        if prefetch && (!self.jmap.is_empty() || !self.host.is_empty()) {
            return Err("Prefetch is only used for IMAP".into());
        }
        let peek = peek || prefetch;
        let full = prefetch;
        if !self.jmap.is_empty() {
            return jmap::exec(self, f, j, offset, peek);
        }
        if !self.host.is_empty() {
            return crate::ews::exec(self, f, j, offset, peek);
        }
        if let Job::Send(d) = j {
            use lettre::{
                transport::smtp::authentication::{Credentials, Mechanism},
                SmtpTransport, Transport,
            };
            let msg = d.smtp(self)?;
            let google = self.client.is_empty();
            let mut b = SmtpTransport::starttls_relay(if !self.smtp.is_empty() {
                self.smtp.as_str()
            } else if google {
                "smtp.gmail.com"
            } else {
                "smtp.office365.com"
            })?
            .credentials(Credentials::new(
                if self.smtp.is_empty() {
                    self.addr.clone()
                } else {
                    self.user.clone()
                },
                self.secret()?,
            ));
            if !google {
                b = b.authentication(vec![Mechanism::Xoauth2])
            }
            b.build().send(&msg)?;
            return Ok(ResultData::Done);
        }
        let (mut s, reused) = self.session()?;
        match self.imap_job(&mut s, f, j.clone(), offset, peek, full) {
            Ok(r) => {
                self.release(s);
                Ok(r)
            }
            Err(e) if reused => {
                drop(s);
                let mut fresh = self.connect()?;
                let r = self.imap_job(&mut fresh, f, j, offset, peek, full)?;
                self.release(fresh);
                let _ = e;
                Ok(r)
            }
            Err(e) => Err(e),
        }
    }
    fn folders(&self, s: &mut Session, need: bool) -> R<[String; 6]> {
        let mut folders =
            ["INBOX", "Sent", "Drafts", "Junk", "Deleted", "Archive"].map(String::from);
        if !need {
            return Ok(folders);
        }
        if let Some((v, at)) = boxes().lock().ok().and_then(|b| b.get(&self.addr).cloned()) {
            if at.elapsed().as_secs() < 900 {
                return Ok(v);
            }
        }
        {
            for n in s.list(Some(""), Some("*"))?.iter() {
                let t = format!("{:?}", n.attributes()).to_lowercase();
                for (i, k) in ["", "sent", "drafts", "junk", "trash", "archive"]
                    .iter()
                    .enumerate()
                    .skip(1)
                {
                    if t.contains(k) {
                        folders[i] = n.name().into()
                    }
                }
                if t.contains("all") && self.client.is_empty() && self.imap.is_empty() {
                    folders[5] = n.name().into()
                }
            }
        }
        if let Ok(mut b) = boxes().lock() {
            b.insert(self.addr.clone(), (folders.clone(), std::time::Instant::now()));
        }
        Ok(folders)
    }
    fn imap_job(
        &self,
        s: &mut Session,
        f: usize,
        j: Job,
        offset: usize,
        peek: bool,
        full: bool,
    ) -> R<ResultData> {
        let folders = self.folders(s, f != 0 || matches!(j, Job::Trash(_) | Job::Move(..)))?;
        let mailbox = s.select(&folders[f])?;
        let count = mailbox.exists.saturating_sub(offset as u32);
        let validity = mailbox.uid_validity.ok_or("Server omitted UIDVALIDITY")?;
        let uid = |id: String| -> R<u32> {
            let (prefix, number) = id.split_once(':').ok_or("Refresh folder first")?;
            if prefix != validity.to_string() {
                return Err("Mailbox changed. Refresh before continuing.".into());
            }
            Ok(number.parse()?)
        };

        match j {
            Job::Category(index, first) => {
                if !self.gmail() || f != 0 || !(6..=10).contains(&index) {
                    return Err("Select a Gmail inbox".into());
                }
                let name = VIEWS[index].to_ascii_lowercase();
                let ids = s.uid_search(format!("UID {first}:* X-GM-RAW \"category:{name}\""))?;
                Ok(ResultData::Category(
                    index,
                    ids.into_iter().map(|v| format!("{validity}:{v}")).collect(),
                ))
            }
            Job::List(limit) => {
                let mut rows = vec![];
                if count > 0 {
                    for x in s
                        .fetch(
                            format!("{}:{count}", count.saturating_sub(limit as u32) + 1),
                            "(UID FLAGS BODYSTRUCTURE BODY.PEEK[HEADER.FIELDS (FROM SUBJECT DATE MESSAGE-ID REFERENCES IN-REPLY-TO)])",
                        )?
                        .iter()
                    {
                        let (h, _) = mailparse::parse_headers(x.header().unwrap_or_default())?;
                        let get = |k| h.get_first_value(k).unwrap_or_default();
                        let date = get("Date");
                        rows.push(Mail {
                            owner: self.addr.clone(),
                            id: format!("{}:{}",validity,x.uid.ok_or("Missing UID")?),
 thread:["References","In-Reply-To","Message-ID"].iter().map(|k|get(k)).find_map(|v|v.split_whitespace().next().map(str::to_owned)).unwrap_or_default(),
                            from: get("From"),
                            subject: get("Subject"),
                            stamp: mailparse::dateparse(&date).unwrap_or(0),
                            date,
                            attached:x.bodystructure().is_some_and(has_file),unread: !x.flags().contains(&imap::types::Flag::Seen),
                        })
                    }
                }
                Ok(ResultData::List(rows))
            }
            Job::Read(id) => {
                let set = s.uid_fetch(
                    uid(id)?.to_string(),
                    if peek { "BODY.PEEK[]" } else { "BODY[]" },
                )?;
                let raw = set
                    .iter()
                    .next()
                    .and_then(|x| x.body())
                    .ok_or("Message unavailable")?;
                let msg = mailparse::parse_mail(raw)?;
                if peek && !full {
                    return Ok(ResultData::Body(content(&msg)));
                }
                Ok(ResultData::Body(Body::Message(
                    Box::new(content(&msg)),
                    mime(&msg),
                )))
            }
            Job::Move(id, dest) => {
                s.uid_mv(uid(id)?.to_string(), &folders[dest])?;
                Ok(ResultData::Done)
            }
            Job::ImapSeen(ids, read) => {
                let set = uid_set(ids, validity)?;
                s.uid_store(set, if read { r"+FLAGS.SILENT (\Seen)" } else { r"-FLAGS.SILENT (\Seen)" })?;
                Ok(ResultData::Done)
            }
            Job::Seen(id, read) => {
                s.uid_store(
                    uid(id)?.to_string(),
                    if read {
                        r"+FLAGS (\Seen)"
                    } else {
                        r"-FLAGS (\Seen)"
                    },
                )?;
                Ok(ResultData::Done)
            }
            Job::Purge(id) => {
                let id = uid(id)?.to_string();
                let caps = s.capabilities()?;
                if !caps.has_str("UIDPLUS") && !caps.has_str("IMAP4rev2") {
                    return Err("Server does not support selective expunge".into());
                }
                // Never expunge other messages flagged by another client.
                s.uid_store(&id, r"+FLAGS.SILENT (\Deleted)")?;
                s.uid_expunge(&id)?;
                if !s.uid_search(format!("UID {id}"))?.is_empty() {
                    return Err("Server did not delete the message".into());
                }
                Ok(ResultData::Done)
            }
            Job::Trash(id) => {
                s.uid_mv(uid(id)?.to_string(), &folders[4])?;
                Ok(ResultData::Done)
            }
            _ => unreachable!(),
        }
    }
}
fn uid_set(ids: Vec<String>, validity: u32) -> R<String> {
    if ids.is_empty() {
        return Err("No messages selected".into());
    }
    let prefix = format!("{validity}:");
    let mut numbers = Vec::with_capacity(ids.len());
    for id in ids {
        let n: std::num::NonZeroU32 = id.strip_prefix(&prefix)
            .ok_or("Mailbox changed. Refresh before continuing.")?.parse()?;
        numbers.push(n.to_string());
    }
    Ok(numbers.join(","))
}

#[test]
fn batch_uids_are_scoped_to_one_mailbox_generation() {
    let ids = (1..=29).map(|n| format!("42:{n}")).collect();
    assert_eq!(uid_set(ids, 42).unwrap().split(',').count(), 29);
    for bad in ["41:2", "42:*", "42:1,2", "42:0"] {
        assert!(uid_set(vec!["42:1".into(), bad.into()], 42).is_err());
    }
}

pub fn content(m: &mailparse::ParsedMail) -> Body {
    fn find(m: &mailparse::ParsedMail, ty: &str) -> Option<String> {
        if m.ctype.params.contains_key("name")
            || m.get_content_disposition().params.contains_key("filename")
            || m.get_content_disposition().disposition == mailparse::DispositionType::Attachment
        {
            return None;
        }
        if m.ctype.mimetype == ty {
            return m.get_body().ok().filter(|b| !b.trim().is_empty());
        }
        m.subparts.iter().find_map(|child| find(child, ty))
    }
    if let Some(html) = find(m, "text/html") {
        Body::html(&html)
    } else {
        Body::Text(find(m, "text/plain").unwrap_or_default())
    }
}

#[test]
fn prefers_rich_alternative() {
    let raw=b"Content-Type: multipart/alternative; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain\r\n\r\none\r\n--x\r\nContent-Type: text/html\r\n\r\n<table><tr><td>Rich</td></tr></table>\r\n--x--\r\n";
    let Body::Formatted(text) = content(&mailparse::parse_mail(raw).unwrap()) else {
        panic!()
    };
    assert!(text.source.contains("<td>Rich</td>"));
}

fn has_file(b: &imap_proto::types::BodyStructure<'_>) -> bool {
    use imap_proto::types::BodyStructure::*;
    let c = match b {
        Multipart { bodies, .. } => return bodies.iter().any(has_file),
        Message { .. } => return true,
        Basic { common, .. } | Text { common, .. } => common,
    };
    c.disposition.as_ref().is_some_and(|d| {
        d.ty.eq_ignore_ascii_case("attachment")
            || d.params
                .iter()
                .flatten()
                .any(|(k, _)| k.eq_ignore_ascii_case("filename"))
    }) || c
        .ty
        .params
        .iter()
        .flatten()
        .any(|(k, _)| k.eq_ignore_ascii_case("name"))
}
