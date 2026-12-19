# Windows Watermark Remover

Portable Windows app that hides the Insider **Evaluation copy** watermark in the desktop corner. No installer. Does not change Windows activation.

![Windows Watermark Remover app window](docs/app-screenshot.png)

## Download

Get the latest build from [Releases](https://github.com/artechio/windows-watermark-remover/releases/latest).

1. Download **Windows-Watermark-Remover.exe**
2. Run it
3. Click **Remove watermark**
4. Optionally turn on **Remove again after I sign in**

When that option is on, the app keeps a silent copy as **Windows Watermark Remover.exe** under your Local AppData folder and registers that fixed path for sign-in — so deleting the download on your Desktop does not break it.

After a reboot, keep that option on and use the latest release — the silent copy re-applies quietly at sign-in for a couple of minutes so the watermark stays gone if Windows refreshes the desktop. It patches Explorer as soon as Explorer loads, usually before the desktop is drawn.

### Updates

The app checks for a new release when it opens and offers **Update and restart**. The sign-in copy also checks once a day, after it finishes its work, and updates itself quietly. Every update is downloaded over HTTPS from this repository's Releases and installed only if its signature matches the key built into the app.

### "Do you want to run this file?" at sign-in

Older versions copied the browser's "downloaded from the internet" mark onto the sign-in copy, so Windows asked about it at every sign-in. From 2.6.0 the mark is removed from the sign-in copy. To fix an existing copy, open 2.6.0 once and click **Remove watermark**.

CI builds are also available from [Actions](https://github.com/artechio/windows-watermark-remover/actions).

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

One-time setup for updates:

1. Make an update signing key. Keep the private key and password safe; without them no further update can be published.

   ```sh
   npx tauri signer generate -w wwr-update.key
   ```

2. In the repository settings under **Secrets and variables → Actions**:
   - variable `WWR_UPDATE_PUBKEY`: the contents of `wwr-update.key.pub`
   - secret `TAURI_SIGNING_PRIVATE_KEY`: the contents of `wwr-update.key`
   - secret `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password

The workflow publishes the exe, its `.sig`, `latest.json` (what the app checks) and `SHA256SUMS.txt`. Builds made without `WWR_UPDATE_PUBKEY` never update themselves. Only versions from 2.6.0 onward can update; anyone on an older version needs to download 2.6.0 once.

### Code signing (optional)

Without an Authenticode signature, Windows SmartScreen warns about the first download. The release workflow signs the exe with [Azure Artifact Signing](https://learn.microsoft.com/azure/artifact-signing/) when these are set:

- variables `AZURE_SIGNING_ENDPOINT`, `AZURE_SIGNING_ACCOUNT`, `AZURE_SIGNING_PROFILE`
- secrets `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, `AZURE_CLIENT_SECRET`

[SignPath Foundation](https://signpath.org/) offers free signing for open-source projects and is an alternative.

## Credits

Inspired by the desktop memory-patch approach explored in [UWD2](https://github.com/machineonamission/uwd2). This project is a separate implementation.

## License

MIT. See [LICENSE](LICENSE).
