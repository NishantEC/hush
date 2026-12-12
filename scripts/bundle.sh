#!/bin/zsh
# Build dist/Hush.app, dist/Hush.dmg and the model pack dist/models/mirage-<version>.hushmodel.
# The app does not contain a model. The pack is copied to site/downloads/models/ and listed in
# site/models/index.json (this script is the only thing that writes those two).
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
  <key>CFBundleDocumentTypes</key>
  <array><dict>
    <key>CFBundleTypeName</key><string>Hush model</string>
    <key>CFBundleTypeRole</key><string>Viewer</string>
    <key>LSHandlerRank</key><string>Owner</string>
    <key>LSItemContentTypes</key><array><string>app.hush.model</string></array>
  </dict></array>
  <key>UTExportedTypeDeclarations</key>
  <array><dict>
    <key>UTTypeIdentifier</key><string>app.hush.model</string>
    <key>UTTypeDescription</key><string>Hush model</string>
    <key>UTTypeConformsTo</key><array><string>public.data</string><string>public.archive</string></array>
    <key>UTTypeTagSpecification</key><dict><key>public.filename-extension</key><array><string>hushmodel</string></array></dict>
  </dict></array>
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

# ---- model pack: a zip of model.json + payload files (format: see README)
MODEL_ID=mirage
MODEL_NAME="Mirage 1"
MODEL_VERSION=1.0.0
PACK=dist/models/$MODEL_ID-$MODEL_VERSION.hushmodel
PACK_STAGE=$(mktemp -d)
cp vendor/mirage.cact vendor/LICENSE $PACK_STAGE/
sha() { shasum -a 256 "$1" | cut -d' ' -f1; }
size() { stat -f%z "$1"; }
cat > $PACK_STAGE/model.json <<EOF
{
  "id": "$MODEL_ID",
  "name": "$MODEL_NAME",
  "version": "$MODEL_VERSION",
  "role": "reader",
  "engine": "cactus-vision",
  "files": [
    {"name": "mirage.cact", "sha256": "$(sha vendor/mirage.cact)", "size": $(size vendor/mirage.cact)},
    {"name": "LICENSE", "sha256": "$(sha vendor/LICENSE)", "size": $(size vendor/LICENSE)}
  ],
  "min_app_version": "$VERSION",
  "license": "Apache-2.0",
  "source_url": "https://huggingface.co/Cactus-Compute/mirage"
}
EOF
mkdir -p dist/models
(cd $PACK_STAGE && zip -q -X "$OLDPWD/$PACK" model.json mirage.cact LICENSE)
rm -rf $PACK_STAGE

# the landing page serves site/downloads/Hush.dmg; the app's model directory serves the rest
mkdir -p site/downloads/models site/models
find site/downloads/models -name "$MODEL_ID-*.hushmodel" -delete
cp $PACK site/downloads/models/
# TODO(owner): benchmark fields (recall, false_blurs, median_ms) are optional; add them here once measured.
cat > site/models/index.json <<EOF
{
  "version": 1,
  "models": [
    {
      "id": "$MODEL_ID",
      "name": "$MODEL_NAME",
      "role": "reader",
      "version": "$MODEL_VERSION",
      "engine": "cactus-vision",
      "min_app_version": "$VERSION",
      "url": "downloads/models/$MODEL_ID-$MODEL_VERSION.hushmodel",
      "sha256": "$(sha $PACK)",
      "size": $(size $PACK),
      "description": "Reads the text on your screen so Hush can find private details. Runs on your Mac."
    }
  ]
}
EOF

echo "app: $(du -sh $APP | cut -f1)  dmg: $(du -sh dist/Hush.dmg | cut -f1)  pack: $(du -sh $PACK | cut -f1)"

# the landing page links to site/downloads/Hush.dmg
mkdir -p site/downloads && rm -f site/downloads/Veil.dmg site/downloads/Pixie.dmg && cp dist/Hush.dmg site/downloads/Hush.dmg
