#!/usr/bin/env node
// `npm create @christianirack/brainllm <name>` (also `npx @christianirack/create-brainllm <name>`): runs `brain new`
// with the brain this package depends on (same version), then installs the app's pinned runtime dependency.
// Flags after the name go to `brain new` (`npm create … <name> -- --static`); `--no-install` skips `npm install`.
// `--yes`/`-y` (the usual answer to create tools that ask) is accepted and dropped: this one never asks.
'use strict'
const { spawnSync } = require('node:child_process')
const { join } = require('node:path')

// `npm create … <name> --static` without `--` hands the flag to npm, which drops it from argv and exports it as
// npm_config_static=true: recover the `brain new` switches from there so the app is not silently created as a server app.
function cliArgs(argv, env) {
  const args = argv.slice()
  for (const flag of ['static', 'backend']) {
    if (env[`npm_config_${flag}`] === 'true' && !args.includes(`--${flag}`)) args.push(`--${flag}`)
  }
  return args
}

function main() {
  const args = cliArgs(process.argv.slice(2), process.env)
  const name = args.find((a) => !a.startsWith('-'))
  if (!name) {
    process.stderr.write('usage: npm create @christianirack/brainllm <app-name>\n')
    process.exit(2)
  }
  const launcher = require.resolve('@christianirack/brainllm/bin/brain.js')
  const run = (cmd, argv, cwd) => {
    const r = spawnSync(cmd, argv, { stdio: 'inherit', cwd, shell: process.platform === 'win32' && cmd === 'npm' })
    if (r.status !== 0) process.exit(r.status ?? 1)
  }
  // BRAIN_NO_DELEGATE: the new app has no node_modules yet; use this package's brain
  process.env.BRAIN_NO_DELEGATE = '1'
  const own = new Set(['--no-install', '--yes', '-y'])
  run(process.execPath, [launcher, 'new', ...args.filter((a) => !own.has(a))], process.cwd())
  if (!args.includes('--no-install')) run('npm', ['install', '--no-audit', '--no-fund'], join(process.cwd(), name))
  process.stdout.write(`\nnext: cd ${name} && npx brain run\n`)
}

module.exports = { cliArgs }
if (require.main === module) main()
