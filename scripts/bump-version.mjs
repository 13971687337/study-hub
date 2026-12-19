import fs from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const __dirname = path.dirname(fileURLToPath(import.meta.url))
const HUB_ROOT = path.resolve(__dirname, '..')
const newVersion = (process.argv[2] || '').trim()

if (!/^\d+\.\d+\.\d+$/.test(newVersion)) {
  console.error('用法: node scripts/bump-version.mjs <x.y.z>')
  process.exit(1)
}

// 1. package.json
const pkgPath = path.join(HUB_ROOT, 'package.json')
const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'))
pkg.version = newVersion
fs.writeFileSync(pkgPath, JSON.stringify(pkg, null, 2) + '\n', 'utf8')

// 2. src-tauri/tauri.conf.json
const confPath = path.join(HUB_ROOT, 'src-tauri', 'tauri.conf.json')
const conf = JSON.parse(fs.readFileSync(confPath, 'utf8'))
conf.version = newVersion
fs.writeFileSync(confPath, JSON.stringify(conf, null, 2) + '\n', 'utf8')

// 3. src-tauri/Cargo.toml
const cargoPath = path.join(HUB_ROOT, 'src-tauri', 'Cargo.toml')
let cargo = fs.readFileSync(cargoPath, 'utf8')
cargo = cargo.replace(/^version\s*=\s*"[^"]+"/m, `version = "${newVersion}"`)
fs.writeFileSync(cargoPath, cargo, 'utf8')

console.log(`Updated StudyHub version to ${newVersion} (package.json, tauri.conf.json, Cargo.toml)`)
