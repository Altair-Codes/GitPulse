#!/usr/bin/env bash
set -euo pipefail

DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$DIR"

CLEAN_WORKSPACE=false
for arg in "$@"; do
  if [ "$arg" = "--clean" ]; then
    CLEAN_WORKSPACE=true
  fi
done

# Prefer Node 22 when available (nvm default in this repo)
if [ -d "$HOME/.nvm/versions/node/v22.22.3/bin" ]; then
  export PATH="$HOME/.nvm/versions/node/v22.22.3/bin:$PATH"
fi

echo "=========================================================="
echo " 1. 构建 GitPulse.app (Tauri 2 Release)..."
echo "=========================================================="
if [ ! -d node_modules ]; then
  npm ci
fi

export CI=true
npm run tauri -- build --bundles app

APP_DIR="src-tauri/target/release/bundle/macos/GitPulse.app"
if [ ! -d "$APP_DIR" ]; then
  echo "错误: 未找到构建产物 $APP_DIR" >&2
  exit 1
fi

echo "=========================================================="
echo " 2. 执行完整 .app 包级签名与严格校验..."
echo "=========================================================="
codesign --force --deep --sign - "$APP_DIR"
codesign --verify --deep --strict --verbose=2 "$APP_DIR"

if [ "$CLEAN_WORKSPACE" = false ]; then
  echo "=========================================================="
  echo " 3. 生成 GitPulse.dmg 安装镜像..."
  echo "=========================================================="
  DMG_STAGE="src-tauri/target/release/bundle/dmg_stage"
  rm -rf "$DMG_STAGE"
  mkdir -p "$DMG_STAGE"
  cp -R "$APP_DIR" "$DMG_STAGE/"
  ln -s /Applications "$DMG_STAGE/Applications"

  DMG_OUTPUT="$DIR/GitPulse.dmg"
  rm -f "$DMG_OUTPUT"
  hdiutil create -volname "GitPulse" -srcfolder "$DMG_STAGE" -ov -format UDZO "$DMG_OUTPUT"
  rm -rf "$DMG_STAGE"
fi

echo "=========================================================="
echo " 4. 安装副本至 /Applications/GitPulse.app..."
echo "=========================================================="
rm -rf /Applications/GitPulse.app 2>/dev/null || true
cp -R "$APP_DIR" /Applications/

if [ "$CLEAN_WORKSPACE" = true ]; then
  echo "=========================================================="
  echo " 5. 清理工作区临时编译与打包产物..."
  echo "=========================================================="
  rm -rf "$DIR/src-tauri/target" "$DIR/dist" "$DIR/GitPulse.dmg"
fi

echo "=========================================================="
echo " 编译与安装完成: /Applications/GitPulse.app"
echo "=========================================================="
