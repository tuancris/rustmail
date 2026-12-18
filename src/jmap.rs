//! JMAP Core and Mail (RFC 8620/8621). Explicit HTTPS session URL, same-origin bearer only.
use super::*;
use serde_json::{json, Value as V};
use std::io::Read;
const CORE: &str = "urn:ietf:params:jmap:core";
const MAIL: &str = "urn:ietf:params:jmap:mail";
const SUB: &str = "urn:ietf:params:jmap:submission";
pub fn endpoint(s: &str) -> R<url::Url> {
    let u = url::Url::parse(s)?;
    if u.scheme() != "https"
        || !u.username().is_empty()
        || u.password().is_some()
        || u.fragment().is_some()
        || u.host_str().is_none()
    {
        return Err("Use a verified HTTPS session URL without credentials".into());
    }
    Ok(u)
}
fn same(a: &Account, url: &str) -> R<()> {
    if endpoint(url)?.origin() != endpoint(&a.jmap)?.origin() {
        return Err("Cross-origin JMAP endpoint blocked".into());
    }
    Ok(())
}
fn data(v: &V) -> R<&str> {
    v.as_str()
        .filter(|s| !s.is_empty())
        .ok_or("JMAP field missing".into())
}
fn read(r: ureq::Response) -> R<Vec<u8>> {
    let mut b = vec![];
    r.into_reader()
        .take(40 * 1024 * 1024 + 1)
        .read_to_end(&mut b)?;
    if b.len() > 40 * 1024 * 1024 {
        return Err("JMAP response exceeds 40 MiB".into());
    }
    Ok(b)
}
fn req(a: &Account, method: &str, url: &str) -> R<ureq::Request> {
    same(a, url)?;
    Ok(ureq::AgentBuilder::new()
        .redirects(0)
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .request(method, url)
        .set("Authorization", &format!("Bearer {}", a.pass)))
}
fn parse(r: Result<ureq::Response, ureq::Error>) -> R<V> {
    let r = r.map_err(|_| "JMAP request failed. Check session URL, token and permissions.")?;
    Ok(serde_json::from_slice(&read(r)?)?)
}
struct Client<'a> {
    a: &'a Account,
    s: V,
    id: String,
}
impl Client<'_> {
    fn call(&self, method: &str, mut arg: V) -> R<V> {
        let submit = method.starts_with("Identity/") || method.starts_with("EmailSubmission/");
        let mut using = vec![CORE, MAIL];
        if submit {
            using.push(SUB)
        }
        arg["accountId"] = json!(self.id);
        let result = parse(
            req(self.a, "POST", data(&self.s["apiUrl"])?)?
                .send_json(json!({"using":using,"methodCalls":[[method,arg,"r"]]})),
        )?;
        let r = &result["methodResponses"][0];
        if r[0] != method || r[2] != "r" || r[1]["accountId"] != self.id {
            return Err(format!("JMAP {method} rejected").into());
        }
        Ok(r[1].clone())
    }
    fn template(&self, field: &str, blob: &str) -> R<String> {
        let enc = |s: &str| url::form_urlencoded::byte_serialize(s.as_bytes()).collect::<String>();
        Ok(data(&self.s[field])?
            .replace("{accountId}", &enc(&self.id))
            .replace("{blobId}", &enc(blob))
            .replace("{name}", "mail.eml")
            .replace("{type}", "message%2Frfc822"))
    }
    fn patch(&self, id: &str, change: V) -> R<()> {
        let r = self.call("Email/set", json!({"update":{(id):change}}))?;
        if r["updated"].get(id).is_none() {
            return Err("JMAP update failed".into());
        }
        Ok(())
    }
    fn submit(&self, d: &Draft, boxes: &V) -> R<ResultData> {
        let drafts = folder(boxes, 2)?;
        let sent = folder(boxes, 1)?;
        let ids = self.call("Identity/get", json!({}))?;
        let identity = ids["list"]
            .as_array()
            .and_then(|v| {
                v.iter().find(|i| {
                    i["email"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case(&self.a.addr))
                })
            })
            .ok_or("No matching JMAP sending identity")?;
        let mail = d.smtp(self.a)?;
        let recipients = mail
            .envelope()
            .to()
            .iter()
            .map(|v| json!({"email":v.to_string()}))
            .collect::<Vec<_>>();
        let upload = parse(
            req(self.a, "POST", &self.template("uploadUrl", "")?)?
                .set("Content-Type", "message/rfc822")
                .send_bytes(&mail.formatted()),
        )?;
        let imported=self.call("Email/import",json!({"emails":{"msg":{"blobId":data(&upload["blobId"])?,"mailboxIds":{(drafts):true},"keywords":{"$draft":true,"$seen":true}}}}))?;
        let id = data(&imported["created"]["msg"]["id"])?;
        let r=self.call("EmailSubmission/set",json!({"create":{"s":{"identityId":data(&identity["id"])?,"emailId":id,"envelope":{"mailFrom":{"email":self.a.addr},"rcptTo":recipients}}},"onSuccessUpdateEmail":{"#s":{"mailboxIds":{(sent):true},"keywords/$draft":null}}}))?;
        data(&r["created"]["s"]["id"]).map_err(|_| "Submission failed. Check Drafts and Sent.")?;
        Ok(ResultData::Done)
    }
}
fn folder(boxes: &V, f: usize) -> R<&str> {
    let role = ["inbox", "sent", "drafts", "junk", "trash", "archive"][f];
    boxes["list"]
        .as_array()
        .and_then(|v| v.iter().find(|b| b["role"] == role))
        .and_then(|b| b["id"].as_str())
        .ok_or("Folder missing on JMAP server".into())
}
fn row(a: &Account, v: &V) -> R<Mail> {
    let date = data(&v["receivedAt"])?.to_string();
    let from = &v["from"][0];
    let addr = from["email"].as_str().unwrap_or("");
    Ok(Mail {
        owner: a.addr.clone(),
        id: data(&v["id"])?.into(),
        thread: v["threadId"].as_str().unwrap_or("").into(),
        from: from["name"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map_or_else(|| addr.into(), |n| format!("{n} <{addr}>")),
        subject: v["subject"].as_str().unwrap_or("").into(),
        stamp: chrono::DateTime::parse_from_rfc3339(&date).map_or(0, |d| d.timestamp()),
        date,
        unread: v["keywords"]["$seen"] != true,
        attached: v["hasAttachment"] == true,
    })
}
pub fn exec(a: &Account, f: usize, j: Job, offset: usize, peek: bool) -> R<ResultData> {
    let s = parse(req(a, "GET", &a.jmap)?.call())?;
    let id = data(&s["primaryAccounts"][MAIL])?.to_owned();
    let c = Client { a, s, id };
    match j {
        Job::Read(id) => {
            let m = c.call("Email/get", json!({"ids":[id],"properties":["blobId"]}))?;
            let url = c.template("downloadUrl", data(&m["list"][0]["blobId"])?)?;
            let raw = read(
                req(a, "GET", &url)?
                    .call()
                    .map_err(|_| "JMAP download failed")?,
            )?;
            let msg = mailparse::parse_mail(&raw)?;
            if peek {
                return Ok(ResultData::Body(mail::content(&msg)));
            }
            let body = Body::Message(Box::new(mail::content(&msg)), mime(&msg));
            c.patch(&id, json!({"keywords/$seen":true}))?;
            return Ok(ResultData::Body(body));
        }
        Job::Seen(id, read) => {
            c.patch(
                &id,
                json!({"keywords/$seen":if read{V::Bool(true)}else{V::Null}}),
            )?;
            return Ok(ResultData::Done);
        }
        _ => (),
    }
    let boxes = c.call("Mailbox/get", json!({"properties":["id","role"]}))?;
    let src = folder(&boxes, f)?;
    match j {
        Job::List(limit) => {
            let mut rows = vec![];
            while rows.len() < limit {
                let n = (limit - rows.len()).min(50);
                let q=c.call("Email/query",json!({"filter":{"inMailbox":src},"sort":[{"property":"receivedAt","isAscending":false}],"position":offset+rows.len(),"limit":n}))?;
                let ids = q["ids"].as_array().ok_or("No JMAP result")?;
                if ids.is_empty() {
                    break;
                }
                let m=c.call("Email/get",json!({"ids":ids,"properties":["id","threadId","subject","from","receivedAt","keywords","hasAttachment"]}))?;
                let list = m["list"].as_array().ok_or("No JMAP messages")?;
                for item in list {
                    rows.push(row(a, item)?)
                }
                if list.len() < n {
                    break;
                }
            }
            Ok(ResultData::List(rows))
        }
        Job::Send(d) => c.submit(&d, &boxes),
        Job::Purge(id) => {
            let current = c.call("Email/get", json!({"ids":[id],"properties":["mailboxIds"]}))?;
            let state = current["state"].as_str().ok_or("Missing email state")?;
            if current["list"][0]["mailboxIds"][src] != true {
                return Err("Message no longer in Trash".into());
            }
            let result = c.call("Email/set", json!({"ifInState":state,"destroy":[id]}))?;
            if result["destroyed"][0] != id {
                return Err("Server did not delete the message".into());
            }
            Ok(ResultData::Done)
        }
        Job::Move(_, _) | Job::Trash(_) => {
            let (id, dest) = match j {
                Job::Move(id, d) => (id, d),
                Job::Trash(id) => (id, 4),
                _ => unreachable!(),
            };
            let dst = folder(&boxes, dest)?;
            if src == dst {
                return Err("Already in folder".into());
            }
            c.patch(
                &id,
                json!({(format!("mailboxIds/{src}")):null,(format!("mailboxIds/{dst}")):true}),
            )?;
            Ok(ResultData::Done)
        }
        _ => Err("Unsupported JMAP operation".into()),
    }
}
#[test]
fn offline_jmap() {
    let a = Account {
        jmap: "https://example.org/session".into(),
        ..Default::default()
    };
    assert!(same(&a, "https://example.org/api").is_ok());
    for v in [
        "http://example.org",
        "https://example.org.evil.test/",
        "https://me@example.org",
        "https://example.org:8443",
    ] {
        assert!(same(&a, v).is_err())
    }
    let m=row(&a,&json!({"id":"1","receivedAt":"2026-01-01T00:00:00Z","keywords":{"$seen":true},"hasAttachment":true})).unwrap();
    assert!(!m.unread && m.attached);
    assert_eq!(
        folder(&json!({"list":[{"role":"inbox","id":"abc"}]}), 0).unwrap(),
        "abc"
    )
}
