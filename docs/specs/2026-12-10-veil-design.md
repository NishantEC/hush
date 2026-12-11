# Veil: on-device screen-share redaction for macOS

Status: approved 2026-12-12 (user: "build it out completely end to end"). "Veil" is a working name (my call; rename freely).
Background spike: `~/mirage-spike` (README.md has benchmarks; `scripts/mlib.py` has the tiled OCR and PII rules this app ports).

## Intent

When you share your screen in a meeting, people should not see your private info: emails, phone numbers, card numbers, API keys, passwords, PAN and Aadhaar numbers, and words you choose. You keep working on a normal, unblurred screen. The blur exists only in what viewers see.

The app is for other people too. It ships as a website download that works on any Apple Silicon Mac with no other tools installed.

## How it works for the user

1. Install Veil and open it. It runs in the menu bar with no Dock icon, and asks once for Screen Recording permission.
2. Veil adds a virtual display named **"Veil – Redacted"**. That display shows a live copy of your real screen with private info blurred.
3. In Meet, Zoom or Teams, choose **Share entire screen**, then **Veil – Redacted**. Viewers see your screen, redacted.
4. Your real screen never shows blur. Clicks, right-clicks and typing go to your apps as usual.
5. Press the **edit hotkey** (default ⌃⌥R; configurable). Outlines appear over your real screen:
   - red: redacted for viewers
   - grey: text Veil read and is showing to viewers
   These outlines are hidden from all screen capture, so viewers never see edit mode.
6. In edit mode, right-click an outline:
   - **Hide this** / **Show this**: applies now, for this item
   - **Always hide text like this** / **Always show text like this**: saved as a rule
   - **Always show everything in <App>**: saved as a per-app rule
   You can also drag a rectangle on empty space to hide a fixed region on this display, for example a sidebar.
7. Press the hotkey again. The outlines disappear and clicks pass through again. Viewers' redactions don't change.

Menu-bar menu: On/Off, Edit mode, Rules… (a list with delete), Launch at login, and a status line ("Redacting · 4.8 checks/s" or "Paused — viewers see full blur").

## Goals

- Viewers never see a frame where detected private info is unblurred. That includes while you scroll.
- Your own screen and input behave exactly as without Veil, except in edit mode.
- Decisions persist across restarts and apply to the same text when it reappears, even if OCR reads it slightly differently.
- Works for others: signed and notarized download, no Python, no BetterDisplay, no network access.

## Non-goals (v1)

- Ad blocking. The spike showed Mirage can't identify ads.
- Blurring objects or people. Mirage can do it, but it's unreliable on people. Planned for v2.
- Webcam redaction.
- Intel Macs, Windows, Linux, the Mac App Store.
- Non-Latin text. Mirage's OCR reads Latin script only.
- Redacting more than one physical display. v1 mirrors one chosen display, the main display by default.

## Anti-goals: failures even if it "works"

- Any frame data or text leaving the Mac. The app makes no network calls.
- A detected secret visible to viewers for even one frame because a box arrived late.
- Veil getting in the way of normal work: stolen clicks, a laggy local screen, visible blur on the user's own screen.

## Constraints and facts from recon

- **"Viewers see it, I don't" requires a separate display.** A macOS window can be hidden *from* capture (`NSWindow.sharingType = .none`). It can't be shown *only* to capture. So viewers watch a virtual display that Veil draws.
- **Virtual display:** created with the private `CGVirtualDisplay` API, the same API DeskPad and BetterDisplay use. BetterDisplay works on macOS 26.5 today. Private API means the app can't be in the Mac App Store, which is fine for a website download. If creating the display fails, for example after a macOS update, Veil falls back to a normal window titled "Veil – Redacted" that users share as a window. The menu bar shows which mode is active.
- **Mirage engine:** `libcactus.dylib` (1.5 MB, macOS arm64; links only libc++ and libSystem; no network code) plus `mirage.cact` (21.6 MB, 2-bit weights). Both are Apache-2.0 and are bundled inside the .app with their NOTICE. C entry points: `cactus_load(bytes, len)`, `cactus_models()` (bit 4 = Mirage), `cactus_describe(rgb, w, h, options_json, language, keywords, out_buf, out_len)`, `cactus_set_threads(n)`, `cactus_last_error()`. The official header comes with `cactus download macos-arm64`. Do not use the Python package: it contains telemetry.
- **Measured speed (M4 Pro, CPU only):** text-only OCR with 2×2 tiles takes about 210 ms per frame, so about 5 checks per second. A full screen in one pass misses most text at 14–18 px. Tiling is required. Mirage boxes use a 0–1000 scale relative to each tile.
- **OCR is close but not exact** (e.g. `OPENALAPLKEY-sk-proj-8Ik2…`). PII rules match leniently, and saved rules match fuzzily.
- **Permissions:** Screen Recording only. Use a Carbon `RegisterEventHotKey` global hotkey, which needs no Accessibility permission.

