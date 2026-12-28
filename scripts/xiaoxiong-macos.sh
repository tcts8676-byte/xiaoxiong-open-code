#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="$PWD/target"
/opt/path/bin/xiaoxiong-cargo build --locked --profile dev-fast -p opencode-desktop
name='OpenCode-Xiao'
bundle="$HOME/Applications/$name.app"
cli=/Applications/OpenCode.app/Contents/Resources
mkdir -p "$HOME/Applications"
stage=$(mktemp -d "$HOME/Applications/.xiaoxiong.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
app="$stage/$name.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
iconset="$stage/XiaoXiong.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
  for scale in 1 2; do
    pixels=$((size * scale))
    suffix=''
    if [[ $scale == 2 ]]; then suffix='@2x'; fi
    sips -z "$pixels" "$pixels" apps/desktop/assets/xiaoxiong.png \
      --out "$iconset/icon_${size}x${size}${suffix}.png" >/dev/null
  done
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/icon.icns"
cp target/dev-fast/opencode-desktop "$app/Contents/MacOS/$name"
cp "$cli/opencode-cli" "$cli/opencode-cli.version" "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleName</key><string>$name</string>
<key>CFBundleDisplayName</key><string>$name</string>
<key>CFBundleIdentifier</key><string>com.labubu.xiaoxiong.opencode</string>
<key>CFBundleExecutable</key><string>$name</string>
<key>CFBundleIconFile</key><string>icon.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>2</string>
<key>NSHighResolutionCapable</key><true/>
<key>NSMicrophoneUsageDescription</key><string>用于语音输入</string>
</dict></plist>
EOF
codesign --force --sign - "$app"
codesign --verify --strict "$app"
if [[ -e "$bundle" ]]; then
  [[ $(plutil -extract CFBundleIdentifier raw "$bundle/Contents/Info.plist") == com.labubu.xiaoxiong.opencode ]]
  mv "$bundle" "$stage/previous.app"
fi
if ! mv "$app" "$bundle"; then
  [[ ! -d "$stage/previous.app" ]] || mv "$stage/previous.app" "$bundle"
  exit 1
fi
echo "$bundle"
