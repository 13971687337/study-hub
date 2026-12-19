#!/usr/bin/env bash
set -e
cd "$(dirname "$0")"

echo "=== 小小学习乐园 (Study Hub) · macOS / Linux 原生打包 ==="
if [ ! -d "node_modules" ]; then
  npm install
fi

npm run sync-courses
npm run pack-courses
npm run tauri:build

OS_NAME="$(uname -s)"
if [ "$OS_NAME" = "Darwin" ]; then
  mkdir -p release-out/macos
  cp -f src-tauri/target/release/bundle/dmg/*.dmg release-out/macos/ 2>/dev/null || true
  echo "✅ macOS .dmg 已输出至 release-out/macos/"
else
  mkdir -p release-out/linux
  cp -f src-tauri/target/release/bundle/appimage/*.AppImage release-out/linux/ 2>/dev/null || true
  cp -f src-tauri/target/release/bundle/deb/*.deb release-out/linux/ 2>/dev/null || true
  echo "✅ Linux .AppImage / .deb 已输出至 release-out/linux/"
fi
