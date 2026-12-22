<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-lockup-dark.png">
    <source media="(prefers-color-scheme: light)" srcset="assets/logo-lockup.png">
    <img width="420" src="assets/logo-lockup.png" alt="Steam Auto Status">
  </picture>
</p>

<p align="center"><strong>Online when you want. Invisible when you don't.</strong></p>

<p align="center">
  <a href="https://github.com/Juankyyy/steam-auto-status/releases/latest"><img src="https://shieldcn.dev/github/release/Juankyyy/steam-auto-status.svg?variant=secondary&amp;size=xs&amp;mode=dark&amp;logoColor=4DD4A0&amp;color=3f3f46" alt="Latest release"></a>
  <a href="https://github.com/Juankyyy/steam-auto-status/releases"><img src="https://shieldcn.dev/github/downloads/Juankyyy/steam-auto-status.svg?variant=secondary&amp;size=xs&amp;mode=dark&amp;logoColor=64C4FD&amp;color=3f3f46" alt="Total downloads"></a>
  <img src="https://shieldcn.dev/badge/platform-Windows%2010%2F11.svg?variant=secondary&amp;size=xs&amp;mode=dark&amp;logo=windows&amp;logoColor=0078D6&amp;color=3f3f46" alt="Platform: Windows 10/11">
  <a href="https://tauri.app"><img src="https://shieldcn.dev/badge/built%20with-Tauri%202.svg?variant=secondary&amp;size=xs&amp;mode=dark&amp;logo=tauri&amp;logoColor=24C8DB&amp;color=3f3f46" alt="Built with Tauri 2"></a>
  <a href="https://react.dev"><img src="https://shieldcn.dev/badge/UI-React%20%2B%20Tailwind.svg?variant=secondary&amp;size=xs&amp;mode=dark&amp;logo=react&amp;logoColor=61DAFB&amp;color=3f3f46" alt="UI: React + Tailwind"></a>
  <img src="https://shieldcn.dev/badge/license-GPL%203.0.svg?variant=secondary&amp;size=xs&amp;mode=dark&amp;logo=lu:Scale&amp;logoColor=A1A1AA&amp;color=3f3f46" alt="License: GPL-3.0">
</p>

Steam Auto Status keeps your Steam presence on your schedule: **Online** during the hours
you choose, **Invisible** the rest of the time. It's a small Windows tray app that doesn't
sign in or store a token — it simply asks the Steam client you already have open to switch
status. No second session, no credentials, and nothing to remember before work or before bed.

## 📸 Screenshot

<p align="center">
  <a href="assets/screenshots/main-screenshot.png"><img src="assets/screenshots/main-screenshot.png" alt="Steam Auto Status dashboard and schedule settings"></a>
</p>

## ✨ Features

- **Schedule-driven presence**: Online inside any of your weekly schedules and Invisible
  outside all of them. Give weekdays and weekends different days and hours on a draggable
  24-hour strip, including overnight windows, or mark a schedule **All day** with one
  switch (default: Monday–Friday, 17:30 → 01:00).
- **One schedule per day**: A day can belong to only one schedule. Reusing one is blocked,
  and a warning toast points to the schedule that already has it.
- **No login, no session**: The app doesn't sign in, store a token or create a second Steam
  session. It asks the official client that is already open to change its own status, using
  the same local commands as the Friends → Status menu.
- **Your Steam client stays yours**: The app only switches Online/Invisible. It never uses
  Offline (which would drop you from friends and chat), never launches games, never signs the
  client out and never touches your credentials.
- **Requires Steam open**: The status can only be applied while the Steam client is running
  and signed in. If it is closed, you are already Offline; the panel shows whether Steam is
  open, starting or closed, offers to open it, and applies the selected presence as soon as
  the client comes up.
- **Steam profile in the header**: See the detected Steam session and, when available in
  Steam's local cache, your display name and avatar. No online profile lookup is needed.
  The session indicator is separate from your Online or Invisible presence.
