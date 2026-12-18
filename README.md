<p align="center"><img src="packaging/icons/rustmail.png" width="92" alt=""></p>
<h1 align="center">RustMail</h1>
<p align="center"><strong>A native Windows inbox you can leave running all day.</strong></p>
<p align="center">
  <a href="https://github.com/tuancris/rustmail/actions/workflows/windows.yml"><img alt="Windows build" src="https://github.com/tuancris/rustmail/actions/workflows/windows.yml/badge.svg"></a>
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/License-MIT-238636"></a>
  <img alt="Windows x64" src="https://img.shields.io/badge/Windows-x64-0078D4">
  <img alt="Rust and Win32" src="https://img.shields.io/badge/Rust-Win32-262626">
</p>
<p align="center"><a href="#get-started">Download</a> · <a href="#memory-footprint">Memory</a> · <a href="#why-win32">Architecture</a> · <a href="#build-from-source">Build</a></p>

Keep personal Gmail, work Exchange and an independent IMAP account in one inbox. Close the window and RustMail can keep listening for new mail in the system tray. Click a notification to return to the message, reply from the account that received it, then get back to work.

RustMail is written in Rust against the Windows desktop APIs. **Win32** owns the window, **Direct2D** draws the interface and **DirectWrite** lays out text. Even HTML email takes a native path. There is no embedded browser, WebView2, Electron or JavaScript runtime.

## Memory footprint

A mail client spends much of its life waiting. The first measurement we care about is what stays in RAM after you close the window.

| RustMail 1.0.12 · Windows x64 | Measured | What it counts |
| --- | ---: | --- |
| **Private working set** | **47.0 MiB** | Resident pages exclusive to RustMail |
| Total working set | 112.5 MiB | All resident pages, including shareable pages |
| Standalone executable | 8.16 MiB | File size on disk, excluding mailbox data |

One existing profile, running in the tray with no visible main window. Both memory counters stayed constant across ten samples taken roughly two seconds apart. The private figure is included in the total. These are observations from one session. Opening image-heavy newsletters, syncing history or composing with attachments can raise memory use.

<details>
<summary>Repeat the measurement in PowerShell</summary>

Let sync settle, close the window with background mode enabled and run the following command. Windows reports both counters in bytes.

```powershell
1..10 | ForEach-Object {
    Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "Name='RustMail'" |
        Select-Object IDProcess,
            @{Name='PrivateMiB'; Expression={[math]::Round($_.WorkingSetPrivate / 1MB, 1)}},
            @{Name='TotalMiB'; Expression={[math]::Round($_.WorkingSet / 1MB, 1)}}
    Start-Sleep -Seconds 2
}
```

</details>

### RustMail, Outlook and Gmail

