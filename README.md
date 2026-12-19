# StudyHub（小小学习乐园）· 项目交接与开发运维手册

> **给下一次在 `F:\study\study-hub` 打开本项目的开发者 / AI 助手**：  
> 本文档是一份完整的**无缝交接资料**。你只需阅读本文件（以及同目录的 [HOW_TO_ADD_COURSE.md](./HOW_TO_ADD_COURSE.md)），即可立刻掌握本项目的架构、已实现能力、关键约定、已验证产物与后续待办方向，无需翻查历史对话。

---

## 一、项目定位与目录拓扑

**StudyHub（窗口显示名：小小学习乐园 · 武汉初中全科互动学习平台）** 是一个基于 **Rust + Tauri v2** 的轻量级多学科桌面学习底座，专为中国初中生（尤其是湖北武汉学子）打造，采用 **「1 个统一底座 + 多学科动态课程包」** 架构。

```text
F:\study\
├── physics\                 # 物理独立源码仓库（Vue 3 + Vite + TS，全 22 章、257 条 MP3、305 题，已配 base: './'）
├── English\                 # 英语独立源码仓库（星航英语 v4.0，零依赖 Node.js 22.5+ server.js + SQLite db.js）
└── study-hub\               # 【本项目】Rust + Tauri v2 全科统一桌面底座
    ├── README.md            # 本交接与总览文档
    ├── HOW_TO_ADD_COURSE.md # 新增学科、单科热更新、底座升级与 Gitee 发布专项手册
    ├── package.json         # npm 脚本与 @tauri-apps/cli v2 依赖
    ├── build-all.bat        # Windows 一键全流程批处理（同步课程 → 打更新 zip → 编 StudyHub.exe）
    ├── build-mac-linux.sh   # macOS (.dmg) / Linux (.AppImage/.deb) 本机打包脚本
    ├── .github\workflows\build-release.yml # GitHub Actions 三平台云端自动打包（Win/Mac/Linux）
    ├── ui\
    │   └── index.html       # 启动大厅 UI + 课程内嵌视口 + Gitee 自动更新弹窗（零框架单文件）
    ├── scripts\
    │   ├── sync-courses.mjs # 从 ../physics 与 ../English 自动构建并同步到 bundled-courses/
    │   └── pack-courses.mjs # 将 bundled-courses/ 各学科打成独立 .zip 并生成 release-packs/manifest.json
    ├── src-tauri\
    │   ├── Cargo.toml       # Rust 依赖：tauri 2, tauri-plugin-dialog 2, tiny_http, mime_guess, zip, reqwest(rustls), open
    │   ├── tauri.conf.json  # productName="StudyHub", NSIS SimpChinese, resources="../bundled-courses/**/*"
    │   ├── capabilities\default.json # dialog:allow-open 等权限配置
    │   ├── icons\           # icon.png / icon.ico
    │   └── src\
    │       ├── main.rs      # Windows release 隐藏黑框入口
    │       └── lib.rs       # 核心 Rust 后端引擎（~460 行）
    ├── bundled-courses\     # 由 sync-courses.mjs 生成的内置学科包（physics/ 与 english/）
    ├── release-packs\       # 各学科独立更新包（physics-v1.0.0.zip、english-v4.0.0.zip、manifest.json）
    └── release-out\windows\ # 最新编译产物（StudyHub_1.0.0_x64-setup.exe、StudyHub-portable.exe）
```

---

## 二、当前已验证状态与本机环境（截至 2026-12-19）

- **已验证本机工具链**：Windows 64-bit、`rustc 1.98.1`、`cargo 1.98.1`、`Node.js v24.12.0`、`@tauri-apps/cli ^2.5.0`。
- **最新构建状态**：`npm run sync-courses` + `npm run pack-courses` + `npm run tauri:build` **全部 0 报错通过**。
- **已产出的可用成品**：
  - `release-out\windows\StudyHub_1.0.0_x64-setup.exe`（**82.65 MB**，简体中文 NSIS 安装向导，内置物理+英语离线完整版）
  - `release-out\windows\StudyHub-portable.exe`（**12.27 MB**，便携底座）
  - `release-packs\physics-v1.0.0.zip`（**79.95 MB**）
  - `release-packs\english-v4.0.0.zip`（**1.55 MB**）
  - `release-packs\manifest.json`（Gitee 自动更新清单模板）

