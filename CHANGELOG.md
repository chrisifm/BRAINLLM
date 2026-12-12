# Changelog

All notable changes to BRAINLLM are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)
and versions follow [Semantic Versioning](https://semver.org/). While the major version is 0, a minor bump may add
diagnostics that reject code an earlier version accepted.

Every npm package (`@christianirack/brainllm`, its seven native platform packages, `brainllm-runtime`,
`create-brainllm` and `create-brainll`) ships the same version as `[workspace.package]` in `Cargo.toml`.

## [Unreleased]

## [0.10.66] - 2026-12-11

0.10.65 failed verify on the length of the static guide and was never released; its fixes ship here.

### Fixed
- A production build no longer folds a `drv` to a constant when it reads its signal only through a local function
  passed by reference (`list.filter(keep).length`) or through a plain top-level value built from one or from a cell
  (`const rules = { keep }`): dev and `brain test` kept it reactive, so `brain doctor` passed while the built page
  never updated.
- B1899 does not count `<img loading="lazy">`: a page whose images were all lazy still reported "asks for N files",
  with no way to resolve it.
- `brain preview` serves a static dist/ whose `/` is only a `redirects.json` rule (no index.html; brain-build.json
  marks the finished build), and reloads dist/ after each new `brain build` instead of serving HTML and CSP hashes
  that point at removed chunks.
- The doctor's `staticArtifact` gate counts links to a `redirects.json` source as `redirected` instead of "missing
  resource or page", matching B0776.
- B0710's fix says an external URL must start with the literal origin of a listed host (a URL whose origin is only
  known at runtime is never accepted), and `brain schema` lists the `redirects` key.

## [0.10.64] - 2026-12-11

### Changed
- Precompression gives a file over 1 MiB (llms-full.txt of a large collection, a big index in public/) the fast codecs
  in every profile and starts the largest files first: one 12 MB file at the smallest codecs held a 4,800-file build in
  `compress` for 5 minutes on one thread.
- A build that fails only `budget.viewKB` exits 4 (dist/ is complete) instead of 2, and `--json` reports phase `budget`.

### Fixed
- An unquoted text default in `<meta props>` (`base:str=/home`) reports B0004 naming the prop and the quoted form
  (`base:str='/home'`) instead of B0001 "unclosed regular expression".

## [0.10.62] - 2026-12-11

### Changed
- The release publishes idempotently: a package whose exact version is already on npm is skipped, so rerunning a
  release that failed halfway (a transient Sigstore 500) completes it. 0.10.61 stopped after two native packages and
  was never released; its fixes ship here.

### Fixed
- A component attribute spelled like an imported name (`<List entries={props.entries} />` beside
  `import { entries } from 'brain:content'`) no longer keeps that import in the browser module, which failed the build
  with "imports `brain:content`: Browser dependency". Words inside string literals (prop keys, template HTML) are not
  uses of an import; a `${…}` interpolation still is.
- A frontmatter flow list keeps the commas of a quoted item: `x: ["a, b", "c"]` is two items, not three
  (`'it''s'` and `"say \"hi\""` escapes included).

## [0.10.59] - 2026-12-10

### Added

- A mobile base on every page, in the lowest cascade layer `brain` so any rule of the app wins: no text
  inflation on rotation, 16px fields (iOS no longer zooms when one takes focus), no 300 ms tap delay and a light tap
  highlight, smooth in-page scrolling unless the visitor reduces motion, anchors clear of the notch,
  `overscroll-behavior: contain` on dialogs and popovers, and balanced headings. Existing apps get it on rebuild.
- `brain theme glass|dark|paper|contrast` keeps the starter's mobile baseline (`100dvh`, 16px fields, 44px targets,
  safe-area padding, no text inflation) and drops `background-attachment: fixed`, which repainted on every scroll.
- Collection permalinks: brain.json `"content": { "permalinks": { "blog": "/:category/:slug" } }` (`:slug`,
  `:collection`, `:year`, `:month`, `:day` or any frontmatter field) or `permalink: /path` in one entry. `entry.url`,
  RSS, Atom, llms.txt and the sitemap use that address; an entry the pattern cannot fill is reported (B1823) and keeps
  `/<collection>/<slug>`.

### Fixed

- A value named `t` (an `{#each … as t}` alias, `rows.map(t => t.id)`) no longer imports i18n into a view's server
  module: a build-time content `load` stayed request-time and `--static` failed with «request-time load() requires a
  server». Only a call `t(…)` reads the locale.
- Router page changes scroll instantly (`behavior: 'instant'`), so smooth scrolling never animates a navigation.
- The `<h1>` (or region) the router focuses after a client navigation no longer shows the theme's focus ring: it is
  focused with `focusVisible: false`, and where a browser still draws the ring it is hidden until that focus leaves.
  Buttons, links and fields keep their ring.
- The IndexNow key file (`<key>.txt`) is written with only the key: the build's attribution line made IndexNow answer 403.
- doctor's staticArtifact failure names `seo.external` for files written after the build, and `brain guide static`
  documents it for post-build files, not only for an API.

### Changed

- `SPEC.md` lists what `sanitize()` keeps (`<img>` and `<figure>` included); `brain guide views` explains the nav
  links `brain add view` writes; `brain guide static` names a content-listing `views/404.brain` as supported.

## [0.10.57] - 2026-12-10

### Fixed

- `{@html sanitize(x)}` keeps `<img src alt width height>` in browsers with the native Sanitizer API: `setHTML()` now
  gets the same allowlist as the fallback sanitizer, whose default config dropped every image (a `<figure>` came out
  empty). `src` still accepts only http(s) or relative URLs.
- `views/404.brain` with a `load` that only reads `brain:content` builds with `--static`: it runs once in the build and
  `dist/404.html` lists that content, instead of failing with «dynamic route `*` needs paths()» while `brain check`
  passed.
- `brain add view` links the new page in the nav with a readable label (`send-story` → «Send story», not
  «SendStory»), and a view behind a `_guard.jsbrain` (noindex: account, admin) no longer goes into the public nav.

## [0.10.56] - 2026-12-06

### Changed

- B0201 on `document` read as a top-level `fx` first runs now says why it fails: `mount` builds the component, running
  its effects, before its nodes (and, in a layout, the view's) are in the page, so a query there finds nothing. The fix
  points to `mounted()`. A `document` read inside a function nested in the `fx` keeps the generic text.

## [0.10.55] - 2026-12-05

### Fixed

- `ctx.backend.resource(name).list({ facets: [...] })` in a `load` or server function no longer fails with 400: the
  server client accepts `facets` (array or comma-separated), the same contract as `GET /api/<name>?facets=`.
- An unknown `list()` option is named in the error (`Unknown native list option \`facet\``), and a `load` refused for
  it logs that reason instead of only «The request could not complete»; the visitor still reads the fixed text.
- B2102 no longer flags `playsinline` on `<video>`: iOS Safari needs it for inline and muted autoplay video, and a
  browser without it plays inline anyway.

### Changed

- A route over `budget.viewKB` now names its largest JS/CSS files, compressed and by source (`comp/chart.brain`,
  `lib/fmt.jsbrain`, `runtime/…`), in the build error; `brain build --report` prints the same list under each page.
- B1819 and B0776 suggest `seo.external` when the missing path is answered by another server on the app's origin (an
  API, `/openapi.json`); B0776 now honors `seo.external` like the build does. SPEC and the seo/static guides document it.

## [0.10.54] - 2026-12-03

### Fixed

- A `ui/` component with no `<script>` that calls `t('key')` in its markup no longer breaks prerender with «t is not
  defined»: when it is inlined into its parent, the parent imports the primitives the child calls.
- `<a href="/about" hreflang="es">` now gets the Spanish path (`/es/…`, or the translated `<meta route>`) in the HTML the
  build writes, on every page, as the i18n guide says; before, it kept `/about` and led to the same page without JS.
- `<meta seo>` values (and the `<head>` block) may read literal `const`s of the view's `<script>`: they are copied into
  the server module, where SSR and prerender evaluate them.

### Added

- B0141 (error): a `<meta seo>` value reads a binding the server cannot see (state, a computed `const`); the fix
  points to `props` or a `lib/` function.
- B0140 (warning): a `drv` or `sig` called like a function (`enPath()`), which throws once a production build
  folds the `drv` to its value.

## [0.10.53] - 2026-12-01

### Fixed

- A prerendered view without `load` whose `fx` sets its state now runs that effect on load: it shipped as an island
  that hydrated on the first user event, so a view that read saved state in `fx` stayed in its initial state under
  `brain build` + `brain start` (it worked in `brain run`). Production no longer folds an effect without reactive
  reads into an inline call either: the inlined body also ran during SSR and prerender.
- An `fx` that reads a browser-only global while the page renders on the server (`localStorage`, `window`,
  `matchMedia`…) logs a `fix` pointing to `mounted()` next to "component failed during SSR", instead of a bare
  `ReferenceError`. The specific `fix` of an "unhandled rejection" log is no longer replaced by the generic one
  for its error type either.
- The debug browser gives a cold Chrome 90 s to open its first tab before each call returns to the 30 s limit: on a
  loaded machine the first `Target.createTarget` timed out and the session never opened.

## [0.10.52] - 2026-11-30

### Fixed

- A `budget.viewKB` recompression with `staticOutput.compression: 'fast'` no longer walks every page's module graph
  again when the pages share one bundle: those pages re-read the sizes of their recompressed code (a 3,900-file site
  still spent 43 s compressing in 0.10.51, against 26 s in 0.10.48).

## [0.10.51] - 2026-11-30

### Fixed

- With `staticOutput.compression: 'fast'`, a page recompressed for `budget.viewKB` no longer makes the build measure
  every page twice: only the pages that share its recompressed page or code are measured again (a 3,900-file site
  went from 26 s to 53 s of compression in 0.10.49).
- Backend migrations no longer need CREATE on the `public` schema once their tables exist: `_brain_migrations` and
  resource tables are created only when missing, because Postgres checks that privilege before `IF NOT EXISTS`.
- B0139 reports a parameter that hides the `text` helper: `(text) => text.fold(text)` compiled cleanly and threw
  "text.fold is not a function" at run time.

## [0.10.49] - 2026-11-30

### Fixed

- `staticOutput.compression: 'fast'` no longer fails `budget.viewKB` on a route the `small` build keeps under it: its
  bounded gzip compressed a large repetitive page about 7% worse, so a page over the budget is now measured, and its
  `.gz` files served, with the smallest gzip; only those pages pay for it.

## [0.10.48] - 2026-11-29

### Fixed

- `staticOutput.compression: 'fast'` is fast for large sites: its gzip is a bounded lazy parse (zlib level 6 style)
  instead of an optimal pass that took seconds per large page, and the per-page report no longer recompresses every
  page with the 15-pass gzip, serially and uncached, to measure the shared tokens sheet and credit.
- `brain doctor` (and `brain upgrade --apply`, which runs it) no longer fails a large static site with "static artifact
  exceeds the declared-reference analysis limit": references are checked file by file instead of kept in a fixed
  200,000-entry inventory, and the scanned-text bound is 1 GiB.
- B0136 no longer reports `navigate()` or a server call that follows a leading
  `if (typeof location === 'undefined') return` in a top-level `fx` (the guard its own fix recommends); `typeof window`
  still does not count, because the server render defines `window`.
- B1107 in a site with `output: "static"` no longer suggests `load()`: its fix points at an `api()` client, which also
  fits a live service another server answers behind the same origin.

## [0.10.47] - 2026-11-29

### Fixed

- A large static site no longer serves empty pages over HTTP/2: each prerendered page that mounted on load put its
  props in its own inline script, so the Content-Security-Policy listed one hash per page (82 KB for 1442 pages, a
  header HTTP/2 clients and proxies drop). Props now travel in a `<script type="application/json">` block and every
  page of a view shares one mount script; a host policy over 32 KB stops `brain build` instead of reaching production.
- Large static sites build much faster: public asset URLs are rewritten in one pass over each page instead of one copy
  of the page per asset and delimiter, the service worker's precache list no longer orders every link of a page, and
  precompression uses one thread per core up to 8 (`BRAIN_COMPRESS_WORKERS` fixes the count). Its cache keeps up to
  16384 files per codec and survives BRAINLLM upgrades that leave the codecs alone, so unchanged files are not
  recompressed (a 1442-page site spent 215 s in cache/SW and 458 s compressing 4477 files).
- B0776 no longer reports links that a `[...rest]` view answers (`/guide/a/b` with `views/guide/[...rest].brain`);
  build link checks, localized links and B1877 also read a catch-all segment as the router does.

## [0.10.46] - 2026-11-29

### Fixed

- The static prerender no longer has one 120 s limit for the whole run, which stopped large sites whose views all
  settled (a 1442-page site on a busy server) with a misleading "a view keeps work pending". Each page has 60 s
  (`BRAIN_PRERENDER_PAGE_TIMEOUT_S`) and the error names that page and its position; sites with more than 100 pages
  render in parallel, one Node process per 100 pages up to 4 (`BRAIN_PRERENDER_WORKERS` fixes the count).

## [0.10.45] - 2026-11-29

### Fixed

- B0111's fix for a `str` prop default suggests single quotes (`label:str='Copy'`): the double-quoted form it
  suggested sits inside `<meta props="…">` and failed with B0003.
- `brain add comp|view|ui --props` keeps a quoted default with spaces as one prop (`label:str='Copy prompt'`), writes
  a double-quoted default with single quotes and quotes a bare word given to a `str` prop, instead of splitting on
  every space and failing with «prop has no type».