| Client | What renders the inbox | How to measure it fairly |
| --- | --- | --- |
| RustMail | Direct2D and DirectWrite | Measure the RustMail process |
| [New Outlook for Windows](https://learn.microsoft.com/en-us/microsoft-365-apps/outlook/overview-new-outlook-windows) | Windows app built on WebView2 | Include the app and its associated WebView2 processes |
| Gmail in a browser | The browser's rendering engine | Use a clean browser profile and report both the full process tree and the increase over a blank tab |

For a side-by-side benchmark, open the same mailbox at the same window size, wait for sync, then repeat with the same HTML message open. Sum **private working sets** across the relevant processes to avoid counting shared pages twice. Measure tray operation separately. Closing a Gmail tab changes the workload.

Only RustMail has been measured here. A RAM ranking would require matching runs of all three clients.

## Why Win32?

The inbox and the email inside it have different jobs. The inbox needs predictable scrolling, keyboard input, DPI changes and a connection to the Windows shell. A message needs a document layout engine. RustMail keeps those responsibilities separate.

### One window, two rendering paths

```text
Mailbox workers ──► Rust application state ──► Inbox rows, toolbar, composer ──┐
                                                                              ├─► Direct2D + DirectWrite
MIME or EWS body ─► litehtml layout worker ──► Text, image and drawing commands ┘
```

- **The inbox** uses a Win32 message loop and custom drawing. Native edit controls handle text entry, including Vietnamese input. The app can check the actual client area before painting after a tray restore, keeping text sharp when the window changes size.
- **The reader** runs [litehtml](https://github.com/litehtml/litehtml) on a worker thread. It produces a display list that the UI thread paints. Scrolling an already laid-out message can reuse those commands. Scripts, forms and frames stay disabled. Complex CSS can differ from Gmail.
- **The recent-message cache** keeps up to 64 bodies within a 48 MiB content budget. Bodies over 4 MiB bypass it. Entries older than 15 minutes miss on lookup. These limits apply to message bodies alone. Decoded images, graphics resources and mailbox indexes consume additional memory.

### Why skip Tauri and GPUI?

| Approach | What it brings | Trade-off for RustMail |
| --- | --- | --- |
| [Tauri](https://v2.tauri.app/concept/process-model/) | Rust backend and a web frontend using the system WebView2 runtime on Windows | Sharing the installed runtime saves distribution space. A running web interface still needs browser processes, document state and rendering resources. |
| [GPUI](https://gpui.rs/) | A native, GPU-accelerated Rust framework with reusable views and elements | A strong fit for cross-platform custom UI. RustMail already uses Windows text, drawing and shell APIs directly, so adopting GPUI would also mean moving the existing UI into its view and rendering model. |
| **Win32 + Direct2D** | Direct control over invalidation, text layout, caches and Windows integration | RustMail maintains its own hit testing, focus handling, layout and DPI behavior. A port needs a new platform layer. |

GPUI draws directly on the GPU. Its memory profile depends on the application, textures, caches and workload. The reason to choose Win32 here is control over what the Windows client keeps alive. A framework name alone cannot predict RAM usage.

## Everyday mail

- **Triage several accounts together.** Search loaded mail, filter unread messages, select senders' avatars for bulk actions, archive, snooze or apply local labels.
- **Read and reply.** Copy verification codes, open links in your default browser, reply all, forward attachments and choose a signature per account.
- **Send on your terms.** Schedule a message or undo a send during the ten-second delay. Queued mail lives on this PC. If RustMail is closed at send time, it processes overdue items when it next starts.
- **Keep notifications discreet.** Hide sender names and subjects while retaining the receiving address and new-message count. Switch between English and Vietnamese in **Settings → General → Language**.

### How mail reaches the tray

For supported IMAP accounts, IDLE lets the server signal a mailbox change over an open connection. RustMail syncs the inbox and submits a Windows notification. Exchange supports EWS streaming. Periodic checks provide a fallback when listening fails.

Enable **Keep running in the background** to keep receiving alerts after closing the window. **Quit** stops the listeners. Windows controls banner delivery. Use **Settings → Notifications → Send test notification** to check delivery without sending an email.

## Get started

1. Open [Windows builds](https://github.com/tuancris/rustmail/actions/workflows/windows.yml) and choose a successful run on `main`.
2. Sign in to GitHub, download **RustMail-Windows-x64** under **Artifacts**, extract it and run `RustMail-Setup.exe`. Artifacts expire after seven days. Builds are unsigned.
3. Launch RustMail from Start and add an account. Setup registers the Start menu shortcut and notification identity.

| Account | What you need |
| --- | --- |
| Gmail | Two-step verification and a Google app password, where available |
| Microsoft 365 or Outlook.com | Your own Entra public client ID with device flow and delegated Exchange Online permissions `IMAP.AccessAsUser.All` and `SMTP.Send`. The mailbox must allow IMAP and SMTP AUTH. |
| On-premises Exchange | A trusted HTTPS EWS endpoint, NTLM credentials and your Windows domain or UPN |
| Other IMAP providers | IMAP over TLS, typically port 993, and SMTP with STARTTLS, typically port 587 |
| JMAP · experimental | A bearer token and same-origin HTTPS endpoints |

### Local data and privacy

Windows DPAPI protects `accounts.bin`, `library.bin` and `outbox.bin` under the current Windows user in `%LOCALAPPDATA%\RustMail`. Processes running as that user can decrypt them. Disabling offline copies leaves drafts and queued sends separate. Uninstalling preserves account data.

Remote images can tell a sender when a message was opened. Disable external images in Settings to prevent those requests. HTTP and HTTPS links open directly in your default browser.

## Build from source

Install stable Rust for MSVC, Visual Studio C++ Build Tools, the Windows SDK and Inno Setup 6. The C++ toolchain builds the vendored HTML layout engine.

```powershell
git clone https://github.com/tuancris/rustmail.git
Set-Location rustmail
.\build.ps1 -PackageOnly
```

This runs tests and packages the executable and installer in `dist\`. Omitting `-PackageOnly` can update an existing local installation. [GitHub Actions](.github/workflows/windows.yml) publishes build outputs separately from source.

### Explore the code

| Start here | Follow the implementation |
| --- | --- |
| [App state](src/app/mod.rs) · [Input](src/app/input.rs) · [Painting](src/app/paint.rs) | From a mouse or keyboard event to the next frame |
| [HTML layout](src/html.rs) · [Graphics](src/gfx.rs) · [Images](src/picture.rs) | From a message body to a native display list |
| [IMAP and SMTP](src/mail.rs) · [Exchange](src/ews.rs) · [JMAP](src/jmap.rs) | Provider connections and background work |
| [Notifications](src/alerts.rs) · [Outbox](src/outbox.rs) · [History](src/history.rs) | Desktop alerts and persistent mail state |

## Credits

The native reader builds on litehtml and its Rust bindings. See [third-party notices](THIRD-PARTY.txt) for attribution and local changes.

## License

RustMail is licensed under the [MIT License](LICENSE). Copyright © 2026 [tuancris](https://github.com/tuancris).

Third-party components retain their [respective licenses](THIRD-PARTY.txt).
