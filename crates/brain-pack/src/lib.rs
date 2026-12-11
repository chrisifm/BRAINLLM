//! brain-pack: production bundler (INTERNALS §6, §10). Builds the module graph from `views/`, emits one content-hashed
//! chunk per module (shared modules are emitted once, so each view only downloads what it imports), one CSS file per
//! view (its component styles, in `@layer` order) plus a shared tokens file, and one HTML page per static route.
//! Compilation is injected (`Compile`) so this crate does not depend on the compiler front end.

/// Where BRAINLLM lives: every built page names it next to `<meta name="generator">` (INTERNALS §32).
pub const HOME: &str = brain_lex::branding::HOME;
pub const REPO: &str = "https://github.com/chrisifm/BRAINLLM";
pub mod gzip;
mod brotli;
mod build_cache;
mod asset_layout;
mod feedback;
mod sentry;
mod native_vitals;
pub use native_vitals::NativeVitalsOptions;
mod error_fallback;
pub use feedback::Optimization;
pub use build_cache::Stats as BuildCacheStats;
pub mod ledger;
pub mod impact;
pub mod cache;
pub mod private;
mod socket_options;
pub use socket_options::{BuildOptions, NativeSocketOptions};
pub mod classes;
pub mod cssdedup;
mod css_values;
pub mod server;
pub mod server_warmup;
mod server_runtime;
pub mod cache_budget;
mod runtime_shake;
mod navigation;
pub mod prerender;
pub mod routes;
pub mod sha;
pub mod dependencies;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What the compiler returns for one source file in production mode.
pub struct Unit {
    pub js: String,
    pub css: String,
    /// Non-empty when the module has `load` / `server:` code (needs `dist/server.mjs`, #51).
    pub server_js: String,
    /// Names of its `server:` functions (RPC endpoints `/_r/<hash>/<fn>`).
    pub server_fns: Vec<String>,
    pub server: brain_lex::ServerMetadata,
}

pub type Compile<'a> = &'a dyn Fn(&str, &Path) -> Result<Unit, String>;

pub struct Input<'a> {
    pub root: PathBuf,
    pub compile: Compile<'a>,
    /// Runtime core already minified with `RUNTIME_MAP` (or plain when `short_runtime` is false).
    pub runtime_core: String,
    /// Sibling runtime modules (brain-dev.js is never shipped; brain-wc.js, brain-form.js… only if imported).
    pub runtime_siblings: Vec<(String, String)>,
    /// `<style>@layer …;</style>` order, from brain-css.
    pub layer_order: String,
    /// Minify JS chunks (mangling + `log()` removal).
    pub minify: bool,
    /// Absolute origin (`--site`) for canonical/og:url.
    pub site: Option<String>,
    /// Runtime DOM shim source; `Some` enables build-time prerender (needs Node).
    pub shim: Option<String>,
    /// `<meta name="generator">` version label (empty omits that tag; build attribution remains).
    pub generator: String,
    /// Writes the server module of a view (its `server_js` with imports resolved) and returns its `file://` URL and
    /// content. Needed to evaluate `paths()`, build-time `load`, `seo(props)` and `head(props)` (INTERNALS §32).
    pub server_module: Option<&'a dyn Fn(&str) -> Result<(String, String), String>>,
    /// `brain.json` `cache` (INTERNALS §35): HTTP headers, service worker, offline page, precache budget.
    pub cache: cache::CacheCfg,
    /// RUNTIME's `runtime/server/server.mjs`. With it, views with `load`, dynamic routes without `paths()` and
    /// `server:` functions ship as `dist/server.mjs` + `dist/_server/` (#51); without it they fail the build.
    pub server_mjs: Option<String>,
    /// Phase reporter `(phase, done, total)` for the terminal view (total 0 = unknown). Cheap; called from workers.
    pub progress: Option<&'a (dyn Fn(&str, usize, usize) + Sync)>,
    /// Post-pages step (brain-cli passes brain-seo's `finish`).
    pub post: Option<Post<'a>>,
}

pub struct Page {
    pub route: String,
    pub file: String,
    pub html: String,
    /// The view it comes from (`views/about.brain`).
    pub view: String,
    /// Evaluated page metadata for discovery; never inferred from a file modification time.
    pub lastmod: Option<String>,
}

/// What the post-pages step (SEO) returns: generated text and binary files plus warnings.
#[derive(Default)]
pub struct PostOut {
    pub files: Vec<(String, String)>,
    pub binary: Vec<(String, Vec<u8>)>,
    pub warnings: Vec<String>,
    /// `(CSP directive, source)` third-party origins the pages need (Google tags): added to the build's CSP.
    pub csp: Vec<(String, String)>,
    /// Absolute origin of the site: the server's `sitemap()` URLs need it even when the build's sitemap lists nothing.
    pub site: Option<String>,
}

/// Runs after the pages are assembled (HTML may be rewritten in place) and before caching, the build signature and
/// precompression, so what it adds is hashed, precached and gzipped like the rest. Gets the other dist files as
/// `(path, size)`. `Err` fails the build (e.g. a broken internal link).
pub type Post<'a> = &'a dyn Fn(&mut [Page], &[(String, u64)]) -> Result<PostOut, String>;

pub struct Output {
    /// `dist/` relative path → content.
    pub files: BTreeMap<String, String>,
    /// `dist/` relative path → bytes (the precompressed `.gz` of every text file).
    pub binary: BTreeMap<String, Vec<u8>>,
    pub pages: Vec<Page>,
    pub warnings: Vec<String>,
    /// Per page: what it downloads, before and after each pass.
    pub report: Vec<ReportRow>,
    /// Build signature (§35.7): hash of everything in dist/; the same source gives the same signature.
    pub signature: String,
    /// Final emitted asset accounting, split into initial and deferred JavaScript.
    pub ledger: Vec<ledger::PageLedger>,
    pub build_cache: BuildCacheStats,
    pub optimizations: Vec<Optimization>,
}

/// Bytes one page downloads: its HTML plus every JS/CSS file it references.
pub struct ReportRow {
    pub route: String,
    /// JS as codegen emitted it (before minification and tree shaking).
    pub js_raw: usize,
    /// JS after minification + tree shaking.
    pub js_min: usize,
    /// …and gzip-compressed (own optimal-parse gzip).
    pub js_gz: usize,
    pub css: usize,
    pub css_gz: usize,
    pub html: usize,
    pub html_gz: usize,
    /// Part of `html_gz` that is not this view's to spend budget on: the credit line and the shared tokens sheet.
    pub html_shared: usize,
    /// The page's largest JS/CSS files, compressed, named by their source (`comp/chart.brain`, `lib/fmt.jsbrain`,
    /// `runtime/…`) when known: what to look at first when the page goes over `budget.viewKB`.
    pub heaviest: Vec<(String, usize)>,
}

/// How many files `ReportRow::heaviest` keeps.
const HEAVIEST: usize = 5;

/// The largest JS/CSS files a page downloads, compressed, largest first; each named by its source when known.
fn heaviest_assets(seen: &HashSet<String>, files: &BTreeMap<String, String>, binary: &BTreeMap<String, Vec<u8>>, sources: &HashMap<String, String>) -> Vec<(String, usize)> {
    let mut all: Vec<(String, usize)> = seen
        .iter()
        .filter(|f| f.as_str() != "sw.js" && (f.ends_with(".css") || f.ends_with(".cssbrain") || ledger::javascript(f.as_str())))
        .filter_map(|f| {
            let c = ledger::emitted_text(f, files, binary)?;
            let z = transfer_size(c.as_bytes(), binary.get(&format!("{f}.gz")).map(Vec::as_slice));
            Some((sources.get(f).cloned().unwrap_or_else(|| f.clone()), z))
        })
        .collect();
    all.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    all.truncate(HEAVIEST);
    all
}

/// Build-step cache in `<app>/.brain/cache/<kind>/` keyed by the input's content hash (INTERNALS §28: the build
/// reuses work whose input did not change). Failures to read or write the cache only cost a recomputation.
fn cached_bytes(root: &Path, kind: &str, input: &[u8], f: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    build_cache::get(root,kind,input,env!("BRAIN_PACK_FP"),f)
}

/// A precompressed copy (`.gz`, `.br`, `.zst`) depends only on the input bytes and the codec: keyed by the codecs'
/// fingerprint (`BRAIN_COMPRESS_FP`, build.rs) instead of the whole toolchain's, it survives a BRAINLLM upgrade that
/// leaves the codecs alone (a 1442-page site recompressed all 4477 files after every release).
fn cached_codec(root: &Path, kind: &str, input: &[u8], f: impl FnOnce() -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> {
    build_cache::get_bounded(root, kind, input, env!("BRAIN_COMPRESS_FP"), build_cache::CODEC_ENTRIES, f)
}

#[cfg(test)]
#[test]
fn compress_workers_never_exceed_the_files() {
    assert_eq!((compress_workers(0), compress_workers(1)), (1, 1));
    assert!((1..=64).contains(&compress_workers(10_000)));
}

/// Files larger than this are precompressed with the fast codecs in every `staticOutput.compression` profile.
const LARGE_COMPRESS: usize = 1 << 20;

/// Threads that precompress the build: one per core up to 8 (each file is independent and lands in a sorted map, so
/// the output does not depend on the count). `BRAIN_COMPRESS_WORKERS` (1..=64) fixes it, e.g. 1 or 2 on a busy server.
fn compress_workers(files: usize) -> usize {
    let fixed = std::env::var("BRAIN_COMPRESS_WORKERS").ok().and_then(|v| v.trim().parse::<usize>().ok()).filter(|n| (1..=64).contains(n));
    fixed.unwrap_or_else(|| std::thread::available_parallelism().map_or(2, |n| n.get()).min(8)).clamp(1, files.max(1))
}

/// brain.json `"base"` (#148): where the app is hosted, normalized to `/` or `/x/…/`. Read here so the build needs
/// no extra input; only a top-level `"base"` string counts.
pub fn read_base(root: &Path) -> String {
    match read_json_str(root, "base") {
        Some(v) => {
            let v = v.trim().trim_matches('/');
            if v.is_empty() { "/".into() } else { format!("/{v}/") }
        }
        None => "/".into(),
    }
}

/// brain.json `"server"` (INTERNALS §11.1): the RPC/form body limit, the RPC/load deadline and the per-IP+function rate.
/// The build writes it into `_server/manifest.json` for server.mjs, and `brain run` reads it per request, so the dev
/// and production servers enforce the same values. `BRAIN_MAX_BODY_KB`, `BRAIN_TIMEOUT_MS` and `BRAIN_RPC_LIMIT` still win.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerLimits {
    pub max_body_kb: u64,
    pub timeout_ms: u64,
    pub rpc_per_minute: u64,
    /// Send 103 Early Hints from the Node server. Off by default: nginx below 1.29 takes a 103 as the final response.
    pub early_hints: bool,
}

impl Default for ServerLimits {
    fn default() -> Self {
        ServerLimits { max_body_kb: 1024, timeout_ms: 10_000, rpc_per_minute: 60, early_hints: false }
    }
}

/// The largest `server.maxBodyKB`: the dev server's global in-flight body cap (64 MB).
pub const MAX_BODY_KB_CAP: u64 = 65_536;

impl ServerLimits {
    pub fn max_body_bytes(&self) -> usize {
        (self.max_body_kb * 1024) as usize
    }
    /// The manifest's `"server"` object, read by server.mjs.
    pub fn to_json(&self) -> String {
        let hints = if self.early_hints { ",\"earlyHints\":true" } else { "" };
        format!("{{\"maxBodyKB\":{},\"timeoutMs\":{},\"rpcPerMinute\":{}{hints}}}", self.max_body_kb, self.timeout_ms, self.rpc_per_minute)
    }
}

/// brain.json `"server"`: absent → the defaults; present → every key must be a known integer in range. The error
/// is a full sentence ending in `; fix: …` (brain check shows it as B0707; the build warns and keeps the defaults).
pub fn read_server_limits(root: &Path) -> Result<ServerLimits, String> {
    let mut limits = ServerLimits::default();
    let Ok(src) = std::fs::read_to_string(root.join("brain.json")) else { return Ok(limits) };
    let Ok(json) = brain_mcp::Json::parse(&src) else { return Ok(limits) }; // malformed brain.json is reported elsewhere
    let Some(server) = json.get("server") else { return Ok(limits) };
    let brain_mcp::Json::Obj(entries) = server else {
        return Err("brain.json `server` must be an object; fix: write \"server\": { \"maxBodyKB\": 1024, \"timeoutMs\": 10000, \"rpcPerMinute\": 60 }".into());
    };
    for (key, value) in entries {
        if key == "warmup" { server_warmup::parse(value)?; continue; }
        if key == "earlyHints" {
            let brain_mcp::Json::Bool(on) = value else {
                return Err("brain.json `server.earlyHints` must be true or false; fix: leave it out unless every proxy in front of the server handles 103 (nginx 1.29 or later)".into());
            };
            limits.early_hints = *on;
            continue;
        }
        let (slot, min, max, unit) = match key.as_str() {
            "maxBodyKB" => (&mut limits.max_body_kb, 1, MAX_BODY_KB_CAP, "KB"),
            "timeoutMs" => (&mut limits.timeout_ms, 100, 600_000, "ms"),
            "rpcPerMinute" => (&mut limits.rpc_per_minute, 1, 100_000, "calls per minute"),
            other => return Err(format!("brain.json `server.{other}` is not a server setting; fix: use maxBodyKB (RPC and form body limit in KB), timeoutMs (RPC and load deadline) or rpcPerMinute (calls per IP and function)")),
        };
        match value {
            brain_mcp::Json::Num(n) if n.fract() == 0.0 && *n >= min as f64 && *n <= max as f64 => *slot = *n as u64,
            _ => return Err(format!("brain.json `server.{key}` must be an integer from {min} to {max} ({unit}); fix: set a whole number in that range")),
        }
    }
    Ok(limits)
}

/// Why one `csp.connectSrc` entry cannot be a `connect-src` source; `None` when it can. Only exact TLS origins (a leading
/// `*.` allowed) and local loopback origins: a bare scheme would bring back the broad form the list exists to replace.
pub fn connect_source_problem(source: &str) -> Option<&'static str> {
    let Some((scheme, authority)) = source.split_once("://") else { return Some("it is not an origin such as https://api.example.com") };
    let (host, port) = authority.split_once(':').unwrap_or((authority, ""));
    if !port.is_empty() && port != "*" && !(port.bytes().all(|b| b.is_ascii_digit()) && port.parse::<u16>().is_ok()) {
        return Some("its port is not a number");
    }
    if authority.ends_with(':') {
        return Some("its port is empty");
    }
    let name = host.strip_prefix("*.").unwrap_or(host);
    let valid_name = !name.is_empty() && name.split('.').all(|l| !l.is_empty() && l.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    if !valid_name {
        return Some("it needs a lowercase host and nothing after it: no path, query, quote or trailing slash");
    }
    let loopback = matches!(host, "localhost" | "127.0.0.1");
    match scheme {
        "https" | "wss" => None,
        "http" | "ws" if loopback => None,
        "http" | "ws" => Some("plain http and ws are only for localhost and 127.0.0.1"),
        _ => Some("its scheme must be https or wss"),
    }
}

/// Why one `csp.frameSrc` entry cannot be a `frame-src` source; `None` when it can. A frame loads a document, so sockets do not apply.
pub fn frame_source_problem(source: &str) -> Option<&'static str> {
    if source.starts_with("wss://") || source.starts_with("ws://") {
        return Some("a frame loads a page, so its scheme must be https");
    }
    connect_source_problem(source)
}

/// Why one `csp.scriptSrc` entry cannot be a `script-src` source; `None` when it can. Code runs with the page's rights, so
/// a host is named exactly: no wildcard.
pub fn script_source_problem(source: &str) -> Option<&'static str> {
    if source.contains('*') {
        return Some("a script runs with the page's rights, so name the exact host, without a wildcard");
    }
    frame_source_problem(source).map(|why| if why.starts_with("a frame") { "a script is a file, so its scheme must be https" } else { why })
}

/// Form submissions carry user input: opt in to exact document origins, never sockets, blobs or wildcards.
pub fn form_action_problem(source: &str) -> Option<&'static str> {
    if source.contains('*') { return Some("name an exact form destination origin, without a wildcard"); }
    frame_source_problem(source)
}

pub fn read_form_action(root: &Path) -> (Vec<String>, Vec<String>) {
    read_added_sources(root, "formAction", "write \"csp\": { \"formAction\": [\"https://forms.example.com\"] }", form_action_problem)
}

/// Media and worker opt-ins accept blob URLs or one exact origin, never a broad executable scheme or wildcard.
pub fn media_source_problem(source: &str) -> Option<&'static str> {
    if source == "blob:" { return None; }
    if source.contains('*') { return Some("name an exact origin, without a wildcard"); }
    if source.starts_with("wss://") || source.starts_with("ws://") { return Some("use blob: or an exact https origin; sockets are not media or worker sources"); }
    connect_source_problem(source)
}

/// One `csp.<key>` list: `(declared valid sources, problems)`. An invalid entry is left out and reported (B0796), so a
/// mistake narrows the policy and never widens it.
fn read_csp_list(list: &brain_mcp::Json, key: &str, fix: &str, problem_of: fn(&str) -> Option<&'static str>) -> (Vec<String>, Vec<String>) {
    let brain_mcp::Json::Arr(items) = list else {
        return (vec![], vec![format!("brain.json `csp.{key}` must be a list of origins; fix: {fix}")]);
    };
    let (mut sources, mut problems) = (Vec::new(), Vec::new());
    for item in items {
        match item.as_str() {
            Some(text) => match problem_of(text) {
                None if !sources.iter().any(|s| s == text) => sources.push(text.to_string()),
                None => {}
                Some(why) => problems.push(format!("brain.json `csp.{key}` has {text:?}: {why}; fix: {fix}")),
            },
            None => problems.push(format!("brain.json `csp.{key}` entries are strings; fix: {fix}")),
        }
    }
    if sources.len() > 64 {
        sources.truncate(64);
        problems.push(format!("brain.json `csp.{key}` lists more than 64 origins; fix: keep the origins this site really uses"));
    }
    (sources, problems)
}

/// brain.json `csp.connectSrc`: `(declared valid sources, problems)`. `None` when the app declares no list.
pub fn read_connect_src(root: &Path) -> (Option<Vec<String>>, Vec<String>) {
    const FIX: &str = "write \"csp\": { \"connectSrc\": [\"https://api.example.com\", \"wss://live.example.com\"] }, or [] for the site's own origin only";
    let Ok(src) = std::fs::read_to_string(root.join("brain.json")) else { return (None, vec![]) };
    let Ok(json) = brain_mcp::Json::parse(&src) else { return (None, vec![]) }; // malformed brain.json is reported elsewhere
    let Some(csp) = json.get("csp") else { return (None, vec![]) };
    let brain_mcp::Json::Obj(entries) = csp else { return (Some(vec![]), vec![format!("brain.json `csp` must be an object; fix: {FIX}")]) };
    let mut problems: Vec<String> = entries.iter().filter(|(k, _)| !matches!(k.as_str(), "connectSrc" | "frameSrc" | "frameAncestors" | "scriptSrc" | "mediaSrc" | "workerSrc" | "formAction")).map(|(k, _)| format!("brain.json `csp.{k}` is not a CSP setting; fix: {FIX}")).collect();
    let Some(list) = csp.get("connectSrc") else { return (None, problems) };
    let (sources, found) = read_csp_list(list, "connectSrc", FIX, connect_source_problem);
    problems.extend(found);
    (Some(sources), problems)
}

fn read_added_sources(root: &Path, key: &str, fix: &str, problem_of: fn(&str) -> Option<&'static str>) -> (Vec<String>, Vec<String>) {
    let Ok(src) = std::fs::read_to_string(root.join("brain.json")) else { return (vec![], vec![]) };
    let Ok(json) = brain_mcp::Json::parse(&src) else { return (vec![], vec![]) };
    let Some(list) = json.get("csp").and_then(|csp| csp.get(key)) else { return (vec![], vec![]) };
    read_csp_list(list, key, fix, problem_of)
}

/// brain.json `csp.frameSrc`: the origins pages may embed in an `<iframe>`, besides the site's own.
pub fn read_frame_src(root: &Path) -> (Vec<String>, Vec<String>) {
    read_added_sources(root, "frameSrc", "write \"csp\": { \"frameSrc\": [\"https://www.youtube-nocookie.com\"] }", frame_source_problem)
}

/// brain.json `csp.scriptSrc`: the hosts pages may load scripts from, besides the site's own.
pub fn read_script_src(root: &Path) -> (Vec<String>, Vec<String>) {
    read_added_sources(root, "scriptSrc", "write \"csp\": { \"scriptSrc\": [\"https://www.googletagmanager.com\"] }", script_source_problem)
}

fn read_blob_sources(root: &Path, key: &str) -> (Option<Vec<String>>, Vec<String>) {
    let Ok(src) = std::fs::read_to_string(root.join("brain.json")) else { return (None, vec![]) };
    let Ok(json) = brain_mcp::Json::parse(&src) else { return (None, vec![]) };
    let Some(list) = json.get("csp").and_then(|csp| csp.get(key)) else { return (None, vec![]) };
    let fix = format!("write \"csp\": {{ \"{key}\": [\"blob:\", \"https://media.example.com\"] }}, or [] for the site's own origin only");
    let (sources, problems) = read_csp_list(list, key, &fix, media_source_problem);
    (Some(sources), problems)
}

/// Who may embed this site's pages: `'self'`, `'none'` or exact origins (http only for localhost or a single-label LAN
/// host such as `http://intranet`). A wildcard port on localhost (`http://localhost:*`) is allowed; any other wildcard is not.
pub fn frame_ancestor_problem(source: &str) -> Option<&'static str> {
    if source == "'self'" || source == "'none'" { return None; }
    if source.starts_with("wss://") || source.starts_with("ws://") { return Some("an embedding page is a document, so its scheme must be https or http"); }
    if let Some(rest) = source.strip_prefix("http://") {
        // Validate the whole authority before allowing a local HTTP origin. Looking only at the prefix
        // would accept paths, invalid ports or delimiters that alter the emitted security policy.
        if let Some(problem) = connect_source_problem(&format!("https://{}", rest.to_ascii_lowercase())) { return Some(problem); }
        let host = rest.split(['/', ':']).next().unwrap_or("").to_ascii_lowercase();
        let label = |l: &str| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
        // `<name>.localhost` is loopback (RFC 6761) and a secure context in browsers, like localhost itself
        let loopback_name = host.strip_suffix(".localhost").is_some_and(|names| names.split('.').all(label));
        let local = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]") || loopback_name || (!host.contains('.') && label(&host));
        if !local { return Some("plain http is only for localhost, <name>.localhost, 127.0.0.1 or a single-label LAN host"); }
        if rest.contains('*') && !rest.starts_with("localhost:*") && !rest.starts_with("127.0.0.1:*") { return Some("only a localhost port may be a wildcard"); }
        return None;
    }
    if source.contains('*') { return Some("name an exact origin, without a wildcard"); }
    connect_source_problem(source)
}

/// brain.json `csp.frameAncestors`: `None` keeps the default (`frame-ancestors 'none'` + `X-Frame-Options: DENY`).
pub fn read_frame_ancestors(root: &Path) -> (Option<Vec<String>>, Vec<String>) {
    let Ok(src) = std::fs::read_to_string(root.join("brain.json")) else { return (None, vec![]) };
    let Ok(json) = brain_mcp::Json::parse(&src) else { return (None, vec![]) };
    let Some(list) = json.get("csp").and_then(|csp| csp.get("frameAncestors")) else { return (None, vec![]) };
    let (sources, problems) = read_csp_list(list, "frameAncestors", "write \"csp\": { \"frameAncestors\": [\"'self'\", \"http://localhost:*\"] }", frame_ancestor_problem);
    (if sources.is_empty() { None } else { Some(sources) }, problems)
}

pub fn read_media_src(root: &Path) -> (Option<Vec<String>>, Vec<String>) { read_blob_sources(root, "mediaSrc") }
pub fn read_worker_src(root: &Path) -> (Option<Vec<String>>, Vec<String>) { read_blob_sources(root, "workerSrc") }

/// brain.json `"ext"` (#26): `"brain"` publishes `.brain`/`.jsbrain`/`.cssbrain`; anything else is `web`.
pub fn read_ext(root: &Path) -> Ext {
    if read_json_str(root, "ext").as_deref() == Some("brain") { Ext::Brain } else { Ext::Web }
}

/// File extensions of dist/ (#26, decided by Chris: `web` by default, the own ones opt-in).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ext {
    /// `.html`/`.js`/`.css`: works on any host without configuration.
    Web,
    /// `.brain`/`.jsbrain`/`.cssbrain` (INTERNALS §10): needs the server to map the types (the emitted configs do).
    Brain,
}

impl Ext {
    pub fn js(self) -> &'static str {
        if self == Ext::Brain { "jsbrain" } else { "js" }
    }
    pub fn css(self) -> &'static str {
        if self == Ext::Brain { "cssbrain" } else { "css" }
    }
    pub fn html(self) -> &'static str {
        if self == Ext::Brain { "brain" } else { "html" }
    }
    pub fn from_name(s: &str) -> Ext {
        if s == "brain" { Ext::Brain } else { Ext::Web }
    }
}

