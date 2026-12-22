use super::*;
use lettre::message::{header::ContentType, Attachment, Mailbox, Mailboxes, MultiPart, SinglePart};
use mailparse::MailHeaderMap;
use std::io::{Read, Write};
pub const LIMIT: usize = 20 * 1024 * 1024;
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum Source {
    Local(PathBuf),
    Bytes(Arc<[u8]>),
    Exchange(String, String),
    Unavailable,
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct FilePart {
    pub name: String,
    pub size: usize,
    pub source: Source,
    #[serde(default)]
    pub inline_photo: bool,
}
#[derive(Clone, Default, Debug)]
pub struct Details {
    pub inline: Vec<(String, Arc<[u8]>)>,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub reply: String,
    pub files: Vec<FilePart>,
}
#[derive(Clone, Default)]
pub struct Draft {
    pub groups: [Vec<String>; 3],
    pub title: String,
    pub text: String,
    pub html: Option<String>,
    pub files: Vec<FilePart>,
}
pub fn addresses(s: &str) -> R<Vec<String>> {
    if s.trim().is_empty() {
        return Ok(vec![]);
    }
    if s.contains(['\r', '\n']) {
        return Err("Invalid address".into());
    }
    let mut list = vec![];
    for group in s.split(';').filter(|s| !s.trim().is_empty()) {
        for m in group.trim().parse::<Mailboxes>()?.iter() {
            let v = m.email.to_string();
            if !list.contains(&v) {
                list.push(v)
            }
        }
    }
    Ok(list)
}
pub fn clean(s: &str) -> String {
    let name = s
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*\u{202e}".contains(c) {
                '_'
            } else {
                c
            }
        })
        .take(180)
        .collect::<String>();
    let n = name.trim_matches([' ', '.']);
    if n.is_empty() {
        "attachment.bin".into()
    } else {
        n.into()
    }
}
impl FilePart {
    pub fn photo_type(&self) -> Option<&'static str> {
        if !self.inline_photo {
            return None;
        }
        match self.name.rsplit_once('.')?.1.to_ascii_lowercase().as_str() {
            "png" => Some("image/png"),
            "jpg" | "jpeg" => Some("image/jpeg"),
            "gif" => Some("image/gif"),
            "webp" => Some("image/webp"),
            _ => None,
        }
    }
    pub fn load(&self, a: &Account) -> R<Vec<u8>> {
        if self.size > LIMIT {
            return Err("Attachment exceeds 20 MiB".into());
        }
        let bytes = match &self.source {
            Source::Bytes(b) => b.to_vec(),
            Source::Local(p) => {
                let mut b = vec![];
                fs::File::open(p)?
                    .take((LIMIT + 1) as u64)
                    .read_to_end(&mut b)?;
                if b.len() != self.size {
                    return Err("File size changed. Attach it again.".into());
                }
                b
            }
            Source::Exchange(owner, id) if owner == &a.addr => ews::download(a, id)?,
            _ => {
                return Err(
                    "Attachment unavailable or unsupported. Check the original message.".into(),
                )
            }
        };
        if bytes.len() > LIMIT {
            return Err("Attachment exceeds 20 MiB".into());
        }
        Ok(bytes)
    }
    pub fn save(&self, a: &Account, path: &PathBuf) -> R<ResultData> {
        let b = self.load(a)?;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        f.write_all(&b)?;
        f.sync_all()?;
        Ok(ResultData::Saved)
    }
}
impl Draft {
    pub fn data(&self, a: &Account) -> R<Vec<(String, Vec<u8>)>> {
        let mut left = LIMIT;
        let mut data = vec![];
        for file in &self.files {
            let b = file.load(a)?;
            left = left
                .checked_sub(b.len())
                .ok_or("Attachments exceed 20 MiB total")?;
            data.push((file.name.clone(), b));
        }
        Ok(data)
    }
    pub fn smtp(&self, a: &Account) -> R<lettre::Message> {
        let mut b = lettre::Message::builder()
            .from(a.addr.parse()?)
            .subject(&self.title);
        for (i, g) in self.groups.iter().enumerate() {
            for v in g {
                let m: Mailbox = v.parse()?;
                b = match i {
                    0 => b.to(m),
                    1 => b.cc(m),
                    _ => b.bcc(m),
                }
            }
        }
        let text = SinglePart::plain(self.text.clone());
        if let Some(html) = &self.html {
            let mut related = MultiPart::related().singlepart(SinglePart::html(html.clone()));
            let mut attachments = Vec::new();
            let mut has_images = false;
            for (i, (name, bytes)) in self.data(a)?.into_iter().enumerate() {
                if let Some(kind) = self.files[i].photo_type() {
                    has_images = true;
                    related = related.singlepart(
                        Attachment::new_inline_with_name(format!("photo{i}@rustmail"), name)
                            .body(bytes, ContentType::parse(kind)?),
                    );
                } else {
                    attachments.push(
                        Attachment::new(name)
                            .body(bytes, ContentType::parse("application/octet-stream")?),
                    );
                }
            }
            let alt = MultiPart::alternative().singlepart(text);
            let alt = if has_images {
                alt.multipart(related)
            } else {
                alt.singlepart(SinglePart::html(html.clone()))
            };
            if attachments.is_empty() {
                return Ok(b.multipart(alt)?);
            }
            let mut parts = MultiPart::mixed().multipart(alt);
            for file in attachments {
                parts = parts.singlepart(file);
            }
            return Ok(b.multipart(parts)?);
        }

        if self.files.is_empty() {
            return Ok(b.singlepart(text)?);
        }
        let mut parts = MultiPart::mixed().singlepart(text);
        for (name, bytes) in self.data(a)? {
            parts = parts.singlepart(
                Attachment::new(name).body(bytes, ContentType::parse("application/octet-stream")?),
            )
        }
        Ok(b.multipart(parts)?)
    }
}
pub fn mime(m: &mailparse::ParsedMail) -> Details {
    fn walk(m: &mailparse::ParsedMail, d: &mut Details, left: &mut usize) {
        let disp = m.get_content_disposition();
        let name = disp
            .params
            .get("filename")
            .or_else(|| m.ctype.params.get("name"));
        let cid = m
            .headers
            .get_first_value("Content-ID")
            .filter(|_| m.ctype.mimetype.starts_with("image/"));
        if cid.is_some()
            || name.is_some()
            || disp.disposition == mailparse::DispositionType::Attachment
        {
            let mut file = FilePart {
                inline_photo: false,
                name: clean(name.map_or("attachment.bin", String::as_str)),
                size: m.raw_bytes.len(),
                source: Source::Unavailable,
            };
            if file.size <= LIMIT * 2 {
                if let Ok(b) = m.get_body_raw() {
                    file.size = b.len();
                    if b.len() <= *left {
                        *left -= b.len();
                        let bytes: Arc<[u8]> = b.into();
                        if let Some(key) = cid {
                            d.inline.push((key, bytes.clone()))
                        }
                        file.source = Source::Bytes(bytes)
                    }
                }
            }
            d.files.push(file);
        } else {
            for p in &m.subparts {
                walk(p, d, left)
            }
        }
    }
    let get = |key: &str| {
        m.headers
            .get_all_values(key)
            .iter()
            .flat_map(|s| addresses(s).unwrap_or_default())
            .collect::<Vec<_>>()
    };
    let mut d = Details {
        to: get("To"),
        cc: get("Cc"),
        reply: get("Reply-To")
            .into_iter()
            .next()
            .or_else(|| get("From").into_iter().next())
            .unwrap_or_default(),
        ..Default::default()
    };
    let mut left = LIMIT;
    walk(m, &mut d, &mut left);
    d
}
pub fn choose(h: HWND, save_as: Option<&str>) -> Option<PathBuf> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let mut buf = vec![0u16; 32768];
    if let Some(name) = save_as {
        let v = w(&clean(name));
        buf[..v.len()].copy_from_slice(&v)
    }
    unsafe {
        let mut dlg: OPENFILENAMEW = std::mem::zeroed();
        dlg.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as _;
        dlg.hwndOwner = h;
        dlg.lpstrFile = buf.as_mut_ptr();
        dlg.nMaxFile = buf.len() as _;
        dlg.Flags = OFN_EXPLORER
            | OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_DONTADDTORECENT
            | OFN_NOREADONLYRETURN;
        let ok = if save_as.is_some() {
            GetSaveFileNameW(&mut dlg)
        } else {
            dlg.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut dlg)
        };
        if ok == 0 {
            return None;
        }
        use std::os::windows::ffi::OsStringExt;
        Some(std::ffi::OsString::from_wide(&buf[..buf.iter().position(|&c| c == 0)?]).into())
    }
}