- `brain add locale` (B1403's edits) no longer writes `{t('…')}` where a local `t` hides the translation function:
  inside an `{#each … as t}` item, an await binding, a slot name, a script variable or a prop, B1403 asks to rename the
  local first.
- `store(init, { persist: true })` flushes a write still waiting on its 100 ms debounce on `pagehide` and when the page
  is hidden, so a change followed by an immediate reload or navigation away is kept.
- A clean clone builds after `cp .brain_env.example .brain_env` when brain.json sets `name` and `site`: B0720 no longer
  stops the build for an empty `PUBLIC_SITE_NAME` or `PUBLIC_SITE_URL` that brain.json covers, and its fix names that
  tracked source.
- `npm create @christianirack/brainllm <app> --static` (or `--backend`) without the `--` npm needs creates the app
  it names: npm keeps those flags as `npm_config_*`, and the creator now passes them on to `brain new`.
- Two `brain build` runs in one app no longer overwrite each other's `dist/` and `.brain/`: a build waits for the one
  holding `.brain/build.lock` and takes over a lock left by a build that crashed.
- B0136 now also reports a top-level `fx` that reads a browser-only global as it runs (`localStorage`, `matchMedia`,
  `requestAnimationFrame`, `navigator`, `scrollY`, `IntersectionObserver`…), which throws during server rendering and
  left the page on its fallback; the fix points to `mounted()`.
- The server sends the route's preload `link` header only on 200 pages and keeps the whole response head under 3 KiB,
  counting CSP and cookies and dropping preload entries first; `brain deploy config nginx` sets
  `proxy_buffer_size 16k`, so a redirect with a large head no longer turns into a 502.
- A queue worker no longer stops when Postgres restarts: a connection reset, refused or closed while obtaining a
  connection, before any claim SQL is sent, is retried with backoff within the existing 15-second budget and logged
  with `retry: true`.
- A plain `throw { status: 404, message, public: true }` (or 410) from `load()`, a guard or a streamed route answers
  like `notFound()`/`gone()` with the 404 view; another plain 4xx answers its status with an info line instead of
  `load failed` and `NODE_INTERNAL_ERROR`.
- `brain run` and `brain start` recognize a previous brain of the same project whose working directory a deploy
  removed (Linux reports it as `<path> (deleted)`), so it is stopped instead of blocking the port.
- `history.replaceState`/`pushState` in the same document no longer reload the view: the client router took them for
  page navigations, so a view that wrote its state to the URL on mount re-mounted itself about 30 times a second (and a
  server redirect was loaded twice).

### Changed

- The starter icon set is an outline brain on the accent tile instead of the letter b: `brain new` writes it, and
  `brain upgrade --apply` swaps `public/favicon.svg`, `icon-192.png`, `icon-512.png` and `og.png` only where they are
  still the earlier starter default (an app's own icons stay), adding a missing icon when the app declares none.
- The brandbook lists untouched draft sections by title under one pending-review notice per group instead of a
  heading and the same paragraph for each one, so the starter page of a new app with a second language stays within
  the default `budget.viewKB` (each title keeps its `#brandbook-<id>` anchor).

### Added

- `brain doctor --no-browser` runs every gate except the browser tests and leak watch, so several agents can
  validate one app at once without starting Chrome; the report says `"partial": true` and is not the ship gate.

### Internal

- The release workflow waits until npm serves the exact version, its tarballs and `latest` before the registry smoke
  test and the GitHub Release agreement check, instead of failing and needing a manual rerun.
- AGENTS.md states that builds and tests run on GitHub CI; contributors run only the text checks locally.

### Upgrading

- Run `brain upgrade --apply` to get the brain starter icons; icons you replaced are reported as kept.

## [0.10.44] - 2026-11-22

### Fixed

- `brain check` reports B0139 when a loop variable named `t` or `fmt` hides the function its block calls
  (`{#each items as t}` around `{t('key')}`, which `brain add locale` can write into an existing loop): the call
  reached the item and failed at run time with «t is not a function» while check stayed silent.

## [0.10.43] - 2026-11-22

### Fixed

- B2102 no longer reports loading and input hints (`fetchpriority`, `loading`, `decoding`, `enterkeyhint`,
  `inputmode`, `autocapitalize`) as outside the browser target: a browser that does not know one ignores it, so a
  feature test or `@supports` cannot apply, and the compiler adds `fetchpriority` to images itself.
- `redirects.json` that is not a list now shows the rule format (`[{ "from": "/old", "to": "/new" }]`) and points
  paths answered by another server on this origin to `seo.external`.

## [0.10.42] - 2026-11-22

### Fixed

- `class={c ? 'card is-cur' : 'card'}` normalizes to `class="card" class:is-cur={c}`: a class in both branches of the
  ternary stays static instead of becoming two `class:card` toggles, which reported a misleading B0209.

## [0.10.41] - 2026-11-22

### Fixed

- `brain upgrade --apply` changes only the `@christianirack/brainllm` pin line in package.json: key order, indentation
  and line endings stay as written (it used to sort every key and reformat the file).

## [0.10.40] - 2026-11-22

0.10.37, 0.10.38 and 0.10.39 failed CI before publishing; their changes ship here.

### Fixed

- `<meta seo jsonld={…}>` adds `"@context": "https://schema.org"` to every top-level node that lacks one, for an
  object or an array, on prerendered pages and on pages rendered per request; search engines dropped those blocks.
- A server function called from an `fx` (directly or through a helper) while the page renders on the server is a
  no-op: the call stays pending instead of running `fetch()` with a relative URL (handled by the Node server; the
  browser runtime does not grow).
- A component boundary's fallback rendered on the server names the request: `data-rid` and the request id in small
  text (plus `data-code` when one component failed with a code), so a user report finds the server log line. The
  server adds it; the client runtime every page loads does not grow.
- `brain run` no longer reloads the page for writes under `.gitignore` globs (`qa-shots/*.png`, `*.log`,
  `**/playwright-report`); a glob never hides `.brain`, `.jsbrain` or `.cssbrain` source.
- `throw notFound()` from `load()` under `brain run` renders `views/404.brain` (and 410) inside its layouts, as
  `brain start` does.
- B1826 no longer reports a page as removed when the server now renders it per request (a literal server route).
- `csp.frameAncestors` accepts `http://<name>.localhost` origins (loopback, RFC 6761).

## [0.10.36] - 2026-11-21

0.10.35 failed CI before publishing; its changes ship here.

### Fixed

- A promise nobody awaited or caught (an async call started inside `fx` while the page rendered on the server) no
  longer ends the Node process and empties every response in flight: the server keeps a process-level sink, the
  failure joins the page's component failures with `where: "promise"`, and after a render it is one structured log line.
- `navigate()` is a no-op on the server, so an `fx` that navigates no longer breaks server rendering.
- A page rendered per request gets its FAQPage when the `faq` group lives in a child component: the server reads the
  rendered `<details>` groups and adds the JSON-LD unless the page already declares one.
- `brain split` of a view turns `props.x` reads into props of the new component: the child reads `x` and the view
  passes `x={props.x}`.
- A `>` inside a `<meta seo>` expression (an arrow or nested braces in `jsonld={{ … }}`) no longer closes the tag
  for the block-order check (a misleading B0125).
- `redirect('/' + encodeURIComponent(a) + '/' + encodeURIComponent(b))` and its template form pass B0710: an encoded
  piece right after the leading slash cannot turn the path into another host.
- An `llms.txt` or `llms-full.txt` written in `public/` is the one published; the generated file no longer replaces it.
- `stub('GET /data/x.json')` also matches a request for `/x.json` under `<meta http base="/data">`.

### Added

- B0136 (warning): a top-level `fx` that calls `navigate()` or a `server:` function, directly or through a local
  helper, also runs during server rendering; the fix moves it to `mounted()` or an event handler.
- B0137 (warning): a view reads `props.x` but has no `load()`, so `props` is empty on every request.
- B0138 (error): the same `let`/`const`/`function` name twice in one block, which made the emitted module fail to
  load (a view's server module answered 500 on every request).
- B0139 (warning): a block declaration hides an import of the same name.
- B0003 for `on:submit|preventDefault` names the missing feature and suggests calling `e.preventDefault()` in the
  handler.
- `seo.external` in brain.json: path prefixes another server answers on the same origin (an API behind nginx); links
  under them are not checked against the build by the SEO audit or the static artifact audit.

### Documentation

- SPEC: a top-level `sig` bound to `<select>`, `<Select>` or `<Tabs>` is kept in the URL as `?ui.<hash>.<name>`, and
  `data-url-state="off"` keeps it private; `stub()` and `<meta http base>`.

## [0.10.34] - 2026-11-21

### Fixed

- `brain run` behind an HTTPS reverse proxy no longer leaves a blank page: the dev client opens its hot-reload socket
  with `wss:` on https pages, and a blocked socket only disables hot reload instead of stopping the page module.
- `brain test` and `brain doctor` start headless Chrome as root (containers, CI images): the launcher adds
  `--no-sandbox` when the effective user is root, which Chromium requires there.

### Documentation

- `brain guide data` notes that `load()` runs in the project root under `brain run` and in dist/ under `brain start`.

## [0.10.33] - 2026-11-20

0.10.32 failed CI before publishing; its changes ship here.

### Fixed

- `<meta seo>` and `load()` read dictionaries whose plural entries span several lines: the dictionary sent to the
  Node sidecar kept those newlines and broke its newline-delimited frame (JSON.parse SyntaxError, the title fell back
  to the app name in dev).
- `brain test` renders components in the app's default language: the test page declared `lang="en"`, so a
  Spanish-only app's `t()` returned the raw key and `fmt.number` used English separators.
- Data files in `public/` (`.json`, `.csv`, `.xml`, `.txt`) keep their path in builds and get no hashed copy, so
  `api('/data/books.json')` reads the deployed file and replacing it needs no rebuild, as in `brain run`.
- The `brain new --static` layout uses the `--line` token instead of the nonexistent `--border` (B0302).

### Documentation

- SPEC states that `emit('ev', data)` calls the parent's `on:ev` handler with `data` as its first argument.

## [0.10.31] - 2026-11-19

### Fixed

- Local HTTP framing origins now validate the complete authority before entering the CSP, rejecting paths,
  malformed ports and policy delimiters through the existing B0796 diagnostic.
- The checker preserves UTF-8 boundaries in block ordering, rejects non-ASCII hex colors without a panic, and
  returns an ordinary error for incomplete split selectors while retaining valid Unicode selector values.
- The Node server revalidates unhashed public files and Markdown twins after deployments, matching static-host
  cache policy, and preserves the negotiated encoding on compressed conditional responses.

### Internal

- Verification now audits reachable Git history, checks the documentation index and runs focused production-cache
  regressions in a separate GitHub Actions job before the longer suites finish.

## [0.10.30] - 2026-11-19

### Fixed

- The generated `_brain/nginx.conf` splits a Content-Security-Policy longer than 3000 bytes into `set` variables the
  header joins back. A static site lists one inline script hash per page, so with about a hundred pages the CSP passed
  nginx's 4 KiB parameter limit and `nginx -t` failed with `too long parameter`. The served header is byte for byte
  the same.

## [0.10.29] - 2026-11-16

### Added

- B0135: a default or named import of something a `.jsbrain` does not export is an error. Before, `brain check`
  passed and a static build failed with only the chunk line (`no content for the paths() page …/_b/<hash>.js:1`).
- `brain add comp --props` writes the usual JS names as SPEC types (`arr`/`array` → `list`, `string` → `str`,
  `number` → `num`, `boolean` → `bool`, `object` → `obj`, `function` → `fn`) instead of rejecting them.
- The test `brain add comp` generates passes an `obj` prop the shape the component reads (`hist.rows.length` →
  `{ rows: [] }`) instead of `{}`, so it does not throw before real data is filled in.

### Fixed

- A prerender failure reports the error's message (`SyntaxError: … does not provide an export named …`), not the
  first line of its stack.
- `npm create @christianirack/brainllm <name> -- --yes` is accepted; this create tool never asks, so `--yes` is dropped.

## [0.10.27] - 2026-11-16

### Added

- A server module raises its B0910 execution ceiling in its header, `<meta server budget="steps:50000000 ms:5000">`
  (up to 100× the default), so a legitimate long job no longer has to be split across timers.
- `brain doctor` tries the tests a second time when their browser does not answer, and exits 3 with
  `"test":{"environment":true}` when that is the only failure, so a loaded machine is told apart from a failing test.

### Fixed

- B0134 no longer rejects a `watch` callback or a nested listener that reads a declaration below it: they run later.
  It still reports the effect body, the `watch` source getter and a callback with `immediate`.
- The server labels the B0910 `ms` overrun as `warning B0910: …` and no longer follows it with
  `BRAIN_ERROR: Operation failed`: it is a wall-clock warning and the work keeps running.

## [0.10.26] - 2026-11-15

### Fixed

- `brain doctor --timeout N` is accepted: 0.10.24 announced it, but the flag table still rejected it as an unknown
  flag before the doctor read it.

## [0.10.25] - 2026-11-15

### Fixed

- A static build of an `{#each}` or `{#if}` inside `<svg>` prerenders instead of failing with «c.replaceChildren is
  not a function»: the build-time DOM gives every node `replaceChildren`, which the SVG block template uses.

## [0.10.24] - 2026-11-15

### Added

- B0134: a top-level `fx`/`watch` that reads a `const`/`let` declared below it is an error; before, `brain check`
  passed and the browser threw «Cannot access before initialization», leaving the component empty.
- `brain doctor --timeout N` sets the test phase limit like `brain test`; a suite that runs out of time says so and
  names the knob, and the leaks line repeats the cause instead of only «the tests did not run».
- `brain.json` `"fallback": { "error": "…" }` sets the toast a failed event handler shows when its error has no
  message for people; before, it was always the English generic line.

### Fixed

- A B0910 steps overrun points at the line that spent the most steps instead of the last line checked, so a runaway
  loop is reported where it spins.
- An element inside `{#each}` or `{#if}` within an `<svg>` keeps the SVG namespace under `brain run`; before, the dev
  hot-reload path rebuilt the block template as HTML, so a `<path>` was in the DOM but never painted.
- `addEventListener`, `removeEventListener` and `dispatchEvent` are known Web globals (no B0111) for page-wide
  listeners inside `fx`.
- A custom property set per instance with `style:--c={…}` counts as declared for `var(--c)` (no B0302), and an
  element with its own `style:background`/`style:color` is not judged by B0408 against its ancestor's fill.

## [0.10.17] - 2026-11-14

### Fixed

- `brain test` and `brain doctor` stop at a folder that is another app (its own `brain.json`, `tokens.cssbrain` or
  `app.brain`); before, a parent app ran the nested apps' tests from the wrong root and failed.

## [0.10.16] - 2026-11-14

### Fixed

- The release publishes the launcher only after every platform package tarball is served by npm; before, an install in
  that window left the app without its compiler.
- When npm skipped the platform package, `brain` installs that exact version once on first run instead of failing.
- `brain.json` `"fallback": { "text": "…", "retry": "…" }` sets the fallback
  text and Retry label of every component at compile time; a component's `<meta fallback retry>` still wins.

## [0.10.13] - 2026-11-14

### Fixed

- `<meta budget="ms:N steps:N">` now raises the B0910 execution ceilings of the component's code (up to 100× the
  default); before, the compiler never passed it on and the runtime only allowed lowering them. B0909 accepts `steps`.
- In the dev overlay, B0910 `ms` overruns (a diagnostic; the page keeps running) show as a warning instead of an error.
- `<meta fallback="…" retry="…">` sets the label of the fallback's Retry button, so a Spanish app no longer shows
  "Retry".

## [0.10.11] - 2026-11-13

### Added

- `brain.json` `"csp": { "frameAncestors": ["'self'", "http://localhost:*"] }` lists who may embed the pages in an iframe.
  Without it pages keep `frame-ancestors 'none'` and `X-Frame-Options: DENY`; with it the CSP decides and XFO is omitted
  (`SAMEORIGIN` for `'self'` alone), in `brain start`, the Node server, `_headers`, nginx and Caddy output. Invalid entries
  are B0796.
- A `.jsbrain` can answer a deliberate 4xx with its message: `throw { status: 404, message: 'Not found', public: true }`.

### Fixed

- `{#each}` and `{#if}` blocks inside `<svg>` create their children in the SVG namespace, so charts are drawn.
- `<meta seo title={t('…')}>` is translated in `brain run` instead of printing the key.
- `brain run` sends `Cross-Origin-Embedder-Policy` and `Cross-Origin-Resource-Policy` with every script, so
  `*.worker.jsbrain` starts on the cross-origin-isolated dev page.
- `brain run` no longer reloads the page when files under `output/` or plain `.gitignore` entries change.
- Several `urlState` writes in one handler are applied together in one history entry; before, only the first survived.
- After a client navigation, `route()` already shows the destination URL and query when the new view mounts.
- `brain run` honors `server.timeoutMs` above 30 s for `load()` and lets a second request wait up to 35 s for a running
  `load()` instead of failing with a 500 after 5 s.
- The router no longer overrides an `aria-current` the author wrote or bound, and a link with its own query is current
  only on that query.
- The prerender DOM accepts `scrollIntoView`, `scrollTo`, `focus`, `blur` and `select`, so an effect that
  calls them no longer fails `brain build --static`.

### Changed

- B0910 explains that a plain `.js` import's time is charged to the next `.brain` line and names the ways out:
  a worker, `<meta budget="ms:N steps:N">` or, on the server, a plain `.mjs`.
- B0941 is reported only when the app has sign-in (`server/auth.jsbrain`, a session channel or a login view).
- B1301 no longer flags a loop that awaits a `Promise.all`/`allSettled` wave per iteration.
- The empty-braces error suggests an optional prop (`state:obj?`) when no default is needed.

## [0.10.6] - 2026-11-09

### Fixed

- Browser back/forward renders the destination view again: the router no longer passes a `precommitHandler` to `intercept()` on non-cancelable traverse navigations, which threw `InvalidStateError` and left the previous view on screen.

## [0.10.4] - 2026-11-09

### Fixed

- A plain `<meta name|property|http-equiv>` at a view's root moves into the page `<head>`, so `<meta name="referrer">` sets a per-page Referrer-Policy instead of staying in the body markup.

## [0.10.3] - 2026-11-06

### Fixed

- Worker database diagnostics retain finite driver causes, connection error kinds and operation phases without exposing private values. SQLSTATE categories and public error messages remain compatible.
- Workers recover from bounded pre-SQL pool contention without consuming a job attempt or replaying a statement. Shutdown cancels acquisition and backoff; other database errors remain fail-fast.
- Worker lease renewal and final database cleanup have finite deadlines, including CLI pool closure after a canceled query. Uncertain leases cancel their handlers without acknowledgment, and dropping a worker cancels its owned liveness and listener tasks. A stalled final pool close emits a private diagnostic and exits with code 2 instead of hanging.

- Headless test-page restoration recovers once from a closed CDP transport within the original deadline, retaining earlier results and resuming only tests that have not started. Navigation failures remain failures; transport errors after assertions begin cannot replay completed actions or restart the suite.

## [0.10.2] - 2026-11-06

Includes the webhook verification guide corrections recorded under 0.10.1. That source tag was withheld
from npm after its repeated backend verification exposed an incomplete statistics measurement fixture.

### Fixed

- TOAST read measurements retain every pooled connection, including connections added during checkout, before forcing statistics and reading the counter. One shared deadline bounds collection, flush and read. A deterministic pool-growth regression preserves the original read budget without sleeps or retries.

## [0.10.1] - 2026-11-06

### Documentation

- Clarify custom webhook verification for certificate and other provider protocols in the embedded guide. Distinguish built-in HMAC secrets and methods, optional declared headers, protocol-required checks, missing-secret route disabling and the unchanged Origin protection for unsigned public writes.

## [0.10.0] - 2026-11-06

Includes the typed input, server helper, discovery metadata, shutdown and migration preview fixes recorded under
0.9.1. That source tag was withheld from npm after its repeated Linux source verification failed.

- Filter filesystem access notifications before the bounded dev watcher queue, so source reads cannot cause false overflow recovery and reload a document during client navigation. Real mutation overflow still triggers recovery, and watcher errors retain their existing handling.
- Ignored runtime traces, logs, generated files and component tests leave capacity for source edits; uncertain paths, mixed renames, environment changes, symlink aliases and large notification batches remain admitted.
- Native watcher rescan notifications trigger full cache recovery even without paths or a full mutation queue, preserving changes the operating system could not report individually.
- Dev navigation fallbacks distinguish watcher overflow, server reconnection, redirects, response status, document mismatch and execution phase; caught exceptions reach the bounded existing browser-error relay without blocking recovery.

### Added and fixed

- Separate Apple native challenge/token/refresh endpoints. Native Apple challenge, token and refresh flows use a separate private audience list and one-use audience-bound nonces. Browser audiences remain unchanged.
- Custom raw route verification runs before the application handler. Custom verification runs a declared bounded server handler before a raw public write, preserving exact bytes, declared headers, deadlines and fixed failures.
- Read-only Postgres audit and anonymous HTTP conformity observations. The selected current database and role can be inspected read-only with bounded statements and proposals, without applying SQL, printing query values or changing cluster settings.
- Edge plan/check/audit compares delivery with the build contract. Bounded anonymous delivery checks compare the build contract with observed headers. Explicit Cloudflare changes require a reviewed origin/build/revision-bound plan and preserve unrelated rules.
- Optional Redis cache shares eligible public SSR entries. Public cached SSR can share bounded standalone RESP2 Redis entries with private runtime credentials, TTL, build/host/base isolation and safe miss degradation. DNS leases, headers and cleanup remain bounded.
- Basic-mode Google bridge gates declared events on consent. One reviewed per-environment destination receives declared consented event names and funnels. Denied/revoked events are not replayed; legacy tags remain compatible unless explicitly opted in. Setup is local and read-only.
- Opt-in startup data warmup prepares exact cached public SSR routes. A small exact public cached SSR working set can be read before readiness under one absolute module/data/cleanup deadline. Static output rejects the option; failures never continue behind a ready process.
- Frontend route parameter constraints share raw-segment matching. Exact route parameter and redirect predicates share a deterministic ASCII grammar and preserve raw matching across dev/SSR/SSG/SEO. Unsupported host exports fail explicitly instead of widening rules.
- Computed field backfills use reviewed resumable atomic batches. Deterministic declared field computation supports a read-only plan, exact approval binding, bounded atomic batches and checkpointed resume. Immutable migrations, row audit and original update timestamps are preserved.
- Named aggregates support deduplicated list and compound groups. Named aggregates group over the complete policy-filtered row set using distinct list elements or up to four dimensions with at most one list. Scalar keys remain compatible; compound keys are objects.
- Explicit systemOnly grants protect actions, transitions and operations. Actions, transitions and operations can require a verified operator-issued system key independently of roles. Roles named system, owner or admin do not acquire that authority and nested steps cannot broaden it.
- Explicit page-level attribution reduces repeated chunk signatures. The default per-file attribution remains unchanged. An explicit page scope removes compiler-owned browser chunk comments before hashing and compression while preserving page/discovery credit and authored/license bytes.
- Generic error pages use escaped locale-specific fallback copy. Four flat dictionary values customize generic fallback copy with locale/English fallback and a scoped stylesheet. Escaped content participates in the build signature; authored error pages and API responses retain precedence.
- Optional native Sentry reporting keeps messages and private maps out of public output. Explicit consented browser error coordinates use owned deterministic debug IDs, private generated-JavaScript maps and a bounded Node HTTPS tunnel. No automatic artifact upload or static conversion occurs.
- Native field-vitals aggregates are independent of behavior analytics. An explicit production Node/native collector stores daily declared-pattern/metric aggregates, not visitors or raw URLs. Shared quota, atomic capacity, lazy retention and read-only reports expose statistical limitations.
- Bounded author tools add bench, adopt audit, connect and practice inventory. Anonymous HTTP bench, source-metadata adoption audit, real local MCP handshake and diagnostic practice pagination expose observed evidence with strict bounds, without source execution or client configuration writes.
- Per-view quality recommendations reuse real build and save evidence. Existing quality/build/save engines project bounded dependency-aware findings and actual artifact bytes into per-view review actions. They do not judge screenshots, synthesize images/pages or infer browser speed.
- Job input and unknown-role failures retain bounded private causes. Job backend input failures retain field and handler location metadata; undeclared authenticated roles produce a bounded fixed private cause without exposing identities. System-key audit attribution follows its immutable key record.
- Doctor uses matched production inputs for budgets and static consistency. Artifact budgets, static consistency and signatures use the same isolated production inputs as build. A separate placeholder-only SEO assessment cannot silently inflate production bytes.
- CAPTCHA diagnostics distinguish proven production test bindings. Declared missing secrets are reported without values. Proven mounted/declared public test site-key bindings refuse production before database setup, respecting overwrites, scopes and incomplete discovery.
- Conservative performance warnings expose structural review opportunities. New native warnings report specific structural traversal, serial await, item-dependent declared GET and proven DOM layout patterns. Guidance is conditional and makes no purity, exact query-count, timing or safe-rewrite claim.
- B0225 warns about mixed eager and lazy uses of the same component. B0225 warns when the same imported component is used both eagerly and lazily, with lexical scope awareness. It does not remove deferred bytes from the conservative route budget.
- Lazy visibility recovery and custom vitals same-origin handling are hardened. A lazy visible import can resume correctly after hidden-document transitions and removes all owned listeners on completion/disposal. Custom vitals endpoints are pinned to the actual same origin even with a foreign base element.
- Live SEO preview, sitemap diff and bounded family sampling improve review. Live preview inspects exactly one anonymous HTML response, while sitemap diff preserves missing-path verdicts. Live crawling uses shared time/request/byte bounds and explicit incomplete errors; title advice avoids substring-only job metadata false positives.
- New theme scaffolds include print and forced-colors defaults. New themes retain browser forced-color semantics and add basic print layout rules without enabling global content-visibility or rewriting existing authored themes.
- Operator MCP parity preserves CLI verdicts and bounded child ownership. New operator tools retain exact CLI reports and apply confirmation through owned current-app children. HTTP clients share four native DNS leases across MCP calls and bounded teardown; Sentry close also cancels admitted partial bodies.

- Optional contract drift explains the explicit approval boundary: `safe:true` does not authorize automatic migration, and even added optional fields require a reviewed `approve-contract --apply`.

- Per-use literal booleans prune inert static UI branches in already-inlined production components, preserving dynamic and owner-sensitive conditionals. One SVG fixture measured 377 to 310 gzip bytes for its component module; this is not a universal route saving.

### Tests

- Generation benchmark specification sizes count UTF-8 bytes instead of JavaScript string units; historical result artifacts remain unchanged.
- Navigation focus acceptance verifies both the heading and polite announcement within the original document for button and link navigation; an unexpected full reload fails immediately instead of retrying the action, with bounded reload reasons and server/browser failure context.
- Browser acceptance and both benchmark launchers wait for a complete debugging port and live bounded discovery, including Chromium endpoints with or without a browser UUID, within their existing startup budgets.
- TCP and Unix socket fixtures restore blocking mode after accepting from a nonblocking listener, preserving bounded request reads on platforms that inherit the listener's mode.
- Backend CLI acceptance observes an active SQL-blocked request against an unresponsive owned database connection, then requires bounded SIGTERM exit, closed database connections, a released listener and a successful restart on the same port.

### Upgrading

- Upgrade the compiler and all generated npm pins together. Review `brain upgrade` and regenerate deployment previews before replacing native processes. Framework migrations 0028–0030 require a compatible binary; inspect the rollback boundary and backups before applying them. Older binaries must continue to refuse unknown applied migrations.
- New performance and mixed eager/lazy advice starts as warnings with no automatic semantic rewrite. Optional WebMCP advice alone can be set to off/info/warning; security, confirmation and tool contracts retain their existing levels.
- Redis, Google basic mode, startup data warmup, raw route constraints, Sentry and native document-performance aggregates are explicit opt-ins. Static builds remain portable and refuse options that require Node/native services. Existing authored themes are not rewritten.
- Sentry needs a private runtime DSN and separately reviewed private artifact upload; it does not include a provider SDK or upload credentials. Native vitals stores declared-pattern aggregates and cannot establish exact p75, unique visitors or trusted samples. Both require explicit analytics consent for browser capture.
- Large live crawls now fail explicitly at shared observation/inventory bounds. Split them into smaller `--path` batches instead of treating a truncated observation as a passing audit. A benchmark observation does not establish a cold/warm cache state.

## [0.9.1] - 2026-11-05

- Typed action, transition and operation inputs accept record metadata names such as `id` as ordinary values; `$input.id` resolves within the input namespace while resource columns and JavaScript prototype names retain their restrictions.

- Pure range and text helpers work in job and route handler graphs, including imported server helpers, without false B0792 diagnostics or browser-only runtime admission. Already server-only sources receive a browser-only usage fix instead of redundant metadata advice.
- Generated HTML describes BRAINLLM as an ultrafast frontend and full-stack web compiler written in Rust; npm discovery metadata names JavaScript, Node.js, SSR, static sites and SEO while explicit compiler branding opt-out remains respected.
- Native backend shutdown bounds socket, worker and pool cleanup by the drain deadline; CLI runtime teardown cannot wait indefinitely for blocking tasks, and PM2 previews cover declared backend and queue shutdown budgets.
- Framework migration previews expose the rollback boundary and pending versions; applying a newer framework migration warns before SQL changes, while checksum and newer-schema startup refusals stay enforced.

### Tests

- Execute every documented pure native helper in direct and indirect job/route graphs; check real CLI acceptance and verify list/text runtimes load only on browser routes that use them.
- Reconcile compressed route growth with identical synthetic inputs on 0.8.12 and 0.9.0; keep project budgets and default signatures unchanged.
- Reproduce held-connection pool shutdown and undersized PM2 timeouts before the fixes; verify migration previews do not execute pending SQL and real native shutdown exits without forced termination.
- Match production diagnostic privacy assertions to their own call site when database tests log concurrently.
- Source CI omits test debug symbols before offline native packaging and reports subprocess timeout causes, preserving production-install assertions and deadlines.
- Queue liveness acceptance requires a healthy completed doctor report instead of searching partial output; its bounded probe uses the registry smoke's existing doctor budget and reports process metadata.
- Backend CI selects an owned browser wrapper for doctor acceptance, matching the full source verification setup without changing consumer browser settings.

## [0.9.0] - 2026-11-05

- Explicit compilerBranding:false removes generated visible and hidden compiler attribution, links and headers while defaults stay enabled and authored/third-party bytes remain unchanged.

- GitHub Pages static preset emits a root .nojekyll and 404 fallback, validates the origin/base contract and prepares a reviewed deployment workflow that uploads dist only.

- Production diagnostics preserve fixed framework causes separately from backend availability; PM2 previews supervise the native executable directly and fuzzy-search cancellation logs actionable metadata without query values.

- Lighthouse process failures and incomplete category reports fail explicitly; quoted Chrome flags and CHROME_PATH support explicit container setup, including both valued-option spellings.

- Component test steps, accessibility audits and runtime feedback stay bound to their registered document in headless Chrome and Viewer; navigation preserves named failures, discards interrupted measurements and restores only assertions that have not run.

- Owned browser tab cleanup waits for confirmed target removal within a bounded deadline, preserving other tabs and the caller timeout instead of racing Chrome close acknowledgements.

- Generated SSR WebPage graph URLs retain the app base, and request image overrides update generated primary images while authored JSON-LD and legacy Twitter head overrides remain authoritative.

- Automatic breadcrumbs start at one language-specific home while shared WebSite and Organization graph identities remain stable.

- Blank optional SEO strings are omitted from SSR and generated schema/article facts without filtering numeric or boolean values or rewriting author JSON-LD.

- Social image URLs preserve app bases and existing escapes, resolve relative references against the canonical page, and agree across prerender and SSR.

- Node SSR executes compiler-owned `.jsbrain` chunks through both module-hook implementations, including direct, mounted and relative imports, while external modules retain their normal loader.

- Static error fallbacks and direct document aliases retain their selected page CSP, opener and cache policy, including encoded names and own output extensions; asset policies remain separate.

- Node serves `.brain`, `.jsbrain` and `.cssbrain` with document security and correct MIME types, including clean routes, Markdown canonical twins and encoded error aliases.

- HTML HEAD responses preserve cached GET nonce policies through subsequent revalidation instead of issuing a policy for an unsent body.

- Literal translation calls without placeholder arguments do not retain unnecessary reactive effects; reactive placeholders and user-defined helpers retain tracking, and each render reads its current locale.

- Managed brandbook messages participate in locale extraction with stable dictionary identities and read-only builds; untouched draft prompts stay in the editable contract while public drafts use a concise pending notice. Technical token categories and CSS contexts retain their source values.

- Direct component prop IDs and ID references preserve caller identity, while local IDs, grouped literal IDs and ARIA/HTML references retain per-instance encapsulation; static doctor detects duplicate IDs and missing document ID targets.

- Locale extraction preserves numeric addition as one placeholder instead of changing sums into string concatenation, including grouped expressions in visible attributes.

- Computed prerender lastmod metadata reaches each sitemap entry as well as the page head and JSON-LD, with empty dates omitted and no file-time inference.

- Headless test-document navigation fails the named test with its file and relevant repair, restores the same test list for remaining assertions, and closes owned tabs without discarding other files.

- Native OAuth start relays the exact LinkedIn HTTPS authorization 303 through the Node gateway while retaining same-site protection for other methods, paths, statuses and redirect targets.

- Invalid creation policy guidance names the project's declared roles and conditional relational-owner alternatives from its real reference fields, without modifying permissions.

- Localized links normalize trailing-slash lookup and preserve existing language prefixes across build, browser and SSR; root-relative canonicals use the same translation table.

- Prerender load initializes its page locale and runtime dictionary before server imports or data loading, preventing previous/default-language content from leaking into localized static pages.

- Native non-bubbling event handlers run on their element with owned cleanup and shared error handling, restoring dialog close/cancel, disclosure, validation, pointer and media behavior.

- Server capabilities use compiler-owned AST metadata for build/dev load, route enumeration, forms and exact RPC mapping; comments, strings and nested functions cannot activate hooks, and ambiguous or incomplete dev RPC inventories fail closed.

- Lifecycle control commands accept an explicit project directory from any working directory, rejecting invalid targets without falling back to the current app.

- Doctor validates a fresh isolated production build and its SEO/static assets without replacing a site's active dist/; temporary output is private and removed on success or failure, with all acceptance gates retained.

- Successful reloads advise when source timestamps are newer than the compiled output or freshness analysis is incomplete; reload stays read-only and never silently builds production source.

- Captcha diagnostics detect public test secrets selected for production without exposing their values, including Turnstile pass/fail/spent fixtures; testing guidance no longer assumes the provider's dummy hostname matches localhost.

- `Dialog dismissible` optionally closes on deliberate primary backdrop clicks while preserving native focus/Escape, URL state, drag containment and listener cleanup; deferred initial URL sync preserves immediate open actions.

- `brain add comp --blank` creates minimal noninteractive markup while retaining typed props and a colocated test; MCP supports the same option and rejects it for unrelated kinds.

- Absolute HTTP(S) anchors marked `rel="external"` can target a separate site on the same origin without a false broken-build link; navigation remains native and static doctor reports the destination as unchecked.

- Browser tests preflight their current local Brain import graph before starting or reusing dev, so a previous valid component cannot hide a new compilation error; unrelated components do not block selected tests.

- Generated build attribution links the compiler landing across robots, static/dynamic sitemaps, own code/styles, documents, host hints and deterministic metadata for binary/protocol assets, before hashes/SRI/compression.

- New sites include a living `/brandbook`: explicit editorial decisions and evidence, current source tokens/UI inventory, shared check/dev/build preparation and a complete LLM authoring guide.

- Public raw JavaScript/CSS keep their authored directories so relative dependencies remain valid; SEO sees planned immutable public assets before link validation.
- Builds reject symlinked or special public assets before output writes, preventing outside-file copies, directory cycles and blocking special-file reads.

- Wholly zero-JavaScript static sites omit unused build-time framework modules while preserving explicit document resources and public downloads.

- Generated component tests provide typed required-prop samples from metadata instead of mounting an empty object, while preserving component defaults and optional props.

- Route ledgers expose service-worker bytes separately from page JavaScript and charge public JS/CSS plus relative module dependencies from the final artifact.

- Running static gateways refresh build validators, headers and redirects after output replacement, preventing stale HTML 304 responses after a rebuild.

- Static doctor audits fresh emitted HTML/SVG, CSS and literal module resources for missing files, broken anchors/symbols, server artifacts and final SHA-384 integrity; incomplete analysis fails explicitly.

- Static packaging can separate fonts and omit precompressed siblings or host configuration hints without removing required runtime assets.

- `seo.siteName` sets the public display name independently of the package identity; assistant discovery links to HTML when Markdown twins are disabled.

- Explicit `csp.formAction` permits native forms to declared external HTTPS origins in static and SSR output, with fail-closed validation and a documented no-JavaScript pattern.

- Static output supports configurable JavaScript, CSS, image and other asset folders, separate stylesheets and fast/small precompression profiles while preserving portable references, SRI, cache hints and measured payload budgets

- New app and static starters keep the exact compiler pin in production dependencies, so npm ci --omit=dev retains the executable required by generated build/start/backend/worker commands; existing project manifests are preserved

- Google Sign-In setup reports configured browser origins per environment in doctor and selected origins at backend startup, with explicit provider registration steps and no credential output or implied external verification

- Server function documentation explicitly states that page guards and middleware do not authorize RPC endpoints; functions must check their authoritative identity and resource policies

- Backend contract approval admits its documented --only selector, while migrate rejects ignored --resource and non-approval operations reject --only before database work

- Backend deployment guidance explains optional-field contract approval, read-only preview and per-resource application instead of implying unsupported migrate dry-run flags

- Generated credit signatures preserve app margins and add the bottom safe-area inset to their padding so device home indicators do not cover the attribution

- Open-redirect guidance explicitly explains why a bare slash plus a runtime value is unsafe and recommends a fixed same-origin path prefix

- B0816 warns when a native route handler reads an undeclared literal request header through a proven alias; unknown keys, mutations and escapes stay conservative and forwarding remains explicit

- Production HTML uses the concise `<!-- by BRAINLLM https://chrisifm.github.io/BRAINLLM/ -->` source attribution next to the generator meta tag, including minified pages and server templates

- Complete POSIX verification uses a nonblocking kernel lease per physical Cargo target, including Cargo configuration; competing runs exit 75 before compilation and the lease follows the actual command through exec

- Chrome CDP disconnects now name the closed browser transport and provide bounded-concurrency retry guidance for call, send and receive failures; transport cleanup and no automatic replay are preserved

- New app and static starters keep reproducible docs/app pages out of Git while preserving authored notes as source; explicit documentation generation and stale-document guidance preserve the project Git policy

- Disposable backend acceptance excludes the explicitly manual release-profile AVIF cost measurement while retaining all database-dependent ignored tests

- CI runs the disposable-Postgres backend integration and real-binary HTTP gates in a separate required verification job, rather than relying on ignored workspace tests

- Static HTML, Markdown copies and generated social images keep encoded URLs separate from decoded physical filenames, so spaces, Unicode and literal percent signs work on ordinary HTTP hosts

- Build output rejects unsafe route dot-segments and file/directory collisions, refuses symlinked destinations, and removes stale symlinks without traversing external directories

- Portable static export with `brain new --static`, `brain build --static` and persistent `output:static`: ordinary minified HTML/CSS/JS and SEO files, with fail-closed server dependency checks and an embedded static-site guide

- Google and Apple sign-in preserve their popup opener policy across client navigation, streamed SSR and conditional 304 responses; entering or leaving a popup-enabled document uses a full navigation, while 304 keeps the cached CSP nonce
- Public media responses stream with Content-Length, strong content ETags and validated If-Range support in both production servers, including full GET, HEAD, partial responses and separately negotiated precompressed files; Node hashes asynchronously and both servers keep the validated descriptor through transmission
- HLS and DASH manifests keep their public directory and revalidate so relative playlists and segments resolve without stale playlists; the service worker bypasses streaming manifests and Range requests, and Node and Rust servers send registered media types for playlists, fragmented MP4, DASH, transport streams and captions

- Explicit `csp.mediaSrc` and `csp.workerSrc` permit blob playback and worker URLs or exact HTTPS origins independently; invalid entries remain B0796 and omission preserves existing CSP fallbacks

- Dev compilation validates exact source content before cache hits, so equal-length edits with restored timestamps cannot serve stale code and metadata-only saves reuse compiled output

- Long preload lists retain critical styles within a 2048-byte Link budget in static host headers and SSR; SSR uses the same bounded selection for 103 hints and logs omitted counts

- Public unique slug fields accept explicit `access: { write: [roles] }`, making the B0794 fix usable while private and write-only slugs remain invalid

- `brain check` checks every positional target and rejects unsupported file extensions with exit 2 instead of parsing plain JavaScript as component markup

- Native sign-in keeps optional provider name and picture hints through session reads, refresh and SSR; Google and LinkedIn normalize signed token hints, Apple keeps its first-authorization name, and migration 0027 preserves existing identity names without changing account linking or JWT claims

- Bounded native `range(from,to)` and `text.fold/distance/fuzzy` helpers work in browser and server code without imports, with explicit integer, Unicode, candidate and edit-distance limits

- The SSR DOM shim preserves the native Node event brand, so native EventTargets and WebSocket remain usable after rendering; shim dispatch retains bubbling and cancelable-event semantics

- Static/form/Markdown fast paths retain matching Node route guards and middleware; dev serves explicit extensionless public verification files before app-page fallback while preserving matching security chains

- A dev backend that misses its startup deadline is killed and reaped before returning, matching normal owned-child shutdown

- `brain data defaults` previews and explicitly fills defaults missing from already-approved stored rows in atomic bounded batches, preserving existing values and cleared nulls unless `--include-null` is selected

- Defaults must satisfy their field patterns before a resource or job contract is accepted, protecting both migration backfills and explicit default repairs
- CLI options that require values reject missing ones before work starts; shared `-q`, spaced `--progress` and `--` termination no longer become unintended positional targets
- Full-text search probes stop at the first authorized filtered match before deciding whether typo fallback is needed, avoiding a redundant full count while preserving exact requested totals
- B0749 no longer mistakes ordinary public enum categories for publication state; named state fields still warn whether required or optional
- Explicit backend migration retires obsolete generated reference mirrors even when the recorded contract is unchanged, preserving stored JSON and leaving pending unapproved changes untouched
- The API-key response example now states its row-ownership assumption and distinguishes ordinary response projection from system-key privileges
- Generated native nginx configurations route exact health aliases through the frontend gateway, avoiding backend 404s under the general `/_brain/` prefix while preserving ordinary native API routing; Rust static and dev gateways translate those aliases to canonical probes for GET and HEAD

### Upgrading

- B0816 is advisory: use ctx.user for authentication, or explicitly declare a safe lowercase request header in its route contract. Existing handlers are not blocked and no headers are automatically forwarded.

Correct any default that contradicts its field pattern before serving. Run `brain backend migrate` before starting the native backend; migration 0027 adds optional provider profile columns and preserves existing identity display names.

### Tests

- Generation benchmark help exits before binary, filesystem or provider work; both help flags are covered without invoking a model.

- Codex generation benchmarks distinguish non-terminal CLI diagnostics from tool calls, retain strict completed-turn/output checks and stop queued generations after an infrastructure failure with exit 1
- LLM release gates reject partial or inconsistent cohorts, share frozen-run validation with matched comparisons and isolate Codex baselines by provider, model, reasoning effort and mode

- Browser benchmark CDP setup probes readiness before creating a target and bounds connection, pending commands and protocol waits; pending commands reject when the owned connection closes

- The stage CPU accounting regression generates bounded per-thread CPU work instead of assuming a wall-clock busy loop receives uninterrupted CPU time; its accounting assertion is unchanged
- The runaway probe regression keeps its two-second work ceiling in process CPU time, preserving functional growth assertions without charging host scheduling delays

## [0.8.12] - 2026-11-03

Upgrade with `npm install -D @christianirack/brainllm@0.8.12 --save-exact`, then run `brain backend migrate` before serving: migration 0026 admits the `apple` and `linkedin` identity providers.

- Sign in with Apple: `APPLE_CLIENT_ID` (Services ID), optional `APPLE_APP_ID` and `APPLE_REDIRECT_URI` enable `/_brain/auth/apple/challenge`, `/_brain/auth/apple` and `/_brain/auth/apple/notifications`, and `brain recipe apple-signin` prepares a popup adapter; a verified address Apple hosts links an existing account, a private relay address never does, and consent revocation or account deletion ends the account's sessions (docs/APPLE-LINKEDIN.md)
- Sign In with LinkedIn: `BRAIN_AUTH_LINKEDIN_CLIENT_ID` and `BRAIN_AUTH_LINKEDIN_CLIENT_SECRET` enable `/_brain/auth/linkedin/start` and `/_brain/auth/linkedin/callback`, a server-side OpenID Connect code flow that works over http on localhost; `BRAIN_AUTH_LINKEDIN_REDIRECT_URI` may be the native callback or a page of the app that relays `code` and `state` to it; a LinkedIn address never links an existing account
- `platform.access` in `brain start`: nothing is limited by default; `perMinute` budgets page renders, form posts and `/api`, `/_brain`, `/s` per client address (429 + Retry-After) and `concurrency` caps them in flight (503, no queue), both checked before the body is read or the backend is asked; static and cached answers carry no budget; `mode: 'own-host'` makes the native API answer its own site only (B0752): other sites, foreign host names and scripts without browser evidence are refused while pages, API keys, provider callbacks, signed webhooks and short links pass, with `origins`, `hosts`, `ips` and `local`; refusals and limited requests are logged with their source and `/_access/sources` on the machine lists the refused addresses (`docs/backend/access.md`)
- migration 0026 admits the `apple` and `linkedin` identity providers and stores the display name a provider shares; run `brain backend migrate` before serving
- `brain backend approve-contract` classifies a wider enum as safe, and a narrower enum as safe when no stored row holds a removed value
- `brain backend approve-contract --only <resource>` approves and applies just the named resources and reports the other changed ones as pending
- `brain backend approve-contract --apply` writes the default of an added field into every stored row that lacks it, so an added required field with a default no longer fails
- the server service `brain add resource` generates reads object-form fields such as `{ type: 'str!', unique: true }` and fields with an access modifier such as `'str! private'`, instead of throwing on `endsWith`
- `brain jobs enqueue <queue> '<json>'` takes a single positional JSON argument as the payload, `brain jobs --help` shows `--payload '<json>'` with an example, and a payload error names the fix (pass the JSON with --payload)
- B0814 accepts browser navigation to an external destination, such as a payment checkout, when the URL is checked against a host that `brain.json` → `"redirects"` lists (`if (new URL(url).host === 'checkout.example.com')`), and to a URL the app's own server answered (`const { url } = await checkout()`, or `.json()` of a fetch of a fixed same-origin path); every other runtime URL still warns, and an unlisted host is named in the message
- a field visible to named roles only (`visible: ['admin']`) can be a declared query filter (B0735 no longer refuses it): those roles filter by it, and any other caller, signed in or not, gets the same 422 as for an undeclared filter

## [0.8.11] - 2026-11-02

- the dev server's `/sitemap.xml` and `llms.txt` stop rendering pages after 3 seconds and list the remaining URLs without their head, and the log says how many pages were rendered
- the B0710 fix says that a same-origin path with a fixed first segment, such as `redirect('/posts/' + slug)`, passes, and that a bare `'/' + value` can become `/\host`

## [0.8.10] - 2026-11-02

Upgrade with `npm install -D @christianirack/brainllm@0.8.10 --save-exact`, then run `brain backend migrate` before serving: backend lists now read a new `query_keys` column.

- every operation step with an id applies the resource's read policy and answers 404 for a row the caller cannot read, as for a missing one, and an `upsert` step whose key matches such a row answers 403 and rolls the operation back; B0809 warns where a role cannot read every row a write step targets
- `route-failed` names the error class, the app file and line that threw and, when the backend client raised it, the backend's status, code and field names; never the message
- `backend-request-failed` carries the answer's error code, such as `OVERLOADED` when every route executor is busy
- a `captcha-unavailable` log line names why the captcha could not be verified, such as `secret-not-set`
- B0740 and B0743 log each refused origin once until the server restarts
- outside production, an allowlist that names an `http` loopback origin also admits every other `http` loopback origin on any port; production still allows exactly the listed origins
- B0812 warns when a server route reads `process.env` instead of `ctx.env`, or reads a variable `.brain_env` declares only under `[production]`
- B0813 warns when an operation `debit` step takes its `subject` from the input or an earlier step instead of `$user.id`, which lets anyone the operation admits spend another person's credits
- `brain test` and `brain doctor` retry once when the browser connection breaks, and a second failure names probable machine load with the 1-minute load average
- `_brain/nginx.conf`, `_brain/Caddyfile` and `brain deploy config nginx` refuse `server.mjs`, `_server/`, `_brain/`, `_headers`, `_redirects` and dot files other than `.well-known`, from one list the static handler and the Node server also follow
- private paths are refused in any letter case, so a case-insensitive disk cannot serve `/_SERVER/`
- a build with server code says at the top of `_headers` that it must not go to a static host, which cannot refuse a path
- bound `xlink:href`, `cite`, `<object data>`, `background`, `longdesc`, `manifest`, `codebase`, `icon`, `ping` and each `srcset`/`imagesrcset` candidate drop `javascript:`, `vbscript:` and non-image `data:` URLs (B0213), in the browser and in SSR
- the checker reports a dangerous literal in the same attributes, each `srcset` candidate included
- a bound iframe `srcdoc` without `sandbox` (or with `allow-same-origin`) is B0210: it would render the value as a same-origin document
- prerendered JSON-LD, page props and route data escape `<`, `>`, `&`, U+2028 and U+2029
- the dev load log describes a rejection that is not an `Error` instead of printing `[object Object]`
- an fx error during a server render is logged with the request's time, id and route, and a 429, 503 or temporary load failure logs `NODE_TEMPORARY_ERROR`
- `<select multiple bind:value>` binds an array in both directions
- the dev load sidecar exits quietly instead of printing `EPIPE` when its reader is gone
- `brain test` adds `toBeFalsy`, `toContain`, a `.not` form for each matcher and `waitFor`, and a browser test that imports a `<meta server>` module gets an error naming `stub()`
- a `GET` through `ctx.backend` asks again on a refused or reset connection or a 502, 503 or 504 with no code, `DRAINING` or `OVERLOADED`, honoring `Retry-After`, until one second before the load timeout; writes and backend error codes are never repeated
- client navigation restarts instance ids, so a layout element keeps its `id` instead of gaining a `~2` suffix
- a `<X lazy/>` that became visible releases itself and its parent on unmount
- the B0901 fix names a primitive an app can call, the escape B1311 proposes is accepted as a safe RegExp source, B0408 lets an unresolvable background hide the ancestor fill, and B0304 and B0305 substitute only an exact color or spacing token
- a dynamic `import()` in statement position is named in the parse error and in the docs
- `brain add --props` accepts bindable props
- a route within max(2%, 256 bytes) of `budget.viewKB` passes with a warning, per-request pages count gzip-compressed like prerendered ones, and every budget message names the environment it measured
- the not-found page carries only site nodes, per-request pages get the `WebSite` and `WebPage` graph with the request URL, `brain seo` no longer reports a per-request title or description as missing, and llms.txt names a per-request page by its route
- page URLs and a literal root-relative canonical keep the built origin and follow `seo.trailingSlash`
- `brain seo` warns when `dist/` is older than the sources and explains that it takes the domain from the build
- `brain seo` warns when a JobPosting title names the hiring company
- B0710 rejects a redirect target built as `'/'` plus a runtime value, `//host` or `/\host`, and client guards and `form()` refuse the same targets; B0814 warns when browser navigation goes to a URL built at runtime
- `brain fix` writes only inside its target and skips files with uncommitted changes unless `--force`, and a relative target works
- a form's `_brain` id must be exactly `<hash>/<name>`; anything else answers 400 and never runs the function
- RPC and form rate limits count only a function that exists, keyed by `<hash>/<name>` and the client address; unknown names answer 404/400 without a rate-limit entry
- RPC and form posts call only a view's `server:` functions, in production and in `brain run`; `load`, `seo` and the module's other exports answer as an unknown function does, so a page's data stays behind its guards and middleware
- the rate-limit map is capped at 50 000 entries (oldest window first) and long keys are stored as a digest
- the native analytics limiter tracks at most 50 000 visitors and evicts the oldest window first, in constant time
- the browser router drops a prefetch rank when its link leaves the queue and on every new page
- `brain run` keeps at most 1000 inspector batches and 32 MiB in /@brain/metrics, besides the 5-minute window
- `brain start` imports the app's server modules before `brain:ready` (at most 15 s), so the first request is warm
- a cached route whose first answer is not 200 replays that answer instead of running `load()` a second time
- backend lists filter, sort, count, facet and aggregate on `query_keys`, an inline generated copy of each document's keys, instead of opening every stored document; run `brain backend migrate` before serving this version, which refuses a database without that column with `BDB_SCHEMA_DRIFT`
- `/_brain/health`, `/_brain/health/live` and `/_brain/health/ready` answer on the web port also when `BRAIN_BACKEND_URL` is set

## [0.8.9] - 2026-11-02

Upgrade with `npm install -D @christianirack/brainllm@0.8.9 --save-exact`.

- `brain run` no longer reloads the browser when `logs/` or `docs/app` change
- a real file or prerendered page wins over a route parameter at the root, so `views/[code].brain` no longer answers 404 for `/favicon.svg` or `/login`
- B0808 warns on `update` without `read`, B0809 on an operation step that reaches rows its role cannot read, and an anonymous denied read answers `401 SIGN_IN_REQUIRED` instead of 403
- a native 503 says why it happened instead of always blaming authentication
- B0810 rejects `notFound()`, `gone()`, `redirect()` and `deny()` called without `throw`; existing code with that mistake stops building
- a rebuild keeps the previous chunks for one day, so a running server and open tabs survive it
- `leave()` asks before leaving a dirty form under `brain run` too
- a failed live SEO audit closes as failed and names a fix that exists
- a declared `PORT` is kept: `brain` stops only this project's previous brain, and names any other owner of the port and leaves it running
- `csp.frameSrc` and `csp.scriptSrc` in `brain.json` add origins to the policy, and B0811 warns on a literal iframe or script outside them
- `brain doctor` names each failed test with its file and first error line
- `job-failed` logs the backend's status, code and field messages when the backend client raised the failure
- a job may declare an empty schema, `{}`, and take no payload
- a system key may list one account's rows with `?owner=<id>`; any other caller still gets 422
- an undeclared name in a prop default is B0111, and for a `str` prop the fix says to quote the text; existing code with that mistake stops building
- B0792 reports a job or route handler whose imports need the browser runtime, before its worker or route starts, and the startup error names the module to fix
- `brain jobs enqueue` no longer requires `--payload`; it defaults to `{}` and the job's schema still validates it
- a backend that cannot be reached logs its transport cause again

## [0.8.8] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.8 --save-exact`.

- a cookie the browser cannot decode (`Cookie: foo=%%%`) keeps its raw value instead of answering 500 on every page, and an unparsable `Host` answers 400
- `<select bind:value>` shows the bound value when its options come from `{#each}` or `{#if}`, also when they mount or change after hydration

## [0.8.7] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.7 --save-exact`.

- a captcha secret written in `.brain_env` resolves like every backend setting; B0790 and a startup warning report one that is missing
- `brain run` accepts an app session (`BRAIN_BACKEND_SESSION=app`) of any shape instead of answering 503 on every view with a `load`; the log keeps the cause of a 503; a leftover backend cookie no longer reaches the backend in development

## [0.8.6] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.6 --save-exact`. The default limit per address is now 10 requests per second with a burst of 300: define `limits` in server/platform.jsbrain if you need another. Clients that write `readonly` or `private` fields through `/batch` or `/upsert` now get an error.

- `/api/<resource>/batch` and `/upsert` reject `readonly` and `private` fields from clients that are not the system; a client writing them now gets an error
- `access: { write: [roles] }` on a field; `pattern` also applies to `list<str>` elements and `obj` keys
- `constraints: { unique: [['$owner']] }` and `perOwner: { except: [roles] }`; B0794 warns on a unique field any user can claim
- removing a `ref` field or changing its target or action retires its column, key and trigger on approval; removed filters and sorts drop their indexes
- list `count`, aggregates and facets read a large document once per row; equality rechecks only values that fill the text key; `?fields=` is trimmed in SQL
- `brain data prepare|maintain`: dry run by default, statistics for declared filters, batched lz4 rewrite and a buffer gate
- `ctx.backend.operation(name, input)`, the `operations.<name>:write` key scope and `debit` steps inside operations
- the CSP opens to the provider a captcha contract names; `brain recipe captcha`; `ctx.backend.login` and `signup` take `{ captcha }`; a one-use `login_grant` lasts 5 minutes; `operator_key_env` lets an operator skip the check; it fails closed
- `BRAIN_AUTH_IDLE_SECONDS`, `session_seconds` per role, `GET /_brain/auth/sessions` with revocation, `POST /_brain/auth/reauth` and `reauth` on routes; B0799 reports session controls that do not apply
- a read refused with 429 or 503 answers 503 with no opt-out; a refused connection (28000, 28P01) answers 503 with `Retry-After: 5` and no stack
- a cold page fills once for concurrent requests; pages and the backend answer HEAD with the validator of GET; anonymous reads revalidate with their ETag
- the default limit per address is 10 requests per second with a burst of 300; set `limits` in server/platform.jsbrain to choose yours
- a visitor who leaves during `load` is logged as info; each stderr line is written in a single call; a failed service worker check stays quiet
- `brain edge plan` and the MCP tool `brain_edge_plan` print a read-only cache plan for a CDN
- a tokens sheet of up to 8192 bytes goes inline in `<head>`
- a page leaves sitemap.xml and llms.txt only for `robots` in its `<meta seo>`, no longer for the word noindex anywhere in the file
- B0505 warns when `keyword` or `canonical` sits on a page its folder guard keeps out of search; a public page that redirects some visitors does it in `load()`; `brain add view` omits both under a guard
- the credit line and the shared tokens sheet do not spend `budget.viewKB`
- B0111 says how a handler receives the event

## [0.8.5] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.5 --save-exact`. A site rendered per request rebuilds with its public origin to get its sitemap (`brain build --site`, or `PUBLIC_SITE_URL`).

- `/sitemap.xml` takes the origin from the manifest and lists public pages rendered per request, as does llms.txt
- B1900 stops a build whose sitemap would list no URL; `brain seo audit --url` reports it on a live site
- `sitemap()` of every view runs at once, an expired list is served while the next is prepared, and a view that fails keeps its last good list
- every generated page ends with a small "By BRAINLLM x.y.z" line linking to the home page; `seo.credit: false` removes it
- generated ids restart for every server render, so a page repeats its ids and its size
- uploads named DOCX, XLSX or PPTX need the package manifest of that format; otherwise they count as ZIP
- a read from `ctx.backend` waits up to about 4 seconds when the backend refuses the connection; writes never repeat
- `backend-ready` and `worker-ready` carry `version`; `backend-request-slow` carries `resource`; `brain start` also writes warnings and errors to stderr
- B0778 in `brain doctor`: accounts hold a role that server/auth/roles.jsbrain does not declare
- B0722 and B0727 know the `BRAIN_JOBS_SYSTEM_KEY`, `BRAIN_ROUTES_API_KEY` and `BRAIN_ROUTES_SYSTEM_KEY` keys of the tooling
- B1002 stays quiet for a store shared by several mounts of one component
- B0766 stays quiet when a local backend is answering
- B0602 names the file that registered a listener when it is not the component

## [0.8.4] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.4 --save-exact`. This release also carries everything listed under 0.8.3.

- the server keeps answering when its log pipes close (EPIPE)
- 503 `BRIDGE_BUSY` with `Retry-After` and `fix` when the backend bridge is at capacity; it logs a warning instead of an unhandled error
- 429 answers `RATE_LIMITED` and `Retry-After` of at least 1 second
- `ctx.backend` sends no backend cookie with `BRAIN_BACKEND_SESSION=app`
- B0766 stays quiet when the backend runs on another host
- `f.status` holds the HTTP status of the last failed submit, 0 with no response
- the analytics collector keeps one visitor id for the page without storage and starts a new session when the stored one belongs to another visitor
- `lazyLabel` sets the words of a `lazy` placeholder; the visible and idle placeholders show no text by default
- a `lazy` component in a page opened in a hidden tab loads without waiting to be shown
- `brain seo audit --url` reports `private` or `no-store` pages with a cache HIT and `Speculation-Rules` injected by a CDN (B1870)

## [0.8.3] - 2026-11-01

Tagged but never published to npm: a test failed on Linux in the release checks. Its changes ship in 0.8.4.


Upgrade with `npm install -D @christianirack/brainllm@0.8.3 --save-exact`. New diagnostics may report code that passed before; B1872 and a removed URL in `seo-urls.txt` (B1879) are errors.

- `httpCall` in a `<meta server>` module that a view reaches no longer stops `brain build`
- a browser dependency error names the importing file and the specifier
- `brain test --heap` and `brain doctor` give an unmounted instance up to 10 s before suspecting B0601, and only spend that time while an instance is alive
- every 5xx from `brain start` logs its cause and a request id
- a page rendered after `load` caught a failed backend read logs a warning and is not stored
- `<meta cache>` pages can read the native backend
- tracking parameters are ignored and the remaining ones sorted
- `stale-if-error` and the copy is kept on a failed revalidation
- `<meta seo query="page">`: `?page=1` redirects to the base and a non-page value is a 404
- `//route`, `/a//b` and `/route/index.html` get one 301 in `brain start`; the static server collapses `/a//b` and `/route/index.html` and answers 400 to a leading `//`
- Markdown twins send `Link: <url>; rel="canonical"`
- no response repeats a `Vary` token
- `<Img>` sets fetchpriority on the first image of at least 50000 square pixels or unknown size
- in `{#each}` only the first iteration gets priority and the first 3 are not lazy; `{#if}` branches own their priority
- Markdown images get `decoding="async"`, the same loading rule and their size from `public/`
- Postgres login failures name the cause and the file the URL came from
- a route or webhook whose secret is absent starts disabled with 503 and Retry-After (B0790); a secret that is too short still stops the server
- `BRAIN_ENV_ONLY=file`, `BRAIN_ENV_KEEP`, and `envSource` with a recreate recipe in the PM2 preview
- `brain deploy check --url <origin>` (B1857, B1891-B1893); a wide `trustProxy` warns (B0784)
- the build reads `dist` back (B1895-B1899)
- `brain release-check [--env production] [--url <origin>] [--json]`
- B1705-B1709 check WebMCP tools; B1705 is a warning because it reads names and text
- `seo.focus` (B1861-B1866)
- `brain seo audit --url` no longer follows redirects: B1867 listed URL redirects, B1868 canonical against sitemap, B1869 URL variants, B1870 declared against observed
- `seo-urls.txt` and `brain seo urls [--write]` keep a register of published URLs (B1879)
- static checks B1871-B1878
- JSON-LD rules for DiscussionForumPosting, QAPage and ProfilePage
- B0602 no longer fires for the `beforeunload` guard of `form`
- reserved pages (`_error`, 404, 500) are not asked for a description (B1601)
- `brain build` stops when a page listed by `paths()` throws or renders nothing, instead of publishing an empty 200
- a write no longer fails with `Unknown field` on a stored field that left the schema; that field is dropped from the row when the row is next written; `brain backend migrate` lists those fields and their row counts as `undeclaredFields`

## [0.8.2] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.2 --save-exact`. SEO scores may change because the weights changed; check `brain seo audit`, and give each `[id]` view a title from its data if B0504 appears.

- `brain seo audit --url <origin>` audits a running site: dynamic routes through the sitemap, B1856 a listed page that answers an error or 200 with noindex, B1857 a security header sent twice, B1858 a site-wide noindex, B1859 a soft 404, B1860 the same link text for different pages
- `brain lighthouse <url>` runs a pinned Lighthouse and checks `lighthouse.minScores` in brain.json; on staging the deliberate noindex is left out of the SEO score
- B0504: a `[id]` view with a literal `title` or `description` gives every page the same one. B1814 and B1815 now say what to do when the content differs. Titles are reported, never shortened
- SEO score no longer depends on word count (B1808), a minimum description length, low keyword density or the keyword in the URL; pixel widths (B1802, B1804) and headings weigh less, and say they are display widths
- Fix: Staging `robots.txt` no longer disallows everything, which hid the `noindex` of its pages
- Structured data: `SearchAction` is no longer emitted and `seo.search` adds nothing; JobPosting checks: description, expired `validThrough`, remote location, heading tags
- AI crawlers: `anthropic-ai` removed and `OAI-AdsBot` added to `seo.ai`
- Fix: `beforeunload` is registered on the first edit, so unedited pages with a form stay eligible for the back/forward cache
- `limits.requestsPerSecond` and `limits.burst` in server/platform.jsbrain size the per-address rate limit; the defaults stay 1 and 120
- Fix: `load` that fails with status 429 or 503 answers 503 with `Retry-After` instead of 500, through the `_error.brain` view
- The backend logs event `shared-rate-limit-bucket` once when a local caller without the visitor's address reaches the rate limit

## [0.8.1] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.1 --save-exact`. Nothing here needs a change in your app. Send `total=false` on long list walks that do not show the count, and take a backup before `brain backend migrate`. A project that only uses operator-created keys can add `selfService: false` to `server/api-keys.jsbrain`.

- `selfService: false` in `server/api-keys.jsbrain` keeps operator-created keys working while `/_brain/keys` answers 404, so a system key no longer opens key management to your users.
- List requests accept `total=false`, which skips the count and leaves `total` out, for walks over many pages.
- An older binary on a newer database names both migration versions and how to return, instead of only `migration version`.
- `brain upgrade` no longer lists every file bucket as a manual step: B0770 reports the ones without `types`.
- Stopping the npm `brain` launcher with a signal now stops the native binary, which used to stay listening as an orphan.
- The upgrade and deploy guides state that migrations do not run backwards, the `approve-contract` step and what `pm2 restart` keeps.

## [0.8.0] - 2026-11-01

Upgrade with `npm install -D @christianirack/brainllm@0.8.0 --save-exact`, then run `brain upgrade`, which measures the
changes against your app. `brain guide whats-new` lists every change with how to start using it, and `brain guide migrate`
is the full upgrade playbook.

### Act on these before upgrading

- **`ne` includes records without a value.** `field[ne]=x` now returns rows where `field` is empty. Nothing fails, so review every use; add `field[exists]=true` for the old result.
- **A file bucket must declare `types`.** Without them, `brain check` reports B0770 and `brain backend serve` refuses to start. Write the accepted types, or `types: '*'` to keep accepting any file.
- **103 Early Hints are off by default.** Set `server.earlyHints` or `BRAIN_EARLY_HINTS=1` to turn them on. Page responses still carry the `Link` header, so a host can produce them.

### What is new and how to use it

| Goal | Start with | Read |
|---|---|---|
| Accounts in an existing or new app | `brain add auth`, `brain new <app> --backend` | `brain guide backend` |
| Frontend and backend from one command | `brain run --backend` | `brain guide backend` |
| Tenant data isolated by the server | a field of kind `org` | `brain guide docs/backend/organizations.md` |
| Who changed which fields | `audit: true` in a policy | `brain guide docs/backend/audit.md` |
| Counts, radius and box filters | `facets`, a `geo` field | `brain guide docs/backend/geo.md` |
| Bot defense on public writes | `server/auth/captcha.jsbrain` | `brain guide docs/backend/captcha.md` |
| Usage balances that cannot overdraw | `/_brain/credits/{subject}` | `brain guide docs/backend/credits.md` |
| Move data from another system | `brain backend import` | `brain guide docs/backend/import.md` |
| Model calls from server code | `ctx.llm.complete`, `ctx.llm.stream` | `brain guide llm` |
| Limit where pages can send data | `csp.connectSrc` in `brain.json` | `SPEC.md` |
| Measure real pages | `vitals()`, `reportVitals(path)`, Alt+Shift+O in `brain run` | `SPEC.md` |
| See what already exists before building it | `brain capabilities`, `brain recipe <id> --apply` | `brain guide docs/CAPABILITIES.md` |

### Known limits

- Organizations reject actions and batch writes, and an organization cannot be deleted yet.
- Credits are administered by an admin only.
- Captcha does not cover email verification or Google sign-in.
- `ctx.llm` does not stream to the browser or call tools, and a call ends at `server.timeoutMs`, 10 seconds by default.
- Speculation Rules apply only to full document navigations.
- Auth emails go out in one language, the default locale.

### All changes

- Fix: `onclick={f}` on a native element compiles to `on:click` (B0223)
- `brain check` warns B0224 on `onclick="..."`, which the Content-Security-Policy blocks
- Fix: `brain start` refuses a native-socket build without BRAIN_BACKEND_URL before printing a URL
- Fix: `brain build` and `brain doctor` agree on native sockets when the site is loopback or a placeholder
- Fix: `brain run` moves focus and announces the new title after a client navigation, and `navigate()` no longer reloads the page
- Fix: `brain upgrade` after `npm install` reads the previous pin from the last commit
- Fix: `brain add channel session` writes the same store as `brain new`
- Fix: `form()` shows `form.rejected` instead of the backend's developer `fix`
- Fix: `brain fix` no longer rewrites `location.assign` to `navigate` in a handler that signs out: B0129 still warns, and the full reload that clears client state stays your decision
- B0777 also warns when a title ends in the bare site name
- Fix: B0765 waits 10 seconds for a worker started at the same time as the server
- Fix: MCP `brain_run_start` reports and opens the declared `localhost` origin
- `brain check` warns B0788 on a member read of a `key()` channel
- `brain check` warns B0789 when a route handler imports `pg`
- Organizations and memberships: a field of kind `org` makes a resource tenant data, isolated by the server on every read and write, with `org`, `org.<role>` and `org.own` grants and invitations.
- An append-only audit log: `audit: true` in a policy records who changed which fields of a row, never their values; organization changes are always recorded.
- Lists count declared `facets` (`?facets=status,tags`) over the rows the reader may list.
- A `geo` field filters by radius and box (`near`, `bbox`) on a built-in index, with no database extension.
- `server/auth/captcha.jsbrain` requires a verified token on signup, login, password reset requests and declared public write routes, and fails closed.
- A credits ledger debits atomically with idempotency keys at `/_brain/credits/{subject}`, and a balance cannot go negative.
- `brain backend import` brings accounts and records from another system, keeping ids, owners, references and dates, with a rollback preview and whole-file refusal (B0798); imported scrypt hashes verify at login and become Argon2.
- **Breaking:** the `ne` list filter now keeps records without a value, matching action guards; add `[exists]=true` to exclude them.
- `brain build --strict` fails when a page ships with a component fallback or a route is left out of `dist/`; the output stays on disk and the JSON report still prints.
- `brain mcp` refuses a stdin line over 32 MiB with a JSON-RPC error and keeps serving; invalid UTF-8 now answers a parse error instead of ending the session.
- A request body that is aborted by the client or cut past its limit now settles its reader, so no request stays pending and no false "body too large" is logged.
- `brain check` warns B0797 on a field named like an internal (`password_hash`, `api_key`, `internal_notes`, `legacy_id`) that every reader receives by default; `docs/backend/ids.md` now says a public legacy number must be declared public, and how to keep one private
- `csp.connectSrc` in brain.json lists the origins pages may call: it replaces the broad `https: wss:` of the production `connect-src`, the site's own origin always stays allowed, and an origin a page calls outside the list warns B0746. Without the list nothing changes and `brain check` warns B0795; an invalid entry is B0796. New apps start with `[]`
- Breaking: a file bucket without `types` (or with `types: []`) is now error B0770 in `brain check`, and `brain backend serve` refuses to start. Write the types it holds, or `types: '*'` to keep accepting any file
- `brain build --json` and the `brain_build` MCP tool report each stage's wall and CPU time and the work it executed, with or without terminal progress
- The build cache scans its directory a logarithmic number of times per build and keeps the entries the running build uses
- A build reads each file's dependency hash and import summary once per source revision, and warns when a source changes while it runs
- The SEO audit compares a page only with the topics it can mention; 4000 pages went from about 23 s to about 2 s of CPU with the same findings (measured on one machine under load)
- Prerendering inserts fragments and walks siblings in linear time
- Fix: a build that fails on a file `brain check` does not reach names its location and real fix; `brain build --json` and `brain_build` report `phase` and `diagnostics` with the fields of `brain check`, marking locations outside the app as `generated`
- Fix: a page rendered per request carries the site's head and its social card (`og:title`, `og:description`, an absolute `og:image`, `twitter:card`, the robots hint, theme color, manifest and feed links) like a prerendered page; a page behind a guard answers `x-robots-tag: noindex` and stays without the site's search and social tags
- `<meta seo query="page">` keeps the listed request parameters in the canonical of a page rendered per request; every other parameter stays out, and a contradictory declaration warns B0503
- `brain add resource --policy owner|public-read` starts a resource with a common policy instead of admin-only.
- B0735 now points at the policy or roles file that is wrong instead of `server/`.
- `BRAIN_VIEWER_PROFILE` and `BRAIN_VIEWER_SERVICE` can live in `.brain_env`; the process environment still wins.
- The server guide no longer forbids PM2 while `brain deploy config pm2` generates its file.
- Form rules gain `tel` and `file`: a phone shape, `file(image/*,.pdf)!<=5000000` for accepted types and size in bytes, with `form.tel` and `form.file*` messages.
- A cross-field `validate` that returns an empty message no longer blocks the submit with no visible error; the option is now documented.
- `brain capabilities` prints the catalog of playbooks, generators, recipes and backend types from the compiler's own tables; `docs/CAPABILITIES.md` is its output, a test fails on drift, and a new app's `AGENTS.md` lists a summary.
- `brain guide whats-new` prints what changed from the release manifests, `brain guide migrate` is the upgrade playbook, and `brain guide docs/<path>` serves every public reference page from the binary, so npm installs read them too.
- `brain guide backend` and `brain guide analytics` are new playbooks with steps, verification and common mistakes.
- `brain add auth` adds signup, login and account pages, the session channel, the auth configuration and the environment keys to an existing app and overwrites nothing; `brain new <app> --backend` starts an app with them.
- `brain run --backend` (and `brain dev --backend`) starts the native backend beside the frontend, waits for it to be ready, refuses a port another process answers, follows `--port` with the backend's public URL and allowed origin, and stops it on exit. `brain backend migrate --create-db` creates a missing local database.
- `brain recipe <id> --apply` writes the files a recipe previews and never overwrites one.
- Speculation Rules for document navigations: pages prefetch public static targets on hover where a click loads a new document, and never a target the router takes; opt out with brain.json `"speculation": false` or `data-prefetch="false"`.
- AVIF media renditions: a preset can use `format: "avif"` with a required PNG, JPEG or WebP fallback; the default plan is unchanged and the native binary grows about 1.2 MB.
- Dev observability panel: Alt+Shift+O or `?brain-observe` in `brain run` shows Web Vitals, requests, long frames, errors and live components, and names an element's source file; a production build holds none of it.
- Core Web Vitals reporting: `vitals()` and `reportVitals(path)` measure LCP, CLS, INP, FCP and TTFB, opt-in with no bytes when unused.
- Server LLM module: `ctx.llm.complete` and `ctx.llm.stream` call Anthropic and OpenAI from server code with keys from the server environment; `ctx.llm` in browser code or a `PUBLIC_` provider key fails with B0920, and streaming to the browser is documented as absent.

- Fix: the Node server no longer sends 103 Early Hints by default; set `server.earlyHints` or `BRAIN_EARLY_HINTS=1` to opt in, never for HTTP/1.0
- Fix: page responses carry the route preloads in a `Link` header, so hosts can still produce early hints
- Fix: with `NODE_ENV=production` and no `--env`, `brain jobs`, `brain backend`, `brain media` and `brain analytics` stop with B0785 instead of B0762 about a variable set under `[production]`; `brain analytics` used to skip the check, and `--env=production` counts as stating it
- B0762 names `[production]` when `DATABASE_URL` is only set there
- Fix: a missing or short route or webhook secret stops `brain backend serve` and `brain jobs work` once, before any database connection, with B0790 and exit status 78; the generated PM2 file and `--with-workers` do not restart that status
- Verification and password emails take their words from `auth.email.*` in the default locale, and `brain doctor` reports B0941 when an app with a non-English locale leaves them in English
- `brain backend serve`, `brain jobs work` and `brain jobs cron` wait up to 60 s on a refused role or missing database, instead of a restart storm under a process manager
- B0940 warns when `app.brain` has no `<head>`, where a build or the server silently dropped every title and head tag
- A JSON body of the wrong shape answers 422 `INVALID_INPUT` naming the key in `error.fields`, on signup and on every other fixed-shape endpoint
- The deploy guide and docs/DEPLOYMENT.md state that a server with `NODE_ENV=production` installs with `npm ci --include=dev`
- `brain explain B0720` names `KEY?=`, and B0720 and B0790 say that it does not make a route or webhook secret optional
- Fix: `brain start` answers `/health`, `/health/live` and `/health/ready`, reserved by B0735, on its own port: forwarded to the native backend, or a plain healthy response without one

## [0.7.0] - 2026-10-31

- `brain dev` recompiles the component when a CSS edit changes its scope identity (a customized copy of a kit file); it used to keep the old script with the new `data-b` CSS.
- In production `ctx.session.set` under a native backend answers visitors with a generic message; the configuration detail
  goes to the log.
- A route handler or before-hook that fails at startup names the import failure instead of only asking for a callable export.
- A native socket no longer loses its final bytes when the backend closes first: the bridge used to drop up to 64 KB still
  queued for a slow browser.
- Guides say which prohibitions no diagnostic enforces ("not machine-checked"), and a text color using `color-mix()` is described as judged by its contrast, not forbidden
- `brain seo audit` warns B1855 on a redirect by meta refresh, which answers 200 with the old URL; a refresh that only reloads the page is not reported
- `brain doctor` warns when the app targets a version older than the installed compiler and names the `brain upgrade` command to run; it never fails the run
- Fix: `brain check` points B0786 at the exact column, B0750 at the route's `route.jsbrain` instead of `server/routes/`, and a handler holding a secret reports B0773 once, without a second B0735
- Fix: the `brain upgrade` Markdown report lists the steps and reason of changes with no location in the app, and why a gate did not run; they appeared only in `--json`
- Fix: a file whose bytes could not be removed is no longer orphaned; `_brain_file_deletions` keeps the delete and `brain backend serve` retries it until the bytes are gone. Run `brain backend migrate`
- `brain check` warns B0790 when a route or webhook secret is missing or too short, instead of `brain backend serve` failing later; a route without its secret is still documented
- Fix: `brain check` and `brain backend schema` report an invalid route contract as B0735 (it was dropped silently)
- `brain check` reports invalid `brain.json` analytics settings and a route handler or before-hook file that does not exist as B0735, instead of `brain backend serve` failing later
- Fix: a non-numeric `analytics.retentionDays` or `eventsPerMinute` is refused instead of silently keeping the default
- Fix: internal links, forms, `navigate()` and `redirect()` on a page outside the default language stay in that language
- Fix: a link to a server-rendered page under a language prefix no longer fails the build with B1819
- B1850 warns when a page shows framework messages and the app's non-English default language lacks their `form.*` or `error_state.*` keys
- Fix: `brain run` loads the dictionary of a single-language app, so `form.*` messages and `t()` match the production build
- `brain new` puts the menu in `views/_layout.brain`, so it can be translated; `brain add view` links there, or in `app.brain` for apps that keep it there
- B1403 also reads `<script>` literals a person sees: variables markup only displays, `alert`, `confirm`, `prompt`, `toast.send` and `.textContent`
- The sitemap warning without a site URL points at `PUBLIC_SITE_URL` and lists the `sitemap()` routes it skips
- Fix: reading an undeclared `PUBLIC_*` variable in the browser gives `undefined` instead of throwing
- Fix: B0721 and B0722 see keys read by destructuring `process.env` or `ctx.env`
- `ctx.signal` in `load()`, guards and server functions aborts when the client disconnects or the deadline passes
- Fix: a newer client navigation aborts the page request it replaced
- Fix: `t()`, `fmt` and `locale()` inside `load()`, guards and form handlers read the page's language, in production and in `brain run`
- Security: `GET /api/<r>/<id>` of a row outside the reader's scope answers 404 like a missing id instead of 403, and a role with no read grant answers 403 for every id, so neither confirms which ids exist
- Security: a write whose author may not read the row (`update: ['owner']` with `read: ['admin']`) returns the `id` and `data: {}` instead of the row
- `brain backend logs <rid>` names the operation and resource of every 5xx, and keeps the stack of a `BACKEND_INTERNAL`, which only reached stderr; a binary without symbols says so instead of listing frames
- Fix: a route handler that throws a 4xx `status`, `notFound()`, `gone()` or `redirect()` answers that status instead of a 500 or a `200` holding the helper object
- Lists name aggregates that hit the 100-group cap in `aggregates_truncated`
- Request log lines carry `dbMs` and `dbWaitMs` for resource reads, so database time and pool wait are visible apart from `ms`
- Fix: plain lists and `created_at`/`updated_at` sorts use their index instead of sorting the whole table on every request
- Declared sorts get an index for their other direction on the next `brain backend migrate`
- `?search=` with one or two punctuation characters finds nothing without scanning, like longer punctuation
- `brain backend serve` warns B0771 when `/_brain/api` is open to anonymous callers, unless you chose `--env development`
- `brain check` reports a handler with no default export (B0772) or a secret-shaped literal (B0773) that used to fail only at boot
- `brain jobs work` refuses those two handlers at start, as `brain backend serve` already did for routes
- Declared `or` groups in `query.jsbrain` (`?group.field[op]=value`), indexed and bounded, validated by `brain check`
- `?owner=me` lists the reader's own rows; the id comes from the session, never from the client
- `?fields=a,b` narrows the `data` of each list item, after policy and visibility; hidden fields answer like undeclared ones
- `?include=a.b.c` follows references up to three levels; each level declares it and applies its own read policy, at most 500 records per request
- Fix: a project API key needs a read scope for every resource reached by `include`, related filters and `count` (they answered with only the list's scope)
- System identity for jobs and routes: `keys create --system` (CLI only), `runAs: 'system'` in `queue.jsbrain` and route contracts; each request is marked `system` in the key's events
- `ctx.backend` in route handlers with `runAs: 'key'|'system'` in the contract
- `ctx.backend.files(bucket)` in jobs, routes and server code; `/_brain/files` accepts keys with a `files.<bucket>` scope
- `brain run` now records requests, payloads, responses, timings and errors in a local store, with one id from browser to server to backend; read it with `brain trace`, `brain trace <requestId>` or `brain trace issues`.
- `brain trace` shows server exceptions and browser errors at their `.brain` line, CSP violations production would block, cross-origin failures, broken sockets, backend queries and leak findings, with B1840-B1844 and a fix.
- The capture never reaches a production build, hides passwords, tokens, cookies and secrets before writing, caps size and age, and turns off with `brain run --no-trace` or `"trace": { "enabled": false }`.
- A new module records with `__brainTrace(module, kind, fields)` or one line in `.brain/trace-spool/`, with no schema change.
- Roles are general: only `admin` is required, a new app has `admin` and `user`, and people who sign up get `user`, so `create: ['user']` admits them. Apps with no roles file whose grants still name `company` or `candidate` keep the old implicit roles and signup role, with warning B0739.
- `brain add roles` declares the roles an app already has; `brain backend rename-role --from <role> --to <role> [--apply]` moves accounts explicitly, and `brain backend migrate` reports accounts whose role is not declared.
- B0735 names the real file and a concrete fix for role errors. B0738 warns when a grant names an undeclared role in field visibility or a route, or when no grant names the signup role.
- Domain vocabulary from one app removed from defaults, messages, docs and examples; `scripts/check-general.sh` keeps it out.
- A bucket can state `types: '*'` to accept any file; a bucket that omits `types` keeps accepting everything and now warns with B0770. `.docx`, `.xlsx`, `.pptx`, `.doc`, `.xls` and `.ppt` are told apart from plain ZIP and OLE containers, and common type aliases (`image/jpg`, `audio/mp3`, `application/x-pdf`) match their canonical type.
- `console.error` and `console.warn` stay in the build (B1308 only removes the debugging calls). B0722 counts keys named as quoted literals under `server/`, and `BRAIN_JOBS_API_KEY` and `BRAIN_SERVICE_API_KEY`.
- A `str` field can declare `pattern`: the whole value must match on every write, or the write answers 422. Adding one needs no migration.
- `transitions.jsbrain` accepts `editable: { field: [states] }`: that field changes only in those states, on every write path.
- Actions and transitions accept `when_any` (at least one guard group holds) and `owner.<ref>[.<ref>]` in `roles`.
- API keys work on `/api/<resource>/<id>/actions/<name>` and `/transitions/<name>`, and `ctx.backend.resource(r)` gains `.action()` and `.transition()`, so a job can update a counter atomically.
- A route handler can return `{ file: { base64, name, type } }`: always an attachment, with `nosniff` and a sandboxing policy.
- Backend docs corrected: route `ctx.user` is `{id, role, verified}`, `ctx.env` is documented, OpenAPI lives at `/_brain/api`, migration does not add constraints to a registered resource, and API keys cover batch and upsert.
- `brain <command> | head -1` ends quietly: a closed pipe no longer reports an internal error, on any command.
- `--help` on any command, at any position, prints its usage and acts on nothing; `brain build --help` used to build and `brain new x --help` used to create the app.
- `brain add` without arguments lists every kind it can create.
- B0780 warns on a `}` in markup that closes nothing (`<p>{x}}</p>`) and on `{{x}}`, with the exact edit; an unclosed `{` now names the tag it ran into.
- B0781 reports `await` with no enclosing `async` function, including nested functions and the top of a component script: that code emitted JavaScript that does not parse.
- B0737 names every credential in `ctx.session.set` and reads `d.password`; B0783 warns on a credential in `console.*` or browser storage, and on a stored password returned by a server function, `load` or a route handler.
- `*.test.brain` under `views/` no longer gets B0501 when it is checked on its own: a test file has no route.
- Every command refuses a flag it does not know, and acts on nothing: `brain test --port 5280` used to read the value as a path and report green.
- `brain test` fails on a path that does not exist, is not a test file or selects no test, on a file that declares no `test()`, and on more than one path.
- With native sockets, `brain test` and `brain doctor` run against the app's own `brain run` on the declared port; another process there is named, with how to find it.
- `brain doctor` no longer says no errors were captured when the tests did not run.
- `--env=<name>` and `brain seo --since=<date>` take effect; they used to be ignored in that spelling.
- `/_brain/analytics.js` answers under `brain run` with native sockets and under `brain start`, and its link keeps the base path.
- `stub()` and `reply()` in `*.test.brain` answer a `server:` function or an endpoint without a server.
- In `*.test.brain`, `#id` finds a component's element on every mount of the file, not only the first.
- A rejected submit puts focus on the first rejected field, or back on the control `disabled={f.busy}` took it from; it used to fall to the page body.
- Leaving a form that holds a password field no longer asks to discard changes.
- `ctx.backend.signup(credentials)` creates a native account from a server function; a refused address is `errors.email` and a bad password `errors.password`.
- `brain card resource:<name>` lists the response shapes, including when `owner` is present.
- A view over `budget.viewKB` is reported once, at its largest page, with JS, CSS and HTML broken down.
- B0736 calls a loopback site URL this machine's own address instead of a placeholder.
- A build refused by `sockets.allowedOrigins` names its environment and where the site URL came from.
- A `DATABASE_URL` without a user connects as the system account, as `psql` does; it used to try the role `anonymous`. B0762 connection failures now say the host, database and user tried and why it failed, never the password.
- B0721 and B0722 read `process.env`, `ctx.env` and `import.meta.env` from tokens: a comment, a string, prose or a CSS rule that mentions a key no longer counts as a read, and a guard in a later statement (`const k = ctx.env.K; if (!k) ...`) makes the key optional.
- A session write without `BRAIN_SECRET` fails with B0782 and how to set it.
- `brain dev` refuses the redirects production refuses (an invalid status, an off-site or malformed location), thrown or returned from `load`; it used to answer them and production then failed with a 500.
### Security
- `brain backend capabilities` and the MCP tool `brain_backend_capabilities` list field types, filter operators, policy grants and limits, generated from the code.
- `brain backend approve-contract` previews a changed resource contract with the rows it touches and records it on `--apply`; changes that can invalidate stored rows also need `--accept <resource>`.
- `brain backend bootstrap-admin --email <address>` selects the account by email.
- `ctx.backend.resource()` failures carry the backend's `code` and `fix` for server code to branch on; the message stays generic.
- `BRAIN_BACKEND_SESSION=app` keeps an app's own signed session beside the native backend; `ctx.session.set` that would answer 409 now warns B0786.
- A batch or write that hits a database time or size limit answers an actionable code (503 `BATCH_TOO_SLOW` or `DATABASE_BUSY`, 413 `VALUE_TOO_LARGE`) that says nothing was written, never `BACKEND_INTERNAL`; upserting an existing row uses the unique index instead of scanning the table.
- `brain backend` commands stop with B0785 when no `--env` was given and the database is remote or `NODE_ENV=production`, `users` actions honor production TLS, and a proxied `/_brain/api` request needs an administrator in every environment.
- The refresh grace window is configurable with `BRAIN_AUTH_REFRESH_GRACE_SECONDS` (0..60, default 10; 0 turns it off), and reuse detection stays on.
- `brain doctor` and `brain check` warn on a public `trustProxy` range or none behind a proxy (B0784), a production `brain backend serve` refuses a public range, and `trustPublicProxy` declares a CDN.
- In production, a refused list query no longer lists the declared filters and sorts in its 422; outside production it still does.
- Google sign-in links an existing account when Google hosts the address (`gmail.com` or a Workspace `hd`); a never-verified account also loses its password, sessions and recovery links, and any other address is denied with the same `AUTH_DENIED`.
- Concurrent JWT refresh inside a 10-second grace no longer revokes the family, so tabs and prefetches keep their session, and the SSR bridge renews an expired access cookie during render.
- Failed sign-ins and reset mail are counted per email and client with a cap per email, so a third party can no longer lock out the owner from another client.
- `ctx.session.setSecret` stores server-only values encrypted; `BRAIN_SECRET_PREVIOUS` rotates the key, `BRAIN_SESSION_VERSION` ends every signed session and `BRAIN_SESSION_SECONDS` sets their length. B0737 warns about a credential passed to `ctx.session.set`.
- Optional variables: `KEY?=` in `.brain_env` declares a variable the app works without. It silences B0720 and B0721, may stay empty, and reads as unset on the server and in the browser.
- B0721 detects reads with a default or a condition (`process.env.X || d`, `?? d`, `if (process.env.X)`, `ctx.env` too) and proposes `KEY?=` instead of asking for a value per environment.
- `brain doctor` no longer rewrites `.brain_env.example`: B0727 reports the pending change and `brain doctor --fix` or `brain fix` writes it. The template is the union of `.brain_env` and the keys the code reads, so it never drops a key in use.
- `BRAIN_MAIL_FROM` accepts `Name <sender@domain>`, the friendly form Resend documents; control characters and unquoted address punctuation in the name are refused.
- Backend startup errors for mail, object storage, the database, pools and the public URL carry a code (B0760–B0764), the variable name without its value, and a fix. `brain check` and `brain doctor` warn about them before start, and `brain backend serve` stops on them before connecting.
- `brain doctor` no longer fails on suspected leak B0601 unless `brain.json` sets `doctor.failOnSuspectedLeaks`; its summary names the gates that failed, and the report has a `failed` list.
- Leak checks wait for in-flight requests before judging an instance (`brain test --heap` and `brain doctor` settle, then abort what remains), and the B0601 fix names in-flight promises and the requests pending at unmount.

- `brain doctor`, `brain backend serve`, `brain start` and `brain run` now list what nothing is running: B0765 a queue with no live worker, B0767 schedules with no scheduler, B0768 active jobs in a queue with no declaration, and B0766 when the database cannot answer so workers were not checked. All are warnings; they never fail doctor.
- `brain check` warns B0769 for a job with a schema and no `handler.jsbrain`, which could be enqueued but never run.
- `brain backend serve` logs a `queue-stalled` line every minute for each queue with due jobs and no worker, or with a job waiting over 5 minutes: queue, pending count and oldest wait, never a payload value. `BRAIN_QUEUE_CHECK_SECONDS` changes the period.
- `brain backend serve --with-workers` also runs one supervised worker per declared queue and a scheduler when there are schedules, for a deployment small enough to run them together.
- `brain jobs stats` with no queue lists every declared queue, and any other queue that still holds jobs, with `oldestWaitSeconds`, live `workers` and `declared`. `brain jobs work`, `enqueue`, `dead` and `retry` without a queue name list the declared queues instead of `invalid queue`.
- A job finishes when its handler settles. A handle left open, such as an idle database pool, kept each job alive until it closed, about 10 s per job; a job that held one now takes under 200 ms. Upgrading: work the handler does not await is cut off 100 ms after it settles, so await everything.
- An idle worker starts a new job within about 50 ms through Postgres `LISTEN/NOTIFY`, with polling as a fallback. Upgrading: run `brain backend migrate` to add the `_brain_workers` table.
- A restart under a process manager no longer fails with `Address already in use`: `brain start`, `brain backend serve` and the generated `server.mjs` wait up to 10 s for the port, and `brain run` waits 1 s before moving to the next port. Two live servers never share a port, and the error now names the live holder and how to find it.
- A job or server module with a local variable named like a runtime helper, such as `const key`, no longer fails the build with `imports /@brain/brain-ch.js, which the build did not emit`.
### Navigation, forms and views
- After a client navigation focus moves to the page heading (or the URL's fragment target, or the region) and `#brain-announce` reads the new title; a focus the new page set itself is respected and scroll behaviour is unchanged.
- New apps start with a skip link to `#brain-view` in `app.brain`.
- A rejected form no longer says "Check the highlighted fields." when nothing is highlighted: a 422 without fields shows the backend's fix or a plain sentence, errors naming no field of the form become `f.error` (`form.rejected` when empty), also without JS, and `<ErrorState>` has `error_state.rejected`.
- Error pages always say what happened: `_error.brain` and `views/403|404|410|5xx.brain` without a `<meta seo title>` get a default title and `noindex`, in the build, in production and in dev; a view's own values win.
- A status page opened directly answers its status: `/403`, `/404`, `/410`, `/5xx` and their `.html` return that code instead of 200 when the app has the page, and the new app's `views/403.brain` no longer says "Missing permission: not specified" when no permission was named. Static hosts keep their own rules.
- `liveResource` no longer looks stuck when the session is gone: a refused connection reads the resource once per outage, and a 401 ends in `auth-required` instead of spending the retries.
- `liveResource` says why a public page has no socket: rooms with a null scope report `anonymous` instead of `idle`, `scope: () => null` is reported by `brain check` (B0775), and `brain guide sockets` covers who can connect, every state and session changes.
- `<Input>`, `<Select>` and `<Checkbox>` bound to a form field take its name, as a native field does, so a form without JavaScript sends them too.
- `/favicon.ico` redirects to `public/favicon.svg` when the app has only the SVG icon, in production and in dev.
- `brain check` reports a link nothing answers (B0776, one finding per source line) and a view title that repeats what `titleTemplate` adds (B0777); before, the first waited for `brain build` and the second went unnoticed.
- A link inside an island whose chunk failed still navigates instead of losing the click, and a lazy component in `interaction` mode acts on the key that loaded it and never replays a press from before a failed import.
- The new app's `/login` sends a signed-in user to `/account`, and `brain guide views` has the recipe for session-dependent navigation.

### Signature
- HTML documents now carry `X-Generated-By` with the official site and repository in `brain start`, `_headers`, nginx and Caddy. It replaces `X-Powered-By` and adds nothing visible to the page.

### Added
- `brain check` and `brain doctor` catch origin mistakes before they run: B0744 for a trailing slash, path, missing scheme, credentials or wildcard, with the exact replacement; B0745 for a socket origin outside the HTTP origins; B0746 for a page calling an undeclared origin.
- `brain check` warns B0749 on an unconditioned public read of a resource with a state field; `expose_all_rows: true` declares it intentional.
- `api: false` declares a server-only resource with no public routes or OpenAPI, reached with `ctx.backend.service(name)` and `BRAIN_SERVICE_API_KEY`.
- `brain backend users disable|enable|revoke-sessions|disable-identity|enable-identity` and matching administrator routes disable users and identities and end sessions without SQL.
- Declared routes accept `auth: 'internal'` with a rotatable secret compared in constant time, limitable to loopback from the manifest.
- `ctx.backend.google.challenge()` and `.login({credential})` bind Google's nonce to the browser over a server function.
- `BRAIN_JWT_SECRET_PREVIOUS` rotates the JWT signing key and `BRAIN_AUTH_SESSION_SECONDS` sets the native session length.
- B0751: `brain check`, `brain doctor` and `brain backend serve` name the exact backend setting that is missing or out of range, such as `GOOGLE_CLIENT_ID` without `BRAIN_JWT_SECRET`.
- `brain upgrade [--from V] [--to V] [--dry-run|--apply] [--json] [--no-doctor]` (MCP `brain_upgrade`) migrates an
  app between versions: from the recorded `brainVersion` in `brain.json` (now written by `brain new`) to the installed
  compiler, it reports codemods, manual steps with `file:line`, capabilities to adopt with their snippet and the gates;
  `--apply` runs the safe codemods and `brain check`/`brain doctor`. `brain upgrade <exact-version>` keeps the
  package pin preview.
- Build-time zstd: `brain build` writes a `.zst` (level 19) next to a text asset when it is smaller than the `.br`;
  `brain start` and `server.mjs` send the smallest precompressed sibling the client accepts and the emitted Caddy
  block lists `precompressed zstd br gzip`.
- Client navigation always gives feedback: the region gets `aria-busy="true"` and `route()` gains `navigating`
  at once; past 150 ms `#brain-nav` shows (the app's own element in `app.brain`, else a native top `<progress>` bar);
  past 400 ms (was 150 ms) `_loading.brain` replaces the region, so fast pages never flash a skeleton.
  `brain guide views` documents a custom spinner.
- Prefetch runs from an ordered queue: hover and focus first, then visible links in the main content from the top of
  the page down, then the compiler's plan, then `footer` and `aside` links. A link that leaves the viewport before its
  turn is dropped, visible links never warm `fullLoad` routes, and a click never waits on the queue.

### Security
- Read grants accept row conditions: `read: [{ public: { where: { status: 'published' } } }, 'owner.shop', 'admin']`. They are OR-ed and enforced as bound SQL on lists, totals, filters, sort, search, aggregates, counts, includes, relational filters, get, slug history, sockets, `related` files, API keys and `ctx.backend`; a hidden row answers exactly like a missing one.
- Writes no longer return a row their author may not read: create, update, patch, upsert, batch, action and transition responses keep the `id` and send `data: {}`.
- `related` file buckets evaluate the same rule as a get on the linked record, through one shared evaluator, so an `owner.<ref>` owner who can read the row can read its file.
- A write the policy does not grant answers `403 POLICY_DENIED` when the writer may read the row, and exactly like a missing row when not, on update, patch, delete, batch, actions, transitions and owned operation steps.
- Anonymous `/meta` of a public file bucket no longer returns `owner`, `resource`, `record`, `field` or `sha256`.

### Fixed
- `POLICY_DENIED` explains which rule classes were evaluated, without revealing data.
- `brain backend logs [rid]` (MCP `brain_backend_logs`) returns failure events kept by `brain backend serve` in
  `.brain/backend/failures.jsonl`: SQLSTATE, resource, operation, branch and code location. Stack frames that a stripped
  binary cannot symbolize are omitted, and production events never quote values.

### Fixed
- Backend search over long text no longer answers 500: typo matching reads the first 256 characters of each field under
  a 400 ms budget, `brain backend migrate` rebuilds older rows once, and a search that cannot finish answers
  `503 DATABASE_BUSY` with `Retry-After`. `degraded: true` marks a typo search that ran out of budget.
- Backend search `total` is exact for full-text results and stop words find nothing. Typo matches now appear only when
  full text finds nothing, and `total_approximate: true` marks a capped typo total. Full-text pages no longer rescan long
  text for a tie-break.
- A route handler returning `{status: 5xx, body}` now answers that status instead of 200, replacing the earlier
  assertion that handlers cannot fake server errors. A status outside 200-599 answers `500 ROUTE_INVALID_STATUS`, and a
  lone `{status: 'open'}` is plain data rather than an empty response.
- A malformed id through `ctx.backend` is now 404 on pages and in jobs, not a 400 or an error view with the raw message;
  development pages honor deliberate `HttpError` statuses as production does. `GET /api/<r>/<bad-id>` answers
  `400 INVALID_ID` and names the UUID format.
- Text Postgres cannot store (a NUL character) answers `422 INVALID_INPUT` on reads and writes, and a malformed cursor
  answers 422. Include failures keep their SQLSTATE and can answer `503 DATABASE_BUSY`.
- B0119 reports an imported module that exists but does not parse as such, with its first error, instead of a missing file.
- The B0110 fix for a classic `for` shows the form for bounded retries.
- A refused origin no longer receives `Access-Control-Allow-Credentials`, `-Expose-Headers`, `-Allow-Methods`, `-Allow-Headers` or `-Max-Age`; only allowed origins do, and `Vary: Origin` stays.
- `brain run` with `localhost` in `backend.sockets.allowedOrigins` no longer stops on its own port: a loopback bind serves that origin. A real mismatch prints `computed=… allowed=[…]`.
- Auth errors tell bad input from a busy server: a busy database answers 503 `SIGNUP_UNAVAILABLE` or `LOGIN_UNAVAILABLE`, a malformed email at sign-in answers the same 401 as any failed sign-in, and a sign-in refused for its origin says B0740 instead of "Wrong email or password".
- Every origin refusal now names its code, the seen and allowed origins, the key and the exact fix in server logs and development answers (B0740–B0743); production answers carry only the code and never the allowlist.
- `brain dev` explains the browser's opaque CORS, `connect-src` and socket failures in the console (B0747, B0743), and production bundles do not carry that code.
- `brain backend serve` names the auth public URL, what it resolves to and the `--origin` values when they do not match (B0748), and origin errors from `brain.json` name the value and key without echoing credentials (B0744, B0745).
- The same-origin gateways now forward the client address: each appends the peer it observed to `X-Forwarded-For`, so with `trustProxy: ['127.0.0.1', '::1']` every visitor gets its own rate-limit bucket and a browser-supplied header cannot choose one. The generated `server.mjs` resolves `ctx.req.ip` the same way from `trustProxy` or `BRAIN_TRUST_PROXY` and ignores `X-Forwarded-For` without them; generated PM2 files set the variable. Trust ranges wider than `/8` (IPv4) or `/16` (IPv6) are refused.
- `/_brain/files` now streams through the gateways up to the bucket limit, with `Range`, `If-Range`, conditional requests, `206`, `304` and a client disconnect closing the backend connection, instead of failing above 20 MiB and refusing uploads above 64 KiB.
- Routes declared in `server/routes` are now reachable through the gateways, with the raw body byte for byte; only declared routes are proxied. New warning B0750 reports a route that hides a view, a `public/` file or a framework prefix, or starts with a parameter; the gateway does not proxy that route, so the page or file keeps answering.
- The gateways now relay `ETag`, `Last-Modified` and `Cache-Control`, forward `If-Match` and `If-None-Match`, and accept the 1 MiB batch body.
- API keys now cross the gateways and the dev proxy: `X-API-Key` was dropped, so a valid key got `403 ORIGIN_DENIED` on writes and an invalid key read public rows as anonymous.
- `brain start` answers 404 for a request path starting with `//`. It answered 500 for `//`.
- Service worker caches are scoped to the app: under a base path they are named `brain/app-<sig>` and `brain/app:*`, so
  activating or opting out one app no longer deletes another app's caches on the same origin, and `sw: false` deletes
  only the app's own caches instead of every cache on the origin. An app at the root keeps its cache names.
- Service worker cache writes for hashed chunks and public files are registered with `waitUntil`, so they finish before
  the worker can stop; a failed write no longer surfaces as an unhandled rejection.
- Client navigation no longer flickers or swaps a stale page: one navigation token guards every late callback, so a
  superseded navigation never swaps, never runs its View Transition callback, never scrolls or moves focus and never
  mounts its loading view; a fetch, parse or swap that throws becomes a full page load; a click reuses a prefetch
  still in flight (even a no-cache page) instead of fetching the page twice.
- The first click on an internal link always navigates: links are no longer held until the view's chunk mounts, a page
  without a mount script no longer inherits the previous page's click hold, a failed prefetch only costs a new request,
  and a navigation that gets no answer in 8 s becomes a full load.
- Client navigation no longer breaks the CSP after the first page: the router keeps the nonce the document was served
  with, instead of reading the first `script[nonce]`, which could be a data script adopted from an earlier response.
- Stopping the History router now removes its service worker `message` listener, as the Navigation API branch
  already did, so repeated start/stop keeps no listener.
- Scoped CSS keeps pseudo-elements (`::backdrop`, `::before`, `:after`, `::-webkit-*`) outside the root anchor's
  `:is()`, so Chrome no longer drops the whole rule list for components that style them at their root.
- Conditional content passed to a named slot (`{#if}<a slot="footer">…{:else}<span slot="footer">…{/if}`) now
  renders in that named slot instead of the default one, and the `slot` attribute no longer reaches the DOM.
- `npm/smoke-registry.mjs` reports invalid arguments, versions and deadlines as structured `invalid-arguments`,
  `invalid-exact-version` and `invalid-deadline` failures instead of only printing the usage text.
- `brain seo indexnow` decodes every XML entity in sitemap `<loc>` values (`&apos;`, `&quot;`, `&lt;`, `&gt;`, not only
  `&amp;`), reads a child listed twice once, and fails with a fix when a sitemap index lists no children or a child is
  not a complete `<urlset>` (S02), instead of sending escaped URLs or silently skipping a truncated child.

### Tests
- S01: sitemap byte limits are covered with image, video and hreflang children, escaped non-ASCII text and an entry
  larger than a whole file (rejected, never written into an oversized child).
- S03: a paginated listing with a translated page-2 slug gets self and reciprocal hreflang per page number in the
  built head tags and the sitemap; page 2 never points at page 1.

## [0.6.1] - 2026-10-31

### Fixed

- `brain doctor` on a newly created app passes again: the placeholder production origin in `.brain_env` is reported
  once by B0736, and SEO audits the pages as they would ship with a real domain instead of also scoring relative
  canonical and `og:image` URLs, which pushed the home page below `seo.minScore` (0.6.0 regression).

## [0.6.0] - 2026-10-31

### Added

- Versioned change manifests ship inside every binary (`crates/brain-cli/releases/<version>/<id>.json`): for each
  release, the new capabilities with why they matter, the smallest adoption snippet and the guide to read, plus
  deprecations and breaking changes with the files they affect, manual steps, diagnostic codes and a codemod id. A test
  fails when a CHANGELOG bullet has no entry (CONTRIBUTING "Release: add a change manifest entry").
- `ctx.backend` speaks the full HTTP list contract from server code: `list({filter, sort, cursor|after, include,
  aggregate, count, search, limit, offset})`, `get(id, {include})`, `patch(id, partial)` and
  `slugRedirect(resource, slug)`. Field errors from the backend reject with `status 422` and `errors`, so a server
  function can hand them back to its form. `list()` without options now uses the backend defaults (25 rows). See
  `docs/backend/server-queries.md`.
- Native backend multi-process mode: `cluster: { shared: true }` in `server/platform.jsbrain` (on by itself when
  `BRAIN_BACKEND_PROCESSES` is above 1) counts route `rate` windows and the API-key per-minute limit in Postgres
  (`_brain_rate_windows`, subjects stored as digests) and relays socket invalidation events between processes with
  `LISTEN/NOTIFY`. See `docs/backend/cluster.md`.
- Response compression in the production server: static and SSR HTML (streamed pages included), JSON and error
  pages are negotiated per request (zstd on Node 22.15+, Brotli, gzip by `Accept-Encoding` weight) with
  `Vary: Accept-Encoding`; static files get the smallest precompressed sibling the client accepts. Before, every HTML
  document left `server.mjs` uncompressed; the scaffold home page drops from 10,492 to 3,741 bytes with Brotli. Opt
  out with `createServer({ compress: false })` or `BRAIN_COMPRESS=off` (docs/PERFORMANCE.md).
- Native backend HTTP caching: every successful `GET /api/...` sends an `ETag` and answers `If-None-Match` with 304;
  `server/cache.jsbrain` declares `maxAge`, `staleWhileRevalidate` and `staleIfError` for anonymous reads of
  public-read resources; `PUT`/`PATCH`/`DELETE` honor `If-Match` and answer 412 `PRECONDITION_FAILED` on a stale
  record. See `docs/backend/caching.md`.
- Job handlers get `ctx.backend` with the same calls, authenticated by a scoped project API key in
  `BRAIN_JOBS_API_KEY` (removed from `ctx.env`). API keys now also work on the read-only slug redirect route
  `/api/<resource>/redirects/<slug>`. See `docs/backend/job-backend.md`.
- Full-text search takes a language and field weights per resource: `query.jsbrain`
  `search: { language, weights }` picks a built-in Postgres configuration (stemming, stop words) and A-D weights.
  Changing either reindexes rows in place on `brain backend migrate`; resources without it are untouched. See
  `docs/backend/search.md`.
- Guide for keeping numeric ids from another backend as a unique, filterable field (`docs/backend/ids.md`).
- `brain risk <target> [--measure] --json` and MCP `brain_risk` measure the risk of an edit before it is made: a
  deterministic 0..100 score with named factors (dependents, routes, public contract, backend schema, covering tests,
  checker errors, SEO/i18n/a11y surfaces, styles and, with `--measure`, budget headroom per affected view) and the
  exact `requiredChecks` that prove the edit safe. `brain preflight <target>` now fills `risks` with the static score,
  and the scaffold AGENTS.md tells agents to run it before editing shared code.

- Service worker data routes: brain.json `"cache": { "routes": [...] }` declares `cache-first`, `network-first`,
  `stale-while-revalidate` or `network-only` per same-origin data path, with `maxEntries`, `maxAge` and a
  network-first `timeout`. Personal responses (Authorization, `Vary: Cookie`, `Set-Cookie`, `private`/`no-store`,
  non-200) are never stored; removed routes drop their caches. See `docs/BROWSER-DATA.md`.
- User-controlled app updates: `"cache": { "update": "prompt" }` keeps a new service worker waiting; `updateReady()`
  and `applyUpdate()` let the page show a reload prompt (0 bytes for views that do not use them).
- WebMCP imperative tools ship (#106): `<meta tools="add_task: Add a task (text:str!, due:date)">` plus a same-named
  function registers the tool with the browser's model context while the component is mounted and unregisters it on
  unmount. Nothing is registered without WebMCP, during SSR or prerender; arguments are validated against the
  declared types before the function runs; a name another mounted instance holds is skipped instead of breaking the
  page. `brain check` no longer reports B0128 for `<meta tools>`, and the new B1704 reports a function that
  destructures other parameters than its tool declares. Only components with tools load `brain-mcp.js`.
- B1837 (warning, `brain build`): a public dynamic view (no guard, not `noindex`) that exports neither `paths()` nor
  `sitemap()` renders per request but no sitemap lists its pages; the warning names the view and the route with the
  fix (`sitemap({ env })`, `paths()` or `noindex`).
- B0309 (warning): a style rule outside any `@layer` in `tokens.cssbrain` beats every view and component rule whatever
  its specificity; `brain check` now reports it with the fix (wrap it in `@layer reset`). Custom properties and
  `color-scheme` stay unlayered.
- brain.json `"server": { "maxBodyKB", "timeoutMs", "rpcPerMinute" }` sets the RPC/form body limit, the call and
  `load` deadline and the per-IP, per-function call rate, with the same values in `brain run` and the production
  server (the build writes them into the server manifest). `BRAIN_MAX_BODY_KB`, `BRAIN_TIMEOUT_MS` and
  `BRAIN_RPC_LIMIT` still override them. The schema documents the keys and `brain check` reports an invalid value as
  B0707.

- Behavior analytics on by default for apps with a native backend: a served collector (`/_brain/analytics.js`,
  zero build bytes) records page views with UTM, dwell, scroll depth, sessions, SPA navigations and every interaction
  kind (clicks, keys, focus, input, toggles, submits, clipboard, drag, hover intent, media, rage and dead clicks) in
  batched beacons. It honors GPC, DNT and webdriver, sends no field values, and stores no IP.
- `POST /_brain/analytics` ingestion with size, batch and per-visitor rate limits, bot filtering, anonymous visitor and
  session ids, configurable retention (default 180 days) and parameterized SQL into `_brain_analytics_*` tables.
- `brain.json` `analytics` switch (`enabled`, `consent: "required"`, `retentionDays`, `countryHeader`,
  `eventsPerMinute`), `data-track` attributes and `brain:track` custom events.
- `brain analytics report|funnel|segment|export|map|purge|erase`: per-route and per-element usage resolved to
  `file:line` through `.brain/analytics/elements.json`, never-used UI, time to first interaction, funnels, segments,
  JSON/CSV export and per-user erasure. MCP tool `brain_analytics_report`; doctor info `B0729` when no backend is set.
- Postgres connections set `application_name` to `brain:<app>:<http|worker:<queue>|migrate|cli>`.
- Native project API keys (opt-in `server/api-keys.jsbrain`): `bk_live_<prefix>_<secret>` keys hashed with SHA-256,
  accepted as `X-API-Key` or `Authorization: Bearer` on `/api` resource routes only, `resource:read|write` scopes that
  never exceed the owner's role, per-key daily/monthly quotas in Postgres with `X-Quota-*` headers, a per-key burst
  limit, an append-only request trace with retention, session endpoints under `/_brain/keys`, OpenAPI security
  schemes and `brain backend keys create|list|rotate|revoke|events|summary`. See `docs/backend/api-keys.md`.
- `brain docs [--json] [--out docs/app] [--check]` and MCP `brain_docs` generate deterministic app documentation from
  source: routes with SEO metadata and guards, component contracts with usage examples, stores and server functions,
  every backend contract key, environment key names (never values) and sitemap sources. Hand-written notes in
  `docs/app/notes/<page>.md` are merged. `brain build` keeps existing docs fresh, new apps opt in with
  `"docs": true`, and `brain doctor` warns about stale pages.
- `docs/INDEX.md` is generated by `scripts/gen-docs-index.mjs` from SPEC sections, CLI guides, `docs/*.md` and
  `docs/backend/*.md`; a script test fails when it is stale or a `docs/backend` page is not linked from `docs/BACKEND.md`.
- JSON-LD checks follow Google's rich-result requirements (Search Central, fetched 2026-10-31). Product and
  SoftwareApplication offers need a price, and AggregateOffer needs `lowPrice` + `priceCurrency`. SoftwareApplication
  needs `name` and a rating or review. JobPosting is checked for `address.addressCountry` and its
  `employmentType`/`unitText` enums. An Event Place location needs an `address`.
- Zero-config icons: the build links the icon the app declares in `public/` (`favicon.svg`, else an icon PNG) as
  every page's `rel=icon`, plus an icon PNG as `apple-touch-icon`, unless the page links its own.
- `brain run` serves /robots.txt and /sitemap.xml with no build step: static routes plus the URLs of `paths()` and
  live `sitemap({ env })` views, on the request's origin. A file in `public/` still wins.
- hreflang keeps page identity on paginated listings (S03): page 2 pairs with page 2 in each language (translated
  slugs included) in head tags, the sitemap and the audit, instead of being dropped or paired with page 1.
- `brain seo indexnow` reads a split sitemap through its index (S02): the local `sitemap-N.xml` children, deduplicated
  and sent 10 000 URLs per request. Child sitemap URLs are never sent as pages; a missing, nested or off-site child
  is an error with a fix.
- B0736: a placeholder site URL (the scaffold's `https://example.com`, `*.test`, localhost) is no site in a production
  build. The build warns, names the skipped `sitemap()` routes and publishes no sitemap or robots `Sitemap:` line
  pointing at it; `brain doctor` flags it before deploy. SPEC and `brain guide seo` show a runnable `[slug]`
  `sitemap({ env })` example.
- Sitemaps respect the 50 MB limit as well as 50 000 URLs (§32, S01): the build and the server's dynamic
  `sitemap()` URLs split into more child files by escaped UTF-8 bytes, and a URL over 2 048 characters is left out
  with a warning.
- Client navigation replaces every route-owned head tag (§32): description, canonical, hreflang and Markdown
  alternates, and `prev`/`next` now follow the page; a page without them no longer keeps the previous page's tags.
  Icons, stylesheets and the RSS feed stay.
- Crawler-safe answers (§33): `throw gone()` in `load` answers 410; a redirect rule, the trailing-slash policy
  (`brain.json` `seo.trailingSlash`: `never` by default, `always`, `ignore`) and the canonical host
  (`seo.canonicalHost`) are one 301 hop with the query kept, in `brain start` for SSR and static apps. Guard
  redirects and 403 pages carry `X-Robots-Tag: noindex, nofollow`; a streamed route waits 50 ms for `load()` so a
  quick 404/410/30x keeps its real status instead of a soft 200.

- Backend contracts accept exact `int`, `decimal(p,s)`, `date`, `datetime`, `enum(a|b)` and `list<str[,N]>` fields,
  object field options `{type, default, unique}` and declarative checks in `constraints.jsbrain`. Decimals travel and
  are stored as canonical strings with a lossless database CHECK; unique and check violations answer 409/422. Records
  expose `created_at`/`updated_at`. Existing contracts record byte-identically and gain no database objects.
- `PATCH /api/<resource>/<uuid>` updates only the sent fields; `null` clears an optional field. The merged record is
  revalidated against the full contract and written with the same conflict check as `PUT` (`docs/backend/patch.md`).
- Declarative operations (`server/operations/<name>.jsbrain`, `POST /_brain/operations/<name>`) run read, create,
  update, upsert, delete, action and transition steps in one Postgres transaction and roll all of them back on any
  failure, with step-prefixed errors (`docs/backend/transactions.md`).
- Atomic actions (`server/resources/<r>/actions.jsbrain`, `POST /api/<r>/<uuid>/actions/<name>`) lock the row and
  apply guarded `set`, `increment` and `decrement` (compare-and-set via `when`), and `POST /api/<r>/upsert` inserts
  if absent on a declared unique key; both are race-safe under concurrent requests (`docs/backend/atomic-updates.md`).
- `POST /api/<r>/batch` creates, updates (PATCH semantics), upserts or deletes up to `batch.jsbrain { max }` items
  (default 100) in one transaction; every item is validated first and errors are keyed `items.<i>.<field>`
  (`docs/backend/batch.md`).
- `transitions.jsbrain` turns one `enum` field into a state machine: records start in a declared initial value and
  change only through `POST /api/<r>/<uuid>/transitions/<name>` with `from` guards, roles, input and side effects
  (`docs/backend/state-machines.md`).
- Job queues accept `server/jobs/<name>/queue.jsbrain` (priority, attempts, fixed or exponential backoff, timeout up to
  one hour with automatic lease renewal, drain on shutdown, concurrency); `brain jobs enqueue --priority/--delay`,
  `dead`, `retry` and `stats` inspect and revive dead letters (`docs/backend/queues.md`).
- `server/cron/<name>.jsbrain` schedules a declared job (`brain jobs cron`, `--once`); each slot is enqueued once even
  with several schedulers, and missed slots outside `catchUp` are skipped (`docs/backend/cron.md`).

- `urlState(initial, { key, values })`: a query value outside `values` falls back to the first allowed value (also
  on the server and on back/forward) without writing history; `<Tabs>` selects its first tab for an unknown bound
  value; `watch(src, cb, { immediate: true })` also runs once with the initial value.
- A `server:` function that throws `{ message }` (400) or an Error subclass with a 4xx `status` reaches the calling
  form's `f.error` through RPC and through a form posted without JS; other exceptions stay private.
- Native file buckets (`server/files/<name>.jsbrain`) accept uploads of any type by default, streamed to private
  disk with a per-bucket size limit (default 25 MiB), magic-byte type detection, optional type allowlists,
  private/public visibility, owner/role/related-record download policy and `Range`/`ETag` downloads.
- Native backend `trustProxy` takes a list of trusted proxy IPs/CIDR ranges and resolves the real client from
  `X-Forwarded-For`, so rate limiting works per visitor behind nginx; `cors.origins` adds origins and `cors.maxAge`
  caches preflights.
- Native backend health is split into `GET /health/live` and `GET /health/ready`; overload (in-flight cap or a 2 s
  database pool wait) answers `503 OVERLOADED` with `Retry-After`, and shutdown fails readiness first, then drains
  open requests within a bound.
- Production refuses a remote `DATABASE_URL` without `sslmode=verify-full` (`BDB_TLS_UNVERIFIED`); `serve` and
  `jobs work` retry the boot connection with full-jitter backoff for up to 60 s.
- Native backend routes (`server/routes/<name>/route.jsbrain` + `handler.jsbrain`) declare method, path, typed
  path/query parameters, forwarded headers, raw or JSON body, and per-route body limit (≤ 1 MiB), timeout, rate
  limit and auth; JSON keys that reach prototypes are refused.
- Signed webhook routes verify HMAC-SHA256 signatures (`t=…,v1=…` with timestamp tolerance, or `sha256=…` in hex
  or base64) over the exact raw body, with constant-time comparison and secret rotation from environment variables.
- `httpCall(url, options)` is auto-imported in server code for outbound API calls: per-attempt timeout, jittered
  retries only for idempotent requests or those with an `Idempotency-Key`, `Retry-After`, a response size cap,
  refusal of private targets and errors that never include query strings or header values.
- The backend OpenAPI document (`/_brain/docs`, `brain backend inspect`) now covers app-declared routes and file
  bucket upload, download, delete and metadata operations, with a shared error schema.
- `platform.logging` selects per-request JSON lines (`errors`, `all` or `off`) and a `slow` threshold; lines carry the
  request id and route template only, never paths, queries, headers, bodies or client addresses.
- Production backend answers send `Strict-Transport-Security` (one year, subdomains included).

### Changed

- `brain test`, `brain doctor` and MCP `brain_test` run in owned headless Chrome by default and never probe or open a
  connected Claude Viewer/Codex Viewer unless the user opts in with `--viewer`, `BRAIN_VIEWER=1`, `brain e2e run` or
  MCP `viewer: true`; the scaffold's agent guide no longer requires an extension.
- Adding the first extra language moves every fixed text to keys: text, sentences with values as one message with
  placeholders, visible attributes, `<meta seo>` title and description, and string literals in markup expressions.
  Keys are scoped by view path (`account.your_account`, not `index.your_account`), folded to ASCII, unique per text
  and never duplicated in the locale files. `brain add locale en` on a site in another language writes the framework
  texts in English.
- The kit's `<ErrorState>` reads its texts from the app's dictionary (`error_state.*` keys, documented in the i18n
  guide and INTERNALS §37) like the `form.*` messages, with the English text as the default when a key is missing.

- Job enqueue takes a per-queue transaction lock and a bounded count instead of one global lock and a full scan, so
  hook-enabled writes on different queues no longer serialize. The 10000 active-job cap now applies per queue.
- Backend relations: `ref:<resource>` fields install a foreign key with `on_delete` `restrict`, `cascade` or
  `set_null`, reject missing ids with 422 `REFERENCE_NOT_FOUND`, and support one-level `?include=` (docs/backend/relations.md).
- Backend list filters declared in `query.jsbrain`: typed operators, comma lists, related-field filters and relative
  times (`now-7d`); undeclared or repeated parameters answer 422 (docs/backend/filters.md).
- Backend list sorting by declared fields with null placement and a stable id tie-break (docs/backend/sorting.md).
- Backend list `total`, named aggregates with exact decimal sums and averages, and per-row related counts
  (docs/backend/aggregates.md).
- Backend keyset pagination: `next_cursor`, accepted back as `cursor` or `after`, bound to its sort (docs/backend/pagination.md).
- Backend search combines with declared filters, totals, aggregates and cursor paging when sorted (docs/backend/search.md).
- Backend relational ownership grants `owner.<ref>[.<ref>]` for read, create, update and delete (docs/backend/ownership.md).
- Backend per-field `visible` grants project responses and close restricted fields to filters, sorts, search and
  aggregates (docs/backend/visibility.md).
- Backend field access modifiers `readonly`, `writeonly` and `private` (`'str writeonly'` or `{ access }`): rejected from
  client input or never serialized as declared, preserved on full replacement, and marked in OpenAPI.
- Backend slug history: a field `{ type: 'str!', unique: true, slug: true }` keeps earlier slugs, and
  `GET /api/<resource>/redirects/<slug>` returns the current one for a permanent redirect (docs/backend/slugs.md).
- `brain backend serve` uses separate HTTP and worker pools (`BRAIN_DB_HTTP_POOL`, `BRAIN_DB_WORKER_POOL`), checks
  them against `max_connections` at boot, and sends Postgres timeouts as startup options instead of a session `SET`;
  HTTP adds a 1 s lock wait and, on Postgres 17+, a 9 s transaction cap.

### Changed

- Backend responses no longer include the record `owner` id for anonymous or unrelated readers; owners, relational
  owners and roles named in the read policy still receive it. Declare `expose_owner: true` in `query.jsbrain` to
  publish it. The OpenAPI row schema marks `owner` optional.
- The shared lexer decodes ASCII directly, scans ASCII identifier runs as bytes and indexes punctuation by first byte
  in the same longest-first order. Source-map scanning skips slash-free trivia gaps and builds its generated line index
  only to locate a failure. Emitted JS, server JS, CSS, maps and diagnostics are byte-identical; no compiler-speed
  claim is made until paired measurement.

### Fixed

- `throw redirect(url, status)` in `load` answers the redirect under `brain run` as it does in production; it was a
  500 with `[load] …: [object Object]` in the log. A thrown non-Error object is now logged as JSON.

- A form posted without JS is validated in the page's language (`form.*` and `form.error` of its dictionary), in
  `dist/server.mjs` and in `brain run`; in development a POST to `/<locale>/page` reached the wrong view (400).
- Pages that show `<ErrorState>` ship its `error_state.*` texts in their dictionary chunk.
- Tests can pass slot content: `mount(Comp, props, { slot: 'Text', slots: { hint: 'Text' } })` renders the default
  and named slots as text, so a component whose accessible text comes only from its slot no longer fails the B0406
  audit in its own test. The test `mount` now also forwards `provide`, which it previously ignored.
- An `{#if}` block no longer throws when its guarded value turns `null`: the scheduler brings an effect's owners up to
  date first, so `{#if data.file}{data.file.name}{/if}` disposes the block before `data.file.name` would re-run, even
  when another dependency of the condition re-ordered the subscriptions.
- B0910 no longer takes a page down because of native work or a loaded machine. The elapsed-time clock stops before
  an awaited expression is evaluated, so the synchronous start of a process's first `fetch` (or four parallel reads in
  `load()`) is not charged; author functions called inside the expression still are. Because that clock is wall-clock
  time, an overrun of the 200 ms allowance is now a diagnostic: it is logged with `console.warn` and reported once
  with `measured`, `limit` and its source location, without an owner, so no error boundary replaces the view. Steps
  and depth stay fatal and still stop runaway loops and recursion.
- The opt-in Viewer lane no longer fails "at open" when Claude Viewer and Codex Viewer are both connected and
  `BRAIN_VIEWER_PROFILE` names a profile of the second one: an explicit open refusal (nothing opened) moves to the next
  connected Viewer, `BRAIN_VIEWER_SERVICE=claude-viewer|codex-viewer` pins one, and Viewer failures now carry the
  adapter code and fix (`VIEWER_OPEN_REFUSED`, `VIEWER_PROFILE_REQUIRED`) instead of a bare stage.

- `brain build` no longer reports "Production removed unused bindings" for constants and imports of a `.brain` view
  that only its `server:` functions use; such facts are marked `serverOnly` and skipped by `brain quality`. The
  warning now needs a verified app-source removal, so runtime tree-shaking and generated helpers do not raise it.
- `:global(…)` after the first compound of a component selector (`.list :global(a)`) passed `brain check`, but the
  framework does not support `:global`, so the browser dropped the rule. It is now B0301 wherever it appears.
- A `load()` exported from `views/_layout.brain` was silently never run, leaving the layout's props empty. `brain check`
  now reports it as B0117 with the fix (load in the view, or read shared state from a channel).
- Production logs recorded a compiler budget failure (B0910/B0911) thrown by a view `load`, an RPC, a form or SSR as
  `NODE_INTERNAL_ERROR` with a generic fix. The log entry now keeps its `code`, `budget`, `limit`, `file`,
  `component`, `line`, `column` and actionable `fix`; the error message is still never logged.
- Streamed SSR routes (static `<meta seo>` with `load`) answered 200 when `load` redirected, threw `notFound()` from
  an imported helper or threw a deliberate 4xx, because the head went out before `load` settled. The head now waits
  up to 200 ms for `load`; an outcome in that time gets the same 303/404/4xx/500 as a non-streamed route. Slower
  loads keep streaming and handle the outcome inline.

- RPC and form bodies were capped at 64 KB with no setting, so an app sending a small file (for example base64 in an
  RPC argument) failed with 413. The default is now 1 MB, configurable up to 64 MB with `server.maxBodyKB`; the 413
  text names that setting and the production server logs it with the limit. Bodies are still read bounded. The dev
  server answers `Expect: 100-continue` (100 within the limit, 413 past it) instead of 417, and its sidecar now honors
  the configured deadline and rate and carries bodies past its former 16 MB request frame.

- The development compile cache keys each source by modification time, size and (on Unix) inode. A file replaced
  atomically while keeping its timestamp is recompiled instead of serving the previous output until a watch event.
- Deeply nested BrainScript, markup or CSS reports B0002/B0003 instead of overflowing the compiler stack; one small
  file could previously abort `check`, `build` and the MCP server. Span columns are computed in logarithmic time, so a
  single very long line no longer makes diagnostics quadratic.
- Live sockets that are accepted and then closed with "try again later" no longer reconnect and refetch forever; the
  retry budget resets only after a healthy connection. Long-lived reconnects keep working.
- Runtime resources are released: settled handler requests leave the component registry, synchronized stores free
  their channels, listeners and sockets on close and subtree unmount, and cached Prompt API sessions are bounded to
  the eight most recent.
- The development server unregisters closed HMR sockets immediately. `brain start` escalates workers that ignore
  SIGTERM to SIGKILL after reloads, memory restarts and health restarts, so an old worker cannot keep the listener.
- JSON-LD `Article`, `BlogPosting` and `NewsArticle` without `headline` are no longer reported as a warning: Google
  requires no Article property, so `headline` is now recommended (info, no score penalty) like `image`, `datePublished`
  and `author`.
- `brain run` serves `/llms.txt` (and `/<locale>/llms.txt`) like the build, and its dev `/sitemap.xml` now carries
  hreflang alternates with `x-default` for every locale and image entries for a view's literal `<img src>`, generated
  by the same code as `brain build`; a split sitemap answers `/sitemap-N.xml`.

### Security

- `httpCall` now checks every address a hostname resolves to, at connect time, and refuses private, loopback,
  link-local (cloud metadata), CGNAT, benchmark, multicast and reserved IPv4 and IPv6 targets, including IPv4-mapped,
  IPv4-compatible, NAT64 and 6to4 forms of them; before, a public name that resolved or rebound to such an address was
  contacted. Connections are not pooled, so a socket opened for an allowed private host is never reused. New options:
  `allowPrivate: ['billing.internal']` allows only the named hosts, `redirects: n` (default 0, redirects stay
  unfollowed) follows up to n hops and checks each target again, refuses https→http downgrades and drops credential
  headers on cross-origin hops, and `lookup` swaps the resolver whose answers are still checked. The development
  opt-out `BRAIN_OUTBOUND_ALLOW_PRIVATE=1` is ignored when `NODE_ENV` is `production`.

### Tests

- Pin that a native socket rejected at the handshake stops retrying within its bounded budget.

## [0.5.0] - 2026-10-30

### Added

- Opt-in `brain add resource ... --admin-ui` prepares project-owned, role-guarded list/detail/create/edit views,
  progressive forms and missing Design System controls in one revision-checked change plan. Existing files are
  never overwritten. The fixed reference edit fixture has no headroom at 30,720 B; arbitrary layouts are not
  guaranteed to fit that budget.
- Experimental native invalidation sockets with explicit exact-Origin configuration, persisted-session/JWT
  authentication, row/role revalidation, bounded rooms and graceful shutdown. Events carry invalidation metadata,
  not records or a durable replay log; this is a single-backend-process capability.
- Development `liveResource(resourceHandle, options)` attaches owner-scoped, coalesced HTTP refresh to those
  metadata events. Public principal changes release the previous connection; unmount releases owned timers and
  handles. Six actual compiled native/browser cases passed on the release binary.
- One `brain.json` declaration feeds native HTTP/socket origins, private build metadata and fixed development,
  static-production and Node gateways. Explicit false overrides disable Node activation. Disabled projects do not
  acquire a socket listener or live runtime asset.
- nginx/PM2 templates route opt-in sockets through the appropriate fixed Rust or Node authority. Exact route,
  query/method/protocol checks, credential projection and disabled-topology compatibility have component coverage.

### Fixed

- Development thread-admission failures return actionable startup errors or best-effort503 responses instead of invoking the CLI panic hook. Admission permits recover and repeated diagnostics are coalesced; the64-connection cap and production worker behavior remain unchanged.
- Development imports of invalid value modules now reject with their original compiler diagnostics instead of returning a component-shaped fallback. Component fallbacks, durable agent feedback and recovery remain intact; static named-import linking retains its explicit limitation.
- Accept the existing GET `cache: 'no'` runtime contract in the checker, including when app-wide data caching is disabled. Keep that explicit endpoint privacy intent instead of suggesting its removal.
- Source-map scanning requests validated token boundaries without copying discarded identifier and literal values.
  The parser keeps its normal token payloads; marker ownership, source maps and generated-code diagnostics remain intact.
- Build DOM access-path strings by appending instead of repeatedly copying their growing prefixes. Generated traversal expressions remain byte-identical; this is not a claim that browser sibling traversal is already linearized.
- Doctor retains fresh build measurements when the payload budget fails, runs SEO against those current pages, and keeps its overall build gate failed. Source failures never reuse stale SEO output; absent test files no longer appear as a measured zero-leak result.
- Future release publication requires the same-commit source verification job to pass, including when reusing reviewed package artifacts. Canceled runs and manual pack-only dispatch cannot publish.
- Release change-metadata, preview-admission and legacy-writer locks explicitly when their leases end,
  including when a forked child temporarily retains the same descriptor. Contention still fails immediately;
  interrupted lock syscalls retry at most three times and other errors preserve their safe error category.
- Release the project-manifest writer lock explicitly when its lease ends. A child forked concurrently by the same
  process (for example an MCP session or a parallel test) no longer makes the next metadata refresh report busy.
- Preserve author strings, template text, regular-expression literals and generated HTML containing source-marker
  lookalikes such as `/*@L71*/`. Source-map stripping recognizes only exact compiler marker comments in the
  framework lexer's trivia; literal tokens remain data, including inlined components and public environment
  constants. Author JavaScript comments are discarded by the parser before emission and cannot redirect maps.
  Parenthesize regex-leading expression statements so compiler-added blocks preserve lexical context. Generated
  syntax that cannot be scanned now stops compilation with an explicit generated-location diagnostic.

### Internal

- Add an opt-in Node Upgrade bridge for native invalidation sockets, including private production/helper
  packaging and development sidecar copies. It delegates protocol authentication and authorization to Rust,
  preserves trusted Origin and native credentials, and bounds connections, buffering and lifetime. Public
  project configuration, browser subscriptions and Rust gateways are integrated and covered by the combined source
  gates and the native/browser acceptance run. The private manifest boolean and explicit overrides are
  strictly typed; helper presence does not activate transport.

### Upgrading

Socket configuration is disabled by default. To opt in, declare canonical `backend.origins` and its explicit
`sockets.allowedOrigins` subset, select the public site URL, and configure a fixed private backend authority.
Development/test servers fail if their actual Origin is not declared; an automatically chosen port is never
silently authorized. Access-token renewal before socket reconnection is not automatic. Administrative views are
an explicit generator flag and preserve existing project sources.

## [0.4.0] - 2026-10-30

### Added

The following 34 points are the detailed feature inventory for this release. Deferred work is labeled explicitly.

1. **Project-owned Design System foundation.** New projects ship editable design tokens and agent instructions for consistent colors, typography, spacing, radii and component organization. Blueprint, seed, configuration and adoption tools extend the project's own CSS system without installing a CSS framework.

2. **Editable basic components.** Project-owned controls expose explicit prop contracts and loading, busy, disabled and validation states. Numeric Input defaults use step="any" only for number controls; existing controls are preserved.

3. **Component gallery and manifests.** A searchable static gallery and per-component manifests expose component contracts, sources and design references. Agents can discover reusable UI without reading every implementation file.

4. **Mobile-first design guidance.** Foundations and generated guidance address responsive layouts, safe areas, touch controls and mobile input behavior. Exact, unambiguous design-token reuse suggestions remain author-reviewed warnings rather than automatic cascade rewrites.

5. **Guarded upgrades and design adoption.** Upgrade previews inventory existing files, preserve unknown configuration/design fields and prepare revision-checked package-pin edits. Design adoption is separate; installation and behavior migrations remain explicit decisions.

6. **Scoped CSS deduplication.** Component styles retain encapsulation while equivalent declarations can share compiler-owned output under compatible selector/context/order rules. Small semantic differences and public contracts keep distinct output.

7. **Production cleanup with agent feedback.** Proven unused bindings, imports and declarations are removed during production compilation, with structured source-cleanup feedback. Observable effects, throwing reads, live bindings and module evaluation are preserved; this is not a claim of complete ESLint/Stylelint coverage.

8. **Deterministic compilation and bounded caches.** Runtime pruning converges in stable bounded passes rather than hash-map iteration order. Content/configuration/compiler-aware caches reject unsafe or incomplete entries, and source reads have explicit file, byte and time bounds.

9. **Zero executable JavaScript for eligible static pages.** Successful static prerenders can emit HTML/CSS without hydration or router startup, including in mixed sites. Interactive, guarded, request-dependent and server-rendered routes retain the execution they require.

10. **Final-asset byte accounting.** Build ledgers attribute emitted raw/gzip/Brotli JS and CSS assets and distinguish initial, deferred and conservative route references, including .mjs modules. Asset accounting is separate from observed network transfer, browser execution time and per-rule compressed-byte provenance.

11. **Predictive navigation workers.** Page-local next-route/asset plans support bounded speculative fetching from link visibility and user intent. Time/byte/concurrency limits, session-write invalidation and cancellation keep speculation within its declared lifecycle.

12. **Immutable assets and precompression.** Content-hashed assets retain immutable caching. Build-time Brotli quality 11 and gzip results are cached by content/settings; native Rust and Node delivery negotiate encoding weights and explicit exclusions without applying static-asset caching to private HTML or APIs.

13. **Fragment hot reload.** Proven-compatible template text and attribute edits preserve live nodes, focus and state. Changed wiring and unproven fragment updates use an explicit fallback; development proof metadata is excluded from production output.

14. **Native types and browser-target diagnostics.** Conservative inference connects declarations, signals, schemas, API bodies and form bindings with mechanical warnings B2001-B2005. Pinned Baseline evidence adds B2101-B2103 for app code; unsupported browser globals remain visible warnings, and unknown flows are not presented as proven types.

15. **Experimental Rust/Postgres backend.** Literal resource schemas and policies drive validation, CRUD, search and OpenAPI. PostgreSQL migrations are explicit and checked; the HTTP/database stack uses maintained Rust infrastructure while the compiler keeps its own parser, bundler and minifier.

16. **Persistent native sessions and JWT.** Argon2id authentication, revocable persisted sessions and optional access/rotating-refresh JWT sessions provide native identity. The backend chooses the configured mode; failed JWT authentication never falls back to another provider.

17. **One native sign-in authority for SSR, RPC and forms.** ctx.backend.login relays validated native HttpOnly cookies and returns only the canonical sanitized user from a same-origin POST server function. New sign-in pages share this flow with JavaScript and progressive no-JavaScript submission; deployed runtimes cannot activate the development demo implicitly.

18. **Google sign-in, recovery, verification and roles.** Google nonce/JWKS verification, password recovery, email verification and configured roles have project-owned recipes. Optional Resend delivery requires private operator configuration, and first-admin promotion is an explicit command rather than a signup privilege.

19. **Request-scoped server services and repositories.** ctx.backend.resource exposes list/get/create/update/remove through the same native schemas, policies and cookie identity used by the API. Operations share bounded transport/cancellation; writes require same-origin POST and are not retried automatically.

20. **Native resource support generation.** brain add resource creates schema/policy/hooks/search contracts, typed collection/detail clients, server services/repositories and a discoverable schema-revision snapshot. It preserves routes, guards, controls and budgets; administrative UI is marked planned and its unfinished renderer is excluded from the public generator.

21. **Enforced hooks and persistent queues.** Configured before-write hooks run through bounded private Node executors on Unix, revalidate returned data and reject same-record conflicts. After-write events commit with the mutation in a PostgreSQL outbox; leased workers, retries and terminal states provide at-least-once delivery, so handlers must be idempotent.

22. **Signed webhooks.** Inbound HMAC verification checks event identity, timestamp and replay state. Durable encrypted payloads, signed outbound deliveries, bounded retries and validated HTTPS destinations keep provider integration explicit; configuring or building a project does not send external messages.

23. **Search, slugs, short links and HTTP helpers.** Explicit public search fields use PostgreSQL full-text/trigram indexes. Native utilities also cover slugs, authenticated short-link creation, validated redirects, status/response helpers and safe default error pages with real HTTP statuses.

24. **Private image library and optional cloud storage.** Content-validated originals, bounded renditions/crops, versioned ownership metadata and leased cleanup support native media. Optional Google Cloud Storage uses an official-SDK adapter and explicit credentials/configuration; it does not create buckets or upload during scaffolding.

25. **Concurrent agent changes.** Per-file leases, SHA-256 revisions, checked plans, individual atomic replacement and conditional recovery protect cooperating agent edits. Multi-file changes are recoverable logical transactions, not an instantaneous filesystem transaction; external-editor races remain explicit.

26. **Native CLI and MCP discovery.** New projects include Claude Code/Cursor MCP registrations, CLAUDE.md importing AGENTS.md, optional edit-time checks and compact tool profiles. Component search, contracts, graph/context/impact/why tools provide structured navigation; registration is distinguished from a verified live client connection.

27. **Actionable error feedback.** Structured diagnostics preserve known source/generated locations, bounded frames, causes, mapping precision, truncation and request references. Durable compiler feedback reaches local agents before browser overlay publication; production public messages exclude raw traces, internal paths and arbitrary exception messages.

28. **Quality panel and project history.** Private JSON/Markdown/panel output exposes code-quality observations, proposed fixes and acceptance evidence. Project-local tasks, history and lesson proposals distinguish reported claims from verified results; they do not imply model retraining or automatic external issue publication.

29. **Native form validation and runtime safeguards.** Required/blank/type checks, field errors and duplicate-submit locking retain client/server consistency. Proven flat literal forms can use smaller capability-specific runtime paths, while dynamic/async validation remains available; owned reactive/worker budgets do not claim to predict every leak or stop all foreign code.

30. **Shareable public navigation state.** Selections and native dialogs can synchronize declared public state with URL parameters and restore direct links/back/forward while preserving unrelated parameters. Credentials, private form values and transient state are excluded from this navigation contract.

31. **Browser data and worker capabilities.** IndexedDB records, small public preferences/cookies and an optional official SQLite Wasm/OPFS adapter support bounded local storage. Dedicated/shared worker RPC and explicit worklet, transfer, shared-memory and canvas capability checks preserve browser prerequisites and fallbacks.

32. **Official integrations and selective dependencies.** Discoverable OpenAI/Claude/Gemini and Google-service adapters favor official SDK compatibility and selective installation/upgrades. Installed ESM imports and explicit integrity-pinned CDN acquisition use the compiler graph with side-effect preservation; native date/hash helpers and library tools are also discoverable.

33. **PM2 and nginx deployment configuration.** Reviewable configurations cover static/Node SSR frontends, optional Rust backends and supervised queue workers with fixed loopback upstreams and graceful lifecycle settings. Four topology configurations passed actual PM2/nginx parsers; syntax validation is not a claim that a public host was activated.

34. **Agent-oriented end-to-end and benchmark tooling.** Detected connected Codex Viewer/Claude Viewer adapters support scenario execution, explicit profile selection and owned-tab cleanup; headless accessibility/optional heap and engine-matrix checks are complementary evidence. Provider-neutral LLM benchmarks record explicit models, frozen spec/binary hashes and real first-pass outcomes, rejecting compiler crashes or malformed diagnostics.

### Changed

- Production public error output uses safe references; raw traces remain in private diagnostic channels.
- Runtime export pruning now converges in stable bounded passes instead of depending on hash-map iteration order;
  removed functions no longer permanently retain another runtime module's unused parser or core exports.
- Server-rendered view styles use immutable compressed stylesheet assets, separate from personalized HTML.
  Proven flat literal form rules use tracked specialized validators; dynamic/bounded/nested schemas retain validation.
- JavaScript ledgers include emitted `.mjs` SDK modules and their static dependencies.
- Safe HMR template text/attribute edits preserve live nodes, focus and state; incompatible wiring has an explicit fallback.
- npm packages foreground the Rust-powered full-stack compiler and carry precise LLM, frontend/backend, CLI,
  Design System and testing discovery keywords, without claiming unrelated IoT, robotics or mathematics capabilities.

### Fixed

- Server module file URLs use platform-native path conversion: Windows verbatim drive/UNC paths and reserved filename characters no longer corrupt module specifiers; modification-time cache busting is retained.
- Native release smoke failures report their phase, allowed diagnostic/Node codes and known exit status before cleaning private scratch output.
- Resources with no configured search fields no longer fail their first write: additive migration 7 handles PostgreSQL's null trigger-argument array without changing prior migration checksums.
- Development HMR proof ranges account for prepended guard imports; location bookkeeping cannot mask the wrong generated string.
- Feedback writers explicitly release their own file lock even when a child retains a duplicate descriptor. Locale generation keeps its existing writer guard while applying translation fixes.
- Runtime npm tarballs retain their actual JavaScript modules alongside notices. Native packages carry verified Cargo/std/toolchain notice inventories, and publication includes native and anonymous-registry smoke checks.
- Decoded static routes cannot expose private server modules, environment files or deployment configuration; private Node traces discard arbitrary exception messages while preserving source frames.
- Native account adapters honor hosting prefixes, reject foreign application bases and never inherit external API origins.
- LLM benchmarks reject compiler crashes/invalid diagnostic output and use valid scaffold names for dotted model identifiers.

### Documentation

- The site hero shows the `npm create` command with a copy button (cbb0917).

### Upgrading

- New type/browser diagnostics are warnings in this minor development cycle. Inspect `brain preflight`; do not
  disable security diagnostics. `brain upgrade <exact-version>` prepares pin edits only; installation and semantic
  migrations remain explicit. Atomic plans require leases and exact revisions, including null for new files.
- Existing app: run `brain agent setup` to merge local MCP registrations; add `--hooks` only to opt into Claude Code
  edit feedback. Restart the client and verify its tools/hooks. Source installations must use the installed brain
  command in their MCP config; npm installations use the pinned local binary.
- New diagnostic B0734 is a doctor warning about missing local MCP configuration, not a failed connection test.
  B0735 rejects invalid opt-in resource/job schemas, policies or hook references. Existing B04/B05 severities do not
  change, and ordinary server folders without backend metadata keep their previous meaning.
- Connect the experimental backend through a fixed loopback BRAIN_BACKEND_URL for native proxy/SSR auth; migrate
  only the selected Postgres environment explicitly. Validate each existing production API slice before replacement. Account email needs explicitly configured delivery; admin provisioning is explicit. Native authenticated socket rooms and production Upgrade tunnels are deferred beyond this checkpoint.
- A fresh frozen LLM generation gate and production topology/latency benchmarks remain acceptance work for this slice.

### Measured migration and known limits

The real npm 0.3.1 compiler generated the migration fixture; its archive integrity was verified before execution.
The same source/data inputs retained `budget.viewKB: 30`. These are verified pre-release build-ledger snapshots,
not measured network traffic or a speed comparison:

| Fixture / compiler snapshot | Conservative `/login` bytes | Original 30 KiB budget |
|---|---:|---|
| Released 0.3.1 starter, compiler 0.3.1 | 26,984 | Pass |
| Same starter, initial 0.4.0 checkout | 32,782 | Fail |
| Same starter, optimized 0.4.0 checkout | 29,836 | Pass |
| New 0.4.0 starter, optimized checkout | 30,223 | Pass |

Totals include gzip JS/CSS plus raw personalized SSR HTML, including conservative deferred-code references.
The real adoption/CAS regression preserved 40 pre-existing non-package files, unknown configuration/design fields,
token/font bytes and opaque local data. It changed the package declaration without installing the destination package.
Two separate cold-cache compiler processes produced identical complete build files and signatures for the new starter.
These checkout snapshots are not release-binary performance benchmarks.

- Native authenticated sockets/rooms and their Node/Rust/nginx Upgrade integration are not part of this checkpoint.
- Source mapping is line-level where proven; source columns remain null when unavailable. Precise arbitrary minified-byte
  provenance and `brain explain-output <offset>` are not implemented. `brain explain <code>` explains diagnostics.
- General cross-module constant propagation, strength reduction, common-subexpression elimination and loop-invariant
  hoisting are not established capabilities. Existing cleanup/mangling is not proof of these mathematical passes.
- Asset ledgers measure emitted payloads and distinguish initial/deferred references; they do not prove browser timings,
  attribute every compressed byte to a CSS rule, or establish a universal advantage over another framework.

## [0.3.1] - 2026-10-29

### Changed

- Releases: every `v*` tag publishes the 11 npm packages through npm Trusted Publishing (OIDC, no stored token, no
  approval step); `docs/NPM-RELEASE.md` describes the new flow (57264a4).

### Documentation

- README, npm package descriptions and the site lead with "built in Rust" and the ~34 ms build benchmark; the npm
  README links the cover and the badges to the website.

## [0.3.0] - 2026-10-29

### Added

- `brain guide [topic] [--json]` and the MCP tool `brain_guide`: task playbooks for agents embedded in the binary
  (`start`, `views`, `data`, `forms`, `server`, `seo`, `a11y`, `webmcp`, `tests`, `i18n`, `performance`), each with
  steps, verify commands, common mistakes with the diagnostic that catches them and a minimal correct example. The
  `seo` guide starts from the target query and covers answer-first pages, FAQ, authors, freshness and the AI crawler
  policy. Tests reject a guide that cites an unknown diagnostic code or command. `brain new`'s AGENTS.md, SPEC.md
  and `brain --help` point to it.
- WebMCP runtime `tool(name, description, params, run, { title, readOnly, consequential, untrusted })` passes
  `title` and `annotations: { readOnlyHint, consequentialHint, untrustedContentHint }` to the registration (WebMCP
  draft 2026-10-27).
- B0411 (error): an `<a href>` with no accessible name (no text, `aria-label` or image with alt).
- B0412 (warning): link text that is only a generic phrase such as "click here" or "read more".
- B0413 (warning): an `alt` that is a file name or a lone generic word such as "image" or "logo".
- B0414 (error): an `<iframe>` without `title` or `aria-label`.
- B0415 (warning): a `<video>` with controls or sound that has no captions or subtitles track.
- `<meta seo keyword="…">` is part of the authoring contract: an indexable view without it is warning B0502, and
  B1816 now also asks for the keyword in the description (the home page `/` is not asked for it in its URL).
  `brain new`, `brain add view|collection`, the examples and the generated AGENTS.md carry a keyword.
- B1836 (info): a page without `keyword` whose title or description does not name its H1 topic ("Home" over an
  "Offline task planner" page). The `brain new` sample posts name their topic in the description.
- Every page gets one JSON-LD `@graph` tying `WebSite`, `Organization`, `WebPage` (name, description, language,
  `dateModified`, primary image, breadcrumb), `BreadcrumbList`, FAQ and `BlogPosting` together by `@id`; before,
  `WebSite` and `Organization` were on the home page only and nothing said which page a node belonged to. A type
  the author declares still replaces its automatic node.
- A page URL requested with `Accept: text/markdown` (preferred over `text/html`) answers its Markdown twin in
  `brain start` and the static server, with `Vary: Accept`; browsers still get HTML. `seo.markdown=false` turns it off
  together with the `.md` copies.

- Every built page names what built it: `<meta name="generator">` is followed by a comment with the BRAINLLM home page
  and repository, llms.txt and llms-full.txt end with a `## Built with` section, and `brain start` answers with
  `X-Powered-By: BRAINLLM (https://chrisifm.github.io/BRAINLLM/)`.
- `rss.xml`, a site-wide feed like WordPress `/feed`, plus `<section>/rss.xml` for every section without a content
  collection, and `sections.json`, one manifest of every section with its title, description, home page, feed and pages
  (URL, Markdown copy, lastmod). Every page links both. On by default; `seo.feed` and `seo.sections` turn them off.
- Predictive prefetch in the client router: internal links that scroll into view are fetched while the browser is
  idle, hover, focus or touch fetch a link first, and the next navigation swaps from memory with the page's chunks
  already preloaded. Any write (a form submit, an `api()` write, a server function call) forgets the fetched pages;
  files, `/api/`, `/auth/`, log-out, unsubscribe and confirm links and URLs with a token are never fetched, and the
  server's `load` sees `ctx.prefetch`. `data-prefetch="false"`, `<meta name="brain-prefetch" content="off">` and
  Save-Data turn it off. Pages no longer carry Speculation Rules: the router intercepts every click, so the browser's
  prerender was never used and only doubled the request.
- `ai`, a primitive for Chrome's built-in AI (Gemini Nano): `ai.ready()`, `ai.prompt`, `ai.stream`, `ai.session`,
  `ai.summarize`, `ai.translate`, `ai.detect`, `ai.write`, `ai.rewrite` and `ai.proofread`, feature-detected and
  `'unavailable'` in other browsers and on the server. `brain guide ai` covers when and how to use it.

### Fixed

- `brain seo audit` reads each view's `keyword`, so it reports the same B1816 findings as `brain build`.
- An app whose name is a runtime helper (`brain new t`) builds again: a word `t` in server text or `logout(` no
  longer imports brain-i18n.js on the server.
- `<meta seo schema="Article">` on an SSR page becomes one JSON-LD node built from that request's title,
  description, canonical, `og:image` and `lastmod`; `brain start` used to write a `<meta name="schema">` tag and keep
  the build's stale node. The build's node now carries `headline` for article types, `image` and `dateModified`, and a
  leftover `<meta name="schema">` (a view's own `<head>` block) is turned into JSON-LD by the SEO step.
- B1831 (questions without FAQ) no longer sells FAQPage as a Google rich result: Google stopped showing FAQ rich
  results on 2026-05-07; the markup stays because answer engines and Bing read it.
- `brain check` on a view outside any app no longer walks up to `/` looking for `_guard.jsbrain`; only the view's
  own folder is searched.

### Documentation

- The served spec (`brain spec`) points to `brain guide forms|server|seo` for form messages, sessions and live
  sitemaps instead of spelling them out, and says that a module the app does not have yet is declared in the file or
  created with `brain add`: Haiku 5.5 had dropped to 17/20 first-try passes on the 0.2.0 spec (bench/llm/README.md).
- Site and README: the title, hero, metadata and footer say up front that BRAINLLM is a compiler written in Rust.

## [0.2.0] - 2026-10-29

### Added

- `export async function sitemap({ env })` in a dynamic view without `paths()`: the server adds those live pages to
  `/sitemap.xml` (cached 5 minutes, capped at 50 000 URLs, `/sitemap-dynamic.xml` when the build wrote an index).
  `sitemap()` outside a dynamic view is B0117 (#8).
- `notFound()` from `load` (thrown or returned) answers 404 with `views/404.brain` in `brain start`, `brain run` and
  prerender; routes whose `load` can return it are not streamed (#7).
- B0133: replacing a form's `f.v` is rejected, because the inputs keep reading the original field signals (#6).
- Validation messages are localized through the app dictionary (`"form.required"` and friends in `i18n/<locale>.json`), falling back to English (#6).
- `brain schema` lists `seo.ai`, `seo.og`, `seo.search` and `seo.news` (#9).

### Fixed

- `<select value>` and `<option value>` keep their value in SSR, prerender and the browser (#7).
- `canonical` and `og:url` on dynamic pages use the request path instead of the route pattern; a view's head tags
  replace the layout's tags with the same name, property or canonical (#7).
- A client-side `_guard.jsbrain` that reads `ctx.user` falls back to a full page load so the server decides (#7).
- Logout no longer stalls in Chrome: session clearing sends `Clear-Site-Data: "storage"` only, and session-bearing
  SSR HTML is `private, no-store` (#7).
- llms.txt section headings use the title of the section's own page (#8).
- The `*` route and special `!` routes never appear in sitemap.xml or llms.txt (#8).
- The starter login button uses `busy={f.busy}`, so it disables while signing in (#9).

### Documentation

- SPEC: `ctx.session` and `ctx.env`, signed session cookies, server function error handling, `load` only in views,
  and that `brain run` does not render view markup on the server (#9).
- Site: a real-world testing section with the fixes above.

## [0.1.0] - 2026-10-28

### Added

- First public npm release for seven native platforms (macOS arm64/x64, Linux x64/arm64/musl, Windows x64/arm64),
  the runtime and the `npm create @christianirack/brainllm` and `npm create @christianirack/brainll` initializers (#5).

[Unreleased]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.34...HEAD
[0.10.34]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.33...v0.10.34
[0.10.33]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.31...v0.10.33
[0.10.31]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.30...v0.10.31
[0.10.3]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.2...v0.10.3
[0.10.2]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.1...v0.10.2
[0.10.1]: https://github.com/chrisifm/BRAINLLM/compare/v0.10.0...v0.10.1
[0.10.0]: https://github.com/chrisifm/BRAINLLM/compare/v0.9.0...v0.10.0
[0.9.1]: https://github.com/chrisifm/BRAINLLM/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/chrisifm/BRAINLLM/compare/v0.8.12...v0.9.0
[0.4.0]: https://github.com/chrisifm/BRAINLLM/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/chrisifm/BRAINLLM/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/chrisifm/BRAINLLM/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/chrisifm/BRAINLLM/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/chrisifm/BRAINLLM/releases/tag/v0.1.0

<!-- Maintainer acceptance is tracked locally; this section describes implemented source, not a release verdict. -->