/// brain.json `"i18n": { "default": "en", "locales": ["en", "es"] }` (INTERNALS §37). None without it (and without
/// `i18n/<default>.json`); one locale = a single-language site (no prefixes, but `t()` still needs its dictionary).
pub fn read_i18n(root: &Path) -> Option<(String, Vec<String>)> {
    let src = std::fs::read_to_string(root.join("brain.json")).ok()?;
    let i = src.find("\"i18n\"")?;
    let open = i + src[i..].find('{')?;
    let end = json_value_end(&src, open)?;
    let obj = &src[open..end];
    let default = obj.find("\"default\"").and_then(|d| obj[d + 9..].split('"').nth(1)).map(String::from)?;
    let mut locales: Vec<String> = match obj.find("\"locales\"").and_then(|l| obj[l..].find('[').map(|b| l + b)) {
        Some(b) => obj[b + 1..obj[b..].find(']').map_or(obj.len(), |e| b + e)].split(',').map(|x| x.trim().trim_matches('"').to_string()).filter(|x| !x.is_empty()).collect(),
        None => vec![],
    };
    if !locales.contains(&default) {
        locales.insert(0, default.clone());
    }
    Some((default, locales))
}

/// Index after the JSON value that starts at `at` (string, object or array; strings and escapes respected).
fn json_value_end(src: &str, at: usize) -> Option<usize> {
    let b = src.as_bytes();
    let mut i = at;
    let mut depth = 0i32;
    loop {
        match *b.get(i)? {
            b'"' => {
                i += 1;
                while *b.get(i)? != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            b'{' | b'[' => depth += 1,
            b'}' | b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ if depth == 0 => {
                // number, true/false/null
                let e = src[i..].find([',', '}', ']']).map_or(src.len(), |e| i + e);
                return Some(e);
            }
            _ => {}
        }
        i += 1;
    }
}

/// `i18n/<locale>.json` → (key, raw JSON value) for every top-level entry, in file order (§37: flat dotted keys;
/// a value is a string or a plural object).
/// Drops whitespace outside strings: a plural `{one, other}` written over several lines kept its newlines, and the
/// load/seo sidecar frames are newline-delimited, so the frame broke right after the `{` (JSON.parse SyntaxError).
fn compact_json(value: &str) -> String {
    let (mut out, mut quoted, mut escaped) = (String::with_capacity(value.len()), false, false);
    for c in value.chars() {
        if quoted {
            out.push(c);
            if escaped { escaped = false } else if c == '\\' { escaped = true } else if c == '"' { quoted = false }
        } else if c == '"' {
            quoted = true;
            out.push(c);
        } else if !c.is_whitespace() {
            out.push(c);
        }
    }
    out
}

pub fn read_dict(root: &Path, locale: &str) -> Vec<(String, String)> {
    let Ok(src) = std::fs::read_to_string(root.join("i18n").join(format!("{locale}.json"))) else { return vec![] };
    let mut out = Vec::new();
    let Some(mut i) = src.find('{').map(|i| i + 1) else { return out };
    let b = src.as_bytes();
    while i < b.len() {
        match b[i] {
            b'"' => {
                let Some(ke) = json_value_end(&src, i) else { break };
                let key = src[i + 1..ke - 1].to_string();
                let Some(colon) = src[ke..].find(':').map(|c| ke + c + 1) else { break };
                let vs = colon + src[colon..].len() - src[colon..].trim_start().len();
                let Some(ve) = json_value_end(&src, vs) else { break };
                out.push((key, compact_json(src[vs..ve].trim())));
                i = ve;
            }
            b'}' => break,
            _ => i += 1,
        }
    }
    out
}

/// Keys a compiled module reads with `t(…)`: literal ones by name, `"*"` when one call is dynamic (`t(k)`).
fn i18n_keys_of(js: &str) -> Vec<String> {
    use brain_min::lex::{lex, Kind};
    if !js.contains("brain-i18n.js") {
        return vec![];
    }
    let Ok(t) = lex(js) else { return vec!["*".into()] };
    let mut out = Vec::new();
    for i in 0..t.len().saturating_sub(2) {
        if t[i].ident("t") && t[i + 1].punct("(") && !(i > 0 && (t[i - 1].punct(".") || t[i - 1].ident("function"))) {
            if t[i + 2].kind == Kind::Str && (t.get(i + 3).is_some_and(|x| x.punct(")") || x.punct(","))) {
                out.push(t[i + 2].text[1..t[i + 2].text.len() - 1].to_string());
            } else {
                out.push("*".into());
            }
        }
    }
    out
}

/// The source file of the component whose `data-b` hash is `hash` (codegen writes `X.h = "<hash>"` and `X.f = "<file>"`).
fn component_file(modules: &HashMap<Node, Module>, hash: &str) -> Option<String> {
    if hash.is_empty() {
        return None;
    }
    let needle = format!(".h = \"{hash}\";");
    modules.iter().find(|(_, m)| m.js.contains(&needle)).and_then(|(n, m)| {
        let i = m.js.find(".f = \"")?;
        let f = m.js[i + 6..].split('"').next().map(String::from);
        f.or_else(|| match n {
            Node::File(r) => Some(r.clone()),
            _ => None,
        })
    })
}

/// `<meta route es="/es/acerca">`: the view's translated path for a locale (§37).
fn route_meta(src: &str, locale: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = src[from..].find("<meta route").map(|i| from + i) {
        let end = tag_end(src, i).unwrap_or(src.len());
        if let Some(v) = cache::attr(&src[i..end.saturating_sub(1)], locale) {
            return Some(v);
        }
        from = end;
    }
    None
}

/// `<html …>` of a page with `lang`, `dir` (`rtl` for ar, he, fa, ur…) and `data-default-lang` (§37, RUNTIME #150).
fn html_lang(doc: &str, locale: &str, default: &str) -> String {
    let Some(i) = doc.find("<html") else { return doc.to_string() };
    let Some(end) = tag_end(doc, i) else { return doc.to_string() };
    let mut tag = doc[i..end - 1].to_string();
    for a in ["lang", "dir", "data-default-lang"] {
        if let Some(v) = cache::attr(&tag, a) {
            for q in ['"', '\''] {
                tag = tag.replace(&format!(" {a}={q}{v}{q}"), "");
            }
            tag = tag.replace(&format!(" {a}={v}"), "");
        }
    }
    let rtl = ["ar", "he", "fa", "ur", "ps", "sd", "ug", "yi", "dv"].contains(&locale.split('-').next().unwrap_or(""));
    format!("{}{tag} lang=\"{locale}\" dir=\"{}\" data-default-lang=\"{default}\">{}", &doc[..i], if rtl { "rtl" } else { "ltr" }, &doc[end..])
}

/// `views/posts/[id].brain` → `posts-id` (dictionary chunk names).
fn view_slug(view: &str) -> String {
    let s: String = view.trim_start_matches("views/").trim_end_matches(".brain").chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let s = s.trim_matches('-').to_string();
    let mut out = String::new();
    for c in s.chars() {
        if !(c == '-' && out.ends_with('-')) {
            out.push(c);
        }
    }
    if out.is_empty() { "home".into() } else { out }
}

/// A top-level string value of brain.json (nested objects are skipped).
fn read_json_str(root: &Path, want: &str) -> Option<String> {
    let src = std::fs::read_to_string(root.join("brain.json")).ok()?;
    let b = src.as_bytes();
    let (mut depth, mut i) = (0usize, 0usize);
    while i < b.len() {
        match b[i] {
            b'{' | b'[' => depth += 1,
            b'}' | b']' => depth = depth.saturating_sub(1),
            b'"' => {
                let start = i + 1;
                i += 1;
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                let key = &src[start..i.min(src.len())];
                if depth == 1 && key == want {
                    let rest = src[i + 1..].trim_start();
                    if let Some(v) = rest.strip_prefix(':').map(str::trim_start).and_then(|r| r.strip_prefix('"')) {
                        return Some(v.split('"').next().unwrap_or("").to_string());
                    }
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// `/app/_b/x.js` → `_b/x.js` (a dist/ path) for the URLs the build writes under the base prefix `pre`.
pub fn url_key<'a>(u: &'a str, pre: &str) -> &'a str {
    u.strip_prefix(pre).filter(|r| r.starts_with('/')).unwrap_or(u).trim_start_matches('/')
}

/// Where the pages of one language live (INTERNALS §37): the routes of the default language, the language's prefix and
/// its translated routes. Internal links of a page in that language go through it, in the HTML and in the browser.
#[derive(Clone, Debug, Default)]
pub struct LocaleLinks {
    pub prefix: String,
    pub routes: Vec<String>,
    pub slugs: BTreeMap<String, String>,
}

impl LocaleLinks {
    /// The app's pages for `locale`, from the views on disk; `translated` = also read `<meta route>`.
    pub fn of(root: &Path, locale: &str, translated: bool) -> Self {
        let mut t = LocaleLinks { prefix: format!("/{locale}"), ..Default::default() };
        for r in routes::discover(root) {
            if r.path == "*" || r.path.starts_with('!') {
                continue;
            }
            if translated && !routes::is_dynamic(&r.path) {
                let src = std::fs::read_to_string(root.join(&r.view)).unwrap_or_default();
                if let Some(slug) = route_meta(&src, locale).filter(|s| s.starts_with('/')) {
                    t.slugs.insert(r.path.clone(), slug);
                }
            }
            t.routes.push(r.path);
        }
        t
    }

    fn matches(route: &str, path: &str) -> bool {
        let want: Vec<&str> = route.split('/').filter(|s| !s.is_empty()).collect();
        let got: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
        for (i, w) in want.iter().enumerate() {
            if w.starts_with('*') {
                return got.len() > i; // `*rest` needs at least one segment, as the router (`routes::matches`)
            }
            match got.get(i) {
                Some(g) if w.starts_with(':') || w == g => {}
                _ => return false,
            }
        }
        want.len() == got.len()
    }

    /// `href` in this language, or `None` when it is not a page of the app or already names a language.
    pub fn to(&self, href: &str) -> Option<String> {
        if !href.starts_with('/') || href.starts_with("//") {
            return None;
        }
        let end = href.find(['?', '#']).unwrap_or(href.len());
        let (path, rest) = href.split_at(end);
        let key = path.trim_end_matches('/');
        let key = if key.is_empty() { "/" } else { key };
        if key == self.prefix || key.starts_with(&format!("{}/", self.prefix)) { return None; }
        let mut new = match self.slugs.get(key) {
            Some(slug) => slug.clone(),
            None if !self.routes.iter().any(|r| Self::matches(r, key)) => return None,
            None if key == "/" => self.prefix.clone(),
            None => format!("{}{key}", self.prefix),
        };
        if key != "/" && path.ends_with('/') && !new.ends_with('/') { new.push('/'); }
        Some(new + rest)
    }

    /// The paths with a page as one regular expression source, for the browser and the server.
    pub fn pattern(&self) -> String {
        let alts: Vec<String> = self
            .routes
            .iter()
            .map(|r| {
                let segs: Vec<String> = r
                    .split('/')
                    .filter(|s| !s.is_empty())
                    .map(|s| match s.chars().next() {
                        Some('*') => "/.*".to_string(),
                        Some(':') => "/[^/]+".to_string(),
                        _ => {
                            let mut lit = String::from("/");
                            for c in s.chars() {
                                if !c.is_alphanumeric() && c != '-' && c != '_' {
                                    lit.push('\\');
                                }
                                lit.push(c);
                            }
                            lit
                        }
                    })
                    .collect();
                segs.concat()
            })
            .collect();
        format!("^(?:{})/?$", alts.join("|"))
    }

    pub fn slugs_json(&self) -> String {
        let items: Vec<String> = self.slugs.iter().map(|(k, v)| format!("{}:{}", prerender_json(k), prerender_json(v))).collect();
        format!("{{{}}}", items.join(","))
    }

    /// `<a href>` and `<form action>` of a whole document, outside `<script>`; `hreflang` names a language on purpose.
    pub fn html(&self, doc: &str) -> String {
        self.html_with_base(doc, "")
    }

    /// Compiled templates may already carry the app base before locale rewriting.
    pub fn html_with_base(&self, doc: &str, base: &str) -> String {
        self.rewrite(doc, base, &|tag| !tag.contains(" hreflang="))
    }

    /// Links that name this language on purpose (`<a href="/about" hreflang="es">`, i18n guide): written in the default
    /// language's form, they get this language's path, so the page works before (or without) scripts.
    pub fn hreflang_with_base(&self, doc: &str, base: &str, locale: &str) -> String {
        let want = [format!(" hreflang=\"{locale}\""), format!(" hreflang='{locale}'"), format!(" hreflang={locale} "), format!(" hreflang={locale}>")];
        self.rewrite(doc, base, &|tag| want.iter().any(|w| tag.contains(w.as_str())))
    }

    fn rewrite(&self, doc: &str, base: &str, pick: &dyn Fn(&str) -> bool) -> String {
        let mut out = String::with_capacity(doc.len() + 64);
        let mut rest = doc;
        while let Some(at) = rest.find('<') {
            let (head, tail) = rest.split_at(at);
            out.push_str(head);
            if let Some(end) = tail.starts_with("<script").then(|| tail.find("</script>")).flatten() {
                out.push_str(&tail[..end]);
                rest = &tail[end..];
                continue;
            }
            let attr = if tail.starts_with("<a ") || tail.starts_with("<a\n") {
                "href="
            } else if tail.starts_with("<form ") || tail.starts_with("<form\n") {
                "action="
            } else {
                out.push('<');
                rest = &tail[1..];
                continue;
            };
            let close = tail.find('>').unwrap_or(tail.len() - 1) + 1;
            let tag = &tail[..close];
            let new = tag.find(&format!(" {attr}")).filter(|_| pick(tag)).and_then(|i| {
                let v = i + 1 + attr.len();
                let q = tag[v..].chars().next().filter(|c| *c == '"' || *c == '\'')?;
                let end = tag[v + 1..].find(q)? + v + 1;
                let href = &tag[v + 1..end];
                let relative = if base.is_empty() { None } else { href.strip_prefix(base).filter(|suffix| suffix.is_empty() || suffix.starts_with('/')) };
                let to = self.to(relative.filter(|value| !value.is_empty()).unwrap_or(if relative.is_some() { "/" } else { href }))?;
                let to = if relative.is_some() { format!("{base}{to}") } else { to };
                Some(format!("{}{to}{}", &tag[..v + 1], &tag[end..]))
            });
            out.push_str(new.as_deref().unwrap_or(tag));
            rest = &tail[close..];
        }
        out.push_str(rest);
        out
    }
}

/// Prefixes root-relative URLs of `href`/`src`/`action`/`formaction`/`poster` attributes with `pre` (`/app`): in
/// HTML and in the template strings of compiled modules (quoted, unquoted or with escaped quotes). Protocol-relative
/// URLs (`//cdn`) and values already under the base are left alone.
pub fn prefix_links(src: &str, pre: &str) -> String {
    if pre.is_empty() {
        return src.to_string();
    }
    let mut out = String::with_capacity(src.len() + 64);
    let mut last = 0;
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // byte comparison: `i` may sit inside a multi-byte character; every match below is ASCII, so `j` is a boundary
        let hit = ["href=", "src=", "action=", "formaction=", "poster="].iter().find(|a| b[i..].starts_with(a.as_bytes())).copied();
        let Some(a) = hit else {
            i += 1;
            continue;
        };
        let before_ok = i > 0 && (b[i - 1] as char).is_whitespace();
        let mut j = i + a.len();
        for q in ["\\\"", "\\'", "\"", "'"] {
            if b[j..].starts_with(q.as_bytes()) {
                j += q.len();
                break;
            }
        }
        let v = &src[j..];
        if before_ok && v.starts_with('/') && !v.starts_with("//") && !v.starts_with(&format!("{pre}/")) && !(v.starts_with(pre) && v[pre.len()..].starts_with(['"', '\'', ' ', '>', '\\'])) {
            out.push_str(&src[last..j]);
            out.push_str(pre);
            last = j;
        }
        i = j.max(i + 1);
    }
    out.push_str(&src[last..]);
    out
}

/// FNV-1a 64 of the content → 8 base36 chars. Content-addressed: same bytes, same name, cache forever.
pub fn content_hash(s: &str) -> String {
    bytes_hash(s.as_bytes())
}

/// `content_hash` over raw bytes (binary assets such as images).
pub fn bytes_hash(s: &[u8]) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in s {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    let mut out = String::new();
    for _ in 0..8 {
        let d = (h % 36) as u8;
        out.push(if d < 10 { (b'0' + d) as char } else { (b'a' + d - 10) as char });
        h /= 36;
    }
    out
}

/// Import specifiers of a compiled module: `from '<s>'`, `import '<s>'` and `import('<s>')`, with byte ranges.
pub fn specifiers(js: &str) -> Result<Vec<(usize, usize, String)>, String> {
    use brain_min::lex::{lex, Kind};
    let t = lex(js)?;
    let mut out = Vec::new();
    for i in 0..t.len() {
        if t[i].kind != Kind::Str {
            continue;
        }
        let prev = i.checked_sub(1).map(|j| &t[j]);
        let is_spec = prev.is_some_and(|p| p.ident("from") || p.ident("import"))
            || (prev.is_some_and(|p| p.punct("(")) && i >= 2 && t[i - 2].ident("import"));
        if is_spec {
            out.push((t[i].start, t[i].start + t[i].text.len(), t[i].text[1..t[i].text.len() - 1].to_string()));
        }
    }
    Ok(out)
}

/// Rewrites the import specifiers of a module (`from '<s>'`, `import '<s>'`, `import('<s>')`): `f` gets each
/// specifier as written and returns the replacement, or None to keep it. The one implementation shared by the build
/// (server modules, #51) and `brain run` (#187).
pub fn rewrite_imports(src: &str, f: &mut dyn FnMut(&str) -> Result<Option<String>, String>) -> Result<String, String> {
    let mut out = String::with_capacity(src.len());
    let mut last = 0;
    for (a, b, spec) in specifiers(src)? {
        if let Some(url) = f(&spec)? {
            out.push_str(&src[last..a]);
            out.push_str(&prerender_json(&url));
            last = b;
        }
    }
    out.push_str(&src[last..]);
    Ok(out)
}

/// `rewrite_imports` for relative specifiers only (`./x`, `../x`): `f` gets `orig_dir.join(spec)`.
pub fn rewrite_specifiers(src: &str, orig_dir: &Path, f: &mut dyn FnMut(&Path) -> Result<String, String>) -> Result<String, String> {
    rewrite_imports(src, &mut |spec| if spec.starts_with("./") || spec.starts_with("../") { f(&orig_dir.join(spec)).map(Some) } else { Ok(None) })
}

/// Literal URL resources use URL-relative semantics and are distinct from module import specifiers.
pub fn url_refs(js: &str) -> Result<Vec<(usize, usize, String)>, String> {
    use brain_min::lex::{lex, Kind};
    let t=lex(js)?;let mut candidates=Vec::new();
    for i in 3..t.len().saturating_sub(7) {
        if t[i].kind==Kind::Str && t[i-1].punct("(") && t[i-2].ident("URL") && t[i-3].ident("new") && t[i+1].punct(",") && t[i+2].ident("import") && t[i+3].punct(".") && t[i+4].ident("meta") && t[i+5].punct(".") && t[i+6].ident("url") && (t[i+7].punct(")") || t[i+7].punct(",")) {candidates.push(i);}
    }
    if candidates.is_empty(){return Ok(vec![]);}
    let native=dependencies::free_identifier_sites(js,&["URL"])?;
    let mut out=Vec::new();
    for i in candidates {
        if native.get("URL").is_some_and(|sites|sites.contains(&t[i-2].start)) {
            out.push((t[i].start,t[i].start+t[i].text.len(),t[i].text[1..t[i].text.len()-1].to_owned()));
        }
    }
    Ok(out)
}
/// JS URL resources (including worker entries). Binary assets never become Brain worker wrappers.
pub fn worker_refs(js: &str) -> Result<Vec<(usize, usize, String)>, String> {
    Ok(url_refs(js)?.into_iter().filter(|(_,_,s)|s.ends_with(".js")||s.ends_with(".mjs")||s.ends_with(".jsbrain")).collect())
}
fn module_refs(js: &str) -> Result<Vec<(usize, usize, String)>, String> {
    let mut v=specifiers(js)?;v.extend(url_refs(js)?);v.sort();Ok(v)
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum Node {
    /// App file, relative to root (`comp/counter.brain`).
    File(String),
    /// Runtime module by name (`brain.js`, `brain-form.js`).
    Runtime(String),
    /// Entry of a plain `*.worker.js` (the app file, relative to root): imports it and serves its exports through
    /// brain-worker.js, so the author writes nothing (`*.worker.jsbrain` gets that trailer from the compiler, #128).
    Worker(String),
}

struct Module {
    js: String,
    css: String,
    /// (specifier as written, resolved node)
    deps: Vec<(String, Node)>,
    /// Specifiers among `deps` that start a Web Worker: their modules run off the page (no modulepreload, no CSS).
    workers: Vec<String>,
    /// Literal non-JS URL resource specifier to contained source file.
    assets: Vec<(String,String)>,
}

fn resolve(from: &str, spec: &str) -> Result<Node, String> {
    if let Some(name) = spec.strip_prefix("/@brain/") {
        return Ok(Node::Runtime(name.to_string()));
    }
    if !(spec.starts_with("./") || spec.starts_with("../")) {
        return Err(format!("`{from}` imports `{spec}`: only relative files and the runtime can be bundled; fix: copy the code into lib/ as a .jsbrain"));
    }
    let base = Path::new(from).parent().unwrap_or(Path::new(""));
    let mut parts: Vec<String> = base.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    for seg in spec.split('/') {
        match seg {
            "." | "" => {}
            ".." => {
                parts.pop().ok_or_else(|| format!("`{from}` imports `{spec}`, which leaves the app folder"))?;
            }
            s => parts.push(s.to_string()),
        }
    }
    Ok(Node::File(parts.join("/")))
}

/// Runtime exports (short names after `RUNTIME_MAP`) that make a page interactive: if none of the modules a view
/// reaches imports one of these, the page ships as plain prerendered HTML with no JavaScript.
const INTERACTIVE: &[&str] = &["o", "s", "d", "f", "b", "u", "r"];

/// Runtime exports whose effects run without a user event (`mounted()`, timers, media queries, `online()`, `route()`,
/// `resource()`…): a view that reaches any of them mounts on load; an island would only wake up on the first event
/// (QA #172 S22, QA #21 F4). `None` = every export of that module. Pure helpers (`debounce`) keep the island.
const LIVE: &[(&str, Option<&[&str]>)] = &[
    ("brain-interop.js", Some(&["interop"])),
    ("brain-env.js", Some(&["mounted", "watch", "every", "media", "visible", "dyn", "portal", "route"])),
    ("brain-data.js", Some(&["resource", "stream", "online"])),
    ("brain-ch.js", None),
    ("brain-persist.js", None),
    ("brain-lazy.js", None),
];

/// App-wide HTTP policy (`api/_http.jsbrain`, INTERNALS §40): loaded by every interactive page before it mounts.
const HTTP_SETUP: &str = "api/_http.jsbrain";

/// A view stylesheet up to this size (minified bytes) is inlined into the page instead of being a request (§13).
const INLINE_CSS: usize = 4096;
/// The shared tokens sheet up to this size (minified bytes) travels in the page's `<head>`: it blocks the first paint on
/// every route, so a small one costs less as bytes in the HTML than as one more request before rendering.
const INLINE_TOKENS_CSS: usize = 8192;

/// A `paths()` page without content in `dist/`: the build stops, `--strict` or not.
pub const EMPTY_LISTED_PAGE: &str = "no content for the paths() page";

pub fn build(
    input: &Input,
    views: &[(String, String)],
    layouts_of: &dyn Fn(&str) -> Vec<String>,
    seo_of: &dyn Fn(&str) -> Vec<(String, String)>,
) -> Result<Output, String> {
    build_inner(input, views, layouts_of, seo_of, false)
}

/// `measure`: the same pipeline for `impact::measure` (§43): no SEO, caching layer, server output or errors for
/// `load`/`server:` without a server runtime; dynamic routes count once by their pattern. Prerender still runs (static
/// pages are their HTML) and is cached per unchanged view.
fn build_inner(
    input: &Input,
    views: &[(String, String)],
    layouts_of: &dyn Fn(&str) -> Vec<String>,
    seo_of: &dyn Fn(&str) -> Vec<(String, String)>,
    measure: bool,
) -> Result<Output, String> {
    build_inner_with_options(input, views, layouts_of, seo_of, measure, &BuildOptions::default())
}

/// Opt-in features are separate from Input so existing Rust callers and literals stay compatible.
pub fn build_with_options(
    input: &Input,
    views: &[(String, String)],
    layouts_of: &dyn Fn(&str) -> Vec<String>,
    seo_of: &dyn Fn(&str) -> Vec<(String, String)>,
    options: &BuildOptions,
) -> Result<Output, String> {
    build_inner_with_options(input, views, layouts_of, seo_of, false, options)
}

fn build_inner_with_options(
    input: &Input,
    views: &[(String, String)],
    layouts_of: &dyn Fn(&str) -> Vec<String>,
    seo_of: &dyn Fn(&str) -> Vec<(String, String)>,
    measure: bool,
    options: &BuildOptions,
) -> Result<Output, String> {
    let data_warmup = server_warmup::read(&input.root)?;
    if options.static_export && data_warmup.is_some() { return Err("Startup data warmup requires automatic SSR output; fix: remove server.warmup for static output".into()); }
    if options.static_export && (options.native_sockets.is_some() || !options.native_routes.is_empty() || !options.trust_proxy.is_empty() || options.access.is_some()) {
        return Err("static output cannot enforce native sockets, routes, trustProxy or access policies; fix: remove the server feature or use automatic output mode".into());
    }
    if options.static_export && input.shim.is_none() {
        return Err("static output requires the prerender DOM shim; fix: supply the embedded build runtime".into());
    }
    let native_vitals = native_vitals::read(&input.root)?;
    if native_vitals != options.native_vitals { return Err("Native vitals requires a configured fixed native backend in the selected environment; fix: configure BRAIN_BACKEND_URL before building or disable vitals".into()); }
    if native_vitals.is_some() && options.static_export { return Err("Native vitals requires existing Node/SSR output and cannot be used with static output; fix: disable vitals or use custom reportVitals(url) with an external collector".into()); }
    let sentry_enabled = sentry::enabled(&input.root)?;
    if sentry_enabled && options.static_export { return Err("Sentry requires the Node server and cannot be used with static output; fix: remove sentry or select automatic output with an SSR route".into()); }
    let route_table=routes::discover(&input.root);
    let route_params=routes::constraints(&input.root,&route_table)?;
    // Restricted redirects need the same raw-URI evaluator as SSR, even in an otherwise static app.
    let constrained_redirects=match std::fs::read_to_string(input.root.join("redirects.json")) {
        Ok(src)=>match brain_lex::Json::parse(&src).map_err(|e|format!("redirects.json: {e}"))? {
            brain_lex::Json::Arr(items)=>items.iter().any(|rule|rule.get("params").is_some_and(|p|!matches!(p,brain_lex::Json::Obj(kv) if kv.is_empty()))),
            _=>return Err("redirects.json must be an array; fix: wrap the redirect rules in an array".into()),
        },
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>false,
        Err(_)=>return Err("redirects.json cannot be read; fix: check the app file permissions".into()),
    };
    if constrained_redirects && options.static_export {
        return Err("static output cannot represent constrained redirects in _redirects; fix: use automatic output with the server runtime or replace these rules with explicit literal redirects".into());
    }
    if constrained_redirects && input.server_mjs.is_none() {
        return Err("constrained redirects require the embedded server runtime; fix: build with the BRAINLLM runtime or use literal redirect rules".into());
    }
    cache::validate_public(&input.root)?;
    let asset_layout = asset_layout::AssetLayout::load(&input.root, options.static_export || measure)?;
    let cache_before=build_cache::stats();
    let mut warnings = Vec::new();
    // brain.json `base` (#148): every URL the build writes starts with `pre` (`/app`, or empty at the root); dist/
    // file paths never do
    let base = read_base(&input.root);
    if sentry_enabled || native_vitals.is_some() {
        let prefix = base.trim_end_matches('/');
        if prefix.len() > 256 || !prefix.bytes().all(|byte| byte.is_ascii_alphanumeric() || b"/_-.".contains(&byte)) || prefix.split('/').skip(1).any(|part| part.is_empty() || matches!(part, "." | "..")) {
            return Err("Optional browser collectors require a literal ASCII base prefix of at most 256 bytes without traversal; fix: choose /app/ or disable sentry/vitals instead of shipping an inactive collector".into());
        }
    }
    if asset_layout.github_pages {
        let site=input.site.as_deref().ok_or("GitHub Pages requires its public origin; fix: set PUBLIC_SITE_URL or build with --site https://example.github.io and set brain.json base separately")?;
        let site=url::Url::parse(site).map_err(|_|"GitHub Pages requires a valid absolute HTTPS origin")?;
        if site.scheme()!="https" || site.host_str().is_none() || !site.username().is_empty() || site.password().is_some() || site.port().is_some() || site.path()!="/" || site.query().is_some() || site.fragment().is_some() {
            return Err("GitHub Pages site must be an HTTPS origin without credentials, port, path, query or fragment; fix: use --site https://example.github.io and brain.json base /repository/ for a project site".into());
        }
        if base.len()>512 || base.split('/').any(|p|matches!(p,"."|"..")) || !base.bytes().all(|b|b.is_ascii_alphanumeric() || b"/_-.".contains(&b)) {
            return Err("GitHub Pages base must be a literal URL path without traversal; fix: use / for an account/custom-domain site or /repository/ for a project site".into());
        }
    }

    // `ext` (#26): `brain build --ext` (cache.ext) wins over brain.json; `web` by default
    let ext = if input.cache.ext.is_empty() { read_ext(&input.root) } else { Ext::from_name(&input.cache.ext) };
    if options.static_export && ext != Ext::Web {
        return Err("static output requires ordinary .html/.js/.css extensions; fix: use --ext web".into());
    }
    // languages (§37): brain.json `i18n`; the views compile once and t() resolves at runtime from a dictionary chunk
    // per view and locale (only the keys that view reads), loaded before the page mounts
    let i18n = read_i18n(&input.root);
    let pre = base.trim_end_matches('/').to_string();
    let key_of = |u: &str| -> String { url_key(u, &pre).to_string() };
    let mut modules: HashMap<Node, Module> = HashMap::new();
    let mut dependency_resolver = dependencies::Resolver::new(&input.root)?;
    let mut dependency_assets: BTreeMap<String,Vec<u8>> = BTreeMap::new();
    let mut source_hashes: HashMap<Node, String> = HashMap::new();
    let mut optimizations = Vec::new();
    let mut needs_server: HashSet<String> = HashSet::new();
    // views whose server module exports something the build evaluates (seo/head/paths), and those with paths()
    let mut has_server: HashSet<String> = HashSet::new();
    let mut has_paths: HashSet<String> = HashSet::new();
    // dynamic views that list their pages at request time (`export async function sitemap()`): server.mjs adds them to
    // /sitemap.xml
    let mut has_sitemap: HashSet<String> = HashSet::new();
    // views whose forms post to a `server:` function (`export const $forms`, §38): server.mjs handles their POST
    let mut has_forms: HashSet<String> = HashSet::new();
    // views whose `load` only reads collections (#273): their data is fixed at build time, so they are prerendered
    let mut content_load: HashSet<String> = HashSet::new();
    // rel → (client js, server js, server fns) of every compiled file with server code
    let mut server_src: BTreeMap<String, (String, String, Vec<String>)> = BTreeMap::new();
    let mut server_metadata: BTreeMap<String, brain_lex::ServerMetadata> = BTreeMap::new();
    let mut server_runtime = server_runtime::Uses::default();

    let progress = input.progress;
    let report = |phase: &str, done: usize, total: usize| {
        if let Some(f) = progress {
            f(phase, done, total)
        }
    };
    // Guards, middleware and error pages by folder (§22): `views/a/_guard.jsbrain` protects every view under views/a/,
    // outermost folder first; the nearest `_error.brain` renders a failure of a server route.
    let folder_chain = |view: &str, name: &str| -> Vec<String> {
        let parts: Vec<&str> = view.split('/').collect();
        let mut out = Vec::new();
        for i in 1..parts.len() {
            let f = format!("{}/{name}", parts[..i].join("/"));
            if input.root.join(&f).is_file() {
                out.push(f);
            }
        }
        out
    };
    let protected = |view: &str| !folder_chain(view, "_guard.jsbrain").is_empty() || !folder_chain(view, "_middleware.jsbrain").is_empty();
    let error_of = |view: &str| folder_chain(view, "_error.brain").pop();
    let has_server_runtime = input.server_mjs.is_some() && input.shim.is_some();
    // 1. Load the graph (DFS from every view and its layouts, plus the error pages server routes may render).
    let mut stack: Vec<Node> = Vec::new();
    if native_vitals.is_some() {
        if !input.runtime_siblings.iter().any(|(name,_)| name == "brain-native-vitals.js") { return Err("Native vitals runtime is not embedded; rebuild the compiler".into()); }
        stack.push(Node::Runtime("brain-native-vitals.js".into()));
    }
    if sentry_enabled {
        if !input.runtime_siblings.iter().any(|(name,_)| name == "brain-sentry.js") { return Err("Sentry runtime is not embedded; rebuild the compiler".into()); }
        stack.push(Node::Runtime("brain-sentry.js".into()));
    }
    // the client router is a graph module (it imports the core: its import must point at the hashed core, QA #172)
    if input.runtime_siblings.iter().any(|(n, _)| n == "brain-router.js") {
        stack.push(Node::Runtime("brain-router.js".into()));
        if input.runtime_siblings.iter().any(|(n, _)| n == "brain-prefetch.js") {
            stack.push(Node::Runtime("brain-prefetch.js".into()));
        }
    }
    if i18n.is_some() && input.runtime_siblings.iter().any(|(n, _)| n == "brain-i18n.js") {
        stack.push(Node::Runtime("brain-i18n.js".into()));
    }
    if i18n.as_ref().is_some_and(|(_, l)| l.len() > 1) && input.runtime_siblings.iter().any(|(n, _)| n == "brain-links.js") {
        stack.push(Node::Runtime("brain-links.js".into()));
    }
    let http_setup = input.root.join(HTTP_SETUP).is_file();
    if http_setup {
        stack.push(Node::File(HTTP_SETUP.into()));
    }
    // app.brain's `<meta http …>` policy: its compiled module calls `http({…})` at the top (COMPILER), so the page
    // imports it for that side effect, before api/_http.jsbrain (whose headers add to the policy)
    let app_http = std::fs::read_to_string(input.root.join("app.brain")).is_ok_and(|s| s.contains("<meta http"));
    if app_http {
        stack.push(Node::File("app.brain".into()));
    }
    for (_, v) in views {
        if options.static_export && protected(v) {
            return Err(format!("{v}: guards and middleware require a server; fix: remove the protected route or use automatic output mode"));
        }
        stack.push(Node::File(v.clone()));
        for l in layouts_of(v) {
            stack.push(Node::File(l));
        }
        if let (true, Some(e)) = (has_server_runtime, error_of(v)) {
            for l in layouts_of(&e) {
                stack.push(Node::File(l));
            }
            stack.push(Node::File(e));
        }
        // the nearest `_loading.brain` (#235): the router mounts it while a slow page is on its way
        if let Some(l) = folder_chain(v, "_loading.brain").pop() {
            stack.push(Node::File(l));
        }
        // folder guards as client chunks (#283): the router imports one when a navigation enters its folder
        for g in folder_chain(v, "_guard.jsbrain") {
            stack.push(Node::File(g));
        }
    }
    while let Some(n) = stack.pop() {
        if modules.contains_key(&n) {
            continue;
        }
        report("compile", modules.len() + 1, 0);
        let (js, css) = match &n {
            Node::File(rel) => {
                let src = if dependencies::is_foreign(rel) { dependency_resolver.read(rel)? } else { std::fs::read_to_string(input.root.join(rel)).map_err(|e| format!("{rel}: {e}"))? };
                source_hashes.insert(n.clone(),sha::sha256(src.as_bytes()).iter().map(|b|format!("{b:02x}")).collect());
                if rel.ends_with(".js") || rel.ends_with(".mjs") {
                    (src, String::new())
                } else {
                    let u = (input.compile)(&src, Path::new(rel))?;
                    if options.static_export && !u.server_fns.is_empty() {
                        return Err(format!("{rel}: server: functions require a server; fix: use browser-only behavior or automatic output mode"));
                    }
                    // Only `load` needs the server to render the page: since #104 server_js also carries `seo`/`head`
                    // (evaluated at build time) and `paths`, which a static build handles itself.
                    if u.server.load {
                        needs_server.insert(rel.clone());
                    }
                    if !u.server_js.trim().is_empty() {
                        has_server.insert(rel.clone());
                    }
                    if u.server.paths {
                        has_paths.insert(rel.clone());
                    }
                    if u.server.sitemap {
                        has_sitemap.insert(rel.clone());
                    }
                    if u.server.load && content_only_load(&u.server_js) {
                        content_load.insert(rel.clone());
                    }
                    if u.server.forms {
                        has_forms.insert(rel.clone());
                    }
                    if !u.server_js.trim().is_empty() {
                        // Only runtime roots enter this graph; private user modules remain in _server/.
                        server_runtime.collect(&input.root,rel,&u.server_js,input.compile,0)?;
                        stack.extend(server_runtime.exports.keys().cloned().map(Node::Runtime));
                        server_src.insert(rel.clone(), (u.js.clone(), u.server_js.clone(), u.server_fns.clone()));
                    }
                    server_metadata.insert(rel.clone(), u.server);
                    (u.js, u.css)
                }
            }
            Node::Runtime(name) if name == "brain.js" => (input.runtime_core.clone(), String::new()),
            // the ui/ kit (`<Button>` → `/@brain/ui/button.brain`): compiled like an app component
            Node::Runtime(name) if name.ends_with(".brain") => {
                let src = input.runtime_siblings.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
                let src = src.ok_or_else(|| format!("kit component `{name}` is not embedded; fix: pass runtime/{name} in runtime_siblings"))?;
                let u = (input.compile)(&src, Path::new(name))?;
                (u.js, u.css)
            }
            Node::Runtime(name) => {
                let src = input.runtime_siblings.iter().find(|(k, _)| k == name).map(|(_, v)| v.clone());
                (src.ok_or_else(|| format!("runtime module `{name}` is not embedded"))?, String::new())
            }
            Node::Worker(rel) => {
                let file = rel.rsplit('/').next().unwrap_or(rel);
                (format!("import * as $m from \"./{file}\";\nimport {{ serve as $serve }} from \"/@brain/brain-worker.js\";\n$serve({{ ...$m }});\n"), String::new())
            }
        };
        let from = match &n {
            Node::File(r) | Node::Worker(r) => r.clone(),
            Node::Runtime(r) => format!("runtime/{r}"),
        };
        let mut deps = Vec::new();
        let mut assets=Vec::new();
        let literal_urls=url_refs(&js)?;
        let urls:HashSet<String>=literal_urls.iter().map(|(_,_,s)|s.clone()).collect();
        let worker_specs:Vec<String>=literal_urls.iter().filter(|(_,_,s)|s.ends_with(".js")||s.ends_with(".mjs")||s.ends_with(".jsbrain")).map(|(_,_,s)|s.clone()).collect();
        let mut references=specifiers(&js)?;references.extend(literal_urls);references.sort();
        for (_, _, spec) in references {
            // the runtime's own server modules load Node's builtins lazily; they stay as written
            if matches!(n, Node::Runtime(_)) && spec.starts_with("node:") {
                continue;
            }
            if urls.contains(&spec) {
                let Some(file)=dependency_resolver.resolve_url(&from,&spec)? else {continue;};
                if !(file.ends_with(".js") || file.ends_with(".mjs") || file.ends_with(".jsbrain")) {
                    if !dependency_assets.contains_key(&file) {let bytes=dependency_resolver.read_asset(&file)?;dependency_assets.insert(file.clone(),bytes);}
                    assets.push((spec,file));continue;
                }
                let dependency=if !dependencies::is_foreign(&file) && file.ends_with(".worker.js") {Node::Worker(file)}else{Node::File(file)};
                stack.push(dependency.clone());deps.push((spec,dependency));continue;
            }
            let d = match &n {
                // runtime siblings import ./brain.js; kit components import their neighbours (`ui/x` → `ui/y`)
                Node::Runtime(r) if spec.starts_with("./") => {
                    let dir = r.rsplit_once('/').map_or(String::new(), |(d, _)| format!("{d}/"));
                    Node::Runtime(format!("{dir}{}", spec.trim_start_matches("./")))
                }
                _ => match if let Some(file) = dependency_resolver.resolve(&from,&spec).map_err(|e| format!("`{from}` imports `{spec}`: {e}"))? { Node::File(file) } else { resolve(&from, &spec)? } {
                    // a plain JS worker gets the generated entry that serves its exports
                    Node::File(r) if worker_specs.contains(&spec) && !dependencies::is_foreign(&r) && r.ends_with(".worker.js") => Node::Worker(r),
                    d => d,
                },
            };
            stack.push(d.clone());
            deps.push((spec, d));
        }
        modules.insert(n, Module { js, css, deps, workers: worker_specs, assets });
    }

    dependency_resolver.verify()?;
    if options.static_export {
        if let Some(module) = needs_server.iter().filter(|module| !views.iter().any(|(_, view)| view == *module)).min() {
            return Err(format!("{module}: load() is supported only on statically listed route views; fix: move build-time data into its view or use automatic output mode"));
        }
        if let Some(view) = has_sitemap.iter().chain(has_forms.iter()).min() {
            return Err(format!("{view}: live sitemap() or server forms require a server; fix: use paths() with static pages and browser-only forms, or automatic output mode"));
        }
        for name in ["brain-live.js", "brain-analytics.js"] {
            if modules.contains_key(&Node::Runtime(name.into())) {
                return Err(format!("{name}: this runtime feature requires BRAINLLM endpoints; fix: remove it for static output or use automatic output mode"));
            }
        }
    }

    // 1b. Production: class names renamed everywhere the compiler wrote them (#260, INTERNALS §11.6)
    let shell_src = std::fs::read_to_string(input.root.join("app.brain")).unwrap_or_default();
    let class_map: BTreeMap<String, String> = if input.minify {
        let (_, shell_style_src) = take_block(&shell_src, "style");
        let mut sheets: Vec<&str> = modules.values().map(|m| m.css.as_str()).collect();
        sheets.push(&shell_style_src);
        let codes: Vec<&str> = modules.values().map(|m| m.js.as_str()).collect();
        let mut public_css: Vec<String> = Vec::new();
        let mut stack = vec![input.root.join("public")];
        while let Some(d) = stack.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "css") {
                    public_css.push(std::fs::read_to_string(&p).unwrap_or_default());
                }
            }
        }
        // the shell's own markup classes count as compiler-owned (they are renamed with the map below)
        let public_refs: Vec<&str> = public_css.iter().map(String::as_str).collect();
        classes::plan(&sheets, &codes, &public_refs)
    } else {
        BTreeMap::new()
    };
    if !class_map.is_empty() {
        for (node,m) in modules.iter_mut() {
            if matches!(node,Node::File(file) if dependencies::is_foreign(file)) { continue; }
            m.js = classes::rename_js(&m.js, &class_map);
            m.css = classes::rename_css(&m.css, &class_map);
        }
    }
    // #287/#306: codegen in adoption mode (Options.adopt) imports fc/nx from brain-hydrate.js in every component
    // module. Without it no page is stamped, so brain-island's adopter is dead code: drop its static import there, and
    // brain-hydrate.js leaves the graph (no chunk, no modulepreload on every hydrating page).
    let adopt = modules.iter().any(|(n, m)| matches!(n, Node::File(_)) && m.js.contains("brain-hydrate.js"));
    if !adopt {
        let island = Node::Runtime("brain-island.js".into());
        if let Some(m) = modules.get_mut(&island) {
            if let Some(line) = m.js.lines().find(|l| l.trim_start().starts_with("import { adopter } from './brain-hydrate.js'")).map(String::from) {
                m.js = m.js.replacen(&line, "const adopter = () => { throw Error('adopt') }", 1);
                m.deps.retain(|(spec, _)| !spec.ends_with("brain-hydrate.js"));
            }
        }
        let hydrate = Node::Runtime("brain-hydrate.js".into());
        if !modules.values().any(|m| m.deps.iter().any(|(_, d)| *d == hydrate)) {
            modules.remove(&hydrate);
        }
    }
    // 2. Minify every module first (it needs the original runtime specifiers to apply RUNTIME_MAP); then tree-shake
    //    the runtime core down to what the graph imports; then emit chunks in post-order (dependencies first) so
    //    each import can point to its dependency's final hashed URL.
    let core_node = Node::Runtime("brain.js".into());
    let mut min_src: HashMap<Node, String> = HashMap::new();
    let mut sentry_maps: HashMap<Node, sentry::Mapping> = HashMap::new();
    for (i, (n, m)) in modules.iter().enumerate() {
        report("minify", i + 1, modules.len());
        let src = if input.minify && matches!(n,Node::File(file) if dependencies::is_foreign(file)) {
            let mut keep = HashSet::new();
            let mut proven = true;
            for consumer in modules.values() {
                for (specifier,dependency) in &consumer.deps {
                    if dependency != n { continue; }
                    if consumer.workers.contains(specifier) { proven=false; break; }
                    match dependencies::used_exports(&consumer.js,specifier)? {
                        Some(names)=>keep.extend(names),
                        None=>{proven=false;break;}
                    }
                }
                if !proven { break; }
            }
            let source = if proven {
                match feedback::shake(&m.js,&keep) {
                    Ok((code,detail))=>{
                        optimizations.push(Optimization{source:match n{Node::File(f)=>f.clone(),_=>unreachable!()},original_source_hash:source_hashes.get(n).cloned(),stage:"foreign-esm-tree-shake",detail});code
                    },
                    Err(_)=>{warnings.push("A foreign ESM module retained all exports because safe tree shaking could not be proven.".into());m.js.clone()}
                }
            } else { m.js.clone() };
            format!("{}{}",dependencies::notices(&m.js)?,dependencies::compact(&source)?)
        } else if sentry_enabled && *n != core_node {
            // Private maps cover generated browser JS token anchors, never original .brain contents.
            let (result, positions) = sentry::minify(&m.js,input.minify)?;
            sentry_maps.insert(n.clone(), sentry::Mapping { input: m.js.clone(), positions });
            optimizations.push(Optimization {source:match n {Node::File(f)|Node::Worker(f)=>f.clone(),Node::Runtime(f)=>format!("runtime/{f}")},original_source_hash:source_hashes.get(n).cloned(),stage:"module-minify",detail:result.report.to_json()});
            result.code
        } else if input.minify && *n != core_node {
            let (code, detail) = feedback::minify(&input.root, &m.js).map_err(|e|format!("{}: production module optimization failed: {e}", match n {Node::File(f)|Node::Worker(f)=>f.as_str(),Node::Runtime(f)=>f.as_str()}))?;
            optimizations.push(Optimization {source:match n {Node::File(f)|Node::Worker(f)=>f.clone(),Node::Runtime(f)=>format!("runtime/{f}")},original_source_hash:source_hashes.get(n).cloned(),stage:"module-minify",detail});
            code
        } else {
            m.js.clone()
        };
        min_src.insert(n.clone(), src);
    }
    if input.minify && modules.contains_key(&core_node) {
        let before: HashMap<Node,String> = sentry_maps.keys().filter(|node| matches!(node,Node::Runtime(_))).map(|node|(node.clone(),min_src[node].clone())).collect();
        let mut roots = server_runtime.exports.clone();
        if native_vitals.is_some() { roots.entry("brain-native-vitals.js".into()).or_default().insert("startNativeVitals".into()); }
        if sentry_enabled { roots.entry("brain-sentry.js".into()).or_default().insert("startSentry".into()); }
        runtime_shake::apply(&mut min_src, &roots, &mut optimizations)?;
        // Runtime export pruning changes coordinates after module minification. Its final generated JS is
        // the truthful source space for those modules; app modules retain the richer pre-minification map.
        for (node, original) in before {
            if original != min_src[&node] {
                let source = &min_src[&node];
                let positions = brain_min::lex::lex(source)?.into_iter().map(|token|(token.start,token.start)).collect();
                sentry_maps.insert(node,sentry::Mapping{input:source.clone(),positions});
            }
        }
    }
    // public/ assets named in JS (`"/og.png"`) point at their immutable copy, before the chunk is hashed, so the
    // chunk's name changes with the asset (QA #124). Same URLs as cache.rs (`hashed_url`).
    let public_urls = if input.cache.http { cache::public_urls_with_layout(&input.root, &asset_layout) } else { BTreeMap::new() };
    if input.cache.http {
        let public: BTreeMap<String, String> = public_urls.iter().map(|(k, v)| (k.clone(), format!("{pre}{v}"))).collect();
        if !public.is_empty() {
            for (n, src) in min_src.iter_mut() {
                if matches!(n, Node::File(file) if !dependencies::is_foreign(file)) {
                    *src = cache::rewrite(src, &public);
                }
            }
        }
    }
    // links inside the app's templates (`<a href=/about>`) go under the base too
    if !pre.is_empty() {
        for (n, src) in min_src.iter_mut() {
            if matches!(n, Node::File(file) if !dependencies::is_foreign(file)) {
                *src = prefix_links(src, &pre);
            }
        }
    }
    if sentry_enabled {
        let public: BTreeMap<String,String> = public_urls.iter().map(|(key,value)|(key.clone(),format!("{pre}{value}"))).collect();
        for (node, mapping) in &mut sentry_maps {
            if !matches!(node, Node::File(file) if !dependencies::is_foreign(file)) { continue; }
            let mut source = mapping.input.clone();
            if input.cache.http && !public.is_empty() { source = cache::rewrite(&source, &public); }
            if !pre.is_empty() { source = prefix_links(&source, &pre); }
            if source != mapping.input {
                let (result, positions) = sentry::minify(&source,input.minify)?;
                mapping.input = source; mapping.positions = positions; min_src.insert(node.clone(), result.code);
            }
        }
    }
    // Empty pruned modules cannot produce an error location and need no invented mapping.
    sentry_maps.retain(|_,mapping| !mapping.positions.is_empty());
    // Preserve reachable SDK layout for import.meta.url and dynamic filename defaults, inside a versioned namespace.
    let mut foreign_snapshot=dependency_resolver.summary().stringify();
    let mut foreign_code:BTreeMap<&String,&String>=BTreeMap::new();
    for(node,source)in &min_src {if let Node::File(file)=node {if dependencies::is_foreign(file){foreign_code.insert(file,source);}}}
    for(file,source)in &foreign_code {foreign_snapshot.push_str(&format!("{}:{file}{}",file.len(),sha::sha256(source.as_bytes()).iter().map(|b|format!("{b:02x}")).collect::<String>()));}
    for(file,bytes)in &dependency_assets {foreign_snapshot.push_str(file);foreign_snapshot.push_str(&sha::sha256(bytes).iter().map(|b|format!("{b:02x}")).collect::<String>());}
    foreign_snapshot.push_str(env!("CARGO_PKG_VERSION"));
    let foreign_namespace=asset_layout.js(&format!("npm/{}",sha::sha256(foreign_snapshot.as_bytes()).iter().take(16).map(|b|format!("{b:02x}")).collect::<String>()));
    let mut asset_urls=BTreeMap::new();
    let mut emitted_assets=BTreeMap::new();
    for(file,bytes)in dependency_assets {
        let key=if dependencies::is_foreign(&file){format!("{foreign_namespace}/{file}")}else{asset_layout.asset(&format!("{}.{}",sha::sha256(&bytes).iter().map(|b|format!("{b:02x}")).collect::<String>(),Path::new(&file).extension().and_then(|e|e.to_str()).unwrap_or("bin")))};
        asset_urls.insert(file,format!("{pre}/{key}"));emitted_assets.insert(key,bytes);
    }
    let mut url_of: HashMap<Node, String> = HashMap::new();
    let mut files = BTreeMap::new();
    let mut sentry_artifacts = Vec::new();
    fn emit(
        n: &Node,
        modules: &HashMap<Node, Module>,
        min_src: &HashMap<Node, String>,
        url_of: &mut HashMap<Node, String>,
        visiting: &mut HashSet<Node>,
        files: &mut BTreeMap<String, String>,
        pre: &str,
        jsx: &str,
        foreign_namespace: &str,
        asset_layout: &asset_layout::AssetLayout,
        asset_urls: &BTreeMap<String,String>,
        sentry_maps: &HashMap<Node, sentry::Mapping>,
        sentry_artifacts: &mut Vec<sentry::Artifact>,
    ) -> Result<String, String> {
        if let Some(u) = url_of.get(n) {
            return Ok(u.clone());
        }
        if !visiting.insert(n.clone()) {
            return Err(format!("import cycle through {n:?}; fix: move the shared code into a lib/*.jsbrain both import"));
        }
        let m = &modules[n];
        let src = &min_src[n];
        let mut js = String::with_capacity(src.len());
        let mut last = 0;
        let mut mapping = sentry_maps.get(n).cloned();
        let mut offset: isize = 0;
        for (a, b, spec) in module_refs(src)? {
            let u=if let Some((_,d))=m.deps.iter().find(|(s,_)|*s==spec) {emit(d,modules,min_src,url_of,visiting,files,pre,jsx,foreign_namespace,asset_layout,asset_urls,sentry_maps,sentry_artifacts)?}else if let Some((_,file))=m.assets.iter().find(|(s,_)|*s==spec){asset_urls.get(file).cloned().ok_or("URL asset was not emitted")?}else{continue};
            js.push_str(&src[last..a]);
            let replacement = format!("\"{u}\"");
            if let Some(mapping) = &mut mapping { mapping.replace((a as isize + offset) as usize, (b as isize + offset) as usize, replacement.len()); }
            offset += replacement.len() as isize - (b-a) as isize;
            js.push_str(&replacement);
            last = b;
        }
        js.push_str(&src[last..]);
        if !matches!(n,Node::File(file) if dependencies::is_foreign(file)) { js=brain_lex::branding::code_with(&js,asset_layout.compiler_branding_assets); }
        let mut artifact = mapping.as_ref().map(|mapping| sentry::artifact(&mut js,mapping)).transpose()?;
        let key=match n {Node::File(file) if dependencies::is_foreign(file)=>format!("{foreign_namespace}/{file}"),_=>asset_layout.js(&format!("{}.{jsx}",content_hash(&js)))};
        let url = format!("{pre}/{key}");
        if let Some(artifact) = &mut artifact { artifact.asset = url.clone(); }
        if let Some(artifact) = artifact { sentry_artifacts.push(artifact); }
        files.insert(key, js);
        visiting.remove(n);
        url_of.insert(n.clone(), url.clone());
        Ok(url)
    }
    let mut visiting = HashSet::new();
    let mut nodes: Vec<Node> = modules.keys().cloned().collect();
    nodes.sort();
    for n in &nodes {
        emit(n, &modules, &min_src, &mut url_of, &mut visiting, &mut files, &pre, ext.js(),&foreign_namespace,&asset_layout,&asset_urls,&sentry_maps,&mut sentry_artifacts)?;
    }

    // 3. Shared tokens CSS + one CSS file per view (styles of every module it reaches statically).
    let tokens = ["tokens.cssbrain", "tokens.brain.css"].iter().find_map(|t| std::fs::read_to_string(input.root.join(t)).ok()).unwrap_or_default();
    let tokens = if class_map.is_empty() { tokens } else { classes::rename_css(&tokens, &class_map) };
    let tokens_head = if tokens.trim().is_empty() {
        String::new()
    } else {
        let css = brain_lex::branding::code_with(&minify_css(&format!("@layer tokens{{{tokens}}}")),asset_layout.compiler_branding_assets);
        if asset_layout.inline_css && css.len() <= INLINE_TOKENS_CSS {
            format!("<style>{css}</style>")
        } else {
            let key = asset_layout.css(&format!("{}.{}", content_hash(&css), ext.css()));
            files.insert(key.clone(), css);
            format!("<link rel=\"stylesheet\" href=\"{pre}/{key}\">")
        }
    };

    report("pack", 0, views.len());
    // 4. Pages: plan each page, prerender the ones without server data, then assemble the HTML.
    let shell = std::fs::read_to_string(input.root.join("app.brain")).unwrap_or_else(|_| "<html lang=\"en\"><head><meta charset=\"utf-8\"></head><body><slot /></body></html>".into());
    let (shell, _) = take_block(&shell, "script");
    let shell = strip_meta_seo(&shell);
    let shell = unindent_shell(&shell);
    let (shell, shell_style) = take_block(&shell, "style");
    let (shell, shell_style) = if class_map.is_empty() { (shell, shell_style) } else { (classes::rename_class_attrs(&shell, &class_map), classes::rename_css(&shell_style, &class_map)) };
    struct Plan {
        /// SSR page (served by dist/server.mjs): `route` is the pattern (`/users/:id`).
        ssr: bool,
        route: String,
        view: String,
        view_url: String,
        head: String,
        script: String,
        interactive: bool,
        prerender: bool,
        /// Route params as JSON (`{}` for static routes): `<meta name="brain-params">` for route() (RUNTIME #169).
        params: String,
        /// Reads a live runtime primitive: mounts on load instead of waiting as an island.
        live: bool,
        /// The view's stylesheet (`<style>` or `<link>`), placed first inside the region.
        css: String,
        /// i18n: the page's locale and its dictionary chunk (imported before the page mounts).
        locale: Option<String>,
        dict: Option<String>,
    }
    let mut plans: Vec<Plan> = Vec::new();
    let mut dicts: HashMap<String, String> = HashMap::new(); // route → its dictionary chunk URL
    // RUNTIME's runaway probe (runtime/shim/probe.js, passed as the sibling `shim/probe.js`); brain.json
    // `"probe": { "seconds": N }` (default 30, 0 turns it off)
    // #287: codegen in adoption mode (Options.adopt) imports fc/nx from brain-hydrate.js in every component module;
    // then the manifest says `adopt`, server.mjs and the prerender stamp the HTML, and islands resume on it
    let hydrate_src: Option<&str> = if adopt { input.runtime_siblings.iter().find(|(n, _)| n == "brain-hydrate.js").map(|(_, s)| s.as_str()) } else { None };
    let probe_src = input.runtime_siblings.iter().find(|(n, _)| n == "shim/probe.js").map(|(_, s)| s.as_str()).filter(|_| !measure);
    let probe_seconds: u32 = std::fs::read_to_string(input.root.join("brain.json"))
        .ok()
        .and_then(|s| {
            let i = s.find("\"probe\"")?;
            let j = i + s[i..].find("\"seconds\"")?;
            s[j + 9..].trim_start().strip_prefix(':')?.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
        })
        .unwrap_or(30);
    // `api/_http.jsbrain` runs first on every interactive page (its headers apply to every api() call)
    let mut http_import = String::new();
    if app_http {
        http_import.push_str(&format!("import\"{}\";", url_of[&Node::File("app.brain".into())]));
    }
    if http_setup {
        http_import.push_str(&format!("import\"{}\";", url_of[&Node::File(HTTP_SETUP.into())]));
    }
    let mut jobs: Vec<prerender::Job> = Vec::new();
    let core = url_of[&Node::Runtime("brain.js".into())].clone();
    // Server modules, written once per view that has one (only when prerender can evaluate them).
    let mut server_of: HashMap<String, (String, String)> = HashMap::new();
    if let (Some(f), true) = (input.server_module, input.shim.is_some()) {
        for (_, view) in views {
            if has_server.contains(view) {
                server_of.insert(view.clone(), f(view)?);
            }
        }
    }
    // Dynamic routes with paths() expand to one page per param set (INTERNALS §32); the rest wait for SSR (#51).
    let mut pages_of: Vec<(String, String, String, bool, bool)> = Vec::new(); // (route, view, params JSON, build-time load, ssr)
    let can_ssr = input.server_mjs.is_some() && input.shim.is_some();
    let want_paths: Vec<(String, String)> = views
        .iter()
        .filter(|(r, v)| routes::is_dynamic(r) && has_paths.contains(v) && server_of.contains_key(v))
        .map(|(_, v)| (v.clone(), server_of[v].0.clone()))
        .collect();
    let listed = match (&input.shim, want_paths.is_empty()) {
        (Some(shim), false) => prerender::paths(&files, shim, &want_paths)?,
        _ => BTreeMap::new(),
    };
    for (route, view) in views {
        // a protected view never becomes a static file: only the server can run its guards (§22)
        let guarded = route != "*" && protected(view);
        if guarded && !can_ssr && !measure {
            return Err(format!(
                "{view}: is protected by {}, but this build has no server runtime (runtime/server/server.mjs) to run it; fix: rebuild brain with the runtime",
                folder_chain(view, "_guard.jsbrain").into_iter().chain(folder_chain(view, "_middleware.jsbrain")).collect::<Vec<_>>().join(", ")
            ));
        }
        if guarded && can_ssr {
            pages_of.push((route.clone(), view.clone(), "{}".into(), false, true));
            continue;
        }
        // the not-found view (`*`) without load is a static page, dist/404.html (static hosts and server.mjs use it)
        // a `load` that only reads `brain:content` runs at build time, as with paths() (#273): the collection index is a
        // static page (sitemap, llms.txt, .md) and needs no server; it is rebuilt with the content. The 404 too: its
        // content-only load runs once in the build (`views/404.brain` listing recent entries in a static site)
        if !routes::is_dynamic(route) && needs_server.contains(view) && content_load.contains(view) && input.shim.is_some() && server_of.contains_key(view) {
            pages_of.push((route.clone(), view.clone(), "{}".into(), true, false));
            continue;
        }
        if !routes::is_dynamic(route) && (route != "*" || !needs_server.contains(view)) {
            let ssr = can_ssr && needs_server.contains(view);
            pages_of.push((route.clone(), view.clone(), "{}".into(), false, ssr));
            // HTML first (§38): a page whose forms post to the server is prerendered for GET and also gets a server
            // template, so server.mjs can re-render it with the errors (422) or redirect (303) without JavaScript
            if !ssr && can_ssr && has_forms.contains(view) && route != "*" {
                pages_of.push((route.clone(), view.clone(), "{}".into(), false, true));
            }
            continue;
        }
        match listed.get(view) {
            Some(Ok(list)) => {
                for params in list {
                    match concrete_route(route, params) {
                        Some(r) => {
                            if let Some(constraints)=route_params.get(route) {
                                if routes::matches_with(route,&r,constraints).is_none() {return Err(format!("{view}: paths() violates routeParams for `{route}`; fix: return only parameters satisfying its declared patterns"));}
                            }
                            pages_of.push((r, view.clone(), params_json(params), needs_server.contains(view), false));
                        },
                        None if options.static_export || params.iter().any(|(_, v)| v.split('/').any(|s| s == "." || s == "..")) => return Err(format!("{view}: paths() returned {params:?}, which does not fill every param of `{route}` safely; fix: supply every route parameter using nonempty segments other than . or ..")),
                        None => warnings.push(format!("{view}: paths() returned {params:?}, which does not fill every param of `{route}`")),
                    }
                }
            }
            Some(Err(e)) => return Err(format!("{view}: paths() threw: {}", prerender::headline(e))),
            None if options.static_export => return Err(format!("{view}: dynamic route `{route}` needs paths() for static output; fix: enumerate its pages at build time or use automatic output mode")),
            None if can_ssr => pages_of.push((route.clone(), view.clone(), "{}".into(), false, true)),
            None if measure => pages_of.push((route.clone(), view.clone(), "{}".into(), false, false)),
            None => warnings.push(format!("{view}: dynamic route `{route}` has no paths() and the server runtime is not embedded; it is left out of dist/")),
        }
    }
    if options.static_export {
        if let Some((_, view, _, _, _)) = pages_of.iter().find(|p| p.4) {
            return Err(format!("{view}: request-time load() requires a server; fix: use build-time content or a dynamic route with paths(), or automatic output mode"));
        }
    }
    // §37 routing: the default locale has no prefix, the others do (`/es/about`), or the view's translated slug
    // (`<meta route es="/es/acerca">`); views are not duplicated, only their pages
    let mut locale_of: HashMap<String, String> = HashMap::new();
    if let Some((def, locs)) = &i18n {
        let base_pages = pages_of.clone();
        for p in &base_pages {
            locale_of.insert(p.0.clone(), def.clone());
        }
        for loc in locs.iter().filter(|l| *l != def) {
            for (route, view, params, bl, ssr) in &base_pages {
                if route == "*" || route.starts_with('!') {
                    continue;
                }
                let src = std::fs::read_to_string(input.root.join(view.as_str())).unwrap_or_default();
                let slug = route_meta(&src, loc).filter(|s| s.starts_with('/') && !routes::is_dynamic(route));
                let r = slug.unwrap_or_else(|| if route == "/" { format!("/{loc}") } else { format!("/{loc}{route}") });
                locale_of.insert(r.clone(), loc.clone());
                pages_of.push((r, view.clone(), params.clone(), *bl, *ssr));
            }
        }
    }
    if options.static_export {
        let mut routes = HashSet::new();
        for (route, view, _, _, _) in &pages_of {
            let target = static_page_path(route, ext)?;
            validate_output_path(&target)?;
            if !routes.insert(target.to_lowercase()) { return Err(format!("{view}: duplicate static destination `{target}` for route `{route}`; fix: return each URL once and avoid normalized route collisions")); }
        }
    }
    // the same page in every locale (same view and params), for <LangSwitch> and the server manifest
    let alternates: HashMap<String, String> = pages_of
        .iter()
        .filter(|me| locale_of.contains_key(&me.0))
        .map(|me| {
            let list: Vec<String> = pages_of
                .iter()
                .filter(|p| p.1 == me.1 && p.2 == me.2 && locale_of.contains_key(&p.0))
                .map(|p| format!("{{\"locale\":{},\"href\":{}}}", prerender_json(&locale_of[&p.0]), prerender_json(&format!("{pre}{}", p.0))))
                .collect();
            (me.0.clone(), format!("[{}]", list.join(",")))
        })
        .collect();
    let alternates_of = |route: &str| -> String { alternates.get(route).cloned().unwrap_or_default() };
    // server templates for the error pages (`!error:<view>`) and views/403.brain (`!forbidden`): never routes
    if can_ssr && pages_of.iter().any(|p| p.4) {
        let mut errs: Vec<String> = pages_of.iter().filter(|p| p.4).filter_map(|p| error_of(&p.1)).collect();
        errs.sort();
        errs.dedup();
        for e in errs {
            pages_of.push((format!("!error:{e}"), e.clone(), "{}".into(), false, true));
        }
        if views.iter().any(|(_, v)| v == "views/403.brain") {
            pages_of.push(("!forbidden".into(), "views/403.brain".into(), "{}".into(), false, true));
        }
    }
    for (route, view, params, build_load, ssr) in &pages_of {
        let has_load = needs_server.contains(view) && !*build_load;
        if has_load && !*ssr && !measure {
            // Without dist/server.mjs nothing runs load(), so the page would mount with undefined props and render
            // broken (QA #70). Failing is better than shipping that page.
            return Err(format!(
                "{view}: exports `load`, but this build has no server runtime (runtime/server/server.mjs) to run it; fix: rebuild brain with the runtime, or add paths() / move the data into the view for a static page"
            ));
        }
        let layouts = layouts_of(view);
        let mut reach: Vec<Node> = Vec::new();
        let mut seen = HashSet::new();
        let mut st: Vec<Node> = std::iter::once(Node::File(view.clone())).chain(layouts.iter().cloned().map(Node::File)).collect();
        while let Some(n) = st.pop() {
            if !seen.insert(n.clone()) {
                continue;
            }
            let m = &modules[&n];
            // only the imports the emitted chunk still has: the minifier drops unused ones, and preloading a module
            // nobody imports (often an empty chunk) is a wasted request on every page (QA #292)
            let emitted = files.get(&key_of(&url_of[&n])).map(String::as_str).unwrap_or("");
            for (spec, d) in &m.deps {
                if !m.workers.contains(spec) && url_of.get(d).is_some_and(|u| emitted.contains(&format!("\"{u}\""))) {
                    st.push(d.clone());
                }
            }
            if !emitted.trim().is_empty() || matches!(n, Node::File(ref f) if *f == *view || layouts.contains(f)) {
                reach.push(n);
            }
        }
        reach.sort();
        // Keep lazy component CSS in the route stylesheet, but preload only static JS imports.
        // A dynamic import is an explicit loading boundary, including its transitive dependencies.
        let mut preload = HashSet::new();
        let mut pending: Vec<Node> = std::iter::once(Node::File(view.clone())).chain(layouts.iter().cloned().map(Node::File)).collect();
        while let Some(n) = pending.pop() {
            if !preload.insert(n.clone()) { continue; }
            let emitted = files.get(&key_of(&url_of[&n])).map(String::as_str).unwrap_or("");
            let tokens = brain_min::lex::lex(emitted)?;
            let static_specs: HashSet<&str> = tokens.windows(2).filter_map(|w| {
                (w[1].kind == brain_min::lex::Kind::Str && (w[0].ident("from") || w[0].ident("import")))
                    .then(|| &w[1].text[1..w[1].text.len() - 1])
            }).collect();
            for (spec, child) in &modules[&n].deps {
                if !modules[&n].workers.contains(spec) && url_of.get(child).is_some_and(|url| static_specs.contains(url.as_str())) {
                    pending.push(child.clone());
                }
            }
        }
        let live_urls: Vec<(&String, Option<&[&str]>)> = LIVE.iter().filter_map(|(n, names)| url_of.get(&Node::Runtime(n.to_string())).map(|u| (u, *names))).collect();
        let live = reach.iter().any(|n| {
            let src = files.get(&key_of(&url_of[n])).map(String::as_str).unwrap_or("");
            matches!(n, Node::File(_))
                && live_urls.iter().any(|(u, names)| {
                    let used = brain_min::imported_names(src, &|sp: &str| sp == u.as_str()).unwrap_or_default();
                    match names {
                        Some(list) => used.iter().any(|x| list.contains(&x.as_str())),
                        None => !used.is_empty() || specifiers(src).is_ok_and(|sp| sp.iter().any(|(_, _, s)| s == *u)),
                    }
                })
        });
        // `fx` runs while the script executes (SPEC): a view that reaches one mounts on load, never as an island that
        // waits for the first event (a prerendered view without `load` kept its initial state forever).
        let live = live || reach.iter().any(|n| {
            let src = files.get(&key_of(&url_of[n])).map(String::as_str).unwrap_or("");
            matches!(n, Node::File(_)) && brain_min::imported_names(src, &|sp: &str| sp == core).is_ok_and(|names| names.iter().any(|x| x == "f" || x == "fx"))
        });
        let interactive = has_load
            || *ssr
            || live
            || reach.iter().any(|n| {
                let src = files.get(&key_of(&url_of[n])).map(String::as_str).unwrap_or("");
                matches!(n, Node::File(_)) && brain_min::imported_names(src, &|sp: &str| sp == core).is_ok_and(|names| names.iter().any(|x| INTERACTIVE.contains(&x.as_str())))
            });
        // SEO tags are added after the render: `seo(props)` needs the props (`head` here is the rest)
        let mut head = input.layer_order.clone();
        head.push_str(&tokens_head);
        let css: String = reach.iter().map(|n| modules[n].css.as_str()).collect::<Vec<_>>().join("\n");
        // a ui/ child inlined into two parents brings its scoped CSS twice (COMPILER §13): keep one copy
        let (css, css_report) = cssdedup::dedupe(&css);
        optimizations.push(Optimization {source:view.clone(),original_source_hash:None,stage:"generated-css",detail:css_report.to_json()});
        let css = format!("{}{css}", if shell_style.trim().is_empty() { String::new() } else { format!("@layer view{{{shell_style}}}") });
        // the view's CSS travels inside the region (#35): the router swaps it with the view, so a client navigation
        // brings the next view's styles and drops the old ones. Static small sheets stay inline; SSR sheets
        // are immutable assets: their compression/cache does not include personalized HTML or props.
        let mut view_css = String::new();
        if !css.trim().is_empty() {
            let css = brain_lex::branding::code_with(&minify_css(&css),asset_layout.compiler_branding_assets);
            if asset_layout.inline_css && !*ssr && css.len() <= INLINE_CSS {
                view_css = format!("<style>{css}</style>");
            } else {
                let key = asset_layout.css(&format!("{}.{}", content_hash(&css), ext.css()));
                view_css = format!("<link rel=\"stylesheet\" href=\"{pre}/{key}\">");
                files.insert(key, css);
            }
        }
        let v = url_of[&Node::File(view.clone())].clone();
        let layout_urls: Vec<String> = layouts.iter().map(|l| url_of[&Node::File(l.clone())].clone()).collect();
        let mut script = String::new();
        if interactive {
            for n in reach.iter().filter(|n| preload.contains(*n)) {
                head.push_str(&format!("<link rel=\"modulepreload\" href=\"{}\">", url_of[n]));
            }
            let mut imports = format!("{http_import}import{{m}}from\"{core}\";import V from\"{v}\";");
            let mut tree = format!("V({PROPS})");
            for (i, l) in layout_urls.iter().enumerate().rev() {
                imports.push_str(&format!("import L{i} from\"{l}\";"));
                tree = format!("L{i}({{children:()=>{tree}}})");
            }
            let mount = match tree.strip_prefix("L0(").and_then(|t| t.strip_suffix(')')) {
                Some(props) => format!("e.$d=m(L0,e,{props})"),
                None => format!("e.$d=m(V,e,{PROPS})"),
            };
            // Client mount (views with `load` or without prerender). The script lives inside the region so the router
            // re-runs it after a swap; the dispose goes to `e.$d` so the router can tear the view down (RUNTIME contract).
            script = format!(
                "<script type=\"module\">{imports}const e=document.getElementById('brain-view');e.$d&&e.$d();for(const c of[...e.childNodes])c.matches&&c.matches('style,link')||c.remove();{mount}</script>"
            );
        }
        // the page's dictionary (§37): the keys its modules read with t() (all of them when one call is dynamic), in
        // its locale, falling back to the default locale's text for keys it lacks
        let locale = locale_of.get(route).cloned();
        let mut dict_url: Option<String> = None;
        if let (Some(loc), Some((def, _)), Some(rt)) = (&locale, &i18n, url_of.get(&Node::Runtime("brain-i18n.js".into()))) {
            // client modules and the view's server code (`<meta seo title={t('…')}>` is evaluated there, QA #153)
            let mut keys: Vec<String> = reach.iter().filter(|n| matches!(n, Node::File(_))).flat_map(|n| i18n_keys_of(&modules[n].js)).collect();
            if let Some((_, sjs, _)) = server_src.get(view.as_str()) {
                keys.extend(i18n_keys_of(sjs));
            }
            keys.sort();
            keys.dedup();
            // a page that validates (form(), api() schemas) reads its messages from the `form.*` keys (§14, §37)
            let validates = reach.iter().any(|n| matches!(n, Node::Runtime(r) if r == "brain-schema.js"));
            // a page with the kit's <ErrorState> reads its texts from the `error_state.*` keys (§37)
            let error_state = reach.iter().any(|n| modules.get(n).is_some_and(|m| m.js.contains("'error_state.'")));
            let mut entries: Vec<String> = Vec::new();
            if !keys.is_empty() || validates || error_state {
                let mine = read_dict(&input.root, loc);
                let fallback = if loc == def { Vec::new() } else { read_dict(&input.root, def) };
                let all = keys.iter().any(|k| k == "*");
                let mut seen: HashSet<String> = HashSet::new();
                for (k, v) in mine.iter().chain(fallback.iter()) {
                    if (all || keys.contains(k) || (validates && k.starts_with("form.")) || (error_state && k.starts_with("error_state."))) && seen.insert(k.clone()) {
                        entries.push(format!("{}:{v}", prerender_json(k)));
                    }
                }
            }
            if !keys.is_empty() || !entries.is_empty() {
                let js = format!("import{{add}}from\"{rt}\";add({},{{{}}});\n", prerender_json(loc), entries.join(","));
                let js = brain_lex::branding::code_with(&js,asset_layout.compiler_branding_assets);
                let key = asset_layout.js(&format!("i18n-{}-{loc}.{}.{}", view_slug(view), content_hash(&js), ext.js()));
                dict_url = Some(format!("{pre}/{key}"));
                dicts.insert(route.clone(), format!("{pre}/{key}"));
                files.insert(key, js);
            }
        }
        let prerender = input.shim.is_some() && !has_load && !*ssr;
        if prerender {
            jobs.push(prerender::Job {
                route: route.clone(),
                core: core.clone(),
                view: v,
                layouts: layout_urls,
                server: server_of.get(view).map(|(u, _)| u.clone()),
                params: params.clone(),
                load: *build_load,
                locale: locale.clone(),
                i18n: dict_url.clone(),
                alternates: alternates_of(route),
                // §30.2: interactive pages are stepped with fake timers to catch runaway growth (#284)
                probe: if interactive && probe_src.is_some() { probe_seconds } else { 0 },
                hydrate: hydrate_src.is_some(),
            });
        }
        plans.push(Plan { ssr: *ssr, route: route.clone(), view: view.clone(), view_url: url_of[&Node::File(view.clone())].clone(), head, script, interactive, prerender, params: params.clone(), live, css: view_css, locale, dict: dict_url });
    }
    // More than one page: the client router (brain-router.js) turns link clicks into fetch + region swap.
    let router_tag = if plans.len() > 1 {
        match url_of.get(&Node::Runtime("brain-router.js".into())) {
            Some(u) => {
                // #235: `loading` = per route (most specific first) the chunk of its nearest _loading.brain; the router
                // mounts it with `core` when the next page takes longer than 150 ms (RUNTIME contract)
                let mut with_loading: Vec<(&String, String)> =
                    views.iter().filter(|(r, _)| r != "*").filter_map(|(r, v)| folder_chain(v, "_loading.brain").pop().map(|l| (r, url_of[&Node::File(l)].clone()))).collect();
                with_loading.sort_by(|a, b| routes::order(a.0, b.0));
                let loading = if with_loading.is_empty() {
                    String::new()
                } else {
                    let entries: Vec<_> = with_loading.iter().map(|(route,url)|((*route).clone(),url.clone())).collect();
                    // one loading view for every route (views/_loading.brain alone): one pattern instead of one per route
                    let every = route_params.is_empty() && with_loading.len() == views.iter().filter(|(r, _)| r != "*").count() && with_loading.windows(2).all(|w| w[0].1 == w[1].1);
                    let table = if every { format!("{{rx:\"^/\",view:{}}}", prerender_json(&with_loading[0].1)) } else if route_params.is_empty() { navigation::loading(&entries) } else {
                        let translations: Vec<_>=i18n.as_ref().map(|(default,locales)|locales.iter().filter(|locale|*locale!=default).map(|locale|(locale,LocaleLinks::of(&input.root,locale,true))).collect()).unwrap_or_default();
                        let mut rows=Vec::new();
                        for (route,url) in &entries {
                            rows.push((route.clone(),route.clone(),url.clone()));
                            for (locale,links) in &translations {
                                let path=links.slugs.get(route).map_or_else(||route.clone(),Clone::clone);
                                rows.push((if path=="/" {format!("/{locale}")}else{format!("/{locale}{path}")},route.clone(),url.clone()));
                            }
                        }
                        rows.sort_by(|a,b|routes::order(&a.0,&b.0));
                        rows.iter().map(|(path,original,url)| {
                            let rx=route_params.get(original).map_or_else(||routes::regex_source(path),|p|routes::regex_source_with(path,p));
                            format!("{{rx:{},view:{}}}",prerender_json(&rx),prerender_json(url))
                        }).collect::<Vec<_>>().join(",")
                    };
                    format!(",core:{},loading:[{table}]", prerender_json(&core))
                };
                // #283: `guards` = folder route → chunk of its `_guard.jsbrain` (RUNTIME runs them outermost first)
                let mut guard_dirs: BTreeMap<String, String> = BTreeMap::new();
                for (_, v) in views.iter() {
                    for g in folder_chain(v, "_guard.jsbrain") {
                        let dir = g.trim_start_matches("views").trim_end_matches("/_guard.jsbrain").to_string();
                        let dir = if dir.is_empty() { "/".to_string() } else { dir };
                        if let Some(u) = url_of.get(&Node::File(g.clone())) {
                            guard_dirs.insert(dir, u.clone());
                        }
                    }
                }
                let guards = if guard_dirs.is_empty() {
                    String::new()
                } else {
                    let items: Vec<String> = guard_dirs.iter().map(|(d, u)| format!("{}:{}", prerender_json(d), prerender_json(u))).collect();
                    format!(",guards:{{{}}}", items.join(","))
                };
                let worker = url_of.get(&Node::Runtime("brain-prefetch.js".into())).map(|u| format!(",prefetchWorker:{}",prerender_json(u))).unwrap_or_default();
                format!("<script type=\"module\">import{{router}}from\"{u}\";router({{region:\"#brain-view\"{loading}{guards}{worker},fullLoad:__BRAIN_ZERO_PATHS__}})</script>")
            }
            None => {
                warnings.push("brain-router.js is not embedded: pages navigate with full reloads".into());
                String::new()
            }
        }
    } else {
        String::new()
    };
    // Speculation Rules cover only real document navigations (§53): the router intercepts other same-origin clicks and
    // predicts them itself (brain-router.js `predict`), so a rule there would only double the request.
    // Prerender is deterministic given the chunks it runs, and chunk URLs are content hashes: a job whose URLs did
    // not change reuses the cached HTML (.brain/cache/pre/), so only edited views start Node.
    // The server module's content (seo/head code) is part of the key; a build-time `load` reads live data, so its
    // pages are never cached.
    let job_key = |j: &prerender::Job| {
        let srv = j.server.as_ref().and_then(|u| server_of.values().find(|(x, _)| x == u)).map_or(String::new(), |(_, c)| content_hash(c));
        format!("{}|{}|{}|{}|{}|{srv}|{:?}|{:?}|{}|{}|{}", j.route, j.core, j.view, j.layouts.join(","), j.params, j.locale, j.i18n, j.alternates, j.probe, j.hydrate)
    };
    let mut rendered: BTreeMap<String, Result<prerender::Rendered, String>> = BTreeMap::new();
    let mut todo: Vec<prerender::Job> = Vec::new();
    for j in jobs {
        if j.load {
            todo.push(j);
            continue;
        }
        let key = job_key(&j);
        match cached_bytes(&input.root, "pre", key.as_bytes(), || Err("miss".into())).ok().and_then(|b| decode_rendered(&b)) {
            Some(r) => {
                rendered.insert(j.route.clone(), Ok(r));
            }
            None => todo.push(j),
        }
    }
    if !todo.is_empty() {
        report("prerender", 0, todo.len());
    }
    if let (Some(shim), false) = (&input.shim, todo.is_empty()) {
        match prerender::run_probed(&files, shim, &prerender::Aux { probe: probe_src, hydrate: hydrate_src }, &todo) {
            Ok(fresh) => {
                for j in todo.iter().filter(|j| !j.load) {
                    if let Some(Ok(r)) = fresh.get(&j.route) {
                        let bytes = encode_rendered(r);
                        let _ = cached_bytes(&input.root, "pre", job_key(j).as_bytes(), || Ok(bytes));
                    }
                }
                rendered.extend(fresh);
            }
            Err(e) => warnings.push(format!("prerender skipped: {e}")),
        }
    }
    // B0907 (§30.2): any runaway finding fails the build, naming the component file (data-b hash → `C.f`)
    let mut runaway: Vec<String> = Vec::new();
    for (route, r) in rendered.iter() {
        let Ok(r) = r else { continue };
        for f in &r.probe {
            let p: Vec<&str> = f.splitn(5, '|').collect();
            let (comp, what, growth, msg, fix) = (p[0], p.get(1).unwrap_or(&""), p.get(2).unwrap_or(&""), p.get(3).unwrap_or(&""), p.get(4).unwrap_or(&""));
            let file = component_file(&modules, comp).unwrap_or_else(|| if comp.is_empty() { "a component".into() } else { format!("component {comp}") });
            runaway.push(format!("B0907 {file} on {route}: {msg} ({what} {growth}); fix: {fix}"));
        }
    }
    if !runaway.is_empty() && !measure {
        runaway.sort();
        runaway.dedup();
        return Err(runaway.join("\n"));
    }
    let app_seo = seo_of("app.brain");
    // Successful static routes need neither hydration nor a router. Guarded routes keep the current
    // client/server integration until their authorization lifecycle can be proven independent of it.
    let zero_routes: HashSet<String> = plans.iter().filter(|p| {
        !p.interactive && !p.ssr && p.prerender && !cache::has_executable_scripts(&shell) && !cache::has_executable_scripts(&p.head)
        && folder_chain(&p.view, "_guard.jsbrain").is_empty()
        && folder_chain(&p.view, "_middleware.jsbrain").is_empty()
        && rendered.get(&p.route).is_some_and(|result| result.as_ref().is_ok_and(|r| r.failed.is_empty() && !r.fetched && !cache::has_executable_scripts(&r.head) && !cache::has_executable_scripts(&r.html)))
    }).map(|p| p.route.clone()).collect();
    let mut zero_paths: Vec<String> = zero_routes.iter().filter(|route|route.as_str()!="*")
        .map(|route|format!("{}{}",pre,if route=="/" {"/"} else {route.trim_end_matches('/')}))
        .map(|path|if path=="/" {path} else {path.trim_end_matches('/').to_string()}).collect();
    zero_paths.sort();
    let zero_json = format!("[{}]",zero_paths.iter().map(|path|prerender_json(path)).collect::<Vec<_>>().join(","));
    let router_tag = if zero_json == "[]" { router_tag.replace(",fullLoad:__BRAIN_ZERO_PATHS__", "") } else { router_tag.replace("__BRAIN_ZERO_PATHS__", &zero_json) };
    // Public static pages can be fetched ahead of a click: no server code runs for them and no guard decides on them.
    let speculation_on = speculation_enabled(&input.root);
    let mut public_paths: Vec<String> = plans.iter().filter(|p| !p.ssr && p.prerender && !protected(&p.view) && !p.route.starts_with('!') && !p.route.starts_with("/_") && p.route != "*" && !routes::is_dynamic(&p.route)
        // a status page (/403, /404) is not a place anyone navigates to on purpose
        && !(p.route.len() == 4 && p.route[1..].bytes().all(|b| b.is_ascii_digit())))
        .map(|p|format!("{}{}",pre,if p.route=="/" {"/"} else {p.route.trim_end_matches('/')})).collect();
    public_paths.sort();
    public_paths.dedup();
    // Nonstatic pages retain hydration across client navigation; static targets use full navigation.
    // hydrate() so islands arriving through the router resume (the core is one cached chunk).
    let hydrate_everywhere = !router_tag.is_empty() && plans.iter().any(|p| p.interactive);
    // Islands resume through the core's hydrate(), which loads brain-island.js and hands it the core functions
    // (RUNTIME #132; the island never imports the core: that would be a hash cycle). The island is preloaded.
    let hydrate_tag = format!("<script type=\"module\">{http_import}import{{h}}from\"{core}\";h()</script>");
    let island_preload = url_of.get(&Node::Runtime("brain-island.js".into())).map(|u| format!("<link rel=\"modulepreload\" href=\"{u}\">")).unwrap_or_default();
    let seo_always=std::fs::read_to_string(input.root.join("brain.json")).ok().and_then(|s|brain_lex::Json::parse(&s).ok()).and_then(|j|j.get("seo").and_then(|j|j.get("trailingSlash")).and_then(brain_lex::Json::as_str).map(|s|s=="always")).unwrap_or(false);
    // `<a href="/about" hreflang="es">` on any page names the Spanish page: one table per non-default language.
    let hreflang_links: Vec<(String, LocaleLinks)> = i18n.as_ref().map(|(def, locales)| locales.iter().filter(|l| *l != def).map(|l| (l.clone(), LocaleLinks::of(&input.root, l, true))).collect()).unwrap_or_default();
    let mut pages = Vec::new();
    for p in plans {
        let r = rendered.get(&p.route).and_then(|r| r.as_ref().ok());
        // SEO: app.brain defaults (titleTemplate, og:image…) < the view's static `<meta seo>` < `seo(props)`
        let mut seo: Vec<(String, String)> = app_seo.iter().filter(|(k, _)| k != "title" && k != "canonical" && k != "description").cloned().collect();
        let over = |seo: &mut Vec<(String, String)>, kv: &[(String, String)]| {
            for (k, v) in kv {
                if k == "seo" || k == "keyword" || k == "query" || v.starts_with('{') && k != "jsonld" {
                    continue; // unevaluated expressions from the static fallback, and audit-only fields
                }
                seo.retain(|(a, _)| a != k);
                seo.push((k.clone(), v.clone()));
            }
        };
        let static_seo = seo_of(&p.view);
        over(&mut seo, &static_seo);
        // an error view that names no title still says what happened, and an error page never enters the index
        if let Some((_, title)) = reserved_view(&p.view) {
            let has = |k: &str| static_seo.iter().any(|(a, _)| a == k) || r.is_some_and(|r| r.seo.iter().any(|(a, _)| a == k));
            if !has("title") {
                over(&mut seo, &[("title".to_string(), title.to_string())]);
            }
            if !has("robots") {
                over(&mut seo, &[("robots".to_string(), "noindex".to_string())]);
            }
        }
        if let Some(r) = r {
            // the compiler already applied app.brain's titleTemplate inside seo(props): never twice
            if r.seo.iter().any(|(k, _)| k == "title") {
                seo.retain(|(k, _)| k != "titleTemplate");
            }
            over(&mut seo, &r.seo);
        }
        // canonical/og:url = site + base + route (#148; brain-seo builds its own absolute URLs the same way)
        let site = input.site.as_deref().map(|s| format!("{}{pre}", s.trim_end_matches('/')));
        let links = p.locale.as_ref().filter(|l| i18n.as_ref().is_some_and(|(def, _)| def != *l)).map(|l| LocaleLinks::of(&input.root, l, true));
        if let Some(links) = &links {
            for (key, value) in &mut seo { if key == "canonical" && let Some(local) = links.to(value) { *value = local; } }
        }
        let (title, seo_html) = prerender::seo_head_with_branding(&seo, site.as_deref(), &brain_lex::url_path::page_path(&p.route,seo_always), if asset_layout.compiler_branding {&input.generator}else{""},asset_layout.compiler_branding);
        let props = r.map_or("{}".to_string(), |r| brain_lex::json::in_html(&r.props));
        let mut head = format!("{seo_html}{}{}", p.head, r.map_or("", |r| r.head.as_str()));
        // `query="page"`: the request parameters that are part of the page's identity. The server reads the marker,
        // removes it and writes them into the canonical; a prerendered file is one URL and cannot vary by them.
        if let Some((_, query)) = static_seo.iter().find(|(k, _)| k == "query") {
            if p.ssr {
                head.push_str(&format!("<meta name=\"brain-query\" content=\"{}\">", query.replace(['"', '<', '>', '&'], "")));
            } else if !warnings.iter().any(|w: &String| w.starts_with(&format!("B0503 {}", p.view))) {
                warnings.push(format!("B0503 {}: `query` has no effect on a prerendered page, which is one URL; fix: remove it, or render the view per request", p.view));
            }
        }
        if !p.ssr && p.params.trim() != "{}" && !p.params.trim().is_empty() {
            head.push_str(&format!("<meta name=\"brain-params\" content='{}'>", p.params.replace('&', "&amp;").replace('\'', "&#39;")));
        }
        // listed by `paths()`: the file is the whole answer for that URL, so a failed render would publish an empty 200
        let listed_page = !p.ssr && !p.params.trim().is_empty() && p.params.trim() != "{}";
        let body_html = match rendered.get(&p.route) {
            Some(Ok(h)) if listed_page && h.html.trim().is_empty() => {
                warnings.push(format!("{}: {EMPTY_LISTED_PAGE} {}: it rendered nothing", p.view, p.route));
                String::new()
            }
            Some(Ok(h)) => {
                // the page still ships (with the fallback), but the author must know (QA #176)
                for f in &h.failed {
                    warnings.push(format!("{}: component failed during prerender of {}: {f}; the page shows its fallback", p.view, p.route));
                }
                h.html.clone()
            }
            Some(Err(_)) if p.ssr => String::new(),
            Some(Err(e)) if listed_page => {
                warnings.push(format!("{}: {EMPTY_LISTED_PAGE} {}: {}", p.view, p.route, prerender::headline(e)));
                String::new()
            }
            Some(Err(e)) => {
                warnings.push(format!("{}: prerender threw, the page renders on the client: {}", p.view, prerender::headline(e)));
                String::new()
            }
            None => String::new(),
        };
        if !p.interactive && body_html.is_empty() && p.prerender {
            warnings.push(format!("{}: static view rendered empty", p.view));
        }
        // Islands (INTERNALS §6.1): prerendered interactive view → its root element is followed by
        // `<script type="b/state">` and the page only calls hydrate(); the view chunk loads on the first event.
        // This also survives client-side navigation (router swaps the region, hydrate listens on document).
        // A prerendered page that mounts on load reads its props from a JSON block, never from the module script: the
        // script is then the same on every page of the view and the CSP needs one hash for it, not one per page (a
        // 1442-page site put 82 KB of hashes in every response's header, which HTTP/2 clients dropped as empty pages)
        let props_block = !p.ssr && props != "{}" && p.script.contains(PROPS) && p.script.contains("const e=document.getElementById('brain-view');");
        let read_props = "const e=document.getElementById('brain-view'),P=JSON.parse(document.getElementById('brain-props').textContent);";
        let mut script = if props_block {
            p.script.replace("const e=document.getElementById('brain-view');", read_props).replace(PROPS, "P")
        } else {
            p.script.replace(PROPS, &props)
        };
        let mut body_html = body_html;
        if p.ssr {
            // server.mjs fills the markers (RUNTIME #98 contract); the mount reads the props before clearing the region
            body_html = "<!--brain:ssr--><script type=\"application/json\" id=\"brain-props\"><!--brain:props--></script>".into();
            script = p
                .script
                .replace("const e=document.getElementById('brain-view');", "const e=document.getElementById('brain-view'),P=JSON.parse(document.getElementById('brain-props').textContent);")
                .replace(PROPS, "P");
        } else if p.interactive && !body_html.is_empty() && (p.live || r.is_some_and(|r| r.fetched)) {
            // the render asked for data: keep the prerendered loading state and mount on load so the client fetches
            // (an island would wait for the first event)
        } else if p.interactive && !body_html.is_empty() {
            let hash = files.get(&key_of(&p.view_url)).and_then(|js| view_hash(js));
            if let Some(island) = hash.and_then(|h| island(&body_html, &h, &p.view_url)) {
                body_html = island;
                script = hydrate_tag.clone();
            } else {
                warnings.push(format!("{}: no island root found; the page mounts on load instead", p.view));
            }
        }
        if props_block && script.contains(read_props) {
            // inside the region, before the script: the mount reads it, then clears the region (the router swaps both)
            body_html.push_str(&format!("<script type=\"application/json\" id=\"brain-props\">{props}</script>"));
        }
        let zero_js = zero_routes.contains(&p.route);
        if script.is_empty() && hydrate_everywhere && !zero_js {
            script = hydrate_tag.clone();
        }
        let mut head = if script == hydrate_tag { format!("{head}{island_preload}") } else { head };
        if zero_js { head.push_str("<meta name=\"brain-zero-js\" content=\"1\">"); }
        // the dictionary loads before the page mounts or resumes (t() is synchronous)
        // (a static page renders its text at build: its dictionary only served the prerender)
        if let (Some(d), true) = (&p.dict, p.interactive && script.starts_with("<script type=\"module\">")) {
            script = script.replacen("<script type=\"module\">", &format!("<script type=\"module\">import\"{d}\";"), 1);
        }
        // a page outside the default language keeps it in the links its views mount (§37)
        if let (Some(t), Some(l), Some(rt), true) = (&links, &p.locale, url_of.get(&Node::Runtime("brain-links.js".into())), p.interactive && script.starts_with("<script type=\"module\">")) {
            let js = format!("import l from\"{rt}\";l({},{},{},{},{});\n", prerender_json(l), prerender_json(&pre), prerender_json(&t.prefix), prerender_json(&t.pattern()), t.slugs_json());
            let js = brain_lex::branding::code_with(&js,asset_layout.compiler_branding_assets);
            let key = asset_layout.js(&format!("links-{l}.{}.{}", content_hash(&js), ext.js()));
            // after the dictionary: the page's first import stays the one its first render needs
            script = match &p.dict {
                Some(d) => script.replacen(&format!("import\"{d}\";"), &format!("import\"{d}\";import\"{pre}/{key}\";"), 1),
                None => script.replacen("<script type=\"module\">", &format!("<script type=\"module\">import\"{pre}/{key}\";"), 1),
            };
            files.insert(key, js);
        }
        // page scripts go INSIDE the region (the router recreates them after a swap); the router itself stays outside
        let page_router = if zero_js { "" } else { router_tag.as_str() };
        let speculation = if speculation_on {
            speculation_rules(&public_paths, zero_js, &zero_paths, &format!("{pre}{}", if p.route == "/" { "/" } else { p.route.trim_end_matches('/') }))
        } else {
            String::new()
        };
        let slot = format!("<div id=\"brain-view\">{}{body_html}{script}</div>{page_router}{speculation}", p.css);
        let mut doc = shell.replace("<slot />", &slot).replace("<slot/>", &slot);
        if let (Some(loc), Some((def, _))) = (&p.locale, &i18n) {
            doc = html_lang(&doc, loc, def);
        }
        if let Some(t) = &title {
            let t = t.replace('&', "&amp;").replace('<', "&lt;");
            doc = match (doc.find("<title>"), doc.find("</title>")) {
                (Some(a), Some(b)) if a < b => format!("{}<title>{t}</title>{}", &doc[..a], &doc[b + 8..]),
                _ => doc.replacen("</head>", &format!("<title>{t}</title></head>"), 1),
            };
        }
        let html = match doc.find("</head>") {
            Some(i) => format!("<!doctype html>{}{}{}", &doc[..i], head, &doc[i..]),
            None => format!("<!doctype html>{}{doc}", head),
        };
        let html = prerender::dedupe_head(&html);
        let mut html = match &links {
            Some(t) => t.html_with_base(&html, &pre),
            None => html,
        };
        for (locale, t) in &hreflang_links {
            if html.contains(" hreflang=") {
                html = t.hreflang_with_base(&html, &pre, locale);
            }
        }
        let file = if p.ssr {
            format!("_server/pages/{}.html", content_hash(&p.route))
        } else if measure && routes::is_dynamic(&p.route) {
            // Impact measures a dynamic route pattern once; it is never a physical export destination.
            format!("_measure/pages/{}.html", content_hash(&p.route))
        } else {
            static_page_path(&p.route, ext)?
        };
        files.insert(file.clone(), html.clone());
        let lastmod=seo.iter().find(|(key,value)|key=="lastmod"&&!value.trim().is_empty()).map(|(_,value)|value.clone());
        pages.push(Page { route: p.route, file, html, view: p.view, lastmod });
    }
    // 4a. Server output (#51): server modules, RPC map, manifest, server.mjs and the DOM shim for SSR
    let mut ssr_pages: Vec<(&Page, &String)> = pages.iter().filter(|p| p.file.starts_with("_server/")).filter_map(|p| pages_of.iter().find(|x| x.0 == p.route && x.4).map(|x| (p, &x.1))).collect();
    // pseudo pages (`!error:…`, `!forbidden`) are templates the routes point at, not routes
    let special: Vec<(&Page, &String)> = ssr_pages.iter().filter(|(p, _)| p.route.starts_with('!')).cloned().collect();
    ssr_pages.retain(|(p, _)| !p.route.starts_with('!'));
    // the one route table (#187): manifest routes in match order, each with the regex server.mjs uses
    ssr_pages.sort_by(|a, b| routes::order(&a.0.route, &b.0.route));
    let rpc_files: Vec<&String> = server_src.iter().filter(|(_, (_, _, f))| !f.is_empty()).map(|(r, _)| r).collect();
    if !ssr_pages.is_empty() || !rpc_files.is_empty() || constrained_redirects {
        match &input.server_mjs {
            None => {
                if !rpc_files.is_empty() && !measure {
                    return Err(format!("{}: has `server:` functions, but this build has no server runtime (runtime/server/server.mjs); fix: rebuild brain with the runtime", rpc_files[0]));
                }
            }
            Some(server_mjs) => {
                let runtime_url = |name: &str| url_of.get(&Node::Runtime(name.to_string())).cloned();
                let mut written: BTreeMap<String, String> = BTreeMap::new(); // rel → _server/<h>.mjs
                let mut routes_json = Vec::new();
                // a template page as server.mjs renders it: `{view, layouts, page}`
                let template = |view: &str, page: &str| {
                    let layouts: Vec<String> = layouts_of(view).iter().map(|l| prerender_json(&url_of[&Node::File(l.clone())])).collect();
                    format!("{{\"view\":{},\"layouts\":[{}],\"page\":{}}}", prerender_json(&url_of[&Node::File(view.to_string())]), layouts.join(","), prerender_json(page))
                };
                let template_of = |key: &str| special.iter().find(|(p, _)| p.route == key).map(|(p, v)| template(v, &p.file));
                for (p, view) in &ssr_pages {
                    let srv = if server_src.contains_key(*view) { Some(server::emit(&input.root, view, input.compile, &runtime_url, &mut written, &mut files, 0)?) } else { None };
                    let layouts: Vec<String> = layouts_of(view).iter().map(|l| prerender_json(&url_of[&Node::File(l.clone())])).collect();
                    // §22: guards and middleware as server modules, outermost folder first; the nearest _error page
                    let mut chain = String::new();
                    for (key, name) in [("guards", "_guard.jsbrain"), ("middleware", "_middleware.jsbrain")] {
                        let mut mods = Vec::new();
                        for f in folder_chain(view, name) {
                            mods.push(prerender_json(&server::emit(&input.root, &f, input.compile, &runtime_url, &mut written, &mut files, 0)?));
                        }
                        if !mods.is_empty() {
                            chain.push_str(&format!(",\"{key}\":[{}]", mods.join(",")));
                        }
                    }
                    if let Some(t) = error_of(view).and_then(|e| template_of(&format!("!error:{e}"))) {
                        chain.push_str(&format!(",\"error\":{t}"));
                    }
                    let forms_only = !needs_server.contains(*view) && !protected(view) && has_forms.contains(*view);
                    // #235 / #232: nearest _loading chunk, `<meta cache="N">`, streaming when the head is static, and the
                    // page's preloads (filled after the SRI pass, below) for 103 Early Hints
                    let src = std::fs::read_to_string(input.root.join(view.as_str())).unwrap_or_default();
                    if let Some(l) = folder_chain(view, "_loading.brain").pop() {
                        chain.push_str(&format!(",\"loading\":{}", prerender_json(&url_of[&Node::File(l)])));
                    }
                    if let Some(n) = meta_attr(&src, "cache").and_then(|v| v.trim().parse::<u32>().ok()) {
                        chain.push_str(&format!(",\"cache\":{n}"));
                    }
                    // a load() that can answer 404 (`notFound()`, F11) is not streamed: the status must not be out yet
                    let not_found = server_src.get(view.as_str()).is_some_and(|(_, sjs, _)| sjs.contains("notFound: true"));
                    if needs_server.contains(*view) && static_seo(&src) && !not_found {
                        chain.push_str(",\"stream\":true");
                    }
                    if has_sitemap.contains(*view) && routes::is_dynamic(&p.route) {
                        chain.push_str(",\"sitemap\":true");
                    }
                    chain.push_str(&format!(",\"links\":\"{LINKS}{}\"", p.file));
                    if let Some(loc) = locale_of.get(&p.route) {
                        chain.push_str(&format!(",\"locale\":{},\"alternates\":{}", prerender_json(loc), alternates_of(&p.route)));
                        if i18n.as_ref().is_some_and(|(def, _)| def != loc) {
                            let t = LocaleLinks::of(&input.root, loc, true);
                            chain.push_str(&format!(",\"hrefs\":{{\"p\":{},\"re\":{},\"s\":{}}}", prerender_json(&t.prefix), prerender_json(&t.pattern()), t.slugs_json()));
                        }
                        // the page's dictionary: server.mjs imports it before render() and seo() (QA #153)
                        if let Some(d) = dicts.get(&p.route) {
                            chain.push_str(&format!(",\"i18n\":{}", prerender_json(d)));
                        }
                    }
                    routes_json.push(format!(
                        "{{\"path\":{},\"rx\":{},\"view\":{},\"layouts\":[{}],\"server\":{},\"page\":{}{}{chain}}}",
                        prerender_json(&p.route),
                        prerender_json(&routes::route_of(view).and_then(|r|route_params.get(&r)).map_or_else(||routes::regex_source(&p.route),|params|routes::regex_source_with(&p.route,params))),
                        prerender_json(&url_of[&Node::File((*view).clone())]),
                        layouts.join(","),
                        srv.map_or("null".to_string(), |s| prerender_json(&s)),
                        prerender_json(&p.file),
                        // forms only (no load, no guard): GET is the prerendered static page, only POST goes to the server
                        if forms_only { ",\"forms\":true" } else { "" }
                    ));
                }
                let mut rpc_json = Vec::new();
                for rel in &rpc_files {
                    let Some(hash) = server_metadata.get(*rel).and_then(|metadata| metadata.rpc.first()).and_then(|id|id.split_once('/')).map(|(hash,_)|hash) else {
                        warnings.push(format!("{rel}: server functions without a client stub; they are not callable"));
                        continue;
                    };
                    let m = server::emit(&input.root, rel, input.compile, &runtime_url, &mut written, &mut files, 0)?;
                    rpc_json.push(format!("{}:{}", prerender_json(&hash), prerender_json(&m)));
                }
                let nf = format!("404.{}", ext.html());
                let not_found = if files.contains_key(&nf) { prerender_json(&nf) } else { "null".into() };
                files.insert(
                    "_server/manifest.json".into(),
                    format!(
                        "{{\"v\":1,{}\"core\":{},\"routes\":[{}],\"rpc\":{{{}}},\"notFound\":{not_found}{}}}\n",
                        if adopt { "\"adopt\":true," } else { "" },
                        prerender_json(&core),
                        routes_json.join(","),
                        rpc_json.join(","),
                        template_of("!forbidden").map_or(String::new(), |t| format!(",\"forbidden\":{t}"))
                    ),
                );
                files.insert("server.mjs".into(), server_mjs.replace("from './native-sockets.mjs'", "from './_server/native-sockets.mjs'").replace("from './llm.mjs'", "from './_server/llm.mjs'").replace("from './redis-cache.mjs'", "from './_server/redis-cache.mjs'").replace("import('./warmup.mjs')", "import('./_server/warmup.mjs')"));
                if data_warmup.is_some() {
                    files.insert("_server/warmup.mjs".into(), include_str!("../../../runtime/server/warmup.mjs").into());
                    files.insert("_server/warmup-watchdog.mjs".into(), include_str!("../../../runtime/server/warmup-watchdog.mjs").into());
                }
                files.insert("_server/redis-cache.mjs".into(), include_str!("../../../runtime/server/redis-cache.mjs").into());
                files.insert("_server/llm.mjs".into(), include_str!("../../../runtime/server/llm.mjs").into());
                files.insert("_server/native-sockets.mjs".into(), include_str!("../../../runtime/server/native-sockets.mjs").into());
                if let Some(shim) = &input.shim {
                    files.insert("_server/dom.js".into(), shim.clone());
                }
                if adopt {
                    if let Some((_, src)) = input.runtime_siblings.iter().find(|(n, _)| n == "brain-hydrate.js") {
                        files.insert("_server/brain-hydrate.js".into(), src.clone());
                    }
                }
                // server.mjs validates form posts with `_server/brain-form.js` (RUNTIME contract): copied unminified
                // with the runtime modules it imports (brain.js, brain-schema.js…), which keep their export names.
                // `brain.js` is the raw core when the caller lists it among the siblings (the bundle uses runtime_core).
                let mut todo = vec!["brain-form.js".to_string()];
                while let Some(name) = todo.pop() {
                    let key = format!("_server/{name}");
                    if files.contains_key(&key) {
                        continue;
                    }
                    match input.runtime_siblings.iter().find(|(n, _)| *n == name) {
                        Some((_, src)) => {
                            for (_, _, spec) in specifiers(src)? {
                                if let Some(dep) = spec.strip_prefix("./").filter(|d| !d.contains('/')) {
                                    todo.push(dep.to_string());
                                }
                            }
                            files.insert(key, src.clone());
                        }
                        None => warnings.push(format!("runtime {name} is not embedded: form posts without JavaScript fail on the server")),
                    }
                }
            }
        }
    }
    if options.static_export {
        if let Some(warning) = warnings.iter().find(|w| ["prerender skipped", "prerender threw", "component failed during prerender", "left out of dist/", EMPTY_LISTED_PAGE, "static view rendered empty"].iter().any(|needle| w.contains(needle))) {
            return Err(format!("static output requires complete prerendered pages: {warning}; fix: correct the render failure and rebuild"));
        }
    }
    if options.static_export && !pages.is_empty() && pages.iter().all(|page| zero_routes.contains(&page.route)) {
        // Prerender used this graph at build time, but a wholly zero-JS site never executes its framework modules.
        // Keep explicit document references and their module dependencies; public originals are copied later.
        let mut retained = HashSet::new();
        let mut queue = Vec::new();
        for page in &pages {
            queue.extend(ledger::html_asset_refs(&page.html, &base));
            queue.extend(ledger::initial_refs(&page.html, &page.file, &base)?);
        }
        while let Some(path) = queue.pop() {
            if !retained.insert(path.clone()) { continue; }
            if let Some(source) = files.get(&path).filter(|_| ledger::javascript(&path)) {
                for (_, _, spec) in specifiers(source)?.into_iter().chain(url_refs(source)?) {
                    if let Some(path) = ledger::asset_key(&spec, &path, &base) { queue.push(path); }
                }
            }
        }
        files.retain(|path, _| !ledger::javascript(path) || retained.contains(path));
    }
    // 4a'. SEO (post step): head rewrite, robots/sitemap/llms/manifest/feeds, social images
    let page_files: HashSet<&String> = pages.iter().map(|page| &page.file).collect();
    let mut immutable: std::collections::BTreeSet<String> = files.keys().filter(|key| !page_files.contains(key) && !private::is_private(key)).cloned().collect();
    immutable.extend(emitted_assets.keys().cloned());
    let mut post_bin: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut post_csp: Vec<(String, String)> = Vec::new();
    if let Some(post) = input.post {
        report("SEO", 0, pages.len());
        let mut assets: Vec<(String, u64)> = files.iter().filter(|(p, _)| !pages.iter().any(|x| &x.file == *p)).map(|(p, c)| (p.clone(), c.len() as u64)).collect();
        // Client constants already name these immutable public copies. SEO validates links before cache copies them.
        for (original, url) in &public_urls {
            let size = std::fs::metadata(input.root.join("public").join(original.trim_start_matches('/'))).map_err(|_| "public asset changed while planning the SEO artifact inventory")?.len();
            assets.push((url.trim_start_matches('/').into(), size));
        }
        let mut out = post(&mut pages, &assets)?;
        if options.static_export && out.files.iter().any(|(p,_)|p=="_brain/redirect-capabilities.json") {
            return Err("static output cannot represent constrained redirects in _redirects; fix: use automatic output with the server runtime or replace these rules with explicit literal redirects".into());
        }
        if asset_layout.custom() {
            let mut urls = BTreeMap::new();
            for (path, _) in &out.files {
                if let Some(new) = asset_layout.post_key(path) {
                    if path.starts_with("_b/") { immutable.insert(new.clone()); }
                    urls.extend(asset_layout.relocation_urls(path, &new, &pre, out.site.as_deref()));
                }
            }
            for (path, _) in &out.binary {
                if let Some(new) = asset_layout.post_key(path) { urls.extend(asset_layout.relocation_urls(path, &new, &pre, out.site.as_deref())); }
            }
            for page in &mut pages { page.html = cache::rewrite(&page.html, &urls); }
            for (path, source) in &mut out.files {
                if let Some(new) = asset_layout.post_key(path) { *path = new; }
                *source = cache::rewrite(source, &urls);
            }
            for (path, _) in &mut out.binary { if let Some(new) = asset_layout.post_key(path) { *path = new; } }
        }
        for p in &pages {
            files.insert(p.file.clone(), p.html.clone());
        }
        if asset_layout.custom() {
            let mut post_paths = HashSet::new();
            for path in out.files.iter().map(|(path, _)| path).chain(out.binary.iter().map(|(path, _)| path)) {
                if files.contains_key(path) || emitted_assets.contains_key(path) || !post_paths.insert(path.clone()) {
                    return Err(format!("static output asset collision at `{path}`; fix: choose distinct asset folders and page names"));
                }
            }
        }
        files.extend(out.files);
        post_bin.extend(out.binary);
        warnings.extend(out.warnings);
        // without a sitemap file server.mjs serves none, so these routes' sitemap() never runs
        let mut skipped: Vec<String> = pages.iter().filter(|p| routes::is_dynamic(&p.route) && has_sitemap.contains(&p.view)).map(|p| p.route.clone()).collect();
        skipped.sort();
        skipped.dedup();
        if let (false, Some(w)) = (skipped.is_empty(), warnings.iter_mut().find(|w| w.starts_with("no sitemap.xml"))) {
            w.push_str(&format!("; sitemap() of {} is skipped until then", skipped.join(", ")));
        }
        post_csp = out.csp;
        if let (Some(site), Some(manifest)) = (&out.site, files.get_mut("_server/manifest.json")) {
            *manifest = manifest.replacen("{\"v\":1,", &format!("{{\"v\":1,\"site\":{},", prerender_json(site)), 1);
        }
    }
    if let Some(config) = &native_vitals {
        if !files.contains_key("server.mjs") { return Err("Native vitals requires existing Node/SSR output; fix: add an SSR route or disable vitals for static hosting".into()); }
        let url = url_of.get(&Node::Runtime("brain-native-vitals.js".into())).ok_or("Native vitals browser module was not emitted")?;
        let routes = config.routes.iter().map(|route| prerender_json(route)).collect::<Vec<_>>().join(",");
        let bootstrap = format!("<link rel=\"modulepreload\" href=\"{url}\"><script type=\"module\">import{{startNativeVitals}}from {};startNativeVitals({{base:{},routes:[{routes}]}})</script>",prerender_json(url),prerender_json(&pre));
        for page in &mut pages {
            page.html = page.html.replace("<meta name=\"brain-zero-js\" content=\"1\">", "").replace("</head>", &format!("{bootstrap}</head>"));
            files.insert(page.file.clone(),page.html.clone());
        }
    }
    if sentry_enabled {
        if !files.contains_key("server.mjs") { return Err("Sentry v1 requires existing Node/SSR output; fix: add an SSR route or remove sentry for static hosting".into()); }
        sentry::validate_catalog(&sentry_artifacts)?;
        let catalog = sentry::catalog(&sentry_artifacts);
        let browser_catalog = sentry::browser_catalog(&sentry_artifacts);
        let url = url_of.get(&Node::Runtime("brain-sentry.js".into())).ok_or("Sentry browser module was not emitted")?;
        let bootstrap = format!("<link rel=\"modulepreload\" href=\"{url}\"><script type=\"module\">import{{startSentry}}from {};startSentry({{base:{},assets:{browser_catalog}}})</script>",prerender_json(url),prerender_json(&pre));
        for page in &mut pages {
            page.html = page.html.replace("<meta name=\"brain-zero-js\" content=\"1\">", "").replace("</head>", &format!("{bootstrap}</head>"));
            files.insert(page.file.clone(),page.html.clone());
        }
        let manifest = files.get_mut("_server/manifest.json").ok_or("Sentry requires the Node server manifest")?;
        *manifest = manifest.replacen("{\"v\":1,", &format!("{{\"v\":1,\"sentry\":{{\"assets\":{catalog}}},"),1);
        files.insert("_server/sentry.mjs".into(),include_str!("../../../runtime/server/sentry.mjs").into());
        if let Some(server) = files.get_mut("server.mjs") { *server = server.replace("import('./sentry.mjs')","import('./_server/sentry.mjs')"); }
    }
    if let Some(socket) = &options.native_sockets {
        post_csp.extend(cache::native_socket_csp(socket));
        // Install the opt-in BEFORE cache::apply hashes shipped source/configuration.
        // A static app receives private metadata without being converted to Node/SSR.
        let manifest = files.entry("_server/manifest.json".into())
            .or_insert_with(|| "{\"v\":1,\"routes\":[],\"rpc\":{}}\n".into());
        *manifest = manifest.replacen("{\"v\":1,", &format!("{{\"v\":1,\"nativeSockets\":true,\"publicOrigin\":{},", prerender_json(socket.public_origin())), 1);
    }
    if let Some(access) = &options.access {
        let manifest = files.entry("_server/manifest.json".into())
            .or_insert_with(|| "{\"v\":1,\"routes\":[],\"rpc\":{}}\n".into());
        *manifest = manifest.replacen("{\"v\":1,", &format!("{{\"v\":1,\"access\":{access},"), 1);
    }
    if !options.native_routes.is_empty() || !options.trust_proxy.is_empty() {
        let strings = |list: &[String]| list.iter().map(|text| prerender_json(text)).collect::<Vec<_>>().join(",");
        let routes = options.native_routes.iter().map(|(path, headers)| format!("{{\"path\":{},\"headers\":[{}]}}", prerender_json(path), strings(headers))).collect::<Vec<_>>().join(",");
        let manifest = files.entry("_server/manifest.json".into())
            .or_insert_with(|| "{\"v\":1,\"routes\":[],\"rpc\":{}}\n".into());
        *manifest = manifest.replacen("{\"v\":1,", &format!("{{\"v\":1,\"nativeRoutes\":[{routes}],\"trustProxy\":[{}],", strings(&options.trust_proxy)), 1);
    }
    // A packaged Wasm module is an explicit compile feature; never grant general JavaScript eval.
    if emitted_assets.keys().any(|path|path.ends_with(".wasm")) {post_csp.push(("script-src".into(),"'wasm-unsafe-eval'".into()));}
    // Explicit compiled-page feature opt-in: exact Google and Apple SDK sources, never a token-controlled URL.
    if pages.iter().any(|page|cache::google_signin(&page.html)) {post_csp.extend(cache::google_csp());}
    if pages.iter().any(|page|cache::apple_signin(&page.html)) {post_csp.extend(cache::apple_csp());}
    post_csp.extend(cache::captcha_csp(&input.root));
    // #148: root-relative links of every page (the author's and SEO's) go under the base, after SEO checked them
    if !pre.is_empty() {
        for p in pages.iter_mut() {
            p.html = prefix_links(&p.html, &pre);
            files.insert(p.file.clone(), p.html.clone());
        }
    }
    navigation::apply(&mut pages, &mut files, &pre);
    // Format-valid attribution for framework-owned documents. Copied assets retain their original byte identity.
    for (path, source) in &mut files {
        if !asset_layout.compiler_branding {
            // Specialize only the owned runtime source; other generators already omit their own attribution.
            if path=="server.mjs" {
                *source=source.lines().filter(|line|!line.trim_start().starts_with("'x-generated-by':") && !line.starts_with("// BRAINLLM production server")).collect::<Vec<_>>().join("\n").replace(brain_lex::branding::HTML,"").replace(brain_lex::branding::CODE,"");
            }
            continue;
        }
        if path.ends_with(".xml") { *source=brain_lex::branding::xml(source); }
        // an ownership key file (IndexNow `<key>.txt` holds only its own name) must stay byte-exact, or the engine
        // answers 403
        else if path.ends_with(".txt") && ownership_key_file(path, source) {}
        else if path.ends_with(".md") || (path.ends_with(".txt") && !source.contains(brain_lex::branding::HOME)) {
            source.push_str(&format!("\n{}\n",if path.ends_with(".md") || path.ends_with("llms.txt") || path.ends_with("llms-full.txt") {brain_lex::branding::HTML}else{brain_lex::branding::HASH}));
        } else if path.ends_with(".html") && !source.contains(brain_lex::branding::HTML) {
            let position=source.find("</head>").unwrap_or(0); source.insert_str(position,brain_lex::branding::HTML);
        } else if private::is_private(path) && ledger::javascript(path) { *source=brain_lex::branding::code(source); }
    }

    // an empty chunk nobody references (its only importers lost the import to tree-shaking) is not written (QA #292)
    let empty: Vec<String> = files.iter().filter(|(k, v)| immutable.contains(*k) && k.ends_with(&format!(".{}", ext.js())) && v.trim().is_empty()).map(|(k, _)| k.clone()).collect();
    for k in empty {
        let name = k.rsplit('/').next().unwrap_or(&k);
        if !files.iter().any(|(o, v)| *o != k && v.contains(name)) {
            files.remove(&k);
            immutable.remove(&k);
        }
    }
    report("cache/SW", 0, 1);
    // 4b. Caching (§35): public/ hashing, headers, service worker and its registration
    let refs: Vec<cache::PageRef> = pages.iter().map(|p| cache::PageRef { route: &p.route, file: &p.file }).collect();
    if asset_layout.custom() {
        for (original, url) in &public_urls {
            let path = url.trim_start_matches('/');
            if files.contains_key(path) || post_bin.contains_key(path) || emitted_assets.contains_key(path) || immutable.contains(original.trim_start_matches('/')) {
                return Err(format!("static output asset collision at `{path}`; fix: choose distinct generated folders and public file names"));
            }
        }
    }
    if asset_layout.github_pages {
        if !files.contains_key("index.html") {return Err("GitHub Pages requires index.html at the artifact root; fix: add views/index.brain".into())}
        // Host control files stay at the artifact root, even for /repository/ hosting.
        files.insert(".nojekyll".into(),String::new());
        if !files.contains_key("404.html") && !input.root.join("public/404.html").is_file() {
            files.insert("404.html".into(),format!("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"robots\" content=\"noindex\"><title>Page not found</title></head><body><main><h1>Page not found</h1><a href=\"{base}\">Home</a></main></body></html>"));
            if asset_layout.compiler_branding && let Some(html)=files.get_mut("404.html") {let at=html.find("</head>").unwrap_or(0);html.insert_str(at,brain_lex::branding::HTML);}
        }
    }
    let mut public_bin: BTreeMap<String, Vec<u8>> = post_bin;
    public_bin.extend(emitted_assets);
    // URL parsing normalizes dot segments; raw constrained routes must refuse such aliases before parsing.
    // This is explicit opt-in metadata and participates in the build signature; legacy apps retain their dispatch.
    if constrained_redirects || route_params.values().any(|params| !params.is_empty()) {
        if let Some(manifest) = files.get_mut("_server/manifest.json") {
            *manifest = manifest.replacen("{\"v\":1,", "{\"v\":1,\"rawRouting\":true,", 1);
        }
    }
    // Generic error messages are public output content and must participate in the build signature.
    if let Some(manifest) = files.get_mut("_server/manifest.json") {
        *manifest = manifest.replacen("{\"v\":1,", &format!("{{\"v\":1,\"errorFallback\":{},", error_fallback::metadata(&input.root)), 1);
    }
    // measuring skips it: the signature changes on every edit and would show as noise in every page's bytes
    let applied = if measure { cache::Applied { warnings: vec![], build_hash: String::new(), csp: (0, 0) } } else { cache::apply_with_layout(&input.root, &cache::CacheCfg { base: base.clone(), ext: (if ext == Ext::Brain { "brain" } else { "web" }).into(), ..input.cache.clone() }, &refs, &post_csp, &mut files, &mut public_bin, &asset_layout, &immutable) };
    if files.contains_key("_brain/redirect-capabilities.json") {
        for path in ["_redirects","_brain/nginx.conf","_brain/Caddyfile","_brain/redirects.nginx","_brain/redirects.caddy"] {files.remove(path);}
    }

    // the host configs (`_headers`, nginx.conf, Caddyfile) send the policy on every page: never publish one that HTTP/2
    // clients drop (without host files the app's own server config decides)
    if asset_layout.host_files && let Some(error) = cache::csp_too_large(applied.csp.0, applied.csp.1) {
        return Err(error);
    }
    warnings.extend(applied.warnings);
    let signature = applied.build_hash.clone();
    if sentry_enabled && !measure { sentry::write_private(&input.root,&signature,&sentry_artifacts)?; }
    // server.mjs answers /_health and X-Brain-Build with it (written after the signature: see cache::apply)
    if let Some(mut m) = files.remove("_server/manifest.json") {
        // `csp`: the site policy without inline hashes; server.mjs adds its per-response nonce to script-src (RUNTIME)
        let policy = prerender_json(&cache::app_csp(&input.root, &[], &post_csp));
        // `base` (#148): server.mjs strips it before routing; routes stay as the app writes them
        m = m.replacen("{\"v\":1,", &format!("{{\"v\":1,\"compilerBranding\":{},\"build\":\"{signature}\",\"base\":{},\"csp\":{policy},",asset_layout.compiler_branding, prerender_json(&base)), 1);
        // `server` (§11.1): brain.json body/time/rate limits; an invalid value keeps the defaults (brain check: B0707)
        let limits = read_server_limits(&input.root).unwrap_or_else(|e| { warnings.push(e); ServerLimits::default() });
        let mut server_settings = limits.to_json();
        if let Some(warmup) = &data_warmup {
            server_settings.pop();
            server_settings.push_str(&format!(",\"warmup\":{}}}",warmup.to_json()));
        }
        m = m.replacen("{\"v\":1,", &format!("{{\"v\":1,\"server\":{},", server_settings), 1);
        // redirects.json for server.mjs (#219): the table brain-seo builds (`redirects::server_json`), in the manifest
        if let Some(r) = files.remove("_server/redirects.json") {
            m = m.replacen("{\"v\":1,", &format!("{{\"v\":1,\"redirects\":{},", r.trim()), 1);
        }
        // each route's preloads, from its final template (with the integrity the SRI pass added); the search resumes
        // after each replacement (the JSON put there holds no marker), so a manifest with a route per page is read once
        let marker = format!("\"{LINKS}");
        let mut from = 0;
        while let Some(i) = m[from..].find(&marker).map(|i| from + i) {
            let end = m[i + 1..].find('"').map_or(m.len(), |e| i + 1 + e + 1);
            let page = m[i + 1 + LINKS.len()..end - 1].to_string();
            let list = files.get(&page).map(|h| cache::early_link_list(h, &pre)).unwrap_or_default();
            let json = format!("[{}]", list.iter().map(|l| prerender_json(l)).collect::<Vec<_>>().join(","));
            m.replace_range(i..end, &json);
            from = i + json.len();
        }
        if let Some(warmup) = &data_warmup {
            let site = warmup.validate_manifest(&m, input.site.as_deref())?;
            if brain_mcp::Json::parse(&m).ok().and_then(|m|m.get("site").and_then(brain_mcp::Json::as_str).map(str::to_owned)).is_none() {
                m = m.replacen("{\"v\":1,", &format!("{{\"v\":1,\"site\":{},",prerender_json(&site)),1);
            }
        }
        files.insert("_server/manifest.json".into(), m);
    }
    if data_warmup.is_some() && !files.contains_key("server.mjs") { return Err("Startup data warmup requires public cached SSR routes; fix: omit server.warmup from a static app".into()); }
    // a static build has no server to read it
    files.remove("_server/redirects.json");
    for p in pages.iter_mut() {
        if let Some(h) = files.get(&p.file) {
            p.html = h.clone();
        }
    }
    if !asset_layout.host_files {
        // These optional deployment hints are never browser resources. Keep every authored public resource.
        for path in ["_headers", "_redirects", "_brain/nginx.conf", "_brain/Caddyfile"] { files.remove(path); }
    }
    // 5. Report and precompression (.gz and .br next to static text files, §26).
    // gzip with optimal parsing is the slowest pass: cached by content and codec, and spread over threads
    // host config files are read by the host, never downloaded: no .gz for them
    // text files, plus the binary copies whose format compresses (SVG, JSON, XML, icons…: QA #21 F7)
    let compressible = |p: &str| p.rsplit_once('.').is_some_and(|(_, e)| matches!(e, "svg" | "json" | "txt" | "xml" | "webmanifest" | "ico" | "map" | "wasm" | "csv" | "md" | "css"));
    let entries: Vec<(&String, &[u8])> = files
        .iter()
        .filter(|(p, _)| asset_layout.precompressed && !private::is_private(p))
        .map(|(p, c)| (p, c.as_bytes()))
        .chain(public_bin.iter().filter(|(p, b)| asset_layout.precompressed && compressible(p) && b.len() > 256 && !p.ends_with(".gz")).map(|(p, b)| (p, b.as_slice())))
        .collect();
    type Codecs = (&'static str, fn(&[u8]) -> Vec<u8>, &'static str, u32, &'static str, i32);
    const FAST: Codecs = ("gz-lazy-c128", gzip::gzip_fast, "br-9.1.1-q5-w22", 5, "zst-0.14-l3", 3);
    const SMALLEST: Codecs = ("gz", gzip_smallest, "br-9.1.1-q11-w22", 11, "zst-0.14-l19", 19);
    // Above LARGE_COMPRESS bytes (llms-full.txt, a big search index or sitemap) every profile uses the fast codecs: the
    // smallest ones took minutes on one 12 MB file for a few percent, and such files are fetched rarely, by crawlers.
    let codecs_for = |len: usize| if asset_layout.fast_compression || len > LARGE_COMPRESS { FAST } else { SMALLEST };
    // Largest first, so a big file does not start last and keep one thread busy after the rest finished.
    let mut entries = entries;
    entries.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(b.0)));
    let results: std::sync::Mutex<BTreeMap<String, Vec<u8>>> = Default::default();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let compressed = std::sync::atomic::AtomicUsize::new(0);
    report("compress", 0, entries.len());
    let workers = compress_workers(entries.len());
    let root = input.root.clone(); // `input` holds the (non-Sync) compile closure: share only the root
    let metrics = brain_metrics::current();
    std::thread::scope(|sc| {
        for _ in 0..workers {
            sc.spawn(|| { let _observed = metrics.as_ref().map(brain_metrics::worker); loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some((p, c)) = entries.get(i) else { break };
                brain_metrics::count(brain_metrics::Counter::Compressions, 1);
                let (gzip_key, gzip_of, brotli_key, brotli_quality, zstd_key, zstd_level) = codecs_for(c.len());
                let z = cached_codec(&root, gzip_key, c, || Ok(gzip_of(c))).unwrap_or_else(|_| gzip_of(c));
                let br = cached_codec(&root, brotli_key, c, || if brotli_quality == 11 { brotli::compress(c) } else { brotli::compress_with_quality(c, brotli_quality) });
                // zstd (Chrome 123+, Firefox 126+): kept only when it beats Brotli, because every client that accepts
                // zstd also accepts br and servers (Caddy's `precompressed zstd br gzip` included) pick it first
                let zst = cached_codec(&root, zstd_key, c, || zstd::bulk::compress(c, zstd_level).map_err(|e| format!("zstd: {e}")));
                let mut r = results.lock().unwrap();
                let br_len = br.as_ref().map_or(c.len(), |b| b.len().min(c.len()));
                if let Ok(br) = br { if br.len() < c.len() { r.insert(format!("{p}.br"), br); } }
                if let Ok(zst) = zst { if zst.len() < br_len { r.insert(format!("{p}.zst"), zst); } }
                // a .gz that is not smaller is never served (`gzip_static` would pick it anyway)
                if z.len() < c.len() {
                    r.insert(format!("{p}.gz"), z);
                }
                if let Some(f) = progress {
                    f("compress", compressed.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1, entries.len());
                }
            }});
        }
    });
    let mut binary = results.into_inner().unwrap();
    binary.extend(public_bin);
    let raw_of: HashMap<String, usize> = url_of.iter().map(|(n, u)| (key_of(u), modules[n].js.len())).collect();
    let sources: HashMap<String, String> = url_of.iter().map(|(node,url)| (key_of(url), match node {Node::File(path)=>path.clone(),Node::Runtime(path)=>format!("runtime/{path}"),Node::Worker(path)=>path.clone()})).collect();
    // `staticOutput.compression: 'fast'` changes how long a build takes, never whether budget.viewKB passes: a page the
    // fast gzip puts over the budget is measured, and served, with the default smallest gzip (the codec and cache of a
    // `small` build) together with its JS and CSS, and the report is measured again. Only those pages pay for it.
    let view_budget = if asset_layout.fast_compression { view_budget_bytes(&root) } else { None };
    let mut smallest_pages: HashSet<String> = HashSet::new();
    let mut page_sizes: HashMap<String, (usize, usize)> = HashMap::new();
    // A round after the first measures again only the pages whose page or code was recompressed: measuring every
    // page twice doubled the phase on a 3,900-file site where one page crossed the budget (26 s → 53 s warm).
    let measured: Vec<&Page> = pages.iter().filter(|p| !p.route.starts_with('!')).collect();
    let mut rows: Vec<Option<(ReportRow, ledger::PageLedger, HashSet<String>)>> = (0..measured.len()).map(|_| None).collect();
    let mut todo: Vec<usize> = (0..measured.len()).collect();
    loop {
        let mut over: Vec<(String, Vec<String>)> = Vec::new();
        for &i in &todo {
            let p = measured[i];
            // A page that only shares recompressed code keeps its asset graph and its HTML sizes: re-read the sizes of
            // its code instead of walking the graph again (every page shares the app bundle, so a full walk re-measured
            // all 3,894 pages of a site: 26 s → 43 s warm). It was under the budget and its code only got smaller.
            if let Some((row, entry, seen)) = rows[i].as_mut()
                && !smallest_pages.contains(&p.file)
                && page_sizes.contains_key(&p.file)
            {
                ledger::refresh(entry, &files, &binary);
                let (mut js_gz, mut css_gz) = (0, 0);
                for f in seen.iter().filter(|f| f.as_str() != "sw.js") {
                    let Some(c) = ledger::emitted_text(f, &files, &binary) else { continue };
                    let z = transfer_size(c.as_bytes(), binary.get(&format!("{f}.gz")).map(Vec::as_slice));
                    if f.ends_with(".css") || f.ends_with(".cssbrain") { css_gz += z } else if ledger::javascript(f) { js_gz += z }
                }
                (row.js_gz, row.css_gz) = (js_gz, css_gz);
                row.heaviest = heaviest_assets(seen, &files, &binary, &sources);
                continue;
            }
            let (mut js_raw, mut js_min, mut js_gz, mut css, mut css_gz) = (0, 0, 0, 0, 0);
            let mut seen = HashSet::new();
            // Conservative route graph: count each emitted JS/CSS asset once, including lazy chunks.
            // Images/fonts are separate payloads, not view code. Incompressible files transfer raw bytes.
            let mut queue = ledger::html_asset_refs(&p.html, &base);
            queue.extend(ledger::initial_refs(&navigation::without_plan(&p.html), &p.file, &base)?);
            while let Some(f) = queue.pop() {
                if !seen.insert(f.clone()) { continue; }
                // Service workers have an independent lifecycle and an explicit ledger bucket, outside the view budget.
                if f == "sw.js" { continue; }
                let Some(c) = ledger::emitted_text(&f, &files, &binary) else { continue };
                let z = transfer_size(c.as_bytes(), binary.get(&format!("{f}.gz")).map(Vec::as_slice));
                if f.ends_with(".css") || f.ends_with(".cssbrain") {
                    css += c.len();
                    css_gz += z;
                } else if ledger::javascript(&f) {
                    js_min += c.len();
                    js_gz += z;
                    js_raw += raw_of.get(&f).copied().unwrap_or(c.len());
                    for (_, _, spec) in specifiers(c)? {
                        if let Some(path) = ledger::asset_key(&spec, &f, &base) { queue.push(path); }
                    }
                }
            }
            let entry = ledger::page(&p.route,&p.file,&p.html,&base,&files,&binary,&sources)?;
            let smallest = smallest_pages.contains(&p.file);
            let (page_key, page_codec): (&str, fn(&[u8]) -> Vec<u8>) = if smallest { ("gz", gzip_smallest) } else { let c = codecs_for(p.html.len()); (c.0, c.1) };
            let known = page_sizes.get(&p.file).copied();
            let (html_gz, html_shared) = match known {
                Some(sizes) => sizes,
                None => {
                    // A page rendered per request (`_server/pages`) has no `.gz` beside it: the server compresses the
                    // response, so it is measured compressed like a prerendered page instead of raw.
                    let page_gz: Option<Vec<u8>> = binary.get(&format!("{}.gz", p.file)).cloned().or_else(|| {
                        p.file.starts_with("_server/").then(|| cached_codec(&root, page_key, p.html.as_bytes(), || Ok(page_codec(p.html.as_bytes()))).unwrap_or_else(|_| page_codec(p.html.as_bytes())))
                    });
                    // the page without its shared parts goes through the same codec and cache as the page's own .gz
                    let shared = shared_html_size(&p.html, page_gz.as_deref(), |rest| cached_codec(&root, page_key, rest, || Ok(page_codec(rest))).unwrap_or_else(|_| page_codec(rest)));
                    let sizes = (transfer_size(p.html.as_bytes(), page_gz.as_deref()), shared);
                    page_sizes.insert(p.file.clone(), sizes);
                    sizes
                }
            };
            if let Some(limit) = view_budget
                && !smallest
                && (js_gz + css_gz + html_gz.saturating_sub(html_shared)) as f64 > limit
            {
                let code: Vec<String> = seen.iter().filter(|f| f.as_str() != "sw.js" && (f.ends_with(".css") || f.ends_with(".cssbrain") || ledger::javascript(f.as_str()))).cloned().collect();
                over.push((p.file.clone(), code));
            }
            let heaviest = heaviest_assets(&seen, &files, &binary, &sources);
            rows[i] = Some((ReportRow { route: p.route.clone(), js_raw, js_min, js_gz, css, css_gz, html: p.html.len(), html_gz, html_shared, heaviest }, entry, seen));
        }
        if over.is_empty() {
            break;
        }
        let mut changed: HashSet<String> = HashSet::new();
        for (file, code) in over {
            changed.insert(file.clone());
            changed.extend(code.iter().cloned());
            let mut smaller: Vec<(String, Vec<u8>)> = Vec::new();
            for path in std::iter::once(&file).chain(code.iter()) {
                let key = format!("{path}.gz");
                if !binary.contains_key(&key) {
                    continue;
                }
                let text = if *path == file { pages.iter().find(|p| p.file == file).map(|p| p.html.as_str()) } else { ledger::emitted_text(path, &files, &binary) };
                let Some(text) = text.map(str::as_bytes) else { continue };
                let z = cached_codec(&root, "gz", text, || Ok(gzip_smallest(text))).unwrap_or_else(|_| gzip_smallest(text));
                if z.len() < text.len() {
                    smaller.push((key, z));
                }
            }
            binary.extend(smaller);
            page_sizes.remove(&file);
            smallest_pages.insert(file);
        }
        todo = (0..measured.len())
            .filter(|&i| changed.contains(&measured[i].file) || rows[i].as_ref().is_some_and(|(_, _, seen)| seen.iter().any(|f| changed.contains(f))))
            .collect();
    }
    let (mut ledger, mut report) = (Vec::new(), Vec::new());
    for (row, entry, _) in rows.into_iter().flatten() {
        report.push(row);
        ledger.push(entry);
    }
    let mut portable_names = HashSet::new();
    for path in files.keys().chain(binary.keys()) {
        validate_output_path(path)?;
        if options.static_export && !portable_names.insert(path.to_lowercase()) {
            return Err(format!("static output has a case-insensitive destination collision at `{path}`; fix: use distinct portable page and asset names"));
        }
        let mut ancestor = path.as_str();
        while let Some((parent, _)) = ancestor.rsplit_once('/') {
            if files.contains_key(parent) || binary.contains_key(parent) {
                return Err(format!("build output file/directory collision at `{parent}`; fix: rename the conflicting page or asset"));
            }
            ancestor = parent;
        }
    }
    if options.static_export {
        if let Some(path) = files.keys().chain(binary.keys()).find(|p| p.as_str() == "server.mjs" || p.starts_with("_server/")) {
            return Err(format!("static output unexpectedly contains private server artifact `{path}`; fix: remove server dependencies and rebuild"));
        }
    }
    optimizations.sort_by(|a,b|(&a.source,a.stage).cmp(&(&b.source,b.stage)));
    Ok(Output { files, binary, pages, warnings, report, signature, ledger, optimizations, build_cache:build_cache::stats().since(cache_before) })
}

