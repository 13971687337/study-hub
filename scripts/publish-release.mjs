import fs from 'node:fs'
import path from 'node:path'
import readline from 'node:readline/promises'
import { stdin as input, stdout as output } from 'node:process'
import { execSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')

function run(cmd, extraEnv = {}) {
  execSync(cmd, {
    cwd: HUB_ROOT,
    stdio: 'inherit',
    env: { ...process.env, ...extraEnv },
  })
}

function hasRemote(name) {
  try {
    execSync(`git remote get-url ${name}`, { cwd: HUB_ROOT, stdio: 'ignore' })
    return true
  } catch {
    return false
  }
}

async function main() {
  const rl = readline.createInterface({ input, output })
  try {
    console.log('============================================================')
    console.log('  StudyHub (小小学习乐园) 一键构建并发布 Gitee 自动更新包')
    console.log('  源码仓库: https://gitee.com/ZaneGitHome/study-hub (保持私有)')
    console.log('  分发仓库: https://gitee.com/ZaneGitHome/study-hub-releases (公开仅存安装包)')
    console.log('============================================================\n')

    const pkgPath = path.join(HUB_ROOT, 'package.json')
    let curVer = JSON.parse(fs.readFileSync(pkgPath, 'utf8')).version
    console.log(`当前底座版本号: v${curVer}`)

    const newVer = (await rl.question(`请输入新版本号 (例如 1.0.1，直接回车保持 ${curVer}): `)).trim()
    if (newVer) {
      run(`node scripts/bump-version.mjs "${newVer}"`)
      curVer = newVer
    }

    const inputNotes = (await rl.question('请输入更新说明 (直接回车使用默认说明): ')).trim()
    const releaseNotes = inputNotes || `小小学习乐园 v${curVer}（支持 Windows / macOS / Linux 自动更新）`

    console.log('\n请选择发布模式:')
    console.log(`  [1] 全平台自动发布 (推荐): 本机编译上传 Windows 版 + 推送 Tag v${curVer} 触发云端编译上传 Win/Mac/Linux 三端`)
    console.log('  [2] 仅本机快速发布 Windows 版并上传到 Gitee Release (latest)')
    console.log(`  [3] 仅推送 Tag v${curVer} 交由 GitHub 云端全自动构建并上传 Win/Mac/Linux 三端`)
    const pubMode = ((await rl.question('请输入数字 (默认 1): ')).trim() || '1')

    console.log('\n[1/4] 同步物理与英语课程并生成最新 manifest.json...')
    run('npm run sync-courses')
    run('npm run pack-courses', { RELEASE_NOTES: releaseNotes })

    if (pubMode !== '3') {
      console.log(`\n[2/4] 编译 Windows 安装包 (StudyHub_${curVer}_x64-setup.exe)...`)
      run('npm run tauri:build')

      const outWinDir = path.join(HUB_ROOT, 'release-out', 'windows')
      fs.mkdirSync(outWinDir, { recursive: true })
      const builtExe = path.join(HUB_ROOT, 'src-tauri', 'target', 'release', 'bundle', 'nsis', `StudyHub_${curVer}_x64-setup.exe`)
      const destExe = path.join(outWinDir, `StudyHub_${curVer}_x64-setup.exe`)
      if (fs.existsSync(builtExe)) {
        fs.copyFileSync(builtExe, destExe)
      }

      console.log('\n[3/4] 自动上传 Windows 安装包与 manifest.json 到公开分发仓 study-hub-releases (latest)...')
      run(
        `node scripts/upload-gitee-release.mjs --repo ZaneGitHome/study-hub-releases --tag latest --title "StudyHub v${curVer} (Win/Mac/Linux)" --body "${releaseNotes.replace(/"/g, '\\"')}" --files "release-packs/manifest.json" "${destExe}"`,
      )
    }

    if (pubMode !== '2') {
      console.log(`\n[4/4] 提交版本并推送 Tag v${curVer} (触发云端并行编译 Windows / macOS / Linux 并回传 Gitee)...`)
      run('git add package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml')
      try {
        execSync('git diff --cached --quiet', { cwd: HUB_ROOT })
      } catch {
        run(`git commit -m "release: v${curVer}"`)
      }
      run('git push origin master')
      run(`git tag -f "v${curVer}"`)
      run(`git push -f origin "v${curVer}"`)

      if (hasRemote('github')) {
        console.log(`\n[CI] 检测到 github 远程，正在推送代码与 Tag v${curVer} 触发三端云端构建...`)
        run('git push github master')
        run(`git push -f github "v${curVer}"`)
        console.log('[CI] 已触发 GitHub Actions！可在 https://github.com/13971687337/study-hub/actions 查看构建进度。')
      } else {
        console.log('[提示] 未检测到 github 远程，跳过云端三端触发。')
      }
    }

    console.log('\n============================================================')
    console.log(`  发布完成！StudyHub 客户端打开后将自动检测到 v${curVer} 更新。`)
    console.log('============================================================')
  } finally {
    rl.close()
  }
}

main().catch((err) => {
  console.error('\n[ERROR] 发布失败：', err.message || err)
  process.exit(1)
})