---

## 三、核心架构与已实现能力（`src-tauri/src/lib.rs`）

### 1. 三级课程发现机制（热更新自动覆盖内置版）
启动与刷新时按以下优先级扫描 `<dir>/<id>/course.json`（后者同名 `id` 自动覆盖前者）：
1. **内置目录**（`builtin`）：打包进安装包的 `bundled-courses/`；
2. **便携目录**（`portable`）：与 `.exe` 同级的 `./courses/`；
3. **外部用户目录**（`external`，最高优先级）：`%APPDATA%\com.wuhan.studyhub\courses\`（Windows）/ `~/Library/Application Support/com.wuhan.studyhub/courses/`（macOS）/ `~/.local/share/com.wuhan.studyhub/courses/`（Linux）。通过 `.zip` 导入或 Gitee 在线下载的课程均安装于此。

### 2. 本地 HTTP 206 流式服务（纯前端学科）
- `start_static_server` 在 `127.0.0.1` 随机空闲端口启动 `tiny_http` 服务，路由为 `/courses/<id>/<path>`；
- **原生支持 `Accept-Ranges: bytes` 与 `HTTP 206 Partial Content`**，保障物理 257 条 MP3 语音与英语听力在 Win/Mac/Linux 下流畅播放与拖动；
- 具备路径穿越防护与 SPA `index.html` 回退。

### 3. Node.js 后台学科全自动托管（以 `English` 为例）
- 若 `course.json` 声明 `"backend": { "type": "node", "entry": "server.js" }`：
  - Rust 自动分配空闲端口，通过 `PORT=<port>` 环境变量**静默拉起 `node server.js`**（Windows 下设置 `CREATE_NO_WINDOW`，无黑框）；
  - 等待端口就绪（最长 3.5 秒）后返回 `http://127.0.0.1:<port>/`；
  - **优雅降级**：若目标电脑未安装 Node.js 22.5+，自动回退到静态前端模式并弹出温和提示，绝不崩溃；
  - **进程清理**：`RunEvent::Exit` 时自动 `kill` 所有托管子进程；
  - **数据零丢失**：热更新 `.zip` 时自动备份并还原原有 `data/` 目录（保护 `English` 的 SQLite 学情数据库）。

### 4. 已暴露的 10 个 Tauri IPC 命令（供 `ui/index.html` 调用）
| 命令名 | 作用 |
| :--- | :--- |
| `list_courses` | 扫描并返回已合并排序的全部学科列表（`physics` → `english` → `chemistry` → 其余） |
| `launch_course(courseId)` | 启动指定学科（纯静态或自动拉起 Node 后台），返回 `{ url, mode, notice }` |
| `import_course_zip(zipPath)` | 校验并解压本地 `.zip` 课程包至外部目录（自动保留 `data/`） |
| `get_hub_config` / `save_hub_config` | 读写 `hub-config.json`（保存用户配置的 Gitee `manifest.json` 链接） |
| `get_external_courses_dir` / `open_external_courses_dir` | 获取/用系统文件管理器打开外部课程包目录 |
| `open_external_url(url)` | 用系统默认浏览器打开当前课程或新版安装包下载链接 |
| `check_gitee_updates(manifestUrl)` | 拉取 Gitee `manifest.json`，对比底座与各学科版本（标记 `new` / `update` / `latest`） |
| `install_remote_course(downloadUrl)` | 从 Gitee 下载课程 `.zip` 并原子解压热安装/热更新 |

---

## 四、必须严格遵守的设计与工程约定（用户明确偏好）