pub use brain_lex::url_path::decode_relative as url_output_path;

fn static_page_path(route: &str, ext: Ext) -> Result<String, String> {
    match route {
        "/" => Ok(format!("index.{}", ext.html())),
        "*" => Ok(format!("404.{}", ext.html())),
        _ => Ok(format!("{}/index.{}", url_output_path(route.trim_matches('/'))?, ext.html())),
    }
}

/// Every published key is relative to dist/ on Unix and Windows, including post-step files.
pub fn validate_output_path(path: &str) -> Result<(), String> {
    if path.is_empty() || path.contains(['\\', '\0']) || path.split('/').any(|p| p.is_empty() || p == "." || p == "..") || path.split('/').next().is_some_and(|p| p.contains(':')) {
        return Err(format!("unsafe build output path `{path}`; fix: use relative paths without empty, dot or parent segments"));
    }
    Ok(())
}

/// Match production serving: precompressed bytes exist only when smaller than raw output.
fn transfer_size(raw: &[u8], gzip: Option<&[u8]>) -> usize {
    gzip.map_or(raw.len(), |compressed| compressed.len().min(raw.len()))
}

/// The default precompression: optimal parsing, up to 15 passes (smallest output, slowest).
fn gzip_smallest(data: &[u8]) -> Vec<u8> {
    gzip::gzip(data, 15)
}

