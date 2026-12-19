import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')

function parseArgs(argv) {
  const opts = { repo: '', tag: 'latest', title: '', body: '', files: [], targetCommitish: 'master' }
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i]
    if (arg === '--repo') opts.repo = argv[++i] || ''
    else if (arg === '--tag') opts.tag = argv[++i] || 'latest'
    else if (arg === '--title') opts.title = argv[++i] || ''
    else if (arg === '--body') opts.body = argv[++i] || ''
    else if (arg === '--branch') opts.targetCommitish = argv[++i] || 'master'
    else if (arg === '--files') {
      while (i + 1 < argv.length && !argv[i + 1].startsWith('--')) {
        opts.files.push(argv[++i])
      }
    }
  }
  return opts
}

function loadToken() {
  if (process.env.GITEE_TOKEN && process.env.GITEE_TOKEN.trim()) {
    return process.env.GITEE_TOKEN.trim()
  }
  const candidates = [
    path.join(process.cwd(), '.gitee-token.local'),
    path.join(HUB_ROOT, '.gitee-token.local'),
  ]
  for (const p of candidates) {
    if (fs.existsSync(p)) {
      const token = fs.readFileSync(p, 'utf8').trim()
      if (token) return token
    }
  }
  return ''
}

async function apiJson(url, init = {}) {
  const res = await fetch(url, init)
  const text = await res.text()
  let data = null
  try {
    data = text ? JSON.parse(text) : null
  } catch {
    data = { raw: text }
  }
  return { ok: res.ok, status: res.status, data }
}

async function ensureRelease(owner, repo, tag, title, body, targetCommitish, token) {
  const getUrl = `https://gitee.com/api/v5/repos/${owner}/${repo}/releases/tags/${encodeURIComponent(tag)}?access_token=${encodeURIComponent(token)}`
  const existing = await apiJson(getUrl)
  if (existing.ok && existing.data?.id) {
    console.log(`[Gitee] Found existing release "${tag}" (id=${existing.data.id})`)
    if (title || body) {
      const patchUrl = `https://gitee.com/api/v5/repos/${owner}/${repo}/releases/${existing.data.id}`
      await apiJson(patchUrl, {
        method: 'PATCH',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({
          access_token: token,
          tag_name: tag,
          name: title || existing.data.name || tag,
          body: body || existing.data.body || '自动发布的最新版本',
        }),
      })
    }
    return existing.data
  }

  console.log(`[Gitee] Creating new release "${tag}" in ${owner}/${repo} ...`)
  const createUrl = `https://gitee.com/api/v5/repos/${owner}/${repo}/releases`
  const created = await apiJson(createUrl, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({
      access_token: token,
      tag_name: tag,
      name: title || `Release ${tag}`,
      body: body || '由自动发布脚本生成并上传',
      target_commitish: targetCommitish,
      prerelease: false,
    }),
  })
  if (!created.ok || !created.data?.id) {
    throw new Error(`创建 Gitee Release 失败 (${created.status}): ${JSON.stringify(created.data)}`)
  }
  return created.data
}

async function listAttachments(owner, repo, releaseId, token) {
  const url = `https://gitee.com/api/v5/repos/${owner}/${repo}/releases/${releaseId}/attach_files?access_token=${encodeURIComponent(token)}&per_page=100`
  const res = await apiJson(url)
  return res.ok && Array.isArray(res.data) ? res.data : []
}

async function deleteAttachment(owner, repo, releaseId, attachId, token) {
  const url = `https://gitee.com/api/v5/repos/${owner}/${repo}/releases/${releaseId}/attach_files/${attachId}?access_token=${encodeURIComponent(token)}`
  await fetch(url, { method: 'DELETE' })
}

async function uploadAttachment(owner, repo, releaseId, filePath, token) {
  const absPath = path.resolve(filePath)
  if (!fs.existsSync(absPath)) {
    throw new Error(`待上传文件不存在: ${absPath}`)
  }
  const fileName = path.basename(absPath)
  const stat = fs.statSync(absPath)
  const sizeMB = (stat.size / 1024 / 1024).toFixed(2)

  // Delete existing attachment with the same filename first
  const existing = await listAttachments(owner, repo, releaseId, token)
  for (const item of existing) {
    if (item.name === fileName && item.id) {
      console.log(`[Gitee] Replacing old attachment: ${fileName} (id=${item.id})`)
      await deleteAttachment(owner, repo, releaseId, item.id, token)
    }
  }

  console.log(`[Gitee] Uploading ${fileName} (${sizeMB} MB) -> ${owner}/${repo} ...`)
  const url = `https://gitee.com/api/v5/repos/${owner}/${repo}/releases/${releaseId}/attach_files`
  const curlBin = process.platform === 'win32' ? 'curl.exe' : 'curl'

  let lastErr = ''
  for (let attempt = 1; attempt <= 3; attempt++) {
    const res = spawnSync(
      curlBin,
      [
        '-sS',
        '-w',
        '\nHTTP_STATUS:%{http_code}',
        '--http1.1',
        '--connect-timeout',
        '30',
        '--max-time',
        '600',
        '-X',
        'POST',
        '-F',
        `access_token=${token}`,
        '-F',
        `file=@${absPath};filename=${fileName}`,
        url,
      ],
      { encoding: 'utf8', maxBuffer: 10 * 1024 * 1024 },
    )

    const out = (res.stdout || '').trim()
    const match = out.match(/HTTP_STATUS:(\d+)$/)
    const status = match ? Number(match[1]) : 0
    const body = match ? out.slice(0, match.index).trim() : out

    if (res.status === 0 && status >= 200 && status < 300) {
      console.log(`[Gitee] Uploaded OK: ${fileName}`)
      return
    }
    lastErr = `attempt ${attempt}/3 failed (exit=${res.status}, http=${status}): ${res.stderr || body}`
    console.warn(`[Gitee] ${lastErr}`)
    if (attempt < 3) {
      await new Promise((r) => setTimeout(r, 5000))
    }
  }
  throw new Error(`上传 ${fileName} 失败: ${lastErr}`)
}

async function main() {
  const opts = parseArgs(process.argv.slice(2))
  if (!opts.repo || !opts.repo.includes('/')) {
    console.error('用法: node upload-gitee-release.mjs --repo <owner/repo> --tag latest --title "标题" --files <file1> <file2> ...')
    process.exit(1)
  }
  const token = loadToken()
  if (!token) {
    console.error('[ERROR] 未找到 Gitee 私人令牌 (GITEE_TOKEN)。')
    console.error('请先在 Gitee 网页「设置 -> 私人令牌」生成勾选 projects 权限的令牌，然后：')
    console.error(`  1) 保存到 ${path.join(HUB_ROOT, '.gitee-token.local')}（三个仓库共用，已被 .gitignore 忽略）`)
    console.error('  2) 或设置环境变量 GITEE_TOKEN')
    process.exit(1)
  }

  const [owner, repo] = opts.repo.split('/')
  const release = await ensureRelease(owner, repo, opts.tag, opts.title, opts.body, opts.targetCommitish, token)

  for (const file of opts.files) {
    await uploadAttachment(owner, repo, release.id, file, token)
  }
  console.log(`\n[SUCCESS] 所有更新文件已成功上传到 https://gitee.com/${owner}/${repo}/releases/tag/${opts.tag}`)
}

main().catch((err) => {
  console.error('[ERROR]', err.message || err)
  process.exit(1)
})
