import fs from 'node:fs'
import path from 'node:path'
import readline from 'node:readline/promises'
import { stdin as input, stdout as output } from 'node:process'
import { execSync, spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')
const CURL_BIN = process.platform === 'win32' ? 'curl.exe' : 'curl'
const GITHUB_REPO = '13971687337/study-hub'
const GITEE_REPO = 'ZaneGitHome/study-hub-releases'

function curlDownload(url, destPath) {
  for (let attempt = 1; attempt <= 3; attempt++) {
    console.log(`  [下载 ${attempt}/3] ${path.basename(destPath)} ...`)
    const res = spawnSync(
      CURL_BIN,
      ['-fL', '--connect-timeout', '20', '--max-time', '600', '--retry', '2', '-o', destPath, url],
      { stdio: 'inherit' },
    )
    if (res.status === 0 && fs.existsSync(destPath) && fs.statSync(destPath).size > 0) {
      return
    }
    console.warn(`  [WARN] 下载尝试 ${attempt}/3 失败，准备重试...`)
  }
  throw new Error(`下载失败: ${url}`)
}

function fetchGitHubRelease(tag) {
  const apiUrl = `https://api.github.com/repos/${GITHUB_REPO}/releases/tags/${encodeURIComponent(tag)}`
  const res = spawnSync(
    CURL_BIN,
    ['-sSfL', '--connect-timeout', '20', '--max-time', '60', '-H', 'User-Agent: StudyHub-Sync', apiUrl],
    { encoding: 'utf8', maxBuffer: 10 * 1024 * 1024 },
  )
  if (res.status !== 0) {
    throw new Error(`获取 GitHub Release (${tag}) 失败: ${res.stderr || res.stdout}`)
  }
  return JSON.parse(res.stdout)
}

async function main() {
  const pkgVer = JSON.parse(fs.readFileSync(path.join(HUB_ROOT, 'package.json'), 'utf8')).version
  let targetVer = (process.argv[2] || '').trim()

  if (!targetVer) {
    const rl = readline.createInterface({ input, output })
    try {
      console.log('============================================================')
      console.log('  StudyHub · 从 GitHub Release 同步全平台包到 Gitee Release')
      console.log(`  来源: https://github.com/${GITHUB_REPO}/releases`)
      console.log(`  目标: https://gitee.com/${GITEE_REPO}/releases (latest)`)
      console.log('============================================================\n')
      const ans = (await rl.question(`请输入要同步的版本号 (直接回车默认 ${pkgVer}): `)).trim()
      targetVer = ans || pkgVer
    } finally {
      rl.close()
    }
  }

  const tag = targetVer.startsWith('v') ? targetVer : `v${targetVer}`
  const ver = tag.replace(/^v/, '')
  const syncDir = path.join(HUB_ROOT, 'release-out', `synced-${tag}`)
  fs.mkdirSync(syncDir, { recursive: true })

  console.log(`\n[1/3] 正在读取 GitHub Release ${tag} 资产列表...`)
  const release = fetchGitHubRelease(tag)
  const assets = Array.isArray(release.assets) ? release.assets : []
  if (assets.length === 0) {
    throw new Error(`GitHub Release ${tag} 中没有找到任何附件！`)
  }

  const filesToUpload = []
  const localWinExe = path.join(HUB_ROOT, 'release-out', 'windows', `StudyHub_${ver}_x64-setup.exe`)
  const hasLocalFullWinExe = fs.existsSync(localWinExe) && fs.statSync(localWinExe).size > 20 * 1024 * 1024

  console.log(`\n[2/3] 正在下载 macOS / Linux / Windows 安装包到 ${syncDir} ...`)
  for (const asset of assets) {
    const name = asset.name
    if (name === 'manifest.json') continue
    // If local Windows installer with full bundled courses exists (>20MB), prefer it over the slim CI shell
    if (hasLocalFullWinExe && name.endsWith('_x64-setup.exe')) {
      console.log(`  [保留本机完整版] 检测到本机内置课程版 Windows 安装包 (${(fs.statSync(localWinExe).size / 1024 / 1024).toFixed(2)} MB)，将优先上传本机版`)
      filesToUpload.push(localWinExe)
      continue
    }
    const dest = path.join(syncDir, name)
    if (fs.existsSync(dest) && fs.statSync(dest).size === asset.size) {
      console.log(`  [已缓存] ${name} (${(asset.size / 1024 / 1024).toFixed(2)} MB)`)
    } else {
      curlDownload(asset.browser_download_url, dest)
    }
    filesToUpload.push(dest)
  }

  // Ensure manifest.json is included (prefer fresh local release-packs/manifest.json if present)
  const localManifest = path.join(HUB_ROOT, 'release-packs', 'manifest.json')
  if (fs.existsSync(localManifest)) {
    filesToUpload.unshift(localManifest)
  } else {
    const remoteManifest = assets.find((a) => a.name === 'manifest.json')
    if (remoteManifest) {
      const dest = path.join(syncDir, 'manifest.json')
      curlDownload(remoteManifest.browser_download_url, dest)
      filesToUpload.unshift(dest)
    }
  }

  console.log(`\n[3/3] 正在通过国内网络高速上传 ${filesToUpload.length} 个文件到 Gitee Release (latest)...`)
  const quotedFiles = filesToUpload.map((f) => `"${f}"`).join(' ')
  execSync(
    `node scripts/upload-gitee-release.mjs --repo ${GITEE_REPO} --tag latest --title "StudyHub v${ver} (Windows / macOS / Linux)" --body "全平台安装包（Windows / macOS Apple芯片 & Intel / Linux）" --files ${quotedFiles}`,
    { cwd: HUB_ROOT, stdio: 'inherit' },
  )

  console.log('\n============================================================')
  console.log(`  全部同步成功！请查看: https://gitee.com/${GITEE_REPO}/releases/tag/latest`)
  console.log('============================================================')
}

main().catch((err) => {
  console.error('\n[ERROR]', err.message || err)
  process.exit(1)
})
