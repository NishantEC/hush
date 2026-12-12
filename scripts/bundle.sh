#!/bin/zsh
# Build dist/Hush.app and dist/Hush.dmg.
#   scripts/bundle.sh                 ad-hoc signed (runs on this Mac; others must right-click > Open)
#   SIGN_ID="Developer ID Application: Name (TEAMID)" scripts/bundle.sh
#                                     signed with hardened runtime, ready for notarization (see README)
set -euo pipefail
cd "$(dirname "$0")/.."

[[ -f vendor/mirage.cact && -f vendor/libcactus.a ]] || scripts/fetch-engine.sh
# separate target dir so the remapped build doesn't thrash the dev cache
export CARGO_TARGET_DIR=target/dist VEIL_BUNDLE=1
export RUSTFLAGS="--remap-path-prefix=$HOME=~ --remap-path-prefix=$PWD=veil"
cargo build --release --bin veil

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
APP=dist/Hush.app
rm -rf dist
mkdir -p $APP/Contents/MacOS $APP/Contents/Resources

cp target/dist/release/veil $APP/Contents/MacOS/veil
cp vendor/mirage.cact $APP/Contents/Resources/mirage.cact
cp vendor/LICENSE $APP/Contents/Resources/LICENSE
cp NOTICE $APP/Contents/Resources/NOTICE

cat > $APP/Contents/Info.plist <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleIdentifier</key><string>app.hush.mac</string>
  <key>CFBundleName</key><string>Hush</string>
  <key>CFBundleDisplayName</key><string>Hush</string>
  <key>CFBundleExecutable</key><string>veil</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
  <key>LSUIElement</key><true/>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSScreenCaptureUsageDescription</key><string>Hush reads your screen on this Mac to blur private details before others see your shared screen. Nothing leaves your Mac.</string>
</dict>
</plist>
EOF

if [[ -n ${SIGN_ID:-} ]]; then
  codesign --force --options runtime --timestamp --sign "$SIGN_ID" $APP
else
  codesign --force --sign - $APP
fi
codesign --verify --strict $APP

# DMG with an Applications shortcut
STAGE=$(mktemp -d)
cp -R $APP $STAGE/
ln -s /Applications $STAGE/Applications
hdiutil create -quiet -volname Hush -srcfolder $STAGE -fs HFS+ -format UDZO dist/Hush.dmg
rm -rf $STAGE
[[ -n ${SIGN_ID:-} ]] && codesign --force --timestamp --sign "$SIGN_ID" dist/Hush.dmg

du -sh $APP dist/Hush.dmg

# the landing page links to site/downloads/Hush.dmg
mkdir -p site/downloads && rm -f site/downloads/Veil.dmg site/downloads/Pixie.dmg && cp dist/Hush.dmg site/downloads/Hush.dmg
