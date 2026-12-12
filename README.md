# Hush

Hush blurs private details on your Mac before the people you share your screen with can see them. Emails, phone numbers, card numbers, ID numbers, API keys and passwords are covered. Names can be covered too, if you turn that on. Everything runs on your Mac and nothing is uploaded.

You keep your normal, sharp screen. Hush adds a second display called **"Hush – Redacted"** that shows the same content with private details blurred. In Zoom, Meet or Teams, share that display instead of your real one.

## Install

1. Open `Hush.dmg` and drag **Hush** to **Applications**.
2. The first time only: right-click Hush and choose **Open**, then click **Open** again. (The build is not notarized yet.)
3. When asked, allow **Screen Recording** in System Settings → Privacy & Security, then reopen Hush.
   Upgrading from Veil or Pixie? macOS treats Hush as a new app, so it asks for Screen Recording again. Your rules carry over.
4. A Hush icon appears in the menu bar. There is no Dock icon.

Needs macOS 14 or later on Apple silicon.

## Use

| Do this | How |
|---|---|
| Share safely | In your meeting app, share the display named **Hush – Redacted** |
| See what is hidden, and fix it | Press **⌃⌥R** to enter edit mode. Press it again, or Esc, to leave |
| Hide something Hush missed | In edit mode, right-click the text → **Hide this**, **Always hide this line** or **Always hide lines containing…**. Or drag a box over the area |
| Show something Hush hid | In edit mode, right-click it → **Show this** (until it leaves the screen) or **Always show this line** |
| Trust an app | In edit mode, right-click → **Always show everything in (app)** |
| Remove a hidden area | In edit mode, click the red box |
| Pause | Menu bar → turn off **Redaction on**. Viewers see the whole screen blurred, never the raw screen |
| Choose what to hide | Menu bar → **Choose what to hide**, then tick or untick a kind. Takes effect on the next frame |
| Manage rules | Menu bar → **Rules** (click a rule to delete it) |

Only you see edit mode. Viewers keep seeing the blurred version the whole time.

## What Hush hides

Menu bar → **Choose what to hide** has one tick per kind:

| Menu item | What it covers | Default |
|---|---|---|
| Email addresses | Addresses, and the value after `email:` | On |
| Card numbers | Card-length digit runs | On |
| Phone numbers | Phone-length numbers, and the value after `phone:` | On |
| API keys and tokens | `sk-…`, `ghp_…`, AWS and similar keys, long mixed tokens | On |
| ID numbers | Aadhaar, PAN, SSN, and the value after `DOB:`, `Date of birth:`, `MRN:` and `Member ID:` | On |
| Passwords and secrets | The value after `password:`, `secret:`, `token:` and similar labels | On |
| Names | People's names, and the value after `Name:`, `Patient:` and `Patient name:` | **Off** |

Only the value is hidden, never its label. Names are off by default because spotting a name in free text is a guess, so Hush sometimes hides an ordinary word that looks like one (for example "Mark" in "Mark as read") or misses a name. Turn it on when you are sharing something full of people's names, such as a patient list. Names are found on your Mac with Apple's built-in language tools. Nothing is sent anywhere.

Your own rules always win. **Always hide** hides a line even when its kind is off, and **Always show** shows it even when its kind is on.

Rules and these choices are saved in `~/Library/Application Support/Hush/state.json`.

## Safety behaviour

- Viewers only see frames that Hush has already checked. If checking falls behind (more than 1 s, or 3× the normal check time), viewers see the whole screen blurred until Hush catches up.
- When redaction is off or paused, viewers get the whole screen blurred, never the raw screen.
- The first check after launch takes about 1.5 s. Until it finishes, viewers see a blurred screen.

## Limits

- Hush only reads text. It does not find faces, ads or images.
- It catches common formats (email, phone, cards, Aadhaar, PAN, SSN, API keys, tokens, labelled passwords, labelled names and health IDs). Use **Always hide** for anything else.
- Name detection is a best guess and can be wrong in both directions.
- macOS may ask again to "bypass the private window picker" after an update. That is a normal prompt for screen-capture apps: click **Allow**.

## Build from source

```sh
scripts/fetch-engine.sh     # downloads the Cactus engine and Mirage weights (sha256-checked) into vendor/
cargo test --release        # unit tests
cargo run --release --bin veil
scripts/bundle.sh           # builds dist/Hush.app and dist/Hush.dmg (ad-hoc signed)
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
   xcrun notarytool submit dist/Hush.dmg --keychain-profile veil --wait
   xcrun stapler staple dist/Hush.dmg
   ```
4. Check: `spctl -a -t open --context context:primary-signature -v dist/Hush.dmg` should say `accepted`.

Note: Hush uses a private macOS API (`CGVirtualDisplay`) to create the redacted display. Notarization allows it. The Mac App Store would not, which is why Hush is a direct download.

## Licences

Hush is Apache-2.0. It bundles the Cactus engine and the Mirage model weights from Cactus Compute, both Apache-2.0. See `NOTICE`.
