// server.mjs: the route's preload `link` header goes on the 200 page only, and the whole response head stays under
// 3 KiB (CSP and cookies included) by dropping preload entries first. A redirect that inherited 2 KB of preloads next
// to its CSP and cookies passed a reverse proxy's 4 KB header buffer, which answered 502.
import { test, after } from 'node:test'
import assert from 'node:assert/strict'
import http from 'node:http'
import { copyFileSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const here = fileURLToPath(new URL('.', import.meta.url))
const { createServer } = await import('../server/server.mjs')
const BUDGET = 3072
const smallLinks = ['</_b/app.css>; rel=preload; as=style', '</_b/v.js>; rel=modulepreload']
const manyLinks = Array.from({ length: 40 }, (_, i) => `</_b/chunk-${String(i).padStart(2, '0')}-abcdefghij.js>; rel=modulepreload`)

const site = csp => {
  const dist = mkdtempSync(join(tmpdir(), 'brain-preload-'))
  const w = (rel, s) => (mkdirSync(join(dist, rel, '..'), { recursive: true }), writeFileSync(join(dist, rel), s))
  mkdirSync(join(dist, '_b'), { recursive: true })
  mkdirSync(join(dist, '_server/pages'), { recursive: true })
  copyFileSync(join(here, '../brain.js'), join(dist, '_b/brain.js'))
  copyFileSync(join(here, '../shim/dom.js'), join(dist, '_server/dom.js'))
  w('_b/v.js', `import { tpl } from '/_b/brain.js'\nexport default function V(p) { return tpl('<h1>' + p.msg + '</h1>')() }\n`)
  w('_server/v.server.mjs', `export async function load(ctx) {\n  if (ctx.query.go) throw { redirect: '/elsewhere', status: 303 }\n  if (ctx.query.nf) throw { notFound: true, status: 404 }\n  if (ctx.query.fail) throw new Error('db down')\n  return { msg: 'ok' }\n}\n`)
  w('_server/pages/p.html', '<!doctype html><html><head><title>t</title></head><body><div id="brain-view"><!--brain:ssr--></div><script type="application/json" id="brain-props"><!--brain:props--></script></body></html>')
  const route = (path, links) => ({ path, rx: `^${path}/?$`, view: '/_b/v.js', layouts: [], server: '_server/v.server.mjs', page: '_server/pages/p.html', links })
  w('_server/manifest.json', JSON.stringify({ v: 1, build: 'p1', core: '/_b/brain.js', rpc: {}, ...(csp ? { csp } : {}), routes: [route('/p', smallLinks), route('/big', manyLinks)] }))
  return dist
}

const start = async csp => {
  const logs = []
  const server = createServer({ dist: site(csp), log: (level, msg, x) => logs.push({ level, msg, ...x }) })
  await new Promise(r => server.listen(0, '127.0.0.1', r))
  after(() => server.close())
  const get = path => new Promise((ok, no) => {
    http.get({ host: '127.0.0.1', port: server.address().port, path, headers: { accept: 'text/html' } }, res => {
      res.resume()
      res.on('end', () => {
        let bytes = Buffer.byteLength(`HTTP/1.1 ${res.statusCode} ${res.statusMessage}\r\n`) + 2
        for (let i = 0; i < res.rawHeaders.length; i += 2) bytes += Buffer.byteLength(res.rawHeaders[i]) + Buffer.byteLength(res.rawHeaders[i + 1]) + 4
        ok({ status: res.statusCode, link: res.headers.link, bytes })
      })
    }).on('error', no)
  })
  return { get, logs }
}

const plain = await start(null)
// a long CSP (allowlisted image hosts) leaves little room for preloads next to it
const longCsp = "default-src 'self'; img-src 'self' " + Array.from({ length: 60 }, (_, i) => `https://img${i}.example.com`).join(' ')
const crowded = await start(longCsp)

test('the 200 page keeps its preload link', async () => {
  const r = await plain.get('/p')
  assert.equal(r.status, 200)
  assert.equal(r.link, smallLinks.join(', '))
  assert.ok(r.bytes <= BUDGET, `${r.bytes}`)
})

test('a redirect, a not-found and an error page from load() carry no preload link', async () => {
  for (const [path, status] of [['/p?go=1', 303], ['/p?nf=1', 404], ['/p?fail=1', 500]]) {
    const r = await plain.get(path)
    assert.equal(r.status, status, path)
    assert.equal(r.link, undefined, path)
  }
})

test('the whole head stays under 3 KiB: preload entries are dropped first, from the end', async () => {
  const r = await crowded.get('/big')
  assert.equal(r.status, 200)
  assert.ok(r.bytes <= BUDGET, `head is ${r.bytes} bytes`)
  const kept = (r.link || '').split(', ').filter(Boolean)
  assert.ok(kept.length >= 1 && kept.length < manyLinks.length, `${kept.length} kept`)
  assert.deepEqual(kept, manyLinks.slice(0, kept.length))
  const warned = crowded.logs.filter(l => l.msg.startsWith('preload hints trimmed to keep response headers under 3072 bytes'))
  assert.equal(warned.length, 1)
  assert.equal(warned[0].route, '/big')
  // logged once per route, not on every request
  await crowded.get('/big')
  assert.equal(crowded.logs.filter(l => l.msg.startsWith('preload hints trimmed to keep response headers')).length, 1)
  const redirected = await crowded.get('/big?go=1')
  assert.equal(redirected.status, 303)
  assert.equal(redirected.link, undefined)
})
