import fs from 'node:fs'
import path from 'node:path'
import { execSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')
const STUDY_ROOT = path.resolve(HUB_ROOT, '..')
const BUNDLED_DIR = path.join(HUB_ROOT, 'bundled-courses')

const PHYSICS_DIR = path.join(STUDY_ROOT, 'physics')
const ENGLISH_DIR = path.join(STUDY_ROOT, 'English')

function cleanAndMkdir(dir) {
  if (fs.existsSync(dir)) fs.rmSync(dir, { recursive: true, force: true })
  fs.mkdirSync(dir, { recursive: true })
}

function copyRecursive(src, dest, excludeNames = new Set()) {
  if (!fs.existsSync(src)) return
  const stat = fs.statSync(src)
  if (stat.isDirectory()) {
    fs.mkdirSync(dest, { recursive: true })
    for (const item of fs.readdirSync(src)) {
      if (excludeNames.has(item)) continue
      copyRecursive(path.join(src, item), path.join(dest, item), excludeNames)
    }
  } else {
    fs.mkdirSync(path.dirname(dest), { recursive: true })
    fs.copyFileSync(src, dest)
  }
}

console.log('=== [1/2] Syncing Physics (小小的物理世界) ===')
if (fs.existsSync(PHYSICS_DIR)) {
  console.log('Building physics dist/ ...')
  execSync('npm run build', { cwd: PHYSICS_DIR, stdio: 'inherit' })
  const physicsTarget = path.join(BUNDLED_DIR, 'physics')
  cleanAndMkdir(physicsTarget)
  copyRecursive(path.join(PHYSICS_DIR, 'dist'), physicsTarget)
  fs.writeFileSync(
    path.join(physicsTarget, 'course.json'),
    JSON.stringify(
      {
        id: 'physics',
        name: '小小的物理世界',
        subject: '物理',
        grade: '八上 · 八下 · 九年级全册',
        version: '1.0.0',
        description: '武汉初中物理全 22 章交互实验室 + 5 幕名师微课 + 257 条真人语音 + 305 道分层真题与压轴附加题',
        icon: '⚡',
        accentColor: 'linear-gradient(90deg, #0d9488, #0284c7)',
        entry: 'index.html',
        backend: { type: 'none' },
      },
      null,
      2,
    ),
    'utf8',
  )
  console.log('Physics synced ->', physicsTarget)
} else {
  console.warn('[WARN] Physics directory not found:', PHYSICS_DIR)
}

console.log('=== [2/2] Syncing English (星航英语) ===')
if (fs.existsSync(ENGLISH_DIR)) {
  const englishTarget = path.join(BUNDLED_DIR, 'english')
  cleanAndMkdir(englishTarget)
  const exclude = new Set([
    'dist',
    'data',
    'scripts',
    'release-course',
    'package-release.bat',
    'publish-update.bat',
    'start-mac.command',
    'start-windows.bat',
    'course-meta.json',
    '.git',
    '.gitignore',
    '.gitattributes',
    '.gitee-token.local',
    'node_modules',
  ])
  copyRecursive(ENGLISH_DIR, englishTarget, exclude)
  fs.writeFileSync(
    path.join(englishTarget, 'course.json'),
    JSON.stringify(
      {
        id: 'english',
        name: '星航英语 · Junior English Quest',
        subject: '英语',
        grade: '武汉八年级上下册',
        version: '4.0.0',
        description: '今日 3 步通关主线 + 音节拼读 + 双角色听力跟读 + 武汉方框选词/首字母模考 + SQLite 学情数据后台',
        icon: '🚀',
        accentColor: 'linear-gradient(90deg, #6366f1, #8b5cf6)',
        entry: 'index.html',
        backend: { type: 'node', entry: 'server.js' },
      },
      null,
      2,
    ),
    'utf8',
  )
  console.log('English synced ->', englishTarget)
} else {
  console.warn('[WARN] English directory not found:', ENGLISH_DIR)
}

console.log('All courses synced successfully!')
