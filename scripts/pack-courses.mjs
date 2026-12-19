import fs from 'node:fs'
import path from 'node:path'
import { execSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')
const BUNDLED_DIR = path.join(HUB_ROOT, 'bundled-courses')
const RELEASE_PACKS = path.join(HUB_ROOT, 'release-packs')

fs.mkdirSync(RELEASE_PACKS, { recursive: true })

const pkg = JSON.parse(fs.readFileSync(path.join(HUB_ROOT, 'package.json'), 'utf8'))
const GITEE_BASE = process.env.GITEE_RELEASE_BASE || 'https://gitee.com/ZaneGitHome/study-hub/releases/download/latest'

const manifest = {
  app: {
    version: pkg.version,
    notes: process.env.RELEASE_NOTES || `小小学习乐园桌面底座 v${pkg.version}（支持 Windows / macOS / Linux 自动更新）`,
    windowsUrl: `${GITEE_BASE}/StudyHub_${pkg.version}_x64-setup.exe`,
    macosUrl: `${GITEE_BASE}/StudyHub_${pkg.version}_aarch64.dmg`,
    macosIntelUrl: `${GITEE_BASE}/StudyHub_${pkg.version}_x64.dmg`,
    linuxUrl: `${GITEE_BASE}/StudyHub_${pkg.version}_amd64.AppImage`,
  },
  courseManifestUrls: [
    'https://gitee.com/ZaneGitHome/physics/releases/download/latest/course-manifest.json',
    'https://gitee.com/ZaneGitHome/english/releases/download/latest/course-manifest.json',
  ],
  courses: [],
}

for (const name of fs.readdirSync(BUNDLED_DIR)) {
  const dir = path.join(BUNDLED_DIR, name)
  const metaPath = path.join(dir, 'course.json')
  if (!fs.existsSync(metaPath)) continue
  const meta = JSON.parse(fs.readFileSync(metaPath, 'utf8'))
  const zipName = `${meta.id}-v${meta.version}.zip`
  const zipPath = path.join(RELEASE_PACKS, zipName)
  if (fs.existsSync(zipPath)) fs.rmSync(zipPath)

  console.log(`Packing course update zip: ${zipName} ...`)
  if (process.platform === 'win32') {
    execSync(
      `powershell -NoProfile -Command "Compress-Archive -Path '${dir}\\*' -DestinationPath '${zipPath}' -Force"`,
      { stdio: 'inherit' },
    )
  } else {
    execSync(`cd "${dir}" && zip -rq "${zipPath}" .`, { stdio: 'inherit' })
  }

  manifest.courses.push({
    id: meta.id,
    name: meta.name,
    subject: meta.subject,
    version: meta.version,
    description: meta.description,
    downloadUrl: `${GITEE_BASE}/${zipName}`,
    changelog: `最新 ${meta.subject} 课程包 v${meta.version}`,
  })
}

const manifestPath = path.join(RELEASE_PACKS, 'manifest.json')
fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2), 'utf8')
console.log('Generated Gitee manifest ->', manifestPath)