#[test]
fn mime_round_trip() {
    let a = Account {
        addr: "sender@example.org".into(),
        ..Default::default()
    };
    let d = Draft {
        groups: [
            addresses("Alex <a@example.org>; b@example.org").unwrap(),
            addresses("c@example.org").unwrap(),
            addresses("hidden@example.org").unwrap(),
        ],
        text: "body".into(),
        html: Some("<b>body</b>".into()),
        title: "test".into(),
        files: vec![FilePart {
            inline_photo: false,
            name: "report.xlsx".into(),
            size: 4,
            source: Source::Bytes(Arc::from(&b"test"[..])),
        }],
    };
    let mut photo = d.clone();
    photo.files.push(FilePart {
        inline_photo: true,
        name: "sample.png".into(),
        size: 4,
        source: Source::Bytes(Arc::from(&b"demo"[..])),
    });
    photo.render_body(&[]);
    let wire = photo.smtp(&a).unwrap().formatted();
    let parsed = mailparse::parse_mail(&wire).unwrap();
    assert_eq!(mime(&parsed).inline.len(), 1);
    assert_eq!(mime(&parsed).files.len(), 2);
    assert!(photo.html.unwrap().contains("cid:photo1@rustmail"));
    let msg = d.smtp(&a).unwrap();
    assert_eq!(msg.envelope().to().len(), 4);
    let raw = msg.formatted();
    let m = mailparse::parse_mail(&raw).unwrap();
    assert!(m.headers.get_first_value("Bcc").is_none());
    assert!(String::from_utf8_lossy(&raw).contains("multipart/alternative"));
    let parts = mime(&m);
    assert_eq!(parts.to.len(), 2);
    assert_eq!(parts.cc, ["c@example.org"]);
    assert_eq!(parts.files[0].name, "report.xlsx");
    assert_eq!(parts.files[0].load(&a).unwrap(), b"test");
    assert_eq!(clean("../../test\\foo:bar.txt"), "foo_bar.txt");
    assert!(addresses("bad\r\nCc: other@example.org").is_err());
    let path = PathBuf::from(format!("target/file-test-{}.bin", std::process::id()));
    let _ = fs::remove_file(&path);
    parts.files[0].save(&a, &path).unwrap();
    assert!(parts.files[0].save(&a, &path).is_err());
    assert_eq!(fs::read(&path).unwrap(), b"test");
    fs::remove_file(path).unwrap();
}

#[test]
fn embedded_without_filename() {
    use base64::Engine;
    let raw=format!("Content-Type: image/png\r\nContent-ID: <company>\r\nContent-Transfer-Encoding: base64\r\n\r\n{}",base64::engine::general_purpose::STANDARD.encode(picture::GOOGLE));
    let d = mime(&mailparse::parse_mail(raw.as_bytes()).unwrap());
    assert!(picture::images(&d.inline).contains_key("cid:company"));
}
