# Pixie

Pixie blurs private details on your Mac before the people you share your screen with can see them. Emails, phone numbers, card numbers, API keys and passwords are all covered. Everything runs on your Mac and nothing is uploaded.

You keep your normal, sharp screen. Pixie adds a second display called **"Pixie – Redacted"** that shows the same content with private details blurred. In Zoom, Meet or Teams, share that display instead of your real one.

## Install

1. Open `Pixie.dmg` and drag **Pixie** to **Applications**.
2. The first time only: right-click Pixie and choose **Open**, then click **Open** again. (The build is not notarized yet.)
3. When asked, allow **Screen Recording** in System Settings → Privacy & Security, then reopen Pixie.
   Upgrading from Veil? macOS treats Pixie as a new app, so it asks for Screen Recording again. Your rules carry over.
4. A Pixie icon appears in the menu bar. There is no Dock icon.

Needs macOS 14 or later on Apple silicon.

## Use

| Do this | How |
|---|---|
| Share safely | In your meeting app, share the display named **Pixie – Redacted** |
| See what is hidden, and fix it | Press **⌃⌥R** to enter edit mode. Press it again, or Esc, to leave |
| Hide something Pixie missed | In edit mode, right-click the text → **Hide this**, **Always hide this line** or **Always hide lines containing…**. Or drag a box over the area |
| Show something Pixie hid | In edit mode, right-click it → **Show this** (until it leaves the screen) or **Always show this line** |
| Trust an app | In edit mode, right-click → **Always show everything in (app)** |
| Remove a hidden area | In edit mode, click the red box |
| Pause | Menu bar → turn off **Redaction on**. Viewers see the whole screen blurred, never the raw screen |
| Manage rules | Menu bar → **Rules** (click a rule to delete it) |

Only you see edit mode. Viewers keep seeing the blurred version the whole time.

Rules are saved in `~/Library/Application Support/Pixie/state.json`.

## Safety behaviour

- Viewers only see frames that Pixie has already checked. If checking falls behind (more than 1 s, or 3× the normal check time), viewers see the whole screen blurred until Pixie catches up.
- When redaction is off or paused, viewers get the whole screen blurred, never the raw screen.
- The first check after launch takes about 1.5 s. Until it finishes, viewers see a blurred screen.

## Limits

- Pixie only reads text. It does not find faces, ads or images.
- It catches common formats (email, phone, cards, Aadhaar, SSN, API keys, tokens, labelled passwords). Use **Always hide** for anything else.
- macOS may ask again to "bypass the private window picker" after an update. That is a normal prompt for screen-capture apps: click **Allow**.

## Build from source

```sh
scripts/fetch-engine.sh     # downloads the Cactus engine and Mirage weights (sha256-checked) into vendor/
cargo test --release        # unit tests
cargo run --release --bin veil
scripts/bundle.sh           # builds dist/Pixie.app and dist/Pixie.dmg (ad-hoc signed)
```

Accuracy check against 26 generated screens with 138 planted private details:

```sh
node scripts/replay-gen/make-replay-set.mjs   # once: writes tests/replay/
cargo run --release --bin veil-replay -- tests/replay --fast
```

Current result: 138/138 caught (100%), 0 false blurs, about 0.46 s per screen.

### Debug switches

| Variable | Effect |
|---|---|
| `VEIL_DEBUG=1` | Prints check rate, timings and edit-mode changes |
| `VEIL_STATE=path` | Uses another rules file |
| `VEIL_WEIGHTS=path` | Uses another `mirage.cact` |
| `VEIL_THREADS=n` | Engine threads (default 4) |
| `VEIL_NO_VDISPLAY=1` | Shows viewers a normal window instead of the virtual display |
| `VEIL_SHOW_OVERLAY=1` | Lets screenshots see the edit overlay (testing only) |
| `VEIL_DUMP=path.png` | Saves the first captured frame |

## Signing and notarization (for public download)

Without this, users must right-click → Open the first time, and macOS forgets the Screen Recording grant whenever the ad-hoc signature changes. Signing needs an Apple Developer account ($99 per year).

1. Make a **Developer ID Application** certificate in Xcode → Settings → Accounts, or at developer.apple.com.
2. Build signed:
   ```sh
   SIGN_ID="Developer ID Application: Your Name (TEAMID)" scripts/bundle.sh
   ```
3. Notarize and staple:
   ```sh
   xcrun notarytool store-credentials veil --apple-id you@example.com --team-id TEAMID
   xcrun notarytool submit dist/Pixie.dmg --keychain-profile veil --wait
   xcrun stapler staple dist/Pixie.dmg
   ```
4. Check: `spctl -a -t open --context context:primary-signature -v dist/Pixie.dmg` should say `accepted`.

Note: Pixie uses a private macOS API (`CGVirtualDisplay`) to create the redacted display. Notarization allows it. The Mac App Store would not, which is why Pixie is a direct download.

## Licences

Pixie is Apache-2.0. It bundles the Cactus engine and the Mirage model weights from Cactus Compute, both Apache-2.0. See `NOTICE`.
