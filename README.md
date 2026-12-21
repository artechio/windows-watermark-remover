# Windows Insider Watermark Remover

Portable app for **Windows Insider (pre-release) builds** that hides the **Evaluation copy** build text in the desktop corner. No installer.

It has nothing to do with Windows activation: it does not activate Windows and does not touch the "Activate Windows" notice.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/app-screenshot-dark.png">
  <img alt="Windows Insider Watermark Remover app window" src="docs/app-screenshot.png" width="720">
</picture>

## Download

Get the latest build from [Releases](https://github.com/artechio/wiwr/releases/latest). See [code signing](#code-signing) for the SmartScreen warning on first run.

1. Download **Windows-Insider-Watermark-Remover.exe**
2. Run it
3. Click **Remove watermark**
4. Optionally turn on **Remove again after I sign in**

When that option is on, the app keeps a silent copy as **Windows Insider Watermark Remover.exe** under your Local AppData folder and registers that fixed path for sign-in — so deleting the download on your Desktop does not break it.

After a reboot, keep that option on and use the latest release — the silent copy re-applies quietly at sign-in for a couple of minutes so the watermark stays gone if Windows refreshes the desktop. It patches Explorer as soon as Explorer loads, usually before the desktop is drawn.

Earlier versions were called **Windows Watermark Remover**. Opening 2.6.0 moves an existing install to the new name, keeps the sign-in option on, and removes the old startup entry.

### Updates

The app checks for a new release when it opens and offers **Update and restart**. The sign-in copy also checks once a day, after it finishes its work, and updates itself quietly. Updates come over HTTPS from this repository's Releases and are checked against the SHA-256 checksum GitHub records for the file.

### "Do you want to run this file?" at sign-in

Older versions copied the browser's "downloaded from the internet" mark onto the sign-in copy, so Windows asked about it at every sign-in. From 2.6.0 the mark is removed from the sign-in copy. To fix an existing copy, open 2.6.0 once and click **Remove watermark**.

CI builds are also available from [Actions](https://github.com/artechio/wiwr/actions).

## What it does

- Removes the Insider evaluation / build string from the desktop corner
- Shows a simple window with a live activity log
- Leaves system files under `C:\Windows` alone
- Does **not** remove the separate “Activate Windows” notice

The watermark comes back after Explorer or Windows restarts unless you enable the optional sign-in setting.

## Develop

```sh
npm install
npm run build
npm run build:app
```

Requires Windows for the full desktop build. Frontend is Vite + React + shadcn/ui. Backend is Rust / Tauri 2.

## Publishing releases

Releases are built by [`.github/workflows/release.yml`](.github/workflows/release.yml) when you push a tag such as `v2.6.0`. The tag must match the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`.

No setup is needed. The workflow publishes `Windows-Insider-Watermark-Remover.exe` and `SHA256SUMS.txt`; the app finds new versions through the GitHub API. A release you publish by hand also works, as long as it has a version tag (for example `v2.7.0`) and an asset named exactly `Windows-Insider-Watermark-Remover.exe`. Only versions from 2.6.0 onward can update; anyone on an older version needs to download 2.6.0 once.

### Code signing (optional)

Without an Authenticode signature, Windows SmartScreen warns about the first download. The release workflow signs the exe with [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/) when these are set:

- variables `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE`
- secrets `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`

[SignPath Foundation](https://signpath.org/) also offers free signing for well-known open-source projects.

## Code signing

Releases are not code-signed yet, so Windows SmartScreen may show "Windows protected your PC" the first time you run a download. Click **More info**, then **Run anyway**. You only see this once per download; the sign-in copy runs without any prompt.

To check that a download is genuine, compare its SHA-256 with `SHA256SUMS.txt` in the same release:

```powershell
Get-FileHash .\Windows-Insider-Watermark-Remover.exe -Algorithm SHA256
```

Every release is built from a tagged commit by this repository's [release workflow](.github/workflows/release.yml).

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

It contacts only these services, and sends no personal data to them:

- `msdl.microsoft.com`, Microsoft's public symbol server, to download the symbol file for your Windows build's `shell32.dll`.
- `api.github.com` and `github.com`, to check this repository's releases for updates and download them.

It does not collect usage data or analytics. Logs and saved settings stay on your computer under `%LOCALAPPDATA%\Windows Insider Watermark Remover`.

## Credits

Inspired by the desktop memory-patch approach explored in UWD2. This project is a separate implementation.

## License

MIT. See [LICENSE](LICENSE).