## Approaches considered

| | Description | Trade-off | Decision |
|---|---|---|---|
| A. Redacted virtual display | Capture the real display, draw a redacted copy on a virtual display, viewers share that | Viewers see you about 0.2 s late; uses a private API | **Chosen.** It's the only way to blur for viewers without blurring for you |
| B. Overlay on the real screen | Blur windows drawn over your real screen | You'd see the blur too, and boxes trail when you scroll | Rejected: you'd see the blur too (macOS limit above) |
| C. Virtual camera | Present the redacted feed as a camera | Viewers get it as your face camera, not a screen share | Rejected: it's not screen sharing |

Distribution choice: a website download (user's decision). The Mac App Store is ruled out by the private API.

## Decided by the user

- Native Rust app for macOS.
- No blur on your own screen unless you press the hotkey.
- Hotkey toggles edit mode. Right-click acts on outlines only in edit mode; otherwise it goes to the app underneath.
- Hide and allow decisions are remembered.
- Distributed to others as a website download, with no BetterDisplay dependency.

## Design (my calls, open to correction)

### Pipeline

```
ScreenCaptureKit (chosen display, excluding Veil's own windows, ~30 fps)
   └─► latest frame ──► Detector thread (Mirage, 2×2 tiled OCR, ~5/s)
                          └─► lines (text, px box) ──► Rules engine ──► redaction set
Virtual display renderer (Metal/CoreAnimation, 30 fps)
   draws: last *checked* frame + its redaction set, blurred
Edit overlay (sharingType=.none windows on the real display, only in edit mode)
```

**Frame gating:** viewers only ever see frames the detector has checked, so redactions always line up with the content (no trailing boxes). Between checks, the virtual display holds the last checked frame. Viewers get about 5 updates per second while the screen changes, and an identical picture when it doesn't. This is my call for safety. See the open question on smooth mode.

**Fail-closed:** if no frame has been checked for over 1 s (detector stalled or the CPU is overloaded), the virtual display shows the last frame fully blurred with "Redaction paused". It recovers automatically.

**Unchanged-frame skip:** if a new capture is pixel-identical (or within a small diff threshold) to the last checked frame, reuse the result without running Mirage. This saves CPU when the screen is idle.

### Detection

- Tiles: 2×2 with 8% overlap. Merge duplicate lines across tiles by IoU, as in `mlib.py`.
- Built-in rules, ported from `mlib.py` and kept lenient: email, phone, card (13–19 digits), API-key prefixes (`sk-`, `pk_`, `ghp_`, `xox[bp]`, `AKIA`, `AIza`), `password|secret|token|api_key` followed by `:` or `=`, PAN, Aadhaar.
- A user keyword list is matched case-insensitively and leniently.
- Redaction granularity is the whole OCR line, padded by 6 px. Lines are short, and line-level is safer than character offsets from imprecise OCR.

### Rules and memory

Stored in `~/Library/Application Support/Veil/state.json`, human-readable and editable from the Rules window.

- `hide_text` / `show_text`: normalized text (lowercase, whitespace collapsed, common OCR confusions folded: `0/o`, `1/l/i`, `5/s`, `8/b`). Matches when normalized similarity ≥ 0.85 (Levenshtein ratio).
- `show_app`: a bundle ID. Lines inside that app's windows are never redacted, except by `hide_text`. Map lines to apps through ScreenCaptureKit window frames.
- `hide_region`: a rectangle relative to the display, always blurred.
- Precedence: `hide_region` > `hide_text` > `show_text` > `show_app` > built-in rules.
- One-off **Hide this / Show this** last until that text leaves the screen for 10 s.

### Edit mode

- A full-screen transparent window per display, with `sharingType=.none` and `ignoresMouseEvents` turned on outside edit mode. It is ordered out entirely when edit mode is off.
- It draws red and grey outlines from the latest redaction set, plus a small hint bar: "Edit mode · right-click to hide/show · drag to hide an area · ⌃⌥R to exit".
- Esc also exits.

### App shell

- Menu-bar app (`LSUIElement`). A Settings window holds the hotkey, display picker, keyword list and the Rules list.
- First run: a permission prompt, then a 3-step onboarding sheet showing the "share Veil – Redacted" step.

### Rust stack (builder may adjust)

- `objc2` family (`objc2-app-kit`, `objc2-foundation`, `objc2-core-graphics`, `objc2-screen-capture-kit`) for AppKit and capture.
- `CGVirtualDisplay`, `CGVirtualDisplayDescriptor`, `CGVirtualDisplayMode` and `CGVirtualDisplaySettings` looked up at runtime with `objc2` `AnyClass::get`. DeskPad (MIT) is the reference for usage.
- A hand-written FFI over `libcactus.dylib`, loaded from `Contents/Frameworks` via `@rpath`.
- Rendering: Metal, or CALayer with `CIGaussianBlur` on the redaction rects. Either is fine if it holds 30 fps at the display's resolution.
- Packaging: a small script that builds the .app. Developer ID signing, hardened runtime, notarization, and a DMG. The user needs an Apple Developer account ($99/yr).

## Calls settled after the builder review (my calls, open to correction)

- **Resolution and CPU budget:** capture at the display's *point* resolution, not native pixels. A Retina MacBook gives about 1512×982 and a 4K display at "looks like 1920×1080" gives 1920×1080, which matches the spike's tested size. The tile grid adapts: 2×2 up to 2000 pt wide, 3×2 above that. Mirage is capped at 4 threads so Zoom/Meet encoding and the local UI stay smooth. Fail-closed triggers after max(1 s, 3 × the measured average check time), so slower Macs (M1) don't blur constantly. Supported: any Apple Silicon Mac. Measure on the slowest available machine before release.
- **The virtual display is an extended display the cursor could reach.** Place it in the arrangement next to the main display's top-right corner. Watch the cursor (`NSEvent.mouseLocation`, polled at 60 Hz, no permission needed) and warp it back with `CGWarpMouseCursorPosition` if it enters. Windows that land there are left alone in v1; the onboarding tells users not to drag windows onto it. Viewers' cursor: the real cursor is drawn at 30 fps on top of the checked frame (ScreenCaptureKit cursor position). The cursor is not private data, so this is an allowed exception to "only checked frames".
- **Crash or quit:** `CGVirtualDisplay` is removed when the process exits. Meet/Zoom then end the share ("screen disconnected"), and viewers see nothing, which is safe. No passthrough ever.
- **Detection precision:** prefer over-blurring to leaks, with a few cheap filters. Card numbers need a Luhn check. Phone numbers need 10 or more digits and must not look like a date or time. Aadhaar needs a 12-digit grouping. Acceptance bar: a replay set of at least 20 real screenshots (light and dark mode, editor, Slack, email, browser) with planted PII. 100% of planted items must be covered, and fewer than 1 false blur per screenshot on average.
- **"Always hide text like this" granularity:** the right-click menu offers **Always hide this line** (fuzzy whole-line, similarity ≥ 0.85) and **Always hide lines containing…**, which opens a small field prefilled with the line text that the user trims to the phrase. Phrase rules match by fuzzy substring. Mirage returns lines, which the spike confirmed.

## Left to the builder

- Exact threading model and channel types.
- Metal vs. Core Image for the blur.
- Virtual display mode list (match the source display's resolution and scale).
- Hotkey settings UI details.
- Test strategy: unit tests for rules, matching and tile merge; a replay harness that feeds saved screenshots (the spike's `testdata/`) through the detector and asserts that the PII boxes are covered.

## Defaults taken at approval (user did not answer; my picks)

- **Off** = viewers see full blur with "Veil paused". No passthrough.
- **Safe mode only** for v1 (viewers see checked frames only, ~5/s while changing; cursor at 30 fps). No smooth mode.
- **Unsigned build** for now (ad-hoc signature). Developer ID signing and notarization are a separate last step once an Apple Developer account exists.
- Redaction style: mosaic (12 px blocks, darkened) instead of Gaussian blur. It's cheaper, easy to test in pure Rust, and harder to reverse.
- Settings UI is the menu-bar menu (display picker, keywords, rules list with delete, launch at login). Hotkey is configurable in the state file.

## Results at v0.1.0 (2026-12-12)

- Replay set (26 screens, 138 planted items): 100% recall, 0 false blurs, about 0.46 s per screen.
- Live on a 2304×1296 display: about 2.5–3.5 checks/s at 170–350 ms. The first check takes about 1.5 s.
- Changes from the design while building:
  - Tiles are sized by target (about 600 px, so 4×3 on 2304×1296), not a fixed grid. Mirage reads far better near its 512 px input.
  - The "thorough" second pass was dropped. Overlapping tiles garbled text and made recall worse.
  - Luhn only labels card numbers. Any run of 13+ digits is hidden, because OCR often swaps digits.
  - Hiding spreads to fragments next to a hidden line, and to a wrapped number on the next row.
- Verified live: the virtual display appears and disappears with the app; edit mode (hotkey, right-click rules, drag regions) saves to state.json; viewers never see edit mode.
- Shipping: `scripts/bundle.sh` → `dist/Veil.app` (24 MB) and `dist/Veil.dmg` (22 MB), ad-hoc signed. `SIGN_ID=…` gives a Developer ID build ready for notarization.
