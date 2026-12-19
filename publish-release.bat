@echo off
chcp 65001 >nul
setlocal enabledelayedexpansion
cd /d "%~dp0"

echo ============================================================
echo   StudyHub (小小学习乐园) 一键构建并发布 Gitee 自动更新包
echo   目标仓库: https://gitee.com/ZaneGitHome/study-hub
echo ============================================================
echo.

for /f "usebackq delims=" %%v in (`node -p "require('./package.json').version"`) do set CUR_VER=%%v
echo 当前底座版本号: v%CUR_VER%
set /p NEW_VER="请输入新版本号 (例如 1.0.1，直接回车保持 %CUR_VER%): "
if not "%NEW_VER%"=="" (
    node scripts/bump-version.mjs "%NEW_VER%"
    if errorlevel 1 (
        echo [ERROR] 版本号格式无效，请使用 x.y.z 格式！
        pause
        exit /b 1
    )
    set CUR_VER=%NEW_VER%
)

set /p RELEASE_NOTES="请输入更新说明 (直接回车使用默认说明): "
if "%RELEASE_NOTES%"=="" set RELEASE_NOTES=小小学习乐园 v%CUR_VER%（支持 Windows / macOS / Linux 自动更新）

echo.
echo 请选择发布模式:
echo   [1] 全平台自动发布 (推荐): 本机编译上传 Windows 版 + 推送 Tag v%CUR_VER% 触发云端同时编译上传 Win/Mac/Linux 三端
echo   [2] 仅本机快速发布 Windows 版并上传到 Gitee Release (latest)
echo   [3] 仅推送 Tag v%CUR_VER% 交由云端全自动构建并上传 Win/Mac/Linux 三端
set /p PUB_MODE="请输入数字 (默认 1): "
if "%PUB_MODE%"=="" set PUB_MODE=1

echo.
echo [1/4] 同步物理与英语课程并生成最新 manifest.json...
call npm run sync-courses
if errorlevel 1 exit /b 1
call npm run pack-courses
if errorlevel 1 exit /b 1

if "%PUB_MODE%"=="3" goto :PUSH_TAG

echo.
echo [2/4] 编译 Windows 安装包 (StudyHub_%CUR_VER%_x64-setup.exe)...
call npm run tauri:build
if errorlevel 1 exit /b 1

if not exist "release-out\windows" mkdir "release-out\windows"
set SETUP_EXE=release-out\windows\StudyHub_%CUR_VER%_x64-setup.exe
if exist "src-tauri\target\release\bundle\nsis\StudyHub_%CUR_VER%_x64-setup.exe" (
    copy /Y "src-tauri\target\release\bundle\nsis\StudyHub_%CUR_VER%_x64-setup.exe" "%SETUP_EXE%" >nul
)

echo.
echo [3/4] 自动上传 Windows 安装包与 manifest.json 到 Gitee Release (latest)...
node scripts/upload-gitee-release.mjs --repo ZaneGitHome/study-hub --tag latest --title "StudyHub v%CUR_VER% (Win/Mac/Linux)" --body "%RELEASE_NOTES%" --files "release-packs/manifest.json" "%SETUP_EXE%"
if errorlevel 1 (
    echo [ERROR] 上传 Gitee 失败，请检查 .gitee-token.local 或网络连接！
    pause
    exit /b 1
)

if "%PUB_MODE%"=="2" goto :DONE

:PUSH_TAG
echo.
echo [4/4] 提交版本并推送 Tag v%CUR_VER% (触发云端并行编译 Windows / macOS / Linux 并回传 Gitee)...
git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml
git diff --cached --quiet
if errorlevel 1 (
    git commit -m "release: v%CUR_VER%"
)
git push origin master
git tag -f "v%CUR_VER%"
git push -f origin "v%CUR_VER%"

REM 如果配置了名为 github 的远程仓库，同时推送以触发 GitHub Actions 三平台云端自动编译并回传 Gitee
git remote get-url github >nul 2>&1
if not errorlevel 1 (
    echo [CI] 检测到 github 远程，正在推送代码与 Tag v%CUR_VER% 触发三端云端构建...
    git push github master
    git push -f github "v%CUR_VER%"
) else (
    echo [提示] 未检测到 github 远程。如需云端全自动生成 macOS (.dmg) 与 Linux (.AppImage) 并回传 Gitee，
    echo        可执行一次: git remote add github https://github.com/你的用户名/study-hub.git
    echo        并在 GitHub 仓库 Secrets 中添加 GITEE_TOKEN。
)

:DONE
echo.
echo ============================================================
echo   发布完成！StudyHub 客户端打开后将自动检测到 v%CUR_VER% 更新。
echo ============================================================
pause
