# Security policy

## Supported versions

Only the [latest release](https://github.com/artechio/windows-watermark-remover/releases/latest) gets fixes. The app updates itself, so please update before reporting.

## Reporting a vulnerability

Please **don't** open a public issue. Report it privately through GitHub instead:

**[Report a vulnerability](https://github.com/artechio/windows-watermark-remover/security/advisories/new)**

Include what you found, how to reproduce it, and which version and Windows build you used. You should get a reply within a week. Once a fix is released, we will credit you in the release notes unless you would rather stay anonymous.

## Useful background

- The app writes one instruction into Explorer's memory in your own user session. It doesn't need admin rights and doesn't change files under `C:\Windows`.
- The sign-in copy lives in `%LOCALAPPDATA%\Windows Insider Watermark Remover` and starts from the current user's `Run` registry key.
- Updates are downloaded over HTTPS from this repository's releases and checked against the SHA-256 checksum GitHub records for the file.
- Symbol files come over HTTPS from Microsoft's symbol server.

Issues in these areas are especially welcome: how updates are fetched and installed, how the sign-in copy is installed or replaced, and anything that could let another program or user abuse the app.
