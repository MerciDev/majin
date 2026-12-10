<div align="center">

<img src="docs/logo.png" width="96" alt="">

# Majin

**A lightweight, deeply customizable browser for Windows and macOS.**

A few megabytes. Your tabs, your colors, your layout.

[**Download**](../../releases/latest) · [Features](#features) · [Build from source](#build-from-source)

<img src="docs/demo.gif" alt="Switching between spaces and browser layouts in Majin">

</div>

## Why Majin

- **Small.** Majin is written in Rust and uses the engine your system already has, WebView2 on Windows and WebKit on macOS, instead of bundling its own.
- **Frugal.** Idle tabs go to sleep and release their memory. You choose how much the browser may use.
- **Yours.** Colors, layout, animations and even the CSS of the interface can be changed.
- **Portable.** On Windows, everything can live in one folder. Delete it and Majin is gone.

## Features

### Spaces, folders and layouts

Keep work, reading and side projects apart. Each space has its own tabs, pinned folders and color theme. Open a temporary space when you don't want to keep anything in your session.

Use a single sidebar, a top bar or a collapsed layout, on the left or on the right. Compact mode hides everything until you need it, and each monitor can have its own layout.

<img src="docs/spaces.webp" alt="A space with a folder, pinned tabs and its own color theme">

### YouTube without the weight

Ads, comments, suggestions and live chat load only if you want them. The video fills the window with an optional ambient glow around it, and drops to audio-grade quality when it plays in the background. If your graphics card can't decode AV1, Majin asks for a format it can.

<img src="docs/youtube.webp" alt="Big Buck Bunny playing in the large video mode">

### See where your memory goes

A built-in monitor shows what each site costs. Set a memory limit, a maximum number of awake tabs and how long a tab may stay idle.

<img src="docs/monitor.webp" alt="Process monitor: 346 MB with seven tabs awake">

<sub>346 MB of private memory with seven tabs awake, measured by Majin while taking this screenshot. Your numbers depend on the sites you open.</sub>

### Make it look like yours

Pick up to three colors, adjust brightness and grain, turn on the glass effect, force dark mode on websites, or write your own CSS.

<img src="docs/theme.webp" alt="Theme editor">

### And also

- **Content blocking** built in, for ads and trackers.
- **Password vault**, encrypted on your device with a master password or PIN.
- **Bitwarden**: use, add and edit logins, and sign in with your saved passkeys.
- Downloads, media controls, cookie clean-up and, on Windows, **extensions**.

## Download

Get the file for your system from the [latest release](../../releases/latest).

| File | System | How to use it |
|---|---|---|
| `Majin-windows-x64-setup.exe` | Windows, installed | Run it. No administrator rights needed |
| `Majin-windows-x64.zip` | Windows, portable | Extract it to a folder you own, not `Program Files`, and run `majin.exe` |
| `Majin-macos.dmg` | macOS 14 or later | Open it and drag Majin to Applications |

On Windows your data is stored in a `datos` folder next to the executable. The installer keeps it when you update, and the uninstaller asks before deleting it. On macOS your data is in `~/Library/Application Support/Majin`.

Majin updates itself: it downloads new versions from this repository and applies them when you restart it. You can turn this off in Settings.

Windows needs the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/), included in Windows 11. The interface is currently in Spanish.

Majin is not code-signed. Windows SmartScreen may ask for confirmation the first time. macOS blocks the first launch: allow it in System Settings → Privacy & Security → Open Anyway.

## Known limitations

- The macOS version is new and has mostly been tested on a virtual Mac. It has no Chrome extensions and no video buffer setting.
- Passkeys stored in Bitwarden can be used, but not created.
- Passkeys don't work in embedded frames or pop-up sign-in windows.
- Bitwarden items that belong to an organization or require a master password re-prompt are not shown.

## Build from source

You need [Rust](https://rustup.rs) and, on Windows, the Visual Studio C++ build tools or, on macOS, the Xcode command line tools.

```powershell
cargo build --release
```

On Windows, create the portable zip and, if [Inno Setup 6](https://jrsoftware.org/isinfo.php) is installed, the installer (PowerShell 7):

```powershell
./empaquetar.ps1
```

On macOS, create the disk image for Apple Silicon and Intel:

```sh
bash mac/empaquetar.sh
```

| Folder | Contents |
|---|---|
| `src` | Application, in Rust. `src/win` and `src/mac` hold what is specific to each system |
| `ui` | Interface and page scripts |
| `bloqueo` | Blocking rules and their generator |
| `mac`, `instalador` | macOS package and Windows installer |
| `pruebas` | Interface tests |
| `bench` | Memory and start-up measurements |

## Credits

- Built with [wry](https://github.com/tauri-apps/wry) and [tao](https://github.com/tauri-apps/tao).
- Blocking rules are generated from [EasyList, EasyPrivacy and EasyList Spanish](https://easylist.to) and [HaGeZi's DNS blocklists](https://github.com/hagezi/dns-blocklists).
- Screenshots show [Wikipedia](https://www.wikipedia.org) articles (CC BY-SA) and *Big Buck Bunny*, © Blender Foundation (CC BY 3.0).
