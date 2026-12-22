use super::*;
use std::ffi::c_void;
use windows_sys::Win32::Networking::WinHttp::*;
struct Handle(*mut c_void);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
fn check(ok: i32) -> R<()> {
    if ok == 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    Ok(())
}
fn handle(h: *mut c_void) -> R<Handle> {
    check((!h.is_null()) as i32)?;
    Ok(Handle(h))
}
fn post(a: &Account, op: &str, q: String) -> R<String> {
    request(a, op, q, None)
}
fn request(a: &Account, op: &str, q: String, on_mail: Option<&dyn Fn()>) -> R<String> {
    unsafe {
        let s = handle(WinHttpOpen(
            w("RustMail/0.1").as_ptr(),
            WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
            null(),
            null(),
            0,
        ))?;
        WinHttpSetTimeouts(
            s.0,
            10000,
            10000,
            15000,
            if on_mail.is_some() { 155000 } else { 25000 },
        );
        let c = handle(WinHttpConnect(s.0, w(&a.host).as_ptr(), 443, 0))?;
        let h = handle(WinHttpOpenRequest(
            c.0,
            w("POST").as_ptr(),
            w("/EWS/Exchange.asmx").as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        check(WinHttpSetOption(
            h.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            &0u32 as *const _ as _,
            4,
        ))?;
        let body = format!(
            r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/" xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><s:Header><t:RequestServerVersion Version="Exchange2010_SP2"/></s:Header><s:Body>{q}</s:Body></s:Envelope>"#
        );
        let headers=w(&format!("Content-Type: text/xml; charset=utf-8\r\nSOAPAction: \"http://schemas.microsoft.com/exchange/services/2006/messages/{op}\"\r\n"));
        for attempt in 0..2 {
            check(WinHttpSendRequest(
                h.0,
                headers.as_ptr(),
                u32::MAX,
                body.as_ptr() as _,
                body.len() as _,
                body.len() as _,
                0,
            ))?;
            check(WinHttpReceiveResponse(h.0, null_mut()))?;
            let mut status = 0u32;
            check(WinHttpQueryHeaders(
                h.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                &mut status as *mut _ as _,
                &mut 4,
                null_mut(),
            ))?;
            if status == 401 && attempt == 0 {
                check(WinHttpSetCredentials(
                    h.0,
                    WINHTTP_AUTH_TARGET_SERVER,
                    WINHTTP_AUTH_SCHEME_NTLM,
                    w(&a.user).as_ptr(),
                    w(&a.pass).as_ptr(),
                    null_mut(),
                ))?;
                continue;
            }
            if status == 401 {
                return Err("EWS 401: Sign-in failed. Check your Windows domain and username or use your full UPN. Check your password and EWS access.".into());
            }
            if status != 200 {
                return Err(
                    format!("EWS HTTP {status}. Check EWS access, server and NTLM.").into(),
                );
            }
            let mut data = Vec::new();
            let mut seen = 0;
            loop {
                let mut buf = [0u8; 16384];
                let mut n = 0;
                let mut available = 0;
                check(WinHttpQueryDataAvailable(h.0, &mut available))?;
                if available == 0 {
                    break;
                }
                check(WinHttpReadData(
                    h.0,
                    buf.as_mut_ptr() as _,
                    available.min(16384),
                    &mut n,
                ))?;
                if n == 0 {
                    break;
                }
                data.extend_from_slice(&buf[..n as usize]);
                if let Some(wake) = on_mail {
                    let now = notices(&data);
                    if now > seen {
                        seen = now;
                        wake()
                    }
                }
                if data.len()
                    > if op == "GetAttachment" {
                        32000000
                    } else {
                        16000000
                    }
                {
                    return Err("EWS response too large".into());
                }
            }
            return Ok(String::from_utf8(data)?);
        }
        Err("Exchange authentication failed".into())
    }
}
fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn exec(a: &Account, f: usize, j: Job, offset: usize, peek: bool) -> R<ResultData> {
    let folders = [
        "inbox",
        "sentitems",
        "drafts",
        "junkemail",
        "deleteditems",
        "archive",
    ];
    let folder = folders[f];
    let (op, q) = match &j {
        Job::List(n) => (
            "FindItem",
            format!(
                r#"<m:FindItem Traversal="Shallow"><m:ItemShape><t:BaseShape>IdOnly</t:BaseShape><t:AdditionalProperties><t:FieldURI FieldURI="item:Subject"/><t:FieldURI FieldURI="item:HasAttachments"/><t:FieldURI FieldURI="item:ConversationId"/><t:FieldURI FieldURI="item:DateTimeReceived"/><t:FieldURI FieldURI="message:From"/><t:FieldURI FieldURI="message:IsRead"/></t:AdditionalProperties></m:ItemShape><m:IndexedPageItemView MaxEntriesReturned="{n}" Offset="{offset}" BasePoint="Beginning"/><m:SortOrder><t:FieldOrder Order="Descending"><t:FieldURI FieldURI="item:DateTimeReceived"/></t:FieldOrder></m:SortOrder><m:ParentFolderIds><t:DistinguishedFolderId Id="{folder}"/></m:ParentFolderIds></m:FindItem>"#
            ),
        ),
        Job::Read(id) => (
            "GetItem",
            format!(
                r#"<m:GetItem><m:ItemShape><t:BaseShape>IdOnly</t:BaseShape><t:BodyType>HTML</t:BodyType><t:AdditionalProperties><t:FieldURI FieldURI="item:Body"/><t:FieldURI FieldURI="item:Attachments"/><t:FieldURI FieldURI="message:From"/><t:FieldURI FieldURI="message:ToRecipients"/><t:FieldURI FieldURI="message:CcRecipients"/><t:FieldURI FieldURI="message:ReplyTo"/></t:AdditionalProperties></m:ItemShape><m:ItemIds><t:ItemId Id="{}"/></m:ItemIds></m:GetItem>"#,
                esc(id)
            ),
        ),
        Job::Move(id, dest) => (
            "MoveItem",
            format!(
                r#"<m:MoveItem><m:ToFolderId><t:DistinguishedFolderId Id="{}"/></m:ToFolderId><m:ItemIds><t:ItemId Id="{}"/></m:ItemIds></m:MoveItem>"#,
                folders[*dest],
                esc(id)
            ),
        ),
        Job::Seen(id, read) => {
            let xml = post(
                a,
                "GetItem",
                format!(
                    r#"<m:GetItem><m:ItemShape><t:BaseShape>IdOnly</t:BaseShape></m:ItemShape><m:ItemIds><t:ItemId Id="{}"/></m:ItemIds></m:GetItem>"#,
                    esc(id)
                ),
            )?;
            let d = verified(&xml)?;
            let key = esc(d
                .descendants()
                .find(|n| n.has_tag_name("ItemId"))
                .and_then(|n| n.attribute("ChangeKey"))
                .ok_or("Missing item version")?);
            (
                "UpdateItem",
                format!(
                    r#"<m:UpdateItem ConflictResolution="NeverOverwrite" MessageDisposition="SaveOnly"><m:ItemChanges><t:ItemChange><t:ItemId Id="{}" ChangeKey="{key}"/><t:Updates><t:SetItemField><t:FieldURI FieldURI="message:IsRead"/><t:Message><t:IsRead>{read}</t:IsRead></t:Message></t:SetItemField></t:Updates></t:ItemChange></m:ItemChanges></m:UpdateItem>"#,
                    esc(id)
                ),
            )
        }
        Job::Purge(id) => (
            "DeleteItem",
            format!(
                r#"<m:DeleteItem DeleteType="HardDelete"><m:ItemIds><t:ItemId Id="{}"/></m:ItemIds></m:DeleteItem>"#,
                esc(id)
            ),
        ),
        Job::Trash(id) => (
            "DeleteItem",
            format!(
                r#"<m:DeleteItem DeleteType="MoveToDeletedItems"><m:ItemIds><t:ItemId Id="{}"/></m:ItemIds></m:DeleteItem>"#,
                esc(id)
            ),
        ),
        Job::Send(d) => return deliver(a, d),
        Job::Category(..) => return Err("Not Gmail".into()),
        Job::ImapSeen(..) | Job::Save(..) | Job::Peek(_) | Job::Prefetch(_) => unreachable!(),
    };
    let xml = post(a, op, q)?;
    let doc = roxmltree::Document::parse(&xml)?;
    let code = doc
        .descendants()
        .find(|n| n.has_tag_name("ResponseCode"))
        .and_then(|n| n.text())
        .unwrap_or("Invalid Exchange response");
    if code != "NoError" {
        return Err(code.to_string().into());
    }
    match j {
        Job::List(_) => {
            let mut rows = vec![];
            for m in doc.descendants().filter(|n| n.has_tag_name("Message")) {
                let get = |k: &str| {
                    m.descendants()
                        .find(|n| n.has_tag_name(k))
                        .and_then(|n| n.text())
                        .unwrap_or("")
                        .to_owned()
                };
                let date = get("DateTimeReceived");
                let stamp = chrono::DateTime::parse_from_rfc3339(&date)
                    .map(|d| d.timestamp())
                    .unwrap_or(0);
                let mut from = get("EmailAddress");
                if !from.contains('@') {
                    from = get("Name")
                }
                rows.push(Mail {
                    owner: a.addr.clone(),
                    id: m
                        .children()
                        .find_map(|n| n.attribute("Id"))
                        .ok_or("Missing EWS id")?
                        .into(),
                    subject: get("Subject"),
                    date,
                    stamp,
                    from,
                    thread: m
                        .children()
                        .find(|n| n.has_tag_name("ConversationId"))
                        .and_then(|n| n.attribute("Id"))
                        .unwrap_or("")
                        .to_owned(),
                    attached: get("HasAttachments") == "true",
                    unread: get("IsRead") == "false",
                })
            }
            if offset != 0 || matches!(j, Job::List(200)) && peek {
                let root = doc
                    .descendants()
                    .find(|n| n.has_tag_name("RootFolder"))
                    .ok_or("Missing EWS folder")?;
                let next = if matches!(
                    root.attribute("IncludesLastItemInRange"),
                    Some("false" | "0")
                ) {
                    Some(
                        root.attribute("IndexedPagingOffset")
                            .and_then(|x| x.parse().ok())
                            .filter(|v: &usize| *v > offset)
                            .ok_or("Missing EWS page offset")?,
                    )
                } else {
                    None
                };
                return Ok(ResultData::HistoryPage(rows, next));
            }
            Ok(ResultData::List(rows))
        }
        Job::Read(_) => {
            let body = doc
                .descendants()
                .find(|n| {
                    n.has_tag_name((
                        "http://schemas.microsoft.com/exchange/services/2006/types",
                        "Body",
                    ))
                })
                .ok_or("Missing EWS body")?;
            let t = body.text().unwrap_or("");
            let parent = body.parent().ok_or("Missing message")?;
            let mut meta = details(parent, &a.addr);
            let mut budget = 10 * 1024 * 1024;
            if !peek && t.contains("cid:") {
                for (file, n) in meta
                    .files
                    .iter_mut()
                    .zip(
                        parent
                            .children()
                            .filter(|n| n.has_tag_name("Attachments"))
                            .flat_map(|n| n.children())
                            .filter(|n| n.is_element()),
                    )
                    .take(12)
                {
                    if let Some(id) = n
                        .children()
                        .find(|n| n.has_tag_name("ContentId"))
                        .and_then(|n| n.text())
                    {
                        if file.size > 0
                            && file.size <= budget.min(6 * 1024 * 1024)
                            && t.contains(id.trim_matches(['<', '>']))
                        {
                            if let Ok(raw) = file.load(a) {
                                if raw.len() <= budget {
                                    budget -= raw.len();
                                    let bytes: Arc<[u8]> = raw.into();
                                    meta.inline.push((id.into(), bytes.clone()));
                                    file.source = Source::Bytes(bytes)
                                }
                            }
                        }
                    }
                }
            }
            Ok(ResultData::Body(Body::Message(
                Box::new(
                    if body
                        .attribute("BodyType")
                        .is_some_and(|v| v.eq_ignore_ascii_case("html"))
                    {
                        Body::html(t)
                    } else {
                        Body::from(t)
                    },
                ),
                meta,
            )))
        }
        _ => Ok(ResultData::Done),
    }
}
#[test]
fn xml() {
    assert_eq!(esc("<a&b>"), "&lt;a&amp;b&gt;")
}

fn notices(data: &[u8]) -> usize {
    data.windows(b"NewMailEvent>".len())
        .filter(|v| *v == b"NewMailEvent>")
        .count()
        / 2
}
pub fn stream(a: &Account, tx: &Sender<Event>, run: &dyn Fn() -> bool) -> R<()> {
    let xml=post(a,"Subscribe",r#"<m:Subscribe><m:StreamingSubscriptionRequest><t:FolderIds><t:DistinguishedFolderId Id="inbox"/></t:FolderIds><t:EventTypes><t:EventType>NewMailEvent</t:EventType></t:EventTypes></m:StreamingSubscriptionRequest></m:Subscribe>"#.into())?;
    let doc = roxmltree::Document::parse(&xml)?;
    let id = esc(doc
        .descendants()
        .find(|n| n.has_tag_name("SubscriptionId"))
        .and_then(|n| n.text())
        .ok_or("EWS streaming unavailable")?);
    let wake = || {
        if run() {
            tx.send(Event::Wake(a.addr.clone())).ok();
        }
    };
    wake();
    let result = (|| -> R<()> {
        while run() {
            let q=format!("<m:GetStreamingEvents><m:SubscriptionIds><t:SubscriptionId>{id}</t:SubscriptionId></m:SubscriptionIds><m:ConnectionTimeout>2</m:ConnectionTimeout></m:GetStreamingEvents>");
            let start = std::time::Instant::now();
            let data = request(a, "GetStreamingEvents", q, Some(&wake))?;
            if !data.contains("NoError")
                || data.contains("ResponseClass=\"Error\"")
                || start.elapsed().as_secs() < 2
            {
                return Err("Stream rejected".into());
            }
            wake();
        }
        Ok(())
    })();
    let _ = post(
        a,
        "Unsubscribe",
        format!("<m:Unsubscribe><m:SubscriptionId>{id}</m:SubscriptionId></m:Unsubscribe>"),
    );
    result
}
#[test]
fn partial_stream() {
    let data = b"<t:NewMailEvent><t:ItemId/></t:NewMailEvent><t:NewMailEvent>";
    assert_eq!(notices(&data[..24]), 0);
    assert_eq!(notices(data), 1);
}

use base64::{engine::general_purpose::STANDARD, Engine};
fn verified(xml: &str) -> R<roxmltree::Document<'_>> {
    let d = roxmltree::Document::parse(xml)?;
    let mut ok = false;
    for code in d.descendants().filter(|n| n.has_tag_name("ResponseCode")) {
        if code.text() != Some("NoError") {
            return Err(code.text().unwrap_or("Exchange error").to_owned().into());
        }
        ok = true;
    }
    if !ok {
        return Err("Missing Exchange response".into());
    }
    Ok(d)
}
fn decode(xml: &str) -> R<Vec<u8>> {
    let doc = verified(xml)?;
    let s = doc
        .descendants()
        .find(|n| n.has_tag_name("Content"))
        .ok_or("No file data returned")?
        .text()
        .unwrap_or("");
    Ok(STANDARD.decode(s.split_whitespace().collect::<String>())?)
}
pub fn download(a: &Account, id: &str) -> R<Vec<u8>> {
    decode(&post(
        a,
        "GetAttachment",
        format!(
            r#"<m:GetAttachment><m:AttachmentIds><t:AttachmentId Id="{}"/></m:AttachmentIds></m:GetAttachment>"#,
            esc(id)
        ),
    )?)
}
fn details(node: roxmltree::Node, owner: &str) -> Details {
    let group = |name: &str| {
        node.children()
            .filter(|n| n.has_tag_name(name))
            .flat_map(|n| n.descendants())
            .filter(|n| n.has_tag_name("EmailAddress"))
            .filter_map(|n| n.text())
            .filter(|s| s.parse::<lettre::Address>().is_ok())
            .map(str::to_string)
            .collect::<Vec<_>>()
    };
    let mut d = Details {
        to: group("ToRecipients"),
        cc: group("CcRecipients"),
        reply: group("ReplyTo")
            .into_iter()
            .chain(group("From"))
            .next()
            .unwrap_or_default(),
        ..Default::default()
    };
    for file in node
        .children()
        .filter(|n| n.has_tag_name("Attachments"))
        .flat_map(|n| n.children())
        .filter(|n| n.is_element())
    {
        let field = |tag: &str| {
            file.children()
                .find(|n| n.has_tag_name(tag))
                .and_then(|n| n.text())
                .unwrap_or("")
        };
        let id = file
            .children()
            .find(|n| n.has_tag_name("AttachmentId"))
            .and_then(|n| n.attribute("Id"));
        let source = match id {
            Some(key) if file.has_tag_name("FileAttachment") => {
                Source::Exchange(owner.into(), key.into())
            }
            _ => Source::Unavailable,
        };
        d.files.push(FilePart {
            inline_photo:false,
            name: clean(field("Name")),
            size: field("Size").parse().unwrap_or_default(),
            source,
        });
    }
    d
}
fn create(d: &Draft) -> String {
    let disposition = if d.files.is_empty() {
        r#"MessageDisposition="SendAndSaveCopy"><m:SavedItemFolderId><t:DistinguishedFolderId Id="sentitems"/></m:SavedItemFolderId>"#
    } else {
        r#"MessageDisposition="SaveOnly"><m:SavedItemFolderId><t:DistinguishedFolderId Id="drafts"/></m:SavedItemFolderId>"#
    };
    let kind = if d.html.is_some() { "HTML" } else { "Text" };
    let mut q=format!("<m:CreateItem {disposition}<m:Items><t:Message><t:Subject>{}</t:Subject><t:Body BodyType=\"{kind}\">{}</t:Body>",esc(&d.title),esc(d.html.as_deref().unwrap_or(&d.text)));
    for (tag, g) in ["ToRecipients", "CcRecipients", "BccRecipients"]
        .iter()
        .zip(&d.groups)
    {
        if !g.is_empty() {
            q += &format!("<t:{tag}>");
            for s in g {
                q += &format!(
                    "<t:Mailbox><t:EmailAddress>{}</t:EmailAddress></t:Mailbox>",
                    esc(s)
                )
            }
            q += &format!("</t:{tag}>")
        }
    }
    q + "</t:Message></m:Items></m:CreateItem>"
}
fn deliver(a: &Account, d: &Draft) -> R<ResultData> {
    let data = d.data(a)?;
    let xml = post(a, "CreateItem", create(d))?;
    let doc = verified(&xml)?;
    if data.is_empty() {
        return Ok(ResultData::Done);
    }
    let item = doc
        .descendants()
        .find(|n| n.has_tag_name("ItemId"))
        .ok_or("Missing draft ID")?;
    let id = esc(item.attribute("Id").ok_or("Missing ID")?);
    let key = esc(item.attribute("ChangeKey").ok_or("Missing change key")?);
    let mut q = format!(
        r#"<m:CreateAttachment><m:ParentItemId Id="{id}" ChangeKey="{key}"/><m:Attachments>"#
    );
    for (i,(name, b)) in data.into_iter().enumerate() {
        let inline = d.files[i].photo_type().map(|kind| format!(
            "<t:ContentType>{kind}</t:ContentType><t:ContentId>photo{i}@rustmail</t:ContentId><t:IsInline>true</t:IsInline>"
        )).unwrap_or_default();
        q += &format!(
            "<t:FileAttachment><t:Name>{}</t:Name>{inline}<t:Content>{}</t:Content></t:FileAttachment>",
            esc(&name),
            STANDARD.encode(b)
        )
    }
    let response = post(
        a,
        "CreateAttachment",
        q + "</m:Attachments></m:CreateAttachment>",
    )?;
    let attached = verified(&response)?;
    let ids = attached
        .descendants()
        .filter(|n| n.has_tag_name("AttachmentId"))
        .collect::<Vec<_>>();
    if ids.len() != d.files.len() {
        return Err("Upload incomplete. Check Drafts.".into());
    }
    let key = esc(ids
        .last()
        .and_then(|n| n.attribute("RootItemChangeKey"))
        .ok_or("Upload not confirmed. Check Drafts.")?);
    let sent = post(
        a,
        "SendItem",
        format!(
            r#"<m:SendItem SaveItemToFolder="true"><m:ItemIds><t:ItemId Id="{id}" ChangeKey="{key}"/></m:ItemIds><m:SavedItemFolderId><t:DistinguishedFolderId Id="sentitems"/></m:SavedItemFolderId></m:SendItem>"#
        ),
    )?;
    verified(&sent)?;
    Ok(ResultData::Done)
}

#[test]
fn attachments() {
    let xml = r#"<t:Message xmlns:t="urn:t"><t:Attachments><t:FileAttachment><t:AttachmentId Id="123"/><t:Name>Report.xlsx</t:Name><t:Size>99</t:Size></t:FileAttachment></t:Attachments><t:ToRecipients><t:Mailbox><t:EmailAddress>me@example.org</t:EmailAddress></t:Mailbox></t:ToRecipients></t:Message>"#;
    let doc = roxmltree::Document::parse(xml).unwrap();
    let m = details(doc.root_element(), "me@example.org");
    assert_eq!(m.files[0].name, "Report.xlsx");
    assert_eq!(m.to, ["me@example.org"]);
    assert!(m.files[0].load(&Account::default()).is_err());
    assert_eq!(
        decode("<r><ResponseCode>NoError</ResponseCode><Content>dGVzdA==</Content></r>").unwrap(),
        b"test"
    );
    assert!(decode("<r><ResponseCode>ErrorAccessDenied</ResponseCode></r>").is_err());
    let d = Draft {
        groups: [
            m.to,
            vec!["c@example.org".into()],
            vec!["b@example.org".into()],
        ],
        title: "<&".into(),
        files: m.files,
        ..Default::default()
    };
    let s = create(&d);
    assert!(
        s.contains("SaveOnly")
            && s.contains("&lt;&amp;")
            && s.contains("BccRecipients")
            && s.contains("CcRecipients")
    );
}
