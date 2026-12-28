#!/bin/bash
# Bundled macOS helper. Only the embedded public key can authorize an archive.
set -euo pipefail
export PATH=/usr/bin:/bin:/usr/sbin:/sbin
umask 077
resources=$(cd "$(dirname "$0")" && pwd -P)
repo=https://github.com/tcts8676-byte/xiaoxiong-open-code/releases
mode=$1
app=$(cd "$resources/../.." && pwd -P)
field() { plutil -extract "$2" raw "$1/Contents/Info.plist"; }
notice() { osascript -e 'on run argv' -e 'display dialog (item 1 of argv) with title "OpenCode-Xiao" buttons {"好"} default button 1' -e 'end run'; }
check_manifest() {
  openssl dgst -sha256 -verify "$resources/public.pem" -signature latest.json.sig latest.json >/dev/null
  version=$(plutil -extract version raw latest.json)
  build=$(plutil -extract build raw latest.json)
  hash=$(plutil -extract sha256 raw latest.json)
  [[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $build =~ ^[1-9][0-9]*$ && $hash =~ ^[0-9a-f]{64}$ ]]
  [[ $(plutil -extract product raw latest.json) == OpenCode-Xiao && $(plutil -extract platform raw latest.json) == macos-arm64 ]]
}
newer() {
  awk -v a="$version.$build" -v b="$1.$2" 'BEGIN {split(a,x,"[.]"); split(b,y,"[.]"); for(i=1;i<=4;i++) if(x[i]+0!=y[i]+0) exit !(x[i]+0>y[i]+0); exit 1}'
}
if [[ $mode == verify ]]; then
  check_manifest
  newer "$2" "$3"
  exit
fi
[[ $mode == auto || $mode == manual ]]
[[ $(uname -m) == arm64 && ${app##*/} == OpenCode-Xiao.app ]]
id=com.labubu.xiaoxiong.opencode
[[ $(field "$app" CFBundleIdentifier) == "$id" ]]
current=$(field "$app" CFBundleShortVersionString)
revision=$(field "$app" CFBundleVersion)
parent=$(dirname "$app")
stage=$(mktemp -d "$parent/.xiao-update.XXXXXXXX")
trap 'rm -rf "$stage"' EXIT
trap 'if [[ $mode == manual ]]; then notice "更新检查或校验未通过，请检查网络和发布版本。"; fi' ERR
cd "$stage"
fetch() { curl --proto '=https' --proto-redir '=https' -fsSL --retry 2 --connect-timeout 12 --max-time "$3" -o "$2" "$1"; }
for file in latest.json latest.json.sig; do fetch "$repo/latest/download/$file" "$file" 60; done
check_manifest
if ! newer "$current" "$revision"; then
  if [[ $mode == manual ]]; then notice "已是最新版本 $current ($revision)"; fi
  exit 0
fi
osascript -e "display dialog \"发现 OpenCode-Xiao $version ($build)，当前 $current ($revision)。下载并在正常退出后安装？\" buttons {\"稍后\",\"下载更新\"} default button 2 cancel button 1" || exit 0
mode=manual
tag=v$version
if (( build > 1 )); then tag=$tag-xiao.$build; fi
fetch "$repo/download/$tag/OpenCode-Xiao-macos-arm64.zip" update.zip 1200
echo "$hash  update.zip" | shasum -a 256 -c -
ditto -x -k update.zip "$stage"
next="$stage/OpenCode-Xiao.app"
codesign --verify --deep --strict "$next"
[[ $(field "$next" CFBundleIdentifier) == "$id" && $(field "$next" CFBundleShortVersionString) == "$version" && $(field "$next" CFBundleVersion) == "$build" ]]
[[ $(field "$next" CFBundleExecutable) == OpenCode-Xiao ]]
notice '已完成下载和签名校验。请保存工作后用 ⌘Q 退出 OpenCode-Xiao，退出后将自动安装并重启。'
pid=$2
while kill -0 "$pid" 2>/dev/null; do sleep 2; done
[[ $(field "$app" CFBundleShortVersionString) == "$current" && $(field "$app" CFBundleVersion) == "$revision" ]]
backup="$parent/.OpenCode-Xiao.previous-$(basename "$stage").app"
mv "$app" "$backup"
if mv "$next" "$app" && open -n "$app"; then
  sleep 10
  if pgrep -f -x "$app/Contents/MacOS/OpenCode-Xiao" >/dev/null; then
    rm -rf "$backup"
    exit 0
  fi
fi
if [[ -d "$app" ]]; then mv "$app" "$stage/failed.app"; fi
mv "$backup" "$app"
notice '新版本启动失败，已恢复上一版本。'
open "$app"