/// `budget.viewKB` in bytes when brain.json declares a usable one; brain-cli reports an invalid one.
fn view_budget_bytes(root: &Path) -> Option<f64> {
    let src = std::fs::read_to_string(root.join("brain.json")).ok()?;
    let json = brain_mcp::Json::parse(&src).ok()?;
    match json.get("budget")?.get("viewKB")? {
        brain_mcp::Json::Num(n) if n.is_finite() && *n >= 0.0 => Some(n * 1024.0),
        _ => None,
    }
}

/// The bytes of a page a view does not answer for: the framework's optional credit line and the tokens every route
/// shares, whether the sheet travels in the head or as its own file. `budget.viewKB` does not charge them to the view.
/// `compress` must be the codec that made `gzip`: the difference of two sizes from different codecs is noise.
fn shared_html_size(html: &str, gzip: Option<&[u8]>, compress: impl Fn(&[u8]) -> Vec<u8>) -> usize {
    let mut rest = html.to_string();
    if let Some((a, b)) = rest.find("<p data-brain-credit").and_then(|a| Some((a, a + rest[a..].find("</p>")? + 4))) {
        rest.replace_range(a..b, "");
    }
    // found by its layer: asset URLs inside the sheet are rewritten after it enters the page
    if let Some((a, b)) = rest.find("<style>@layer tokens{").and_then(|a| Some((a, a + rest[a..].find("</style>")? + 8))) {
        rest.replace_range(a..b, "");
    }
    if rest.len() == html.len() {
        return 0;
    }
    let whole = transfer_size(html.as_bytes(), gzip);
    whole.saturating_sub(transfer_size(rest.as_bytes(), gzip.map(|_| compress(rest.as_bytes())).as_deref()))
}

