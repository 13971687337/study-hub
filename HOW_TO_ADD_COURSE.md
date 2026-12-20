# 如何新增一门新学科 / 新项目接入指南（StudyHub）

本文档说明如何将未来新开发的学科项目（例如 `f:\study\chemistry` 化学、`f:\study\math` 数学、`f:\study\biology` 生物等）接入 **StudyHub（小小学习乐园）** 桌面底座。

你有 **两种接入方式**：
- **方式 1（推荐·免重编软件）**：打成标准 `.zip` 课程包，在已安装的 `StudyHub` 中一键导入，或上传到 Gitee Releases 在线热更新；
- **方式 2（内置进安装包）**：在 `scripts/sync-courses.mjs` 中加一段同步代码，运行 `build-all.bat` 即可把新学科一起打进 `StudyHub_x.x.x_x64-setup.exe`。

---

## 一、核心规范：每个学科根目录放一个 `course.json`

无论哪种方式，新学科的发布目录根下**必须**有一个 `course.json`：

### 1. 纯前端静态项目模板（如 Vue / Vite / React / 纯 HTML）
```json
{
  "id": "chemistry",
  "name": "奇妙化学实验室",
  "subject": "化学",
  "grade": "九年级全册",
  "version": "1.0.0",
  "description": "武汉九年级化学交互实验、方程式配平与中考压轴推断题训练",
  "icon": "🧪",
  "accentColor": "linear-gradient(90deg, #10b981, #059669)",
  "entry": "index.html",
  "backend": {
    "type": "none"
  }
}
```

> **前端项目必做 1 处配置（非常关键）**：
> - 如果是 **Vite** 项目：在 `vite.config.ts` 中添加 `base: './'`，确保静态资源与音频路径使用相对路径（例如 `./audio/xxx.mp3` 而非 `/audio/xxx.mp3`），这样在 `/courses/<id>/` 子路径下 100% 正常加载。

### 2. 带 Node.js 后台的项目模板（参考 `f:\study\English`）
```json
{
  "id": "english",
  "name": "星航英语 · Junior English Quest",
  "subject": "英语",
  "grade": "武汉八年级上下册",
  "version": "4.0.0",
  "description": "今日 3 步通关主线 + 音节拼读 + 双角色听力跟读 + SQLite 学情数据后台",
  "icon": "🚀",
  "accentColor": "linear-gradient(90deg, #6366f1, #8b5cf6)",
  "entry": "index.html",
  "backend": {
    "type": "node",
    "entry": "server.js"
  }
}
```

> **后台项目必做 2 条约定**：
> 1. `server.js` 必须优先读取环境变量 `process.env.PORT` 监听端口（StudyHub 启动时会自动分配空闲端口传入 `PORT`）；
> 2. 所有用户学习记录/数据库文件统一存放在项目根目录的 **`data/`** 文件夹下——今后热更新 `.zip` 时，StudyHub 会**自动备份并保留原有 `data/`**，孩子历史记录零丢失！

### 字段说明表
| 字段 | 必填 | 说明 |
| :--- | :---: | :--- |
| `id` | 是 | 唯一英文标识（仅限字母、数字、`-`、`_`，如 `chemistry`、`math`） |
| `name` | 是 | 课程标题（显示在卡片顶部） |
| `subject` | 是 | 学科简称（如 `化学`、`数学`） |
| `grade` | 否 | 适用年级（如 `九年级全册`） |
| `version` | 是 | 语义化版本号（如 `1.0.0`；更新时递增如 `1.0.1`，Gitee 自动更新靠它判断新旧） |
| `description` | 是 | 卡片简介（1~2 句话） |
| `icon` | 否 | 学科 Emoji 图标（如 `🧪`、`📐`、`🧬`） |
| `accentColor` | 否 | 卡片顶部渐变色（CSS `linear-gradient(...)`） |
| `entry` | 否 | 默认入口页，默认为 `index.html` |
| `backend` | 否 | `{ "type": "none" }` 或 `{ "type": "node", "entry": "server.js" }` |