1. **命名规范**：
   - 生成的程序与安装包文件名**必须使用英文 `StudyHub`**（`StudyHub_1.0.0_x64-setup.exe` / `StudyHub-portable.exe` / `StudyHub_1.0.0_aarch64.dmg` / `StudyHub_1.0.0_amd64.AppImage`），不要使用中文文件名；
   - 软件窗口标题与界面内部面向学生，使用温暖中文「小小学习乐园」。
2. **UI 视觉风格规范**：
   - 保持与 `F:\study\physics` 完全一致的**柔和护眼青白视觉体系**（`#f1f8fa` 柔雾底色 + 毛玻璃白顶栏 + 青蓝渐变 `#0f766e → #0284c7` 横幅 + 小江老师欢迎气泡 + 渐变头卡）；
   - **禁止使用黑色大按钮**，全部使用柔和渐变胶囊与浅色描边按钮，所有导航胶囊必须加 `white-space: nowrap` 防止窄屏竖排折行。
3. **跨平台打包原则**：
   - `tauri.conf.json` 中 `bundle.targets` 使用 `["nsis", "dmg", "appimage", "deb"]`（Windows 端使用支持简体中文的 NSIS `.exe`，避开 WiX `.msi` 的 1252 编码坑）；
   - Windows 本机双击 `build-all.bat` 产出 Windows 包；macOS/Linux 包通过 `.github/workflows/build-release.yml`（推送 tag `v*`）或本机 `./build-mac-linux.sh` 产出。
4. **学科前端路径规范**：
   - 任何新接入的纯前端项目必须使用相对资源路径（如 `physics` 已在 `vite.config.ts` 中配置 `base: './'`，音频请求使用 `./audio/...`）。
5. **Windows `.bat` 批处理规范（严防乱码与截断铁律）**：
   - **禁止在 `.bat` 文件中直接编写中文字符或复杂 `if (...)` / `for (...)` 逻辑**；
   - `.bat` 必须保持**纯 ASCII 英文启动器**（仅保留 `@echo off`、`chcp 65001 >nul`、`cd /d "%~dp0"`、`node scripts/xxx.mjs`、`pause` 约 5 行），且**必须使用 Windows `CRLF (\r\n)` 换行**（已在 `.gitattributes` 中锁定 `*.bat text eol=crlf`）；
   - 所有中文提示、交互菜单、文件操作与网络请求统一放进 Node.js `.mjs` 脚本实现。

---

## 五、常用开发与发布命令速查

```powershell
# 1. 开发模式启动（实时调试 ui/index.html 与 Rust）
npm run tauri:dev

# 2. 仅同步物理与英语最新内容 + 生成 Gitee 单科更新 .zip 与 manifest.json（免重编 .exe）
npm run sync-courses
npm run pack-courses

# 3. Windows 一键全流程（同步 + 打包 zip + 编译 StudyHub_x.x.x_x64-setup.exe）
.\build-all.bat
```

详细的新增学科（如化学）、单科更新、底座升级与 Gitee Releases 自动更新步骤，请直接查阅 👉 **[HOW_TO_ADD_COURSE.md](./HOW_TO_ADD_COURSE.md)**。

---

## 六、下一次会话可直接推进的建议清单

1. **实机体验验收**：在 Windows 上安装运行 `release-out\windows\StudyHub_1.0.0_x64-setup.exe`，实测进入「小小的物理世界」（含 257 条 MP3 语音）与「星航英语」（验证 Node SQLite 后台自动启动与学情保存）。
2. **配置真实 Gitee 仓库**：创建开源 Gitee 仓库后，将 `scripts/pack-courses.mjs` 中的默认 `GITEE_RELEASE_BASE` 替换为真实仓库地址，并上传首个 `latest` Release 实测在线自动更新。
3. **品牌图标精细化**：目前 `src-tauri/icons/icon.png` / `icon.ico` 为渐变占位图标，后续可替换为定制「小小学习乐园」高清矢量图标并生成 `icon.icns`（macOS 专用）。
4. **接入下一门新学科（如 `F:\study\chemistry` 化学）**：按 [HOW_TO_ADD_COURSE.md](./HOW_TO_ADD_COURSE.md) 规范接入并测试 `.zip` 热插拔导入。
