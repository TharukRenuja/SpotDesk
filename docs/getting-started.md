# Getting started

Install SpotDesk, connect a Spotify account and start listening.

## Requirements

- A Spotify account, Free or Premium.
- A 64-bit Linux, macOS or Windows computer with OpenGL 2.0 support.
- Rust 1.98 or newer, if you build from source.
- On Linux: the X11 or Wayland development libraries and an OpenGL driver. `nix develop` supplies the whole toolchain if you use Nix.

Premium is only needed for Native (Soloist), Spotify's own player. Free accounts use Spotify's Web Player.

## Build from source

```sh
git clone https://github.com/TharukRenuja/SpotDesk
cd SpotDesk
cargo build --release --locked
./target/release/spotdesk
```

You can also install it into Cargo's binary directory:

```sh
cargo install --git https://github.com/TharukRenuja/SpotDesk --locked
```

The first build takes several minutes because the dependency tree is large. Later builds reuse the cache.

## First run

SpotDesk opens a sign-in window. Pick one of two ways in.

### Sign in with Spotify

1. Choose **Sign in with Spotify**.
2. Finish Spotify's sign-in in the window that opens.
3. SpotDesk verifies the account, saves the credentials and closes that window. If saving fails, the window stays open so you can copy the message.

If the window never appears, check that the installed `spotdesk-engine` (or legacy `spotcore-qt-engine`) matches SpotCore v0.2.5 and lists `--verified-login` in its `--help` output. Updating SpotDesk’s Rust dependency does not update a separately installed Qt helper.

### Use an sp_dc cookie

1. Choose **Enter cookies instead**. The button becomes a password field with an inline Proceed action.
2. Paste the `sp_dc` cookie from a signed-in Spotify web session.
3. Choose **Proceed**, or press Enter. SpotDesk shows “Verifying your session cookie…” while checking it.

Hover the cookie button or click its info icon for browser-specific instructions on finding `sp_dc`. Treat the cookie like a password. SpotDesk stores it in your system credential store, never in plain settings JSON. Cookies expire; sign in again to replace one.

## Choose a player

After sign-in, Free accounts connect Web playback automatically and move to appearance setup. There is no playback choice screen for Free accounts. A failed connection offers Retry. Premium accounts see **Choose playback**, with Native (Soloist) recommended and Web playback available as an alternative. The two playback cards have Native and Web icons. Select a mode and use **Connect Native** or **Connect Web** in the footer. Native requires a personal Soloist key, or a previously saved key. During download, open Spotify’s mobile or desktop app with the same account on the same network so it is ready. When SpotDesk appears in Spotify’s device picker, select it and leave Spotify open while the connection is verified. The choice is remembered per account and can be changed later in the account menu or in Settings.

Setup uses a centered dark panel over the current Sleeves wall. Free accounts have three steps (sign-in, appearance and completion), while Premium accounts have four, including playback selection. The live poster appears while the 720p video loads. Video uses the integrated VP9 decoder with native acceleration on Windows and macOS when available and a built-in software fallback. No extra player or codec installation is required. Reduced motion keeps the poster visible. **Make it yours** uses the same bundled-theme and accent selectors as Settings, with a separate icon control for Light, Dark and System colour modes. Custom accent selection reveals the colour picker. Themes that fix their colour mode or accent disable those overrides. A noninteractive miniature app previews the sidebar, sample tracks and player bar, reflecting the selected appearance and interface size. Album artwork accent uses local sample artwork in this preview and makes no Spotify requests. The setup screen keeps its neutral style. These choices apply to the app when setup finishes. Interface-size changes apply immediately. The final **Welcome aboard** screen shows the account avatar with a brief confetti burst, the account name and playback readiness. Reduced motion replaces the burst with static accents. **Start listening** opens the library. Finishing setup does not start or transfer playback.

The steps are explained in [Playback](playback.md#choosing-a-player).

## Later launches

Saved accounts restore automatically, and each one keeps its own credentials, browser profile and player settings. Home shows cached content while the account reconnects. If the saved session cannot be restored, the sign-in screen offers **Retry** and **Sign out**.

## Try the interface without an account

Demo mode fills the app with fixed sample data for screenshots and interface checks:

```sh
cargo run --features demo -- --demo
```

Demo mode does not authenticate or control Spotify playback. It may download public artwork for the sample content.

## Where to go next

- [Using SpotDesk](using-spotdesk.md) explains the interface.
- [Troubleshooting](troubleshooting.md) covers sign-in and playback failures.
- [Privacy](privacy.md) lists the files SpotDesk keeps and the services it contacts.

During Native connection, Cancel stops only the connection attempt and keeps your account signed in. Native is recommended only on supported platforms. Setup reports download percentage when Spotify supplies a total size, then shows starting, pairing and verification stages. Detailed startup errors are under Technical details. If playback disconnects before setup finishes, use Reconnect playback on the final screen. Cookie input stays masked and available after a failed verification; successful sign-in or explicit cancellation clears it.