- **Panel at a glance**: The dashboard shows the last status sent with its time and the next
  change. Each schedule row highlights its start days, labels overnight end times, and
  opens that schedule's card in **Settings → Schedule**.
  The cards stay centered at the same maximum width as the full Settings layout. The
  dashboard scrolls when needed with the scrollbar hidden.
  If a command fails, the dashboard offers **Reapply now**; you can also resend the status
  from **Settings › Steam client** after changing it by hand.
- **Manual control**: Choose **Set me online** or **Set me invisible** below the main status
  card. While automation is enabled, Steam is ready and no temporary override is active, the
  button matching the current schedule stays disabled; a tooltip on that button explains
  why it is disabled.
  The choice survives app restarts; it expires at the next schedule flip to the
  opposite state (the card shows when, with a countdown) or when you select the floating
  **Return to schedule** button. If automation is paused when the choice expires, it stays
  paused until you resume it. The dashboard transitions back to the schedule display
  once the app confirms the change, smoothly resizing as the button appears or disappears.
- **Countdown your way**: choose whether the dashboard countdown shows hours, hours and
  minutes, or hours, minutes and seconds (default), in **Settings › Appearance**.
- **Dot-grid app background**: every tab sits on a fixed dot grid whose active dots light up
  around the pointer in the current state colour. Without a pointer there is no spotlight at
  all, never a static one in the middle. Choose **Full**, **Static** or **Off** in
  **Settings › Appearance**; the active dots are painted on a viewport 2D canvas only while the
  pointer moves.
- **Light by design**: In the tray the app idles at ~35 MB; the installer is ~3 MiB and the
  executable ~12.6 MiB, with no Node runtime or background service. Built to stay open 24/7;
  WebView2 processes exist only while the window is open, and closing the window releases
  them (minimizing pauses them).
- **Tray-first, panel when you want it**: Right-click the tray icon for **Home**, **Settings**,
  manual presence and **Return to schedule**, or to pause or resume the schedule. Manual
  presence actions and their retries are silent; schedule changes can show optional Windows
  notifications. The window opens at 1013×691 logical pixels by default and can be resized.
  The tray icon doubles as a status light: green online, grey invisible/closed.
- **Spanish and English**: Switch language at runtime; the panel, tray menu, tooltip and
  notifications follow the same setting. On first run it matches your Windows language.
- **In-app updates**: Install a signed stable update and restart from the update dialog.
  Your installation folder, settings, logs, shortcuts and Windows startup settings are kept.
- **Local by default**: Settings and logs live in one folder under `Documents` (configurable
  from the panel). The Space Grotesk interface font is bundled, with its SIL OFL 1.1 license
  available offline in **Settings › About**. Presence commands only go to the local Steam client.

## 🚀 Getting started

### 1. Download & install

