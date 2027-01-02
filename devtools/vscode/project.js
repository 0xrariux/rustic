'use strict'
const fs = require('node:fs')
const os = require('node:os')
const path = require('node:path')
const { execFile } = require('node:child_process')

function relative(name) {
  if (typeof name !== 'string' || name.includes('\\') || name.includes('\0') ||
      name.split('/').some(part => !part || part === '..' || part === '.')) {
    throw Error('Expected a relative path inside the project')
  }
  return name
}
function inside(root, file) {
  const part = path.relative(root, file)
  return part && part !== '..' && !part.startsWith('../') && !path.isAbsolute(part)
}
function localFile(file) {
  let stat
  try { stat = fs.lstatSync(file) } catch (e) {
    if (e.code === 'ENOENT') return
    throw e
  }
  if (!stat.isFile() || stat.size > 65536) throw Error('Invalid local configuration in ' + file)
  return fs.readFileSync(file, 'utf8')
}
function project(file, folder) {
  // For a loose document only inspect its directory and the immediate parent.
  const here = path.dirname(file)
  const boundary = folder || path.dirname(here)
  for (let root = here; inside(boundary, file); root = path.dirname(root)) {
    const raw = localFile(path.join(root, '.rustic.json'))
    if (raw !== undefined) {
      const scripts = JSON.parse(raw).scripts
      const key = path.relative(root, file)
      if (scripts && Object.hasOwn(scripts, key)) {
        const rule = scripts[relative(key)]
        if (!rule || typeof rule !== 'object') throw Error('Expected a script configuration object')
        const profile = rule.profile ?? 'full'
        if (!['minimal', 'bigint', 'bytecode', 'full', 'macos-build', 'inspection'].includes(profile)) throw Error('Unknown Rustic profile')
        return { root, file, rule, profile, declared: true }
      }
    }
    if (root === boundary || path.dirname(root) === root) break
  }
  return { root: here, file, rule: {}, profile: 'full', declared: false }
}
function binary(name, key, env) {
  const file = env[key] ?? path.join(os.homedir(), '.local', 'bin', name)
  if (!path.isAbsolute(file)) throw Error(key + ' must be absolute')
  return file
}
function environment() {
  const env = { ...process.env }
  // Keep the user's absolute search paths and include Homebrew on Dock launches.
  const paths = (env.PATH || '').split(':').filter(path.isAbsolute)
  const system = ['/usr/bin', '/bin', '/usr/sbin', '/sbin']
  env.PATH = [...new Set([...paths.filter(p => !system.includes(p)),
    '/opt/homebrew/bin', '/usr/local/bin', ...system])].join(':')
  return env
}
function selected(root, env) {
  let backend = env.RUSTIC_BACKEND
  if (backend === undefined) {
    const raw = localFile(path.join(root, '.rustic-backend'))
    backend = raw === undefined ? (env.GITHUB_ACTIONS === 'true' ? 'python' : 'rustic') : raw.replace(/\n$/, '')
  }
  if (!['rustic', 'python'].includes(backend)) throw Error('Expected rustic or python as backend')
  return backend
}
function engine(env, forceVM) {
  const value = forceVM ? 'bytecode' : (env.RUSTIC_ENGINE ?? 'ast')
  if (!['ast', 'bytecode'].includes(value)) throw Error('Expected ast or bytecode as engine')
  return value
}
function plan(p, forceVM, env) {
  if (p.profile === 'inspection') throw Error('Use static Preview or run with explicit grants in your terminal')
  if (p.profile === 'macos-build') throw Error('Use Preview Local Build or Build Local App')
  let { root, file, rule, profile } = p
  // Even a manually selected capacity script must use the read-only launcher.
  if (file.endsWith('/calculs/capacite.rs')) {
    root = path.dirname(path.dirname(file))
    rule = {command: 'calculs/capacite', args: ['--check']}
  }
  const backend = selected(root, env)
  const selectedEngine = backend === 'python' ? null : engine(env, forceVM)
  if (selectedEngine === 'bytecode' && !['full', 'bytecode'].includes(profile)) {
    throw Error('This profile does not include bytecode')
  }
  const args = rule.args ?? []
  if (!Array.isArray(args) || args.some(arg => typeof arg !== 'string')) throw Error('Invalid arguments')
  env = { ...env, RUSTIC_BACKEND: backend }
  if (selectedEngine) {
    env.RUSTIC_ENGINE = selectedEngine
    env.RUSTIC_AUTO_BIN = binary('rustic-auto', 'RUSTIC_AUTO_BIN', env)
  }
  let exe, argv
  if (rule.command !== undefined) {
    exe = path.join(root, relative(rule.command))
    if (!inside(fs.realpathSync(root), fs.realpathSync(exe))) throw Error('Launcher escapes the project')
    argv = rule.command === 'calculs/capacite' ? ['--check'] : args
  } else {
    if (!selectedEngine) throw Error('Python requires a project launcher')
    exe = env.RUSTIC_AUTO_BIN
    argv = ['run', file, '--engine', selectedEngine]
    for (const grant of ['read', 'stream', 'write']) {
      const names = rule[grant] ?? []
      if (!Array.isArray(names)) throw Error('Expected a grant list')
      for (const name of names) argv.push('--' + grant, relative(name))
    }
    argv.push('--', ...args)
  }
  return { root, exe, argv, env, backend, engine: selectedEngine }
}
function buildPlan(p, preview, env) {
  const {root, file, profile, declared} = p
  if (!declared || profile !== 'macos-build' || !file.endsWith('.rs')) {
    throw Error('Declare this script with profile macos-build')
  }
  if (!env.RUSTIC_BUILD_HOST) throw Error('Set RUSTIC_BUILD_HOST to the candidate path')
  const host = binary('rustic-auto', 'RUSTIC_BUILD_HOST', env)
  const selectedEngine = engine(env, false)
  const common = {root, engine:selectedEngine, backend:'rustic', env}
  if (preview) {
    // No project launcher, CWD grants or build tools for a plan.
    return {...common, exe:host, argv:['preview', file, '--engine', selectedEngine]}
  }
  const launcher = file.slice(0, -3)
  for (const local of [file, launcher]) {
    if (!fs.lstatSync(local).isFile() || !inside(fs.realpathSync(root), fs.realpathSync(local))) {
      throw Error('Expected a local script and its sibling launcher')
    }
  }
  return {...common, exe:launcher, argv:['build'], env:{...env,RUSTIC_BACKEND:'rustic',RUSTIC_ENGINE:selectedEngine},
    timeout: 1850000}
}
function invoke({root, exe, argv, env, timeout = 30000}, input = '', signal) {
  return new Promise((resolve, reject) => {
    const options = {cwd: root, env, signal, shell: false, timeout, maxBuffer: 8 * 1024 * 1024}
    const child = execFile(exe, argv, options, (err, stdout, stderr) => {
      if (err && typeof err.code !== 'number') reject(err)
      else resolve({ code: err?.code ?? 0, stdout, stderr })
    })
    child.stdin.on('error', e => { if (e.code !== 'EPIPE') reject(e) })
    child.stdin.end(input)
  })
}
module.exports = { project, binary, environment, engine, plan, buildPlan, invoke }
