import fs from 'node:fs'
import path from 'node:path'
import { execSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')

function run(cmd) {
  execSync(cmd, { cwd: HUB_ROOT, stdio: 'inherit' })
}

function main() {
  console.log('============================================================')
  console.log('  小小学习乐园 (StudyHub) · 一键多学科构建与打包脚本')
  console.log('============================================================')

  console.log('\n[1/4] 检查本机 Node / Rust 环境...')
  try {
    execSync('node -v', { stdio: 'ignore' })
  } catch {
    throw new Error('未找到 Node.js，请先安装 Node 22+')
  }
  try {
    execSync('cargo --version', { stdio: 'ignore' })
  } catch {
    throw new Error('未找到 Rust Cargo，请先安装 Rust')
  }

  if (!fs.existsSync(path.join(HUB_ROOT, 'node_modules'))) {
    console.log('首次运行，正在安装 Tauri CLI 依赖...')
    run('npm install')
  }

  console.log('\n[2/4] 同步物理 (physics) 与英语 (English) 最新课程包...')
  run('npm run sync-courses')

  console.log('\n[3/4] 生成各学科独立更新包 (.zip) 与 Gitee manifest.json...')
  run('npm run pack-courses')

  console.log('\n[4/4] 编译 Windows 原生桌面安装包 (.exe)...')
  run('npm run tauri:build')

  const outWin = path.join(HUB_ROOT, 'release-out', 'windows')
  fs.mkdirSync(outWin, { recursive: true })
  for (const f of fs.readdirSync(outWin)) {
    if (f.endsWith('.exe')) fs.rmSync(path.join(outWin, f), { force: true })
  }

  const nsisDir = path.join(HUB_ROOT, 'src-tauri', 'target', 'release', 'bundle', 'nsis')
  if (fs.existsSync(nsisDir)) {
    for (const f of fs.readdirSync(nsisDir)) {
      if (f.endsWith('.exe')) {
        fs.copyFileSync(path.join(nsisDir, f), path.join(outWin, f))
      }
    }
  }
  const portableSrc = path.join(HUB_ROOT, 'src-tauri', 'target', 'release', 'study-hub.exe')
  if (fs.existsSync(portableSrc)) {
    fs.copyFileSync(portableSrc, path.join(outWin, 'StudyHub-portable.exe'))
  }

  console.log('\n============================================================')
  console.log('  Windows 版本与课程更新包已全部生成！')
  console.log(`  - Windows 安装包目录: ${outWin}`)
  console.log(`  - 学科独立更新包目录: ${path.join(HUB_ROOT, 'release-packs')}`)
  console.log('  - 如需自动上传并同步构建 Mac/Linux 三端，请运行 publish-release.bat')
  console.log('============================================================')
}

try {
  main()
} catch (err) {
  console.error('\n[ERROR]', err.message || err)
  process.exit(1)
}
