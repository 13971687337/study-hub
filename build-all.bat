@echo off
chcp 65001 >nul
setlocal enabledelayedexpansion

echo ============================================================
echo   小小学习乐园 (Study Hub) · 一键多学科构建与全平台发布脚本
echo ============================================================
cd /d "%~dp0"

echo.
echo [1/4] 检查本机 Node / Rust 环境...
where node >nul 2>nul || (echo [ERROR] 未找到 Node.js，请先安装 Node 22+ & pause & exit /b 1)
where cargo >nul 2>nul || (echo [ERROR] 未找到 Rust Cargo，请先安装 Rust & pause & exit /b 1)

if not exist "node_modules" (
  echo 首次运行，正在安装 Tauri CLI 依赖...
  call npm install || (echo [ERROR] npm install 失败 & pause & exit /b 1)
)

echo.
echo [2/4] 同步物理 (physics) 与英语 (English) 最新课程包...
call npm run sync-courses || (echo [ERROR] 课程同步失败 & pause & exit /b 1)

echo.
echo [3/4] 生成各学科独立更新包 (.zip) 与 Gitee manifest.json...
call npm run pack-courses || (echo [ERROR] 课程更新包打包失败 & pause & exit /b 1)

echo.
echo [4/4] 编译 Windows 原生桌面安装包 (.exe / .msi)...
call npm run tauri:build || (echo [ERROR] Tauri Windows 构建失败 & pause & exit /b 1)

if not exist "release-out\windows" mkdir "release-out\windows"
del /Q "release-out\windows\*.exe" >nul 2>nul
xcopy /Y /Q "src-tauri\target\release\bundle\nsis\*.exe" "release-out\windows\" >nul 2>nul
copy /Y "src-tauri\target\release\study-hub.exe" "release-out\windows\StudyHub-portable.exe" >nul 2>nul

echo.
echo ============================================================
echo   ✅ Windows 版本与课程更新包已全部生成！
echo   - Windows 安装包目录: %~dp0release-out\windows\
echo   - 学科独立更新包目录: %~dp0release-packs\  (直接上传到 Gitee Releases)
echo.
echo   📌 关于 macOS (.dmg) 与 Linux (.AppImage / .deb) 版本：
echo      Tauri v2 依赖各系统原生 WebView，Windows 本机无法直接交叉编译 macOS/Linux 安装包。
echo      请使用以下两种标准方式之一生成 macOS 与 Linux 版本：
echo      1) 推荐：把 f:\study\study-hub 推送到 GitHub，打标签 (git tag v1.0.0 ^&^& git push --tags)
echo         已内置 .github\workflows\build-release.yml，自动并行产出 Win + Mac + Linux 全套安装包！
echo      2) 在 Mac 或 Linux 电脑上直接运行本目录的:  ./build-mac-linux.sh
echo ============================================================
if "%CI%"=="" pause
