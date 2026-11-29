import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import test from 'node:test'

const { cliArgs } = createRequire(import.meta.url)('../create-brainllm/bin/create.js')

test('flags after `--` reach brain new unchanged', () => {
  assert.deepEqual(cliArgs(['my-app', '--static'], {}), ['my-app', '--static'])
})

test('a --static or --backend that npm kept (no `--`) is recovered from npm_config_*', () => {
  assert.deepEqual(cliArgs(['my-app'], { npm_config_static: 'true' }), ['my-app', '--static'])
  assert.deepEqual(cliArgs(['my-app'], { npm_config_backend: 'true' }), ['my-app', '--backend'])
  assert.deepEqual(cliArgs(['my-app', '--static'], { npm_config_static: 'true' }), ['my-app', '--static'], 'never twice')
  assert.deepEqual(cliArgs(['my-app'], { npm_config_static: '' }), ['my-app'])
})