---

## 二、方式 1：免重编 `.exe`，热插拔新增/更新学科

1. 将新学科构建产物（如 `dist/` 内全部文件）与 `course.json` 放在同一文件夹，压缩为 **`chemistry-v1.0.0.zip`**；
2. 打开已安装的 **StudyHub**，任选以下 3 种方式之一生效：
   - **本机一键导入**：点击顶部 **`📦 导入/更新课程包`** → 选中 `chemistry-v1.0.0.zip` → 大厅立刻出现化学卡片；
   - **拷贝到目录**：点击顶部 **`📂 课程目录`**，直接把 `chemistry/` 文件夹放进去，点击 **`↻ 刷新学科`**；
   - **Gitee 在线分发**：将 `chemistry-v1.0.0.zip` 和更新后的 `manifest.json` 上传到 Gitee Releases，其他设备点 **`🔄 Gitee 自动更新`** 即可一键下载安装。

---

## 三、方式 2：将新学科加入 `build-all.bat` 内置打包

如果您希望以后每次双击 `build-all.bat` 时，自动把新学科（如 `f:\study\chemistry`）一起同步、生成更新 `.zip` 并打进 `StudyHub_x.x.x_x64-setup.exe`：

1. 打开 `f:\study\study-hub\scripts\sync-courses.mjs`；
2. 在文件末尾照着物理或英语的代码复制一段（仅需 ~20 行）：
   ```js
   const CHEM_DIR = path.join(STUDY_ROOT, 'chemistry')
   if (fs.existsSync(CHEM_DIR)) {
     execSync('npm run build', { cwd: CHEM_DIR, stdio: 'inherit' })
     const chemTarget = path.join(BUNDLED_DIR, 'chemistry')
     cleanAndMkdir(chemTarget)
     copyRecursive(path.join(CHEM_DIR, 'dist'), chemTarget)
     fs.writeFileSync(
       path.join(chemTarget, 'course.json'),
       JSON.stringify({
         id: 'chemistry',
         name: '奇妙化学实验室',
         subject: '化学',
         grade: '九年级全册',
         version: '1.0.0',
         description: '武汉九年级化学互动实验与中考真题闯关',
         icon: '🧪',
         accentColor: 'linear-gradient(90deg, #10b981, #059669)',
         entry: 'index.html',
         backend: { type: 'none' },
       }, null, 2),
       'utf8',
     )
   }
   ```
3. 双击运行 **`f:\study\study-hub\build-all.bat`** 即可自动完成：
   - 构建并同步所有学科到 `bundled-courses/`
   - 生成所有学科的独立更新包 `release-packs/<id>-v<version>.zip` 与 `manifest.json`
   - 编译输出最新英文命名安装包 `release-out/windows/StudyHub_1.0.0_x64-setup.exe` 与 `StudyHub-portable.exe`！

---

## 四、如何单独更新某一个学科课程（免重装软件）

例如只修改了物理的某章内容、或给英语新增了模考试卷，**完全不需要重新编译或重装 `StudyHub`**：

1. **修改该学科源码并递增版本号**：
   - 若通过 `sync-courses.mjs` 同步：打开 `f:\study\study-hub\scripts\sync-courses.mjs`，把对应学科的 `version` 从 `1.0.0` 递增为 `1.0.1`（或 `4.0.0` → `4.0.1`）；
   - 若手动打包独立学科：直接把该学科根目录 `course.json` 里的 `"version"` 递增。