#[test]
fn shared_page_bytes_are_the_credit_and_the_tokens_sheet() {
    let tokens = "<style>@layer tokens{@font-face{src:url(\"/_b/a.woff2\")}}</style>";
    let credit = "<p data-brain-credit>By</p>";
    let page = format!("<head>{tokens}</head><body><main>view</main>{credit}</body>");
    assert_eq!(shared_html_size(&page, None, gzip::gzip_fast), tokens.len() + credit.len());
    assert_eq!(shared_html_size("<head><style>a{}</style></head><body></body>", None, gzip::gzip_fast), 0);
    // with a .gz, both sizes come from the same codec, so the shared part is what it adds compressed
    let big = format!("<head>{tokens}</head><body><main>{}</main>{credit}</body>", "lesson ".repeat(100));
    let rest = format!("<head></head><body><main>{}</main></body>", "lesson ".repeat(100));
    let gz = gzip::gzip_fast(big.as_bytes());
    let shared = shared_html_size(&big, Some(&gz), gzip::gzip_fast);
    assert_eq!(shared, gz.len().min(big.len()) - gzip::gzip_fast(rest.as_bytes()).len().min(rest.len()));
    assert!(shared > 0, "{shared}");
}

#[test]
fn transfer_size_counts_uncompressed_payload_instead_of_zero() {
    assert_eq!(transfer_size(b"abcd", None), 4);
    assert_eq!(transfer_size(b"abcd", Some(b"ab")), 2);
    assert_eq!(transfer_size(b"abcd", Some(b"larger header")), 4);
}