Grab **`steam-auto-status_X.Y.Z_x64-setup.exe`** from the
[**latest release**](https://github.com/Juankyyy/steam-auto-status/releases/latest) and
run it. Per-user install: no admin rights needed.

> ⚠️ **"Windows protected your PC"?** The app isn't code-signed, so SmartScreen warns
> about an unknown publisher. Click **More info → Run anyway**. The full source is in this
> repository, so you can inspect (or build) it yourself.

### 2. Keep Steam open

No login and no QR code. Start Steam normally and leave it running (the tray is enough).
The panel header shows **Steam session detected** when it identifies your account. The app
applies the schedule through the local Steam client.

### 3. Forget about it

The app lives in the tray and switches your presence on schedule. Open the panel any time
to adjust each schedule's days and hours, mark a schedule as all day, pause or resume
automation, or change notifications.

### 4. Keep the app up to date

Open **Settings › About › Check for updates** and choose **Install and restart**. Windows
shows installation progress, then Steam Auto Status reopens automatically. If it fails, you
can retry or choose **Download installer**.

If your installed version does not yet have **Install and restart**, download the latest
installer and run it over your current installation. Choose **Do not uninstall** when asked.
After this one-time manual upgrade, use the in-app updater for later stable releases.

## ⚙️ How it works

Steam has no native schedule for presence, but its client understands local `steam://`
commands. The app sends the same command the Friends → Status menu uses:

- `steam://friends/status/online`
- `steam://friends/status/invisible`

There is no separate session, no refresh token and no password. The app checks that
`steam.exe` is running, sends the command, and records what it sent. Outside all your
schedules it asks for Invisible (not Offline: Offline would sign you out of friends and
chat). If Steam
is closed, your status is already Offline; the app waits for the client and applies the
schedule when it appears, retrying for up to two minutes while Steam finishes signing in.

The local command has no reply, so the app cannot read Steam's real presence. If you change
your status by hand, it is not corrected until the next schedule transition, the next app or
Steam start, or **Reapply now**; the app deliberately does not re-send the command every few
seconds to fight manual changes.

## 🔐 Your data

- Your settings and logs live **locally** in `Documents\steam-auto-status\`; the folder is
  configurable from **Settings › Data & logs**.
- The app stores **no credentials and no token**. Scheduling works offline; checking for
  and downloading updates uses GitHub.
- If you used an older version, it may have left `auth.json`, `profile.json` and
  `steam-data/` behind. This version never reads them; you can delete them from
  **Settings › Steam client**. Deleting the files does not invalidate the old token, so
  also revoke it in Steam (Manage Steam devices).
- Uninstalling **keeps your data**; delete the folder manually if you want a clean slate.

## ❓ FAQ & troubleshooting

<details>
<summary><strong>It didn't change my status</strong></summary>

Check four things:

1. **Steam is open and signed in**: the panel header should say "Steam open". If it says
   "Steam closed", open Steam and wait a few seconds; the app applies the schedule when it
   appears.
2. **The app is running**: look for the tray icon.
3. **A schedule covers the current time**: **Settings › Schedule** (overnight windows
   included).
4. **Force a resend**: if the panel says "Could not change the status", or you changed your
   status by hand, press **Reapply now** (in the panel alert or **Settings › Steam client**).

If another device is signed in and Online (the mobile app, a Steam Deck, the web chat),
friends may still see you Online even when the desktop client is Invisible. The app can only
control the local client. Live logs are in `Documents\steam-auto-status\logs\`.

If Steam is running as administrator, Windows may ignore the local command: restarting Steam
without elevation usually fixes it.

</details>

<details>
<summary><strong>The panel stays loading, or something looks stuck</strong></summary>

Close the app from the tray and open it again. If it persists, copy a diagnostic from
**Settings › Data & logs › Copy diagnostics** (version, client state and the latest log
lines) and [open an issue](https://github.com/Juankyyy/steam-auto-status/issues) with it.

</details>

<details>
<summary><strong>Can it change my status while Steam is closed?</strong></summary>

No. Without a session of its own, the app needs the official Steam client running. If Steam
is closed you are already Offline; the app warns you and applies the schedule as soon as the
client starts. This is the deliberate trade-off for not logging in or storing a token.

</details>

<details>
<summary><strong>Can I use different hours on weekdays and weekends?</strong></summary>

Yes. Add a second schedule in **Settings › Schedule**: with the default Mon–Fri block in
place, **Add schedule** proposes Sat–Sun. You are Online while any schedule is active.

A day can belong to only one schedule, so a split shift on the same day (for example
09:00–12:00 and 18:00–23:00) isn't supported; the app warns you if you try to reuse a day.

</details>

<details>
<summary><strong>Can a schedule cover the whole day?</strong></summary>

Yes. Turn on **All day** in that schedule: it covers 00:00–24:00 on its selected days and
keeps the previous hours for when you turn it off. With all seven days in **All day** mode,
you stay Online and the dashboard shows **No upcoming change**.

</details>

<details>
<summary><strong>How do I switch Steam accounts?</strong></summary>

Just switch accounts in Steam as usual. The header refreshes the profile from Steam's local
cache, and presence commands always go to the local client.

</details>

<details>
<summary><strong>How do I close it completely?</strong></summary>

Tray icon → **Exit**. If **Settings › Application › Start with Windows** is enabled, turn it
off first or the app will come back on reboot.

</details>

<details>
<summary><strong>How do I update?</strong></summary>

The app checks for stable releases at startup and every six hours while it runs in the tray.
Windows notifies you once per version. If the startup check finds an update while the window
is open, the release notes appear as soon as the check finishes. When the window is closed
or minimized, or a later scheduled check finds an update, the dialog waits until you open
or restore the window. You can reopen the details or **Check for updates** in
**Settings › About**.

Use **Install and restart** when offered. **Download installer** is the browser fallback,
also available from the [latest release](https://github.com/Juankyyy/steam-auto-status/releases/latest).
For the one-time upgrade from a version without in-app installation, run the installer over
your current version and select **Do not uninstall**.

</details>

<details>
<summary><strong>Does my PC need to stay on? Does Steam?</strong></summary>

Yes to both: the app and the official Steam client must be running to update your status.
Enable **Start with Windows** in **Settings › Application**, and Steam's own "Run Steam when
my computer starts" option if you want the schedule to apply from boot.

</details>

<details>
<summary><strong>Will this get me banned?</strong></summary>

The app doesn't touch games or inject into any process. It uses the client's own local
`steam://friends/status/*` commands, the same ones the Friends → Status menu uses, and it
does not log in or create a second session. That removes the login pattern that can look
suspicious to Steam, but automating your own status is still a grey area of Steam's terms:
use it at your own risk.

</details>

<details>
<summary><strong>What languages are available?</strong></summary>

The interface ships in English and Spanish; switch it any time in **Settings › Application**
(it applies instantly to the panel, the tray menu, the tooltip and notifications). On first
run the app follows your Windows language.

</details>

## 🛠️ For developers

<details>
<summary>Project structure, building and releases</summary>

| Folder | Contents |
|---|---|
| `src-tauri/` | Native app (Tauri 2): tray, window, single instance and autostart |
| `src-tauri/src/` | Rust core: schedule, config, logs, pause/force and Steam client control |
| `ui/` | Interface (React + TypeScript + Tailwind + shadcn/ui) |
| `assets/` | Visual identity and the screenshot used in this README |
| `scripts/` | Build helpers: version bump, installer rename and updater manifest |

Requirements: Node.js 22 or newer (UI tooling only) and Rust (rustup) + MSVC Build Tools.

| Command | What it does |
|---|---|
| `npm install` | Installs the workspace dependencies (`ui`) |
| `npm run dev` | Opens the app with Vite + Tauri (controls the local Steam client) |
| `npm run build` | Full NSIS installer → `src-tauri/target/release/bundle/nsis/` |
| `npm run typecheck -w ui` | Types only, no output |
| `npm run lint -w ui` | oxlint over the UI |
| `cargo check --manifest-path src-tauri/Cargo.toml` | Checks the Rust app |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Rust unit tests |

The build renames the installer to `steam-auto-status_X.Y.Z_x64-setup.exe`. The result is a
~3 MiB installer with one native executable (~12.6 MiB), using WebView2 (already present on
Windows 10/11). It bundles no Node runtime or extra resources.

**Releases:** push a `vX.Y.Z` tag from `main`. GitHub Actions builds everything on Windows
and publishes the stable installer with its Tauri signature and `latest.json`. Local
`npm run build` does not require a signing key.

**Updater smoke test:** with two test builds on Windows, install the lower version in a
custom folder and update it from the dialog. Check that the app restarts with the same
settings, logs, shortcuts and Windows startup state. Try a broken download and an invalid
signature and confirm you can still use the installed version. See
[SPEC.md §7](SPEC.md#7-cómo-verificar-que-funciona) for the full checklist.

Design decisions and internals are documented in [SPEC.md](SPEC.md) (Spanish), and
[AGENTS.md](AGENTS.md) covers the working conventions.

</details>

## 🤝 Contributing

Bug reports and ideas are welcome in
[Issues](https://github.com/Juankyyy/steam-auto-status/issues). If you send a change, keep
the conventions: English code, comments and commits; user-facing texts through the bilingual
dictionary in `ui/src/lib/i18n.ts`; and a look at [SPEC.md](SPEC.md) before touching
behaviour.

## 📄 License

[GPL-3.0](LICENSE) — free to use, study, share and improve.

---

<p align="center">⭐ <strong>Finding it useful?</strong> A star helps other people discover the project.</p>
