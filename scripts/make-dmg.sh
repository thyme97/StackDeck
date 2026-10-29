#!/usr/bin/env bash
# 构建 DMG（不依赖 Finder AppleScript，任何会话环境可用）
# 用法：npm run app:dmg（需先 npm run app:build 产出 .app）
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(node -p "require('./package.json').version")
BUNDLE_DIR="src-tauri/target/release/bundle"
APP="$BUNDLE_DIR/macos/StackDeck.app"
OUT="$BUNDLE_DIR/dmg/StackDeck_${VERSION}_aarch64.dmg"

if [ ! -d "$APP" ]; then
  echo "✕ 未找到 $APP，请先运行 npm run app:build" >&2
  exit 1
fi

mkdir -p "$BUNDLE_DIR/dmg"
rm -f "$OUT"
hdiutil create -volname "StackDeck" -srcfolder "$APP" -ov -format UDZO "$OUT" >/dev/null
echo "✓ DMG → $OUT"