/// `Comp.h = "abcd"` of a compiled (possibly minified) view chunk.
fn view_hash(js: &str) -> Option<String> {
    let i = js.rfind(".h=\"").or_else(|| js.rfind(".h = \""))?;
    let rest = &js[i..];
    let a = rest.find('"')? + 1;
    let b = rest[a..].find('"')? + a;
    Some(rest[a..b].to_string())
}

/// Inserts `<script type="b/state">{"c":url,"p":{}}</script>` right after the element with `data-b="hash"`.
fn island(html: &str, hash: &str, url: &str) -> Option<String> {
    let attr = format!("data-b=\"{hash}\"");
    let at = html.find(&attr)?;
    let open = html[..at].rfind('<')?;
    let end = element_end(html, open)?;
    Some(format!("{}<script type=\"b/state\">{{\"c\":\"{url}\",\"p\":{{}}}}</script>{}", &html[..end], &html[end..]))
}

/// Byte index just past the element that opens at `open` (well-formed HTML from the prerender serializer).
fn element_end(html: &str, open: usize) -> Option<usize> {
    const VOID: &[&str] = &["area", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"];
    let b = html.as_bytes();
    let mut i = open;
    let mut depth = 0i32;
    while i < b.len() {
        if b[i] != b'<' {
            i += 1;
            continue;
        }
        if html[i..].starts_with("<!--") {
            i = html[i..].find("-->").map(|e| i + e + 3)?;
            continue;
        }
        let close = html[i..].find('>').map(|e| i + e)?;
        let tag = &html[i + 1..close];
        if let Some(name) = tag.strip_prefix('/') {
            let _ = name;
            depth -= 1;
            if depth == 0 {
                return Some(close + 1);
            }
        } else {
            let name: String = tag.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>().to_ascii_lowercase();
            if !VOID.contains(&name.as_str()) && !tag.ends_with('/') {
                depth += 1;
            } else if depth == 0 {
                return Some(close + 1);
            }
        }
        i = close + 1;
    }
    None
}

/// Removes the first `<tag>…</tag>` block that belongs to BrainScript and returns (rest, body). A `<script src=…>`
/// (third-party script with SRI in app.brain's head, B0123) is markup, not the app's script: it is skipped and kept.
/// Does `src` load a module matching `is_it` with a dynamic `import("…")`?
fn dynamic_import_of(src: &str, is_it: &dyn Fn(&str) -> bool) -> bool {
    let Ok(t) = brain_min::lex::lex(src) else { return true };
    t.windows(3).any(|w| w[0].ident("import") && w[1].punct("(") && w[2].kind == brain_min::lex::Kind::Str && is_it(&w[2].text[1..w[2].text.len() - 1]))
}

/// Indentation in front of a tag is never rendered and is sent on every page. Lines stay, so inline spacing is the same;
/// a shell with whitespace-sensitive or inline-script content is left as written.
fn unindent_shell(shell: &str) -> String {
    if ["<pre", "<textarea", "<script"].iter().any(|t| shell.contains(t)) {
        return shell.to_string();
    }
    shell.lines().map(|l| if l.trim_start().starts_with('<') { l.trim_start() } else { l }).collect::<Vec<_>>().join("\n")
}

/// The views the framework answers with an error status: `_error.brain` in any folder and `views/403|404|410|5xx.brain`.
/// Gives the status and the title the page shows when the view names none.
pub fn reserved_view(view: &str) -> Option<(u16, &'static str)> {
    if view.ends_with("/_error.brain") {
        return Some((500, "Something went wrong"));
    }
    let code: u16 = view.strip_prefix("views/")?.strip_suffix(".brain")?.parse().ok()?;
    match code {
        403 => Some((403, "Access denied")),
        404 => Some((404, "Page not found")),
        410 => Some((410, "Page removed")),
        500..=599 => Some((code, "Something went wrong")),
        _ => None,
    }
}

/// app.brain's `<meta seo …>` holds site defaults (read through `seo_of`); it is not markup of the page.
pub fn strip_meta_seo(src: &str) -> String {
    let mut out = src.to_string();
    // `<meta http …>` is the app's HTTP policy (compiled into app.brain's module), never markup either
    while let Some(i) = out.find("<meta seo").or_else(|| out.find("<meta http ").or_else(|| out.find("<meta http>"))) {
        // only removes the tag from the shell markup: its values come from brain-check's view_info (`seo_of`)
        let Some(end) = tag_end(&out, i) else { break };
        let end = if out[end..].starts_with('\n') { end + 1 } else { end };
        out.replace_range(i..end, "");
    }
    out
}

/// Placeholder for a route's preload list in the server manifest until the SRI pass has run.
const LINKS: &str = "\u{1}links:";

/// Collection readers may carry compiler execution checkpoints; other imports and request reads stay server-only (#273).
fn content_only_load(server_js: &str) -> bool {
    let Ok(specs) = specifiers(server_js) else { return false };
    if !specs.iter().any(|(_, _, s)| s == "brain:content")
        || specs.iter().any(|(_, _, s)| s != "brain:content" && s != "/@brain/brain-budget.js") {
        return false;
    }
    !["ctx.request", "ctx.req", "ctx.cookies", "ctx.session", "ctx.user", "ctx.query", "ctx.url", "ctx.headers", "ctx.ip", "ctx.env", "ctx.params"]
        .iter()
        .any(|k| server_js.contains(k))
}

/// A root `<key>.txt` whose whole content is `<key>`: the verification file of IndexNow and similar ownership checks.
fn ownership_key_file(path: &str, source: &str) -> bool {
    let name = path.strip_suffix(".txt").unwrap_or(path);
    !name.contains('/') && !name.is_empty() && source.trim() == name
}

/// `<meta NAME="value">` of a view source (`<meta cache="60">`, #235).
fn meta_attr(src: &str, name: &str) -> Option<String> {
    let mut from = 0;
    while let Some(i) = src[from..].find("<meta ").map(|i| from + i) {
        let end = tag_end(src, i).unwrap_or(src.len());
        if let Some(v) = cache::attr(&src[i..end.saturating_sub(1)], name) {
            return Some(v);
        }
        from = end;
    }
    None
}

/// The view's `<meta seo …>` has no expressions, so the head can go out before `load()` finishes (#232).
fn static_seo(src: &str) -> bool {
    match src.find("<meta seo") {
        Some(i) => !src[i..tag_end(src, i).unwrap_or(src.len())].contains('{'),
        None => true,
    }
}

/// Placeholder for the mount props in page scripts, filled once the prerender returns them.
const PROPS: &str = "__BRAIN_PROPS__";

/// `/blog/:slug` + {slug: "a b"} → `/blog/a%20b`; None when a param is missing.
fn concrete_route(route: &str, params: &[(String, String)]) -> Option<String> {
    let enc = |v: &str| {
        v.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect::<String>()
    };
    let segs: Option<Vec<String>> = route
        .split('/')
        .map(|s| match (s.strip_prefix(':'), s.strip_prefix('*').filter(|k| !k.is_empty())) {
            (Some(k), _) => params.iter().find(|(a, _)| a == k).filter(|(_, v)| !v.is_empty() && v != "." && v != "..").map(|(_, v)| enc(v)),
            // a catch-all value keeps its `/` separators (each part encoded on its own)
            (_, Some(k)) => params.iter().find(|(a, _)| a == k).filter(|(_, v)| !v.is_empty() && v.split('/').all(|s| !s.is_empty() && s != "." && s != "..")).map(|(_, v)| v.split('/').map(enc).collect::<Vec<_>>().join("/")),
            _ => Some(s.to_string()),
        })
        .collect();
    segs.map(|s| s.join("/"))
}

fn params_json(params: &[(String, String)]) -> String {
    let esc = |s: &str| prerender_json(s);
    format!("{{{}}}", params.iter().map(|(k, v)| format!("{}:{}", esc(k), esc(v))).collect::<Vec<_>>().join(","))
}

fn prerender_json(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Cache format for a rendered page: fields separated by NUL (none of them can contain one).
fn encode_rendered(r: &prerender::Rendered) -> Vec<u8> {
    let seo: Vec<String> = r.seo.iter().map(|(k, v)| format!("{k}\u{1f}{v}")).collect();
    [r.html.as_str(), &seo.join("\u{1e}"), &r.head, &r.props, if r.fetched { "1" } else { "" }, &r.failed.join("\u{1e}"), &r.probe.join("\u{1e}")].join("\0").into_bytes()
}

fn decode_rendered(b: &[u8]) -> Option<prerender::Rendered> {
    let s = String::from_utf8_lossy(b);
    let f: Vec<&str> = s.split('\0').collect();
    if f.len() != 7 {
        return None;
    }
    let seo = f[1].split('\u{1e}').filter(|x| !x.is_empty()).filter_map(|kv| kv.split_once('\u{1f}').map(|(k, v)| (k.to_string(), v.to_string()))).collect();
    Some(prerender::Rendered { html: f[0].into(), seo, head: f[2].into(), props: f[3].into(), fetched: f[4] == "1", failed: f[5].split('\u{1e}').filter(|x| !x.is_empty()).map(String::from).collect(), probe: f[6].split('\u{1e}').filter(|x| !x.is_empty()).map(String::from).collect() })
}

/// Interns only adjacent rules/groups in an identical generated CSS context.
/// Nonadjacent or differently scoped rules are preserved because cascade equivalence is unproven.
pub fn dedupe_scopes(css: &str) -> String {
    cssdedup::dedupe(css).0
}

/// Index just after the `>` that closes the start tag at `start`, skipping `>` inside quoted values and inside
/// `{…}` expressions (with their own strings and template literals): `title={a > b}`, `jsonld={{ "k": ">" }}`.
pub fn tag_end(src: &str, start: usize) -> Option<usize> {
    let b = src.as_bytes();
    let mut i = start + 1;
    let mut depth = 0usize; // `{` nesting
    while i < b.len() {
        match b[i] {
            q @ (b'"' | b'\'' | b'`') if depth > 0 || q != b'`' => {
                i += 1;
                while i < b.len() && b[i] != q {
                    if b[i] == b'\\' && depth > 0 {
                        i += 1;
                    }
                    i += 1;
                }
            }
            b'{' => depth += 1,
            b'}' => depth = depth.saturating_sub(1),
            b'>' if depth == 0 => return Some(i + 1),
            _ => {}
        }
        i += 1;
    }
    None
}

fn take_block(src: &str, tag: &str) -> (String, String) {
    let (open, close) = (format!("<{tag}"), format!("</{tag}>"));
    let mut from = 0;
    while let Some(a) = src[from..].find(&open).map(|a| from + a) {
        let after = src[a + open.len()..].chars().next();
        let Some(gt) = tag_end(src, a).map(|i| i - 1) else { break };
        let Some(b) = src[gt..].find(&close).map(|b| gt + b) else { break };
        let is_tag = matches!(after, Some(c) if c == '>' || c == '/' || c.is_whitespace());
        let external = src[a..gt].contains(" src=");
        if is_tag && !external {
            return (format!("{}{}", &src[..a], &src[b + close.len()..]), src[gt + 1..b].to_string());
        }
        from = b + close.len();
    }
    (src.to_string(), String::new())
}

/// Conservative CSS minifier: drops comments and collapses whitespace outside strings; keeps one space where a
/// token boundary needs it (`a b`, `1px solid`, `and (`), removes it around `{}:;,>` and before `!important`.
pub fn minify_css(css: &str) -> String {
    css_values::preserve(css, |masked| shorten_css(&minify_css_ws(masked)))
}

/// Shortest forms after whitespace minification: `#aabbcc` → `#abc`, `0.5` → `.5`, and `0px`/`0em`… → `0` outside
/// parentheses (inside `calc()` a unitless 0 is invalid). Strings are left untouched.
fn shorten_css(css: &str) -> String {
    css_values::shorten(css)
}

fn minify_css_ws(css: &str) -> String {
    let b: Vec<char> = css.chars().collect();
    let mut out = String::with_capacity(css.len());
    let mut i = 0;
    let mut pending_space = false;
    // inside (...) — calc(), min(), max(), clamp(), media features — `+`, `-`, `>` and `~` are operators that
    // need their surrounding spaces (`calc(a+b)` is invalid CSS), so only `,` `:` `(` `)` drop them there
    let mut depth = 0u32;
    while i < b.len() {
        let c = b[i];
        if c == '/' && b.get(i + 1) == Some(&'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            pending_space = true;
            continue;
        }
        if c == '"' || c == '\'' {
            if pending_space && needs_space(out.chars().last(), c) {
                out.push(' ');
            }
            pending_space = false;
            out.push(c);
            i += 1;
            while i < b.len() && b[i] != c {
                if b[i] == '\\' && i + 1 < b.len() {
                    out.push(b[i]);
                    i += 1;
                }
                out.push(b[i]);
                i += 1;
            }
            if i < b.len() {
                out.push(c);
            }
            i += 1;
            continue;
        }
        if c.is_whitespace() {
            pending_space = true;
            i += 1;
            continue;
        }
        if pending_space && (if depth > 0 { needs_space_in_parens(out.chars().last(), c) } else { needs_space(out.chars().last(), c) }) {
            out.push(' ');
        }
        pending_space = false;
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth = depth.saturating_sub(1);
        }
        if c == ';' && b[i + 1..].iter().find(|x| !x.is_whitespace()) == Some(&'}') {
            i += 1; // last `;` before `}`
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn needs_space_in_parens(prev: Option<char>, next: char) -> bool {
    match prev {
        None => false,
        Some(p) => !matches!(p, '(' | ',' | ':') && !matches!(next, ')' | ',' | ':'),
    }
}

fn needs_space(prev: Option<char>, next: char) -> bool {
    match prev {
        None => false,
        Some(p) => !matches!(p, '{' | '}' | ':' | ';' | ',' | '>' | '(' | '~' | '+') && !matches!(next, '{' | '}' | ':' | ';' | ',' | '>' | ')' | '!' | '~' | '+'),
    }
}

/// brain.json `"speculation": false` removes the rules from every page.
fn speculation_enabled(root: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(root.join("brain.json")) else { return true };
    let Some(i) = text.find("\"speculation\"") else { return true };
    !text[i + 13..].trim_start().strip_prefix(':').is_some_and(|rest| rest.trim_start().starts_with("false"))
}
/// At most this many targets on a page: past it, the bytes outweigh a hint browsers may ignore anyway.
const SPECULATION_TARGETS: usize = 64;
/// A same-origin prefetch on hover, never a prerender, so a page's scripts do not run ahead of the visit.
/// `data-prefetch="false"` on a link or an ancestor is the router's own opt-out and works here too.
fn speculation_rules(public: &[String], zero_js: bool, zero_paths: &[String], current: &str) -> String {
    // A page with the router loads only zero-JS targets as documents; a page without it loads every target that way.
    let list: Vec<String> = public.iter().filter(|path| path.as_str() != current && (zero_js || zero_paths.contains(path))).take(SPECULATION_TARGETS).map(|path| prerender_json(path)).collect();
    if list.is_empty() {
        return String::new();
    }
    format!("<script type=\"speculationrules\">{{\"prefetch\":[{{\"where\":{{\"and\":[{{\"href_matches\":[{}]}},{{\"not\":{{\"selector_matches\":\"[data-prefetch=false],[data-prefetch=false] *,[download]\"}}}}]}},\"eagerness\":\"moderate\"}}]}}</script>", list.join(","))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_multiline_plural_entry_reads_as_one_line() {
        let root = std::env::temp_dir().join(format!("brain-dict-{}", std::process::id()));
        std::fs::create_dir_all(root.join("i18n")).unwrap();
        std::fs::write(root.join("i18n/fr.json"), "{\n  \"a.b\": \"Hello\",\n  \"summary.ratings\": {\n    \"one\": \"one  € review\",\n    \"other\": \"{n} € reviews \\\" ok\"\n  }\n}\n").unwrap();
        let dict = super::read_dict(&root, "fr");
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(dict[0], ("a.b".to_string(), "\"Hello\"".to_string()));
        assert_eq!(dict[1].1, "{\"one\":\"one  € review\",\"other\":\"{n} € reviews \\\" ok\"}");
        assert!(dict.iter().all(|(_, v)| !v.contains('\n')), "sidecar frames are newline-delimited");
    }
    #[test]
    fn locale_links_rewrite_pages_and_leave_the_rest() {
        let t = LocaleLinks { prefix: "/es".into(), routes: vec!["/".into(), "/about".into(), "/posts/:id".into()], slugs: BTreeMap::from([("/contact".to_string(), "/es/contacto".to_string())]) };
        assert_eq!(t.to("/").as_deref(), Some("/es"));
        assert_eq!(t.to("/about?a=1#x").as_deref(), Some("/es/about?a=1#x"));
        assert_eq!(t.to("/posts/7").as_deref(), Some("/es/posts/7"));
        assert_eq!(t.to("/contact").as_deref(), Some("/es/contacto"));
        assert_eq!(t.to("/contact/?q=1#part").as_deref(), Some("/es/contacto/?q=1#part"));
        let dynamic = LocaleLinks { prefix:"/es".into(), routes:vec!["/:slug".into()], slugs:BTreeMap::new() };
        assert_eq!(dynamic.to("/es"), None, "a dynamic route must not relocalize its own locale prefix");
        assert_eq!(dynamic.to("/es/"), None);
        assert_eq!(t.html_with_base("<a href=\"/app/contact/\">Contact</a><a href=\"/app/es/\">Home</a>","/app"),"<a href=\"/app/es/contacto/\">Contact</a><a href=\"/app/es/\">Home</a>");
        for other in ["/favicon.svg", "/_b/a.js", "//cdn/x", "#top", "https://a.test/about", "/es/about"] {
            assert_eq!(t.to(other), None, "{other}");
        }
        let doc = "<a href=\"/about\">A</a><a hreflang=\"en\" href=\"/about\">B</a><link rel=\"alternate\" href=\"/about\"><script>x=\"<a href='/about'>\"</script><form action=\"/about\"></form><a class=\"c\" href='/'>H</a>";
        assert_eq!(t.html(doc), "<a href=\"/es/about\">A</a><a hreflang=\"en\" href=\"/about\">B</a><link rel=\"alternate\" href=\"/about\"><script>x=\"<a href='/about'>\"</script><form action=\"/es/about\"></form><a class=\"c\" href='/es'>H</a>");
        assert_eq!(t.pattern(), "^(?:|/about|/posts/[^/]+)/?$");
        // A link that names the language on purpose gets that language's path in the HTML (no JS needed); other
        // languages, plain links and links already in the language stay.
        let doc = "<a href=\"/contact\" hreflang=\"es\">ES</a><a hreflang='es' href=\"/\">Inicio</a><a href=\"/about\" hreflang=\"fr\">FR</a><a href=\"/about\">EN</a><a href=\"/es/contacto\" hreflang=\"es\">ok</a>";
        assert_eq!(t.hreflang_with_base(doc, "", "es"), "<a href=\"/es/contacto\" hreflang=\"es\">ES</a><a hreflang='es' href=\"/es\">Inicio</a><a href=\"/about\" hreflang=\"fr\">FR</a><a href=\"/about\">EN</a><a href=\"/es/contacto\" hreflang=\"es\">ok</a>");
        assert_eq!(t.hreflang_with_base("<a href=\"/app/about\" hreflang=\"es\">ES</a>", "/app", "es"), "<a href=\"/app/es/about\" hreflang=\"es\">ES</a>");
    }

    #[test]
    fn the_shell_loses_indentation_only_where_it_is_safe() {
        assert_eq!(super::unindent_shell("<head>\n  <title>x</title>\n</head>\n  text\n"), "<head>\n<title>x</title>\n</head>\n  text");
        let pre = "<body>\n  <pre>\n  a</pre>\n</body>";
        assert_eq!(super::unindent_shell(pre), pre);
        let script = "<head>\n  <script>const t = `\n  <b>`</script>\n</head>";
        assert_eq!(super::unindent_shell(script), script);
    }

    #[test]
    fn reserved_views_are_the_error_views_only() {
        use super::reserved_view as r;
        assert_eq!(r("views/_error.brain"), Some((500, "Something went wrong")));
        assert_eq!(r("views/admin/_error.brain"), Some((500, "Something went wrong")));
        assert_eq!(r("views/403.brain"), Some((403, "Access denied")));
        assert_eq!(r("views/410.brain"), Some((410, "Page removed")));
        assert_eq!(r("views/503.brain"), Some((503, "Something went wrong")));
        for ordinary in ["views/home.brain", "views/200.brain", "views/600.brain", "views/a/403.brain", "views/_loading.brain"] {
            assert_eq!(r(ordinary), None, "{ordinary}");
        }
    }

    use super::*;

    #[test]
    fn css_minifier_keeps_meaning() {
        assert_eq!(minify_css("a  b ,c > d { color : red ; margin: 0 auto !important; }\n/* x */ .e{content:\"a  b\"}"), "a b,c>d{color:red;margin:0 auto!important}.e{content:\"a  b\"}");
        assert_eq!(minify_css("@media (min-width: 600px) and (hover: hover) { a { b: c } }"), "@media (min-width:600px) and (hover:hover){a{b:c}}");
        assert_eq!(minify_css(":where(:scope):is(button) { x: 1 }"), ":where(:scope):is(button){x:1}");
    }

    #[test]
    fn css_shortest_forms() {
        assert_eq!(minify_css("a { color: #FFFFFF; b: #aabbcd; c: 0.5s; d: 0px 10px; e: calc(0px + 1em); f: 10.5px; g: url(\"#ffffff\") }"), "a{color:#fff;b:#aabbcd;c:.5s;d:0 10px;e:calc(0px + 1em);f:10.5px;g:url(\"#ffffff\")}");
        assert_eq!(minify_css("#aabbcc { x: 1 }"), "#aabbcc{x:1}", "an id selector is not a color");
    }

    #[test]
    fn css_math_keeps_operator_spaces() {
        assert_eq!(minify_css("a { r: calc(var(--radius) + 6px); }"), "a{r:calc(var(--radius) + 6px)}");
        assert_eq!(minify_css("a { r: calc( var(--a) - 4px ) }"), "a{r:calc(var(--a) - 4px)}");
        assert_eq!(minify_css("a { m: calc(-1 * var(--space-2)) }"), "a{m:calc(-1 * var(--space-2))}");
        assert_eq!(
            minify_css("a { w: clamp(10px , min(50% , calc(100vw - 2 * var(--s))) , max(20px, 1rem + 2vw)) }"),
            "a{w:clamp(10px,min(50%,calc(100vw - 2 * var(--s))),max(20px,1rem + 2vw))}"
        );
        assert_eq!(minify_css("@media (width > 600px) { a { b: c } }"), "@media (width > 600px){a{b:c}}");
    }

    #[test]
    fn islands_follow_the_view_root() {
        let html = "<section data-b=\"lay1\"><nav>x</nav><main data-b=\"v1\"><input><p>a<!----></p></main></section>";
        let out = island(html, "v1", "/_b/v.js").unwrap();
        assert!(out.contains("</main><script type=\"b/state\">{\"c\":\"/_b/v.js\",\"p\":{}}</script></section>"), "{out}");
        assert_eq!(view_hash("function a(){}a.h=\"bhng\";export default a;").as_deref(), Some("bhng"));
    }

    #[test]
    fn meta_seo_with_expressions_is_removed_whole() {
        let shell = "<html><head><meta seo title={a > b ? 'x>' : `y>${c}`} jsonld={{ \"@type\": \"WebSite\", \"k\": \"a>b\" }}>\n<meta charset=\"utf-8\"></head><body><slot /></body></html>";
        assert_eq!(strip_meta_seo(shell), "<html><head><meta charset=\"utf-8\"></head><body><slot /></body></html>");
        assert_eq!(tag_end("<a title=\"x>y\">", 0), Some(15));
        let (rest, css) = take_block("<style data-x={1 > 0}>b{}</style><p>", "style");
        assert_eq!((rest.as_str(), css.as_str()), ("<p>", "b{}"));
    }

    #[test]
    fn server_limits_from_brain_json() {
        let d = std::env::temp_dir().join(format!("brain-server-limits-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        // absent file or key: the defaults (1 MB bodies, 10 s, 60 calls per minute)
        assert_eq!(read_server_limits(&d), Ok(ServerLimits::default()));
        assert_eq!(ServerLimits::default(), ServerLimits { max_body_kb: 1024, timeout_ms: 10_000, rpc_per_minute: 60, early_hints: false });
        std::fs::write(d.join("brain.json"), r#"{"name":"x","server":{"maxBodyKB":8192,"timeoutMs":30000,"rpcPerMinute":600}}"#).unwrap();
        assert_eq!(read_server_limits(&d), Ok(ServerLimits { max_body_kb: 8192, timeout_ms: 30_000, rpc_per_minute: 600, early_hints: false }));
        assert_eq!(read_server_limits(&d).unwrap().max_body_bytes(), 8192 * 1024);
        std::fs::write(d.join("brain.json"), r#"{"server":{"maxBodyKB":2048}}"#).unwrap();
        assert_eq!(read_server_limits(&d), Ok(ServerLimits { max_body_kb: 2048, ..ServerLimits::default() }));
        for (json, key) in [
            (r#"{"server":{"maxBodyKB":65537}}"#, "server.maxBodyKB"),
            (r#"{"server":{"maxBodyKB":0}}"#, "server.maxBodyKB"),
            (r#"{"server":{"maxBodyKB":1.5}}"#, "server.maxBodyKB"),
            (r#"{"server":{"maxBodyKB":"8MB"}}"#, "server.maxBodyKB"),
            (r#"{"server":{"timeoutMs":50}}"#, "server.timeoutMs"),
            (r#"{"server":{"rpcPerMinute":0}}"#, "server.rpcPerMinute"),
            (r#"{"server":{"maxBodyMB":8}}"#, "server.maxBodyMB"),
            (r#"{"server":{"earlyHints":1}}"#, "server.earlyHints"),
            (r#"{"server":true}"#, "server"),
        ] {
            std::fs::write(d.join("brain.json"), json).unwrap();
            let e = read_server_limits(&d).unwrap_err();
            assert!(e.contains(key) && e.contains("fix:"), "{json}: {e}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn base_from_brain_json_and_link_prefixing() {
        let d = std::env::temp_dir().join(format!("brain-base-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for (json, want) in [
            ("{\"name\":\"x\",\"base\":\"/app\"}", "/app/"),
            ("{\"base\": \"docs/v2/\"}", "/docs/v2/"),
            ("{\"http\":{\"base\":\"/api\"},\"name\":\"x\"}", "/"),
            ("{\"base\":\"/\"}", "/"),
        ] {
            std::fs::write(d.join("brain.json"), json).unwrap();
            assert_eq!(read_base(&d), want, "{json}");
        }
        let _ = std::fs::remove_dir_all(&d);
        let html = "<a href=\"/about\">a</a><a href=\"//cdn.x/y\">b</a><a href=\"https://x.y/\">c</a><form action=\"/save\"></form><img src=\"/app/_b/x.png\"><a href=\"/app\">d</a><a data-href=\"/no\">e</a>";
        assert_eq!(
            prefix_links(html, "/app"),
            "<a href=\"/app/about\">a</a><a href=\"//cdn.x/y\">b</a><a href=\"https://x.y/\">c</a><form action=\"/app/save\"></form><img src=\"/app/_b/x.png\"><a href=\"/app\">d</a><a data-href=\"/no\">e</a>"
        );
        // compiled templates: unquoted and escaped quotes inside a JS string
        assert_eq!(prefix_links("tpl(\"<a href=/about>x</a><a href=\\\"/b\\\">\")", "/app"), "tpl(\"<a href=/app/about>x</a><a href=\\\"/app/b\\\">\")");
        assert_eq!(prefix_links(html, ""), html);
        assert_eq!(prefix_links("<p>a · b</p><a href=\"/x\">", "/app"), "<p>a · b</p><a href=\"/app/x\">", "multi-byte text before a link");
    }

    #[test]
    fn identical_scoped_blocks_require_adjacent_compatible_context() {
        let child = "@scope ([data-b=\"k1\"]) to ([data-b]){.a{color:red}}";
        let css = format!("@layer view{{{child}}}@layer view{{{child}}}");
        let out = dedupe_scopes(&css);
        assert_eq!(out.matches("data-b=\"k1\"").count(), 1, "{out}");
        let css = format!("@layer view{{{child}.a{{color:blue}}{child}}}");
        assert_eq!(dedupe_scopes(&css),css,"source order across intervening rules is observable");
        let css=format!("@media (width>1px){{{child}}}@media (width>2px){{{child}}}");
        assert_eq!(dedupe_scopes(&css),css,"identical scopes under different conditions are not duplicates");
        assert_eq!(dedupe_scopes("a{b:c}"), "a{b:c}");
    }

    #[test]
    fn ownership_key_files_are_left_byte_exact() {
        assert!(ownership_key_file("a1b2c3d4e5f6.txt", "a1b2c3d4e5f6"));
        assert!(!ownership_key_file("robots.txt", "User-agent: *"));
        assert!(!ownership_key_file("docs/a1b2.txt", "a1b2"), "only the site root holds a key file");
    }

    #[test]
    fn content_only_loads() {
        assert!(content_only_load("import { page } from \"brain:content\";\nexport async function load() { return { posts: page(1) } }"));
        assert!(!content_only_load("import { page } from \"brain:content\";\nexport async function load(ctx) { return { posts: page(ctx.query.p) } }"), "reads the request");
        assert!(!content_only_load("import db from \"../lib/db.js\";\nexport async function load() { return db.all() }"), "another import");
        assert!(!content_only_load("export async function load() { return { n: Date.now() } }"), "no collection: stays on the server");
        let instrumented="import { budgetEnter } from \"/@brain/brain-budget.js\"; import { page } from \"brain:content\"; export async function load() { budgetEnter({},null); return page('notes',1) }";
        assert!(content_only_load(instrumented), "owned execution checkpoints do not add a request dependency");
        assert!(!content_only_load(&instrumented.replace("page('notes',1)","page('notes',ctx.query.p)")), "instrumentation cannot authorize request reads");
        assert!(!content_only_load(&instrumented.replace("brain:content","brain:other")), "a collection reader is still required");
        assert!(!content_only_load(&instrumented.replace("/@brain/brain-budget.js","../brain-budget.js")), "foreign lookalikes remain server-only");
    }

    #[test]
    fn catch_all_pages_from_paths() {
        let p = |k: &str, v: &str| vec![(k.to_string(), v.to_string())];
        assert_eq!(concrete_route("/docs/*rest", &p("rest", "guide/a b")).as_deref(), Some("/docs/guide/a%20b"));
        assert_eq!(concrete_route("/docs/*rest", &p("rest", "")), None);
        assert_eq!(concrete_route("/u/:id", &p("id", "a/b")).as_deref(), Some("/u/a%2Fb"));
        for value in [".", "..", ""] { assert_eq!(concrete_route("/u/:id", &p("id", value)), None); }
        for value in ["../outside", "a/../../outside", "a/./b", "/leading", "trailing/", "a//b"] { assert_eq!(concrete_route("/docs/*rest", &p("rest", value)), None); }
        for path in ["../outside.html", "a/../../outside", "/absolute", "a\\b", "C:/outside", "a//b", "./index.html"] { assert!(validate_output_path(path).is_err(), "{path}"); }
        assert!(validate_output_path("docs/start/index.html").is_ok());
        assert_eq!(url_output_path("docs/a%20b").unwrap(), "docs/a b");
        assert_eq!(url_output_path("docs/caf%C3%A9").unwrap(), "docs/caf\u{00e9}");
        assert_eq!(url_output_path("docs/percent%252F").unwrap(), "docs/percent%2F");
        for path in ["docs/%2e", "docs/%2E%2e", "docs/a%2Fb", "docs/a%5Cb", "docs/%00", "docs/%7F", "docs/%FF", "docs/%", "docs/a%3Ab"] { assert!(url_output_path(path).is_err(), "{path}"); }
    }

    #[test]
    fn hashes_are_stable_base36() {
        let h = content_hash("abc");
        assert_eq!(h.len(), 8);
        assert_eq!(h, content_hash("abc"));
        assert_ne!(h, content_hash("abd"));
    }

    #[test]
    fn resolves_relative_specifiers() {
        assert_eq!(resolve("views/home.brain", "../comp/a.brain").unwrap(), Node::File("comp/a.brain".into()));
        assert_eq!(resolve("views/home.brain", "/@brain/brain.js").unwrap(), Node::Runtime("brain.js".into()));
        assert!(resolve("views/home.brain", "lodash").unwrap_err().contains("fix"));
        assert!(resolve("a.brain", "../../x.brain").is_err());
    }
}
