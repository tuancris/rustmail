<p align="center"><img src="packaging/icons/rustmail.png" width="96" alt="RustMail"></p>
<h1 align="center">RustMail</h1>
<p align="center">Native Windows mail client built with Rust and Win32 · 0.9.1 alpha · <a href="README.vi.md">Tiếng Việt</a></p>

## Install

Use the Inno Setup wizard to install RustMail, then open it from Start. Windows Settings can uninstall the app. Account data stays in %LOCALAPPDATA%\RustMail. Builds are unsigned. With Inno Setup 6 installed, close RustMail and run .\build.ps1 to test, package and update an existing local installation with SHA-256 verification. Use -PackageOnly to skip deployment. No online update service is enabled.

## Accounts

- Gmail requires a Google app password with two-step verification.
- Microsoft 365 and Outlook.com require your own Entra public client application ID with device flow enabled and delegated Exchange Online IMAP.AccessAsUser.All and SMTP.Send permissions. Enter the code at https://microsoft.com/devicelogin. IMAP and SMTP AUTH must be allowed.
- On-premises Exchange requires NTLM and HTTPS EWS at /EWS/Exchange.asmx. Get the host and Windows domain from your administrator. Only enter a verified hostname. Enter a separate user name and domain or a UPN with a blank domain.

Check From before sending a new message. Reply uses the receiving account. Use All accounts to merge messages, search loaded headers and use More to expand the 50-message window. Minimize to keep receiving mail. Closing exits. IMAP IDLE and EWS streaming fall back to periodic checks on errors.

Select All mail or Unread to filter the list. Press Esc to return from a message.

## Scope

Experimental. No live account tests in this release. IMAP with TLS on 993 and SMTP STARTTLS on 587 can also be configured manually. Server folder support varies. See [feature comparison and shortcuts](FEATURES.vi.md).

## Build

Install stable Rust MSVC, Windows SDK and Visual Studio C++ Build Tools. Run .\build.ps1 to test and package in dist. The IMAP dependency currently emits a Rust future compatibility warning.

- src/main.rs — native UI, DPAPI, account state and installer
- src/mail.rs — IMAP, SMTP, OAuth, MIME and background workers
- src/ews.rs — WinHTTP, NTLM, EWS SOAP operations and streaming
- packaging/icons — application resources






Windows DPAPI protects accounts.bin, library.bin and outbox.bin under the current user. Same-user processes can decrypt them. Actions can clear and disable offline headers and text. Drafts and queued sends persist separately. Send waits 10 seconds for Ctrl+Z in the mailbox. Overdue messages are processed at next launch. Check Sent before retrying an uncertain result.

## Native reader

RustMail lays out EWS and MIME messages using litehtml in a background thread. Win32 paints the result with Direct2D and DirectWrite. Text view uses Windows RichEdit for selection, copying and fallback when a document is too large or complex. No WebView2, scripts or external downloads. HTTP(S) links require confirmation. Inline CID PNG and JPEG images are supported within size limits. External images and some CSS are not rendered. Build with the MSVC C++ toolchain. See THIRD-PARTY.txt for native reader licenses.

## Mail actions

Choose the paperclip under the date to save an attachment under a new filename. Exchange downloads individual files on demand. IMAP decodes them when opening the message. Limit of 20 MiB per outgoing message in file data and 20 MiB of decoded files per incoming IMAP message. Attached Exchange items are not supported. Failed Exchange uploads may leave a draft.

Reply all uses the sender or Reply-To and other To/Cc addresses. Forward includes files and a plain-text quote. Enter addresses separated by commas or semicolons. Click To, Cc or Bcc for suggestions from the selected account in the current list. Attach adds one file at a time. Click the attachment count to remove one. Settings manages notifications, accounts and plain-text signatures.

## 0.9.1
Actions now supports optional history downloads, local labels, conversation grouping and reassignment of eleven shortcuts. History snapshots are DPAPI protected and exclude attachments. Disable offline copies to clear downloaded history. IMAP / JMAP offers experimental JMAP with a bearer token and same-origin HTTPS endpoints. See FEATURES.vi.md for limits. No live provider testing was performed.

## Windows notifications
Use Setup to register the Start menu shortcut and Windows notification ID. Settings → Test notification submits one synthetic toast without sending email. Save Notifications on per account. Keep RustMail open or minimized. Windows controls banners and Notification Center. The app shows the mailbox address, not the subject or message body. Clicking a toast does not open the message.
