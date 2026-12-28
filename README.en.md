<div align="center">

<img src="src-tauri/icons/128x128.png" width="96" alt="DownAll4K icon">

# DownAll4K

**Download high-quality video from YouTube, TikTok, Douyin, Bilibili and many other sites.**<br>
Free, open source, no account required.

[Tiếng Việt](README.md) · **English**

[![Download for Windows](https://img.shields.io/badge/Download%20for%20Windows-0078D4?style=for-the-badge)](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64-setup.exe)
[![Download for Mac with Apple silicon](https://img.shields.io/badge/Mac%20with%20Apple%20silicon-111111?style=for-the-badge)](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_aarch64.dmg)
[![Download for Mac with Intel](https://img.shields.io/badge/Mac%20with%20Intel-555555?style=for-the-badge)](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64.dmg)

Version 0.1.2 · Each button downloads the installer directly

<img src="assets/screenshots/app-en.png" width="860" alt="The DownAll4K download screen with a list of analyzed videos">

</div>

## Contents

- [Features](#features)
- [Download and install](#download-and-install)
- [Antivirus warnings or deleted files](#antivirus-warnings-or-deleted-files)
- [How to use](#how-to-use)
- [Troubleshooting](#troubleshooting)
- [Support](#support)
- [For developers](#for-developers)
- [License](#license)

## Features

| | |
|---|---|
| **Many sources** | YouTube, TikTok, Douyin, Bilibili, Facebook, Instagram, X, Pinterest, Dailymotion and [many more](https://github.com/yt-dlp/yt-dlp/blob/master/supportedsites.md) |
| **Bulk downloads** | Single videos, playlists, channels or user pages; up to 8 at a time; pause and resume |
| **Quality** | Up to 4K when the source has it, including vertical video; or audio only as MP3 |
| **Subtitles** | Download existing subtitles, choose languages and embed them in the video |
| **Post-processing** | Trim the start and end, normalize to MP4, split long videos; uses your graphics card when available |
| **File names** | By title, number, channel or upload date; titles can be translated to Vietnamese, English, Japanese or Korean |
| **Private** | Sign-ins are encrypted and stay on your computer |
| **Self-updating** | The app tells you about a new version and installs it when you agree; the yt-dlp download tool is updated automatically every day |

## Download and install

| Your computer | Click to download |
|---|---|
| Windows 10 or 11 (64-bit) | [**Download the .exe installer**](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64-setup.exe) |
| Mac with Apple silicon (M1, M2, M3 or later) | [**Download the .dmg**](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_aarch64.dmg) |
| Mac with Intel | [**Download the .dmg**](https://github.com/sangnguyen09/DownAll4K/releases/download/v0.1.2/DownAll4K_0.1.2_x64.dmg) |

Not sure which Mac you have? Click the Apple menu in the top-left corner, choose **About This Mac** and look for **Chip** or **Processor**.

### Windows

1. Open the `.exe` file you downloaded.
2. If *Windows protected your PC* appears, click **More info**.
3. Click **Run anyway**.
4. Follow the steps on screen.

### macOS

1. Open the `.dmg` file you downloaded.
2. Drag **DownAll4K** to the **Applications** folder.
3. Open DownAll4K. macOS blocks it the first time.
4. Go to **System Settings → Privacy & Security**.
5. Scroll down and click **Open Anyway**.

These warnings appear because the installers do not have a paid code-signing certificate, which is how Windows and macOS recognize a publisher.

## Antivirus warnings or deleted files

> [!WARNING]
> Some antivirus programs may mistake DownAll4K for malware and block or delete its files. The app is new, has no paid code signature, and ships with automated download tools (yt-dlp, FFmpeg, Node.js).
>
> Do **Step 1** first. Add an exclusion only when you are sure the file came from this page.

### Step 1. Check that the file is genuine

1. Use only files downloaded from the buttons on this page, never a copy from someone else or another site.
2. Right-click the Start button and choose **Terminal** or **Windows PowerShell**.
3. Paste this command and press Enter:

   ```powershell
   Get-FileHash "$env:USERPROFILE\Downloads\DownAll4K_0.1.2_x64-setup.exe"
   ```

4. Compare the **Hash** with the `sha256` value next to the file name on the [release page](https://github.com/sangnguyen09/DownAll4K/releases/tag/v0.1.2). Upper and lower case do not matter.

If the values are **different**, delete the file and download it again from this page. Do not open it.

### Step 2. Exclude the DownAll4K folder

On Windows the app is installed in this folder. Replace `YOUR_NAME` with your Windows user name:

```text
C:\Users\YOUR_NAME\AppData\Local\DownAll4K
```

To get the exact path, press `Windows + R`, paste `%LOCALAPPDATA%\DownAll4K` and press Enter. Then copy the path from the address bar.

If the installer was deleted right after the download, this folder does not exist yet. Restore the file as described below, install the app, then add the exclusion.

> [!IMPORTANT]
> Exclude only this folder. Do not turn off your antivirus, and do not exclude the whole `C:` drive or your `Downloads` folder.

<details>
<summary><b>Windows Security (Microsoft Defender, built into Windows)</b></summary>

**Add an exclusion:**

1. Open **Windows Security** from the Start menu.
2. Select **Virus & threat protection**.
3. Under *Virus & threat protection settings*, select **Manage settings**.
4. Under **Exclusions**, select **Add or remove exclusions**.
5. Select **Add an exclusion**, choose **Folder** and pick the DownAll4K folder.

**Restore a quarantined file:**

1. Go to **Virus & threat protection → Protection history**.
2. Select the entry that names a DownAll4K file.
3. Select **Actions → Restore**.
4. If the file is detected again, open the new alert and choose **Allow on device**.

Microsoft's guides: [exclusions](https://support.microsoft.com/en-us/windows/security/threat-malware-protection/virus-and-threat-protection-in-the-windows-security-app) · [protection history](https://support.microsoft.com/en-us/windows/security/windows-security/protection-history-in-the-windows-security-app)

</details>

<details>
<summary><b>Kaspersky</b></summary>

**Add an exclusion:**

1. Open Kaspersky and click the gear icon, **Settings**.
2. Go to **Security settings → Exclusions and actions on object detection**.
3. Click **Manage exclusions**, then **Add**.
4. In **File or folder**, choose the DownAll4K folder.
5. Keep the status **Active** and click **Add**.

**Restore a quarantined file:**

1. Open Kaspersky and go to **Security**.
2. Click **Quarantine** in the upper-right corner.
3. Select the DownAll4K file and click **Restore**.

Kaspersky's guides: [exclusions](https://support.kaspersky.com/kaspersky-for-windows/21.21/227390) · [restoring files](https://support.kaspersky.com/kaspersky-for-windows/21.21/70904)

</details>

<details>
<summary><b>Bitdefender</b></summary>

1. Click **Protection** in the sidebar.
2. In the **Antivirus** pane, click **Open**.
3. Open the **Settings** tab and click **Manage Exceptions**.
4. Click **+Add an Exception** and choose the DownAll4K folder.
5. Turn on the **Antivirus** switch and click **Save**.

Bitdefender's guide: [adding an exception](https://www.bitdefender.com/consumer/support/answer/13427/)

</details>

<details>
<summary><b>Other programs (Avast, AVG, Norton, McAfee...)</b></summary>

Open the settings and look for **Exclusions**, **Exceptions** or **Trusted applications**, then add the DownAll4K folder. The name differs between versions.

</details>

### Step 3. Tell us

Send a screenshot of the warning to our [Zalo support group](https://zalo.me/g/z4r3l7nmivzo2fobuggk) or open a [GitHub issue](https://github.com/sangnguyen09/DownAll4K/issues), so we can ask the vendor to correct it. You can also report a wrong detection to [Microsoft](https://www.microsoft.com/en-us/wdsi/filesubmission) yourself.

## How to use

1. Copy the link of a video, playlist, channel or user page.
2. Open **Download**, paste the link and click **Analyze**.
3. Choose the videos and the quality.
4. Click **Add to queue**.
5. Follow the progress under **Queue**.

Videos are saved in `Downloads/DownAll4K`. Change this under **Output folder**.

### Sites that need an account

This needs Google Chrome or Microsoft Edge on your computer.

1. Go to **Browser profiles** and click **Open browser**.
2. Sign in to the site you need, such as Douyin.
3. Close that browser completely so the app can save the sign-in. On a Mac, press `Cmd + Q`.
4. Return to **Download** and analyze the link.

> [!NOTE]
> Downloading a lot with a real account may lead the site to restrict that account.

## Troubleshooting

| Problem | What to do |
|---|---|
| No supported browser was found | Install [Google Chrome](https://www.google.com/chrome/) and try again |
| The profile's browser window is still open | Completely close the browser window that DownAll4K opened |
| A site that used to work now fails | Go to **Settings → Tools** and click **Check for a new version** to update yt-dlp |
| The site is temporarily refusing requests | Wait a few minutes, or sign in to it under **Browser profiles** |
| A Douyin user page shows only a few videos | Sign in to Douyin under **Browser profiles**, then analyze again |
| The app disappeared or does not open | See [antivirus warnings](#antivirus-warnings-or-deleted-files) |

## Support

| Channel | Contact |
|---|---|
| Bug reports | [GitHub Issues](https://github.com/sangnguyen09/DownAll4K/issues) |
| Zalo group | [Join the support group](https://zalo.me/g/z4r3l7nmivzo2fobuggk) |
| Zalo | [+84 985 026 855](https://zalo.me/0985026855) |
| Facebook | [NTS Gen AI community](https://www.facebook.com/groups/6308934275831978) |
| Website | [ntsgenai.com](https://ntsgenai.com) |

Please include a screenshot, the app version and the link you were downloading.

## For developers

You need [Node.js 22+](https://nodejs.org), [Rust](https://rustup.rs) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```sh
npm ci
npm run tools        # download yt-dlp, FFmpeg and Node.js, and verify their SHA-256
npm run tauri dev    # run the app
npm run tauri build  # create an installer
```

Before sending a change, run:

```sh
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

| Folder | Contents |
|---|---|
| `src/` | React interface |
| `src-tauri/` | Rust core: queue, video processing, storage |
| `helper/` | Opens Chrome or Edge to sign in and to read Douyin pages |
| `src-tauri/src/tool_update.rs` | Downloads a newer yt-dlp from GitHub and checks its SHA-256 before using it |
| `scripts/fetch-tools.mjs` | Versions and checksums of the bundled tools |

## License

DownAll4K © 2026 [NTS Gen AI](https://ntsgenai.com), released under [AGPL-3.0](LICENSE) with [additional terms](NOTICE.md). Modified versions must:

- keep the NTS Gen AI credit;
- be clearly marked as modified;
- publish their source code;
- use their own name and logo, not those of DownAll4K or NTS Gen AI.

Only download content you own or are allowed to download. The app does not bypass DRM, the copy protection used by paid services.

<sub>Videos in the screenshot: [Blender open movies](https://studio.blender.org/films/), licensed CC BY.</sub>
