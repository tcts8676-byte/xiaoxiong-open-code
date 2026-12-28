#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
export OPENCODE_RUNE_VERSION=$(cat xiao/version)
build=${XIAO_BUILD:-0}
[[ $OPENCODE_RUNE_VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $build =~ ^[0-9]+$ ]]
profile=${XIAO_PROFILE:-dev-fast}
cargo_bin=${XIAO_CARGO:-/opt/path/bin/xiaoxiong-cargo}
"$cargo_bin" build --locked --profile "$profile" -p opencode-desktop
name='OpenCode-Xiao'
out=${XIAO_OUT:-$HOME/Applications}
bundle="$out/$name.app"
cli=${XIAO_CLI:-/Applications/OpenCode.app/Contents/Resources}
[[ $(cat "$cli/opencode-cli.version") == "$OPENCODE_RUNE_VERSION" ]] || { echo 'CLI version mismatch'; exit 1; }
mkdir -p "$out"
stage=$(mktemp -d "$out/.xiaoxiong.XXXXXXXX")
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
cp "$CARGO_TARGET_DIR/${CARGO_BUILD_TARGET:+$CARGO_BUILD_TARGET/}$profile/opencode-desktop" "$app/Contents/MacOS/$name"
cp xiao/public.pem xiao/update.sh "$app/Contents/Resources/"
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
<key>CFBundleShortVersionString</key><string>$OPENCODE_RUNE_VERSION</string>
<key>CFBundleVersion</key><string>$build</string>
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
