# Contributing

Thanks for helping out. Bug reports, fixes and ideas are all welcome.

## Reporting a bug

Open a [bug report](https://github.com/artechio/windows-watermark-remover/issues/new/choose). Include:

- your Windows build (run `winver`)
- the app version (shown at the bottom of the window)
- what happened, and the activity log from the window
- for problems after sign-in: `startup.log` from `%LOCALAPPDATA%\Windows Insider Watermark Remover`

For a security problem, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## Making changes

You need Windows, [Node.js](https://nodejs.org) 22 and [Rust](https://rustup.rs) (stable).

```sh
npm install
npm run dev:app     # run the app with hot reload
npm run build:app   # build the release exe
```

- Frontend: `src/` (Vite, React, shadcn/ui). Run `npm run lint` and `npm run format`.
- Backend: `src-tauri/src/` (Rust, Tauri 2). Run `cargo fmt` and `cargo clippy` in `src-tauri`.
- The app must only change Explorer's memory, never files under `C:\Windows`.
- Test on a real Insider build: remove the watermark, restart Explorer, and sign out and in with the sign-in option on.

## Pull requests

- Keep each pull request to one change, and explain what it fixes and how you tested it.
- CI must pass. It builds the exe on Windows for every push.
- Don't bump the version; maintainers do that when they release.

## Releases (maintainers)

Bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, merge to `main`, then push a matching tag such as `v2.7.0`. The release workflow builds and publishes it, and installed copies update themselves.

By contributing, you agree that your work is released under the [MIT License](LICENSE) and that you follow the [Code of Conduct](CODE_OF_CONDUCT.md).