2. **生成新版单科 `.zip` 更新包与 `manifest.json`**：
   ```powershell
   cd f:\study\study-hub
   npm run sync-courses
   npm run pack-courses
   ```
   产物在 `f:\study\study-hub\release-packs\` 下，例如：`physics-v1.0.1.zip` 与最新的 `manifest.json`。
3. **分发给孩子更新（二选一）**：
   - **离线手动更新**：把 `physics-v1.0.1.zip` 发给孩子 → 打开 StudyHub → 点顶部 **`📦 导入/更新课程包`** 选中该 `.zip` → 秒级完成热更新（孩子已有进度与英语 `data/` 数据库 100% 保留！）；
   - **Gitee 在线自动更新**：把 `physics-v1.0.1.zip` 和新 `manifest.json` 上传到 Gitee Releases → 孩子在 StudyHub 点 **`🔄 Gitee 自动更新 → 立即检查 → ⬆️ 一键更新`** 即可全自动下载替换！

---

## 五、如何更新 StudyHub 程序本体（`.exe` / `.dmg` / `.AppImage`）

只有当您修改了**桌面底座程序本身**（例如修改了 `ui/index.html` 启动大厅界面、或 `src-tauri/src/lib.rs` Rust 底层功能）时，才需要更新程序本体：

1. **同步递增 3 处程序版本号**（例如从 `1.0.0` 改为 `1.1.0`）：
   - `f:\study\study-hub\package.json` → `"version": "1.1.0"`
   - `f:\study\study-hub\src-tauri\tauri.conf.json` → `"version": "1.1.0"`
   - `f:\study\study-hub\src-tauri\Cargo.toml` → `version = "1.1.0"`
2. **重新编译产出三平台安装包**：
   - **Windows**：双击根目录 `build-all.bat` → 产出 `release-out/windows/StudyHub_1.1.0_x64-setup.exe` 与 `StudyHub-portable.exe`；
   - **macOS / Linux**：推送代码并打标签 `git tag v1.1.0 && git push --tags` 触发 `.github/workflows/build-release.yml` 云端自动构建，或在 Mac/Linux 本机运行 `./build-mac-linux.sh` 产出 `StudyHub_1.1.0_aarch64.dmg` 与 `StudyHub_1.1.0_amd64.AppImage`。
3. **发布新版安装包**：
   - 把新版安装包上传到 Gitee Releases（标签 `latest`），同时替换更新后的 `release-packs/manifest.json`（其中 `app.version` 已自动变为 `"1.1.0"`）；
   - 孩子打开旧版 StudyHub 点 **`🔄 Gitee 自动更新 → 立即检查`**，顶部会出现 **`🚀 发现桌面程序新版本 v1.1.0`** 与 **`前往下载`** 按钮，下载安装覆盖即可（已导入的外部课程包与学情数据全部保存在用户目录，升级安装绝不丢失！）。

---

## 六、Gitee Releases 自动更新发布速查清单

每次发布到 Gitee（建议统一使用一个固定 Release 标签 `latest`，或将 `manifest.json` 放在仓库主分支直链）只需核对 4 步：

1. **设置仓库直链前缀**（运行 `pack-courses` 前可指定环境变量，也可直接编辑 `release-packs/manifest.json`）：
   ```powershell
   $env:GITEE_RELEASE_BASE = "https://gitee.com/ZaneGitHome/study-hub-releases/releases/download/latest"
   npm run pack-courses
   ```
2. **上传附件到 Gitee Releases (`latest`)**：
   - 必传：`manifest.json`
   - 更新了哪门学科就传哪门的新包：如 `physics-v1.0.1.zip`、`english-v4.0.1.zip`、`chemistry-v1.0.0.zip`
   - 更新了程序本体才需上传：`StudyHub_1.1.0_x64-setup.exe`、`StudyHub_1.1.0_aarch64.dmg`、`StudyHub_1.1.0_amd64.AppImage`
3. **客户端首次配置（只需配一次，永久记住）**：
   - 打开 StudyHub → 点 **`🔄 Gitee 自动更新`** → 粘贴 `https://gitee.com/ZaneGitHome/study-hub-releases/releases/download/latest/manifest.json` → 点 **`立即检查`**；
4. **验证生效**：
   - 有新程序版本 → 顶部橙色提示卡片 + `前往下载`；
   - 有新学科（如化学） → 显示 `⬇️ 一键安装新学科`；
   - 有学科新版本（如物理 v1.0.1） → 显示 `⬆️ 一键更新`；
   - 已是最新 → 显示绿色 `已是最新`。
