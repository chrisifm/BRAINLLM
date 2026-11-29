//! INTERNALS §36: the `.brain_env` file — one file, every environment.
//!
//! `KEY=value` lines before any `[section]` are shared; a `[name]` section overrides them for that environment.
//! dotenv syntax: optional single/double quotes, `#` comments (outside quotes), `${OTHER}` expanded within the same
//! environment. Keys are `UPPER_SNAKE_CASE`. Precedence: process environment > section > shared.
//! `KEY?=` declares an optional key: empty is allowed and the program sees it as unset. The line that wins for an
//! environment decides, so `[production]` can make required (`KEY=`) what the shared block leaves optional.
//!
//! Diagnostics never contain a value, only key names:
//! - B0720 a key whose final value is empty in the build environment ([`empty_keys`], for `brain build`/`start`).
//! - B0721 (warning) a key used in code but missing from `.brain_env` (edit adds `KEY=` to the shared block, or
//!   `KEY?=` when the code reads it with a default).
//! - B0722 (info) a key declared but used nowhere in the app ([`unused_keys`]).
//! - B0723 a `PUBLIC_*` value shaped like a secret (it would ship to every visitor).
//! - B0724 a malformed line or section header.

use brain_lex::{LineIndex, Lexer, Tok, Token};
use brain_parse::{Diag, Span};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

pub const FILE: &str = ".brain_env";
/// `public_env` value of an optional `PUBLIC_*` key with no value. No `.brain_env` value can contain it.
pub const UNSET: &str = "\0";

/// Keys the toolchain reads (brain build, brain-seo, brain start): never reported as unused (B0722).
pub const TOOLING_KEYS: &[&str] = &["PORT", "PUBLIC_SITE_URL", "PUBLIC_SITE_NAME", "INDEXNOW_KEY", "BRAIN_BACKEND_SESSION", "BRAIN_AUTH_IDLE_SECONDS", "BRAIN_SECRET", "BRAIN_SECRET_PREVIOUS", "BRAIN_SESSION_VERSION", "BRAIN_SESSION_SECONDS", "BRAIN_TRUST_PROXY", "BRAIN_JWT_SECRET_PREVIOUS", "BRAIN_AUTH_SESSION_SECONDS", "BRAIN_AUTH_REFRESH_GRACE_SECONDS", "PORT", "HOST", "NODE_ENV", "DATABASE_URL", "BRAIN_BACKEND_URL", "BRAIN_JWT_SECRET", "BRAIN_JWT_ISSUER", "BRAIN_JWT_AUDIENCE", "GOOGLE_CLIENT_ID", "APPLE_CLIENT_ID", "APPLE_APP_ID", "APPLE_REDIRECT_URI", "BRAIN_AUTH_LINKEDIN_CLIENT_ID", "BRAIN_AUTH_LINKEDIN_CLIENT_SECRET", "BRAIN_AUTH_LINKEDIN_REDIRECT_URI", "BRAIN_GCS_BUCKET", "BRAIN_GCS_PREFIX", "BRAIN_GCS_ADAPTER", "BRAIN_MAIL_RESEND_KEY", "BRAIN_MAIL_FROM", "BRAIN_VIEWER_PROFILE", "BRAIN_JOBS_API_KEY", "BRAIN_JOBS_SYSTEM_KEY", "BRAIN_ROUTES_API_KEY", "BRAIN_ROUTES_SYSTEM_KEY", "BRAIN_SERVICE_API_KEY"];

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub key: String,
    pub value: String,
    /// Declared as `KEY?=`: an empty value is not an error and the program sees the key as unset.
    pub optional: bool,
    /// 1-based line in the file.
    pub line: u32,
    /// Byte offset of the start of the line.
    pub offset: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnvFile {
    pub shared: Vec<Entry>,
    /// `[name]` sections in file order.
    pub sections: Vec<(String, Vec<Entry>)>,
    /// `(line, offset, message)` of malformed lines (B0724). The message never quotes the value.
    pub errors: Vec<(u32, usize, String)>,
    /// Byte offset just after the last line of the shared block (where B0721 inserts `KEY=`).
    pub shared_end: usize,
}

fn is_key(k: &str) -> bool {
    !k.is_empty() && k.starts_with(|c: char| c.is_ascii_uppercase()) && k.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn unquote(raw: &str) -> Result<String, &'static str> {
    let v = raw.trim();
    for q in ['"', '\''] {
        if let Some(rest) = v.strip_prefix(q) {
            return match rest.find(q) {
                Some(end) => {
                    let after = rest[end + 1..].trim();
                    if !after.is_empty() && !after.starts_with('#') {
                        return Err("text after the closing quote");
                    }
                    let inner = &rest[..end];
                    Ok(if q == '"' { inner.replace("\\n", "\n").replace("\\\"", "\"") } else { inner.to_string() })
                }
                None => Err("unclosed quote"),
            };
        }
    }
    // Unquoted: a ` #` (or a `#` right after `=`) starts a comment.
    if v.starts_with('#') {
        return Ok(String::new());
    }
    let v = match v.find(" #").or_else(|| v.find("\t#")) {
        Some(i) => &v[..i],
        None => v,
    };
    Ok(v.trim().to_string())
}

/// Parses the text of a `.brain_env` file.
pub fn parse(src: &str) -> EnvFile {
    let mut f = EnvFile::default();
    let mut current: Option<usize> = None;
    let mut offset = 0;
    let mut seen_shared: HashSet<String> = HashSet::new();
    let mut seen_section: HashSet<String> = HashSet::new();
    for (i, raw) in src.split('\n').enumerate() {
        let line = (i + 1) as u32;
        let start = offset;
        offset += raw.len() + 1;
        let t = raw.trim().trim_end_matches('\r');
        if t.is_empty() || t.starts_with('#') {
            if current.is_none() {
                // Comments and blank lines after the last shared key still belong to the shared block's tail only
                // when a key follows; `shared_end` is updated on keys.
            }
            continue;
        }
        if let Some(rest) = t.strip_prefix('[') {
            let name = rest.split_once(']').map(|(n, after)| (n.trim(), after.trim()));
            match name {
                Some((n, after)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && (after.is_empty() || after.starts_with('#')) => {
                    if f.sections.iter().any(|(s, _)| s == n) {
                        f.errors.push((line, start, format!("section `[{n}]` appears twice")));
                    }
                    f.sections.push((n.to_string(), Vec::new()));
                    current = Some(f.sections.len() - 1);
                    seen_section.clear();
                }
                _ => f.errors.push((line, start, "a section header is `[name]` (letters, digits, `-`, `_`)".into())),
            }
            continue;
        }
        let t = t.strip_prefix("export ").unwrap_or(t);
        let Some((k, v)) = t.split_once('=') else {
            f.errors.push((line, start, "expected `KEY=value`".into()));
            continue;
        };
        let k = k.trim();
        let (key, optional) = match k.strip_suffix('?') {
            Some(rest) => (rest.trim_end(), true),
            None => (k, false),
        };
        if !is_key(key) {
            f.errors.push((line, start, format!("`{key}` is not an UPPER_SNAKE_CASE key")));
            continue;
        }
        let value = match unquote(v) {
            Ok(v) => v,
            Err(why) => {
                f.errors.push((line, start, format!("`{key}`: {why}")));
                continue;
            }
        };
        let seen = if current.is_some() { &mut seen_section } else { &mut seen_shared };
        if !seen.insert(key.to_string()) {
            f.errors.push((line, start, format!("`{key}` is declared twice in the same block")));
        }
        let e = Entry { key: key.to_string(), value, optional, line, offset: start };
        match current {
            Some(s) => f.sections[s].1.push(e),
            None => {
                f.shared.push(e);
                f.shared_end = offset.min(src.len());
            }
        }
    }
    f
}

impl EnvFile {
    /// Every key declared anywhere (shared or any section).
    pub fn keys(&self) -> HashSet<String> {
        self.shared.iter().chain(self.sections.iter().flat_map(|(_, e)| e.iter())).map(|e| e.key.clone()).collect()
    }

    /// Section names in file order.
    pub fn environments(&self) -> Vec<String> {
        self.sections.iter().map(|(n, _)| n.clone()).collect()
    }

    /// Final values for `env`: process > section > shared, with `${OTHER}` expanded inside that environment.
    pub fn resolve(&self, env: &str, process: &dyn Fn(&str) -> Option<String>) -> BTreeMap<String, String> {
        let mut raw: BTreeMap<String, String> = BTreeMap::new();
        for e in &self.shared {
            raw.insert(e.key.clone(), e.value.clone());
        }
        if let Some((_, entries)) = self.sections.iter().find(|(n, _)| n == env) {
            for e in entries {
                raw.insert(e.key.clone(), e.value.clone());
            }
        }
        for (k, v) in raw.iter_mut() {
            if let Some(p) = process(k) {
                *v = p;
            }
        }
        // Expansion, at most a few rounds so `A=${B}`, `B=${C}` resolve and a cycle stops.
        let mut out = raw.clone();
        for _ in 0..8 {
            let mut changed = false;
            let snapshot = out.clone();
            for v in out.values_mut() {
                let mut s = String::new();
                let mut rest = v.as_str();
                while let Some(i) = rest.find("${") {
                    s.push_str(&rest[..i]);
                    match rest[i + 2..].find('}') {
                        Some(end) => {
                            let name = &rest[i + 2..i + 2 + end];
                            s.push_str(snapshot.get(name).map(String::as_str).or(process(name).as_deref()).unwrap_or(""));
                            rest = &rest[i + 3 + end..];
                        }
                        None => {
                            s.push_str(&rest[i..]);
                            rest = "";
                        }
                    }
                }
                s.push_str(rest);
                if s != *v {
                    *v = s;
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        out
    }

    /// Whether the line that wins for `env` (its section, else the shared block) declares `key` optional.
    pub fn optional_in(&self, env: &str, key: &str) -> bool {
        self.sections
            .iter()
            .find(|(n, _)| n == env)
            .and_then(|(_, es)| es.iter().find(|e| e.key == key))
            .or_else(|| self.shared.iter().find(|e| e.key == key))
            .is_some_and(|e| e.optional)
    }

    /// What a program of `env` receives: [`Self::resolve`] without optional keys that have no value, so
    /// `process.env.KEY ?? fallback` takes its fallback.
    pub fn runtime(&self, env: &str, process: &dyn Fn(&str) -> Option<String>) -> BTreeMap<String, String> {
        let mut vars = self.resolve(env, process);
        vars.retain(|k, v| !(v.trim().is_empty() && self.optional_in(env, k)));
        vars
    }

    /// The `PUBLIC_*` values of `env`, for the codegen (constants in client code, §13). An optional key with no value
    /// is [`UNSET`], which compiles to `undefined` instead of leaving a `process.env` read in browser code.
    pub fn public(&self, env: &str, process: &dyn Fn(&str) -> Option<String>) -> Vec<(String, String)> {
        self.resolve(env, process)
            .into_iter()
            .filter(|(k, _)| k.starts_with("PUBLIC_"))
            .map(|(k, v)| if v.trim().is_empty() && self.optional_in(env, &k) { (k, UNSET.to_string()) } else { (k, v) })
            .collect()
    }
}

fn span_at(src: &str, line: u32, offset: usize) -> Span {
    let len = src[offset.min(src.len())..].find('\n').unwrap_or(src.len() - offset.min(src.len()));
    Span { start: offset as u32, end: (offset + len) as u32, line, col: 1 }
}

/// Model provider keys `ctx.llm` reads from the server environment.
pub const LLM_KEYS: &[&str] = &["ANTHROPIC_API_KEY", "OPENAI_API_KEY"];

/// `PUBLIC_ANTHROPIC_API_KEY` and the like: B0920 whatever the value looks like.
pub fn is_public_llm_key(key: &str) -> bool {
    key.strip_prefix("PUBLIC_").is_some_and(|k| LLM_KEYS.contains(&k))
}

/// B0724 and B0723 for the file itself (`file` is how the diagnostics name it, usually `.brain_env`).
pub fn check_file(src: &str, file: &str) -> Vec<Diag> {
    let f = parse(src);
    let mut out = Vec::new();
    for (line, offset, msg) in &f.errors {
        out.push(Diag::new("B0724", file, span_at(src, *line, *offset), format!("malformed line: {msg}"), "write `KEY=value` (UPPER_SNAKE_CASE key, optional quotes) or a `[section]` header; comments start with `#`"));
    }
    for e in f.shared.iter().chain(f.sections.iter().flat_map(|(_, e)| e.iter())) {
        if is_public_llm_key(&e.key) {
            out.push(Diag::new("B0920", file, span_at(src, e.line, e.offset), format!("`{}` would ship a model provider key to every visitor", e.key), format!("rename it to `{}`; `ctx.llm` reads it on the server", e.key.trim_start_matches("PUBLIC_"))));
            continue;
        }
        if e.key.starts_with("PUBLIC_") && !crate::scan_secrets(&e.value).is_empty() {
            out.push(Diag::new(
                "B0723",
                file,
                span_at(src, e.line, e.offset),
                format!("`{}` looks like a secret and every `PUBLIC_*` value ships to the browser", e.key),
                format!("rename it without `PUBLIC_` and read it on the server (`load()`, `server:`, `ctx.env.{}`)", e.key.trim_start_matches("PUBLIC_")),
            ));
        }
    }
    out
}

/// B0720: keys with an empty final value in `env` (call from `brain build` / `brain start`).
pub fn empty_keys(src: &str, file: &str, env: &str, process: &dyn Fn(&str) -> Option<String>) -> Vec<Diag> {
    let f = parse(src);
    let resolved = f.resolve(env, process);
    let mut out = Vec::new();
    for (k, v) in &resolved {
        if v.trim().is_empty() && !f.optional_in(env, k) {
            let decl = f.sections.iter().find(|(n, _)| n == env).and_then(|(_, es)| es.iter().find(|e| &e.key == k)).or_else(|| f.shared.iter().find(|e| &e.key == k));
            let span = decl.map(|e| span_at(src, e.line, e.offset)).unwrap_or(Span { start: 0, end: 0, line: 1, col: 1 });
            let tracked = match k.as_str() {
                "PUBLIC_SITE_NAME" => "; it is not a secret: `\"name\"` in brain.json (tracked by git) also covers it",
                "PUBLIC_SITE_URL" => "; it is not a secret: `\"site\"` in brain.json (tracked by git) also covers it",
                _ => "",
            };
            out.push(Diag::new("B0720", file, span, format!("variable `{k}` has no value in `{env}`"), format!("set `{k}=…` under `[{env}]` in .brain_env or in the host's environment; if the app works without it, declare it optional with `{k}?=` (a route or webhook whose secret is absent answers 503 until it is set, B0790){tracked}")));
        }
    }
    out
}

/// Env keys read by a source file: `import.meta.env.X`, `process.env.X`, `ctx.env.X` (also `['X']`).
pub fn keys_used(src: &str) -> Vec<(String, usize)> {
    reads(src).into_iter().map(|r| (r.key, r.at)).collect()
}

/// One env read in a source file.
#[derive(Clone, Debug, PartialEq)]
pub struct Read {
    pub key: String,
    /// Byte offset of the read.
    pub at: usize,
    /// The code handles the key being absent: a default, a condition or a comparison.
    pub guarded: bool,
}

/// `X || d`, `X ?? d`, `X && y`, `X ? a : b`, `X?.y`, `X === y`, `Number(X) || d`, `parseInt(X, 10) || d`,
/// `!X` and `if (X)`: the read at `src[at..end]` tolerates an absent key. A whitespace and parenthesis scan, because it
/// only chooses the wording of a fix.
fn guarded(src: &str, at: usize, end: usize) -> bool {
    let mut after = src[end..].trim_start();
    if let Some(rest) = after.strip_prefix(',') {
        let rest = rest.trim_start();
        let digits = rest.len() - rest.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits > 0 && rest[digits..].trim_start().starts_with(')') {
            after = rest[digits..].trim_start();
        }
    }
    let closed = after.starts_with(')');
    let after = after.trim_start_matches(|c: char| c == ')' || c.is_whitespace());
    if ["||", "??", "&&", "?", "===", "!==", "==", "!="].iter().any(|t| after.starts_with(t)) {
        return true;
    }
    let before = src[..at].trim_end();
    if before.ends_with('!') {
        return true;
    }
    let Some(open) = before.strip_suffix('(') else { return false };
    let open = open.trim_end();
    closed && open.strip_suffix("if").is_some_and(|w| !w.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$'))
}

/// Tokens of `src[start..end]`. A byte the lexer rejects skips to the next line, so one odd line hides no later read.
fn tokens(src: &str, idx: &LineIndex, start: usize, end: usize) -> Vec<Token> {
    let mut out = Vec::new();
    let mut from = start;
    while from < end {
        let mut lexer = Lexer::new(src, "", idx, from, end);
        loop {
            match lexer.next_token_bytes() {
                Ok(t) if t.tok == Tok::Eof => return out,
                Ok(t) => out.push(t),
                Err(_) => {
                    let at = lexer.pos().max(from);
                    from = src[at..end].find('\n').map_or(end, |n| at + n + 1);
                    break;
                }
            }
        }
    }
    out
}

/// The tokens of the `{…}` expression opening at `open`, with the offset after its `}`; `None` if it never closes.
fn expression(src: &str, idx: &LineIndex, open: usize) -> Option<(Vec<Token>, usize)> {
    let mut lexer = Lexer::new(src, "", idx, open + 1, src.len());
    let mut out = Vec::new();
    let mut depth = 0usize;
    loop {
        let t = lexer.next_token_bytes().ok()?;
        match &t.tok {
            Tok::Eof => return None,
            Tok::Punct("{") => depth += 1,
            Tok::Punct("}") if depth == 0 => return Some((out, t.span.end as usize)),
            Tok::Punct("}") => depth -= 1,
            _ => {}
        }
        out.push(t);
    }
}

/// Tokens of the code in a markup file: `<script>` bodies and `{…}` values. Prose, HTML comments, `<style>` and literal
/// attribute values are not code.
fn markup_tokens(src: &str) -> Vec<Vec<Token>> {
    let closes = |from: usize, end: &str| src[from..].find(end).map_or(src.len(), |n| from + n);
    let opens = |at: usize, tag: &str| src[at..].starts_with(tag) && src[at + tag.len()..].starts_with(|c: char| c == '>' || c.is_ascii_whitespace());
    let idx = LineIndex::new(src);
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(n) = src[at..].find(['<', '{']) {
        at += n;
        if src[at..].starts_with("<!--") {
            at = (closes(at, "-->") + 3).min(src.len());
        } else if opens(at, "<style") {
            at = closes(at, "</style");
        } else if opens(at, "<script") {
            let body = (closes(at, ">") + 1).min(src.len());
            let end = closes(body, "</script");
            out.push(tokens(src, &idx, body, end));
            at = end;
        } else if src[at..].starts_with('{') {
            match expression(src, &idx, at) {
                Some((t, next)) => {
                    out.push(t);
                    at = next;
                }
                None => at += 1,
            }
        } else {
            at += 1;
        }
    }
    out
}

/// The name `const NAME = <read>` binds, also through `Number(…)`, `parseInt(…, 10)` and the like: only a value that
/// reaches the name unchanged carries the absent key with it.
fn bound_name(t: &[Token], first: usize, last: usize) -> Option<usize> {
    let mut before = first;
    let mut after = last + 1;
    if before >= 2 && t[before - 1].is_punct("(") && matches!(&t[before - 2].tok, Tok::Ident(w) if matches!(w.as_str(), "Number" | "String" | "Boolean" | "parseInt" | "parseFloat")) {
        before -= 2;
        if t.get(after).is_some_and(|x| x.is_punct(",")) && matches!(t.get(after + 1).map(|x| &x.tok), Some(Tok::Num(_))) {
            after += 2;
        }
        if !t.get(after).is_some_and(|x| x.is_punct(")")) {
            return None;
        }
        after += 1;
    }
    let ends = t.get(after).is_none_or(|x| x.nl_before || x.is_punct(";"));
    (ends && before >= 3 && t[before - 1].is_punct("=") && matches!(&t[before - 2].tok, Tok::Ident(_)) && (t[before - 3].is_word("const") || t[before - 3].is_word("let") || t[before - 3].is_word("var"))).then(|| before - 2)
}

/// A later use of the name in the same block handles the key being absent: `const k = ctx.env.K; if (!k) return null`.
fn guarded_later(src: &str, t: &[Token], name: usize, from: usize) -> bool {
    let Tok::Ident(word) = &t[name].tok else { return false };
    let mut depth = 0usize;
    for (i, x) in t.iter().enumerate().skip(from) {
        match &x.tok {
            Tok::Punct("{") => depth += 1,
            Tok::Punct("}") if depth == 0 => return false,
            Tok::Punct("}") => depth -= 1,
            Tok::Ident(w) if w == word && !(t[i - 1].is_punct(".") || t[i - 1].is_punct("?.")) && guarded(src, x.span.start as usize, x.span.end as usize) => return true,
            _ => {}
        }
    }
    false
}

/// One `key`, `key: target` or `key = default` of a destructuring pattern, as token indexes.
struct PatternEntry {
    key: usize,
    target: usize,
    default: bool,
}

/// The entries of the `{…}` pattern opening at token `open`, with the index of its `}`. Not a pattern → `None`.
fn pattern(t: &[Token], open: usize) -> Option<(usize, Vec<PatternEntry>)> {
    let mut entries = Vec::new();
    let mut depth = 0usize;
    let mut start = open + 1;
    let mut default = false;
    let mut close = None;
    for i in open + 1..t.len() {
        let x = &t[i];
        if x.is_punct("{") || x.is_punct("[") || x.is_punct("(") {
            depth += 1;
        } else if x.is_punct("]") || x.is_punct(")") {
            depth = depth.checked_sub(1)?;
        } else if depth == 0 && x.is_punct("=") {
            default = true;
        } else if depth > 0 && x.is_punct("}") {
            depth -= 1;
        } else if depth == 0 && (x.is_punct(",") || x.is_punct("}")) {
            if i > start && matches!(t[start].tok, Tok::Ident(_) | Tok::Str { .. }) {
                let target = if t[start + 1].is_punct(":") { start + 2 } else { start };
                entries.push(PatternEntry { key: start, target, default });
            }
            (start, default) = (i + 1, false);
            if x.is_punct("}") {
                close = Some(i);
                break;
            }
        }
    }
    Some((close?, entries))
}

/// The `{` that the `}` at token `close` ends.
fn pattern_open(t: &[Token], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in (0..=close).rev() {
        if t[i].is_punct("}") {
            depth += 1;
        } else if t[i].is_punct("{") {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

fn key_of(x: &Token) -> Option<&str> {
    match &x.tok {
        Tok::Ident(k) => Some(k),
        Tok::Str { value, .. } => Some(value),
        _ => None,
    }
}

/// The token after which the env object starting at `i` ends (`process.env`, `ctx.env`, `import.meta.env`, or a name
/// bound to one of them), when `t[i]` starts one.
fn env_object(t: &[Token], i: usize, names: &[String]) -> Option<usize> {
    // `const x =` at the end of unfinished source has nothing to read.
    t.get(i)?;
    let member = |i: usize| t.get(i).is_some_and(|x| x.is_punct(".") || x.is_punct("?."));
    let word = |i: usize, w: &str| t.get(i).is_some_and(|x| x.is_word(w));
    let after_dot = i > 0 && member(i - 1);
    // `env` sits after these; `x.ctx.env` is still a context, and `process` is only the global one.
    let env = if word(i, "ctx") {
        i + 2
    } else if word(i, "process") && (!after_dot || (i >= 2 && word(i - 2, "globalThis"))) {
        i + 2
    } else if word(i, "import") && !after_dot && member(i + 1) && word(i + 2, "meta") && member(i + 3) {
        i + 4
    } else if !after_dot && matches!(&t[i].tok, Tok::Ident(n) if names.contains(n)) {
        return Some(i);
    } else {
        return None;
    };
    (member(env - 1) && word(env, "env")).then_some(env)
}

/// The keys of a pattern over the env object, each tolerant when it has a default or a later use handles it absent.
fn pattern_reads(src: &str, t: &[Token], entries: &[PatternEntry], after: usize, out: &mut Vec<Read>) {
    for e in entries {
        let Some(key) = key_of(&t[e.key]).filter(|k| is_key(k)) else { continue };
        let later = matches!(t[e.target].tok, Tok::Ident(_)) && guarded_later(src, t, e.target, after);
        out.push(Read { key: key.to_string(), at: t[e.key].span.start as usize, guarded: e.default || later });
    }
}

/// Names bound to the env object, and the keys read in a parameter pattern (`load({ env: { KEY } })`).
fn env_names(src: &str, t: &[Token], out: &mut Vec<Read>) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for i in 0..t.len() {
        // `const e = process.env`
        if matches!(t[i].tok, Tok::Ident(_))
            && i > 0
            && (t[i - 1].is_word("const") || t[i - 1].is_word("let") || t[i - 1].is_word("var"))
            && t.get(i + 1).is_some_and(|x| x.is_punct("="))
            && let Some(end) = env_object(t, i + 2, &names)
            && !t.get(end + 1).is_some_and(|x| x.is_punct(".") || x.is_punct("?.") || x.is_punct("[") || x.is_punct("("))
            && let Tok::Ident(name) = &t[i].tok
        {
            names.push(name.clone());
        }
        if !t[i].is_punct("{") {
            continue;
        }
        let Some((close, entries)) = pattern(t, i) else { continue };
        let holder = t.get(close + 1).is_some_and(|x| x.is_punct("=")) && (t.get(close + 2).is_some_and(|x| x.is_word("process") || x.is_word("ctx"))) && !t.get(close + 3).is_some_and(|x| x.is_punct(".") || x.is_punct("?."));
        let param = i > 0 && t[i - 1].is_punct("(") && t.get(close + 1).is_some_and(|x| x.is_punct(")")) && t.get(close + 2).is_some_and(|x| x.is_punct("{") || x.is_punct("=>"));
        if !holder && !param {
            continue;
        }
        for e in entries.iter().filter(|e| t[e.key].is_word("env")) {
            match &t[e.target].tok {
                Tok::Ident(name) => names.push(name.clone()),
                Tok::Punct("{") => {
                    if let Some((end, inner)) = pattern(t, e.target) {
                        pattern_reads(src, t, &inner, end + 1, out);
                    }
                }
                _ => {}
            }
        }
    }
    names
}

fn reads_of_tokens(src: &str, t: &[Token], out: &mut Vec<Read>) {
    let member = |i: usize| t.get(i).is_some_and(|x| x.is_punct(".") || x.is_punct("?."));
    let names = env_names(src, t, out);
    for i in 0..t.len() {
        let Some(env) = env_object(t, i, &names) else { continue };
        // `const { KEY, KEY2: name } = process.env`
        if i >= 2 && t[i - 1].is_punct("=") && t[i - 2].is_punct("}") && !member(env + 1) {
            if let Some((close, entries)) = pattern_open(t, i - 2).and_then(|open| pattern(t, open)) {
                pattern_reads(src, t, &entries, close + 1, out);
            }
            continue;
        }
        let (key, last) = match (t.get(env + 1), t.get(env + 2), t.get(env + 3)) {
            (Some(_), Some(Token { tok: Tok::Ident(k), .. }), _) if member(env + 1) => (k.clone(), env + 2),
            (Some(_), Some(open), Some(k)) if member(env + 1) && open.is_punct("[") && t.get(env + 4).is_some_and(|c| c.is_punct("]")) => {
                let Tok::Str { value, .. } = &k.tok else { continue };
                (value.clone(), env + 4)
            }
            (Some(open), Some(k), Some(close)) if open.is_punct("[") && close.is_punct("]") => {
                let Tok::Str { value, .. } = &k.tok else { continue };
                (value.clone(), env + 3)
            }
            _ => continue,
        };
        if !is_key(&key) {
            continue;
        }
        let at = t[i].span.start as usize;
        let tolerant = guarded(src, at, t[last].span.end as usize) || bound_name(t, i, last).is_some_and(|name| guarded_later(src, t, name, last + 1));
        out.push(Read { key, at, guarded: tolerant });
    }
}

/// Every env read of a script (`.jsbrain`, `.js`), with whether it tolerates an absent key. Read from tokens: a comment,
/// a string or a regex that mentions `process.env.X` reads nothing.
pub fn reads(src: &str) -> Vec<Read> {
    reads_in(src, false)
}

/// `reads` for a script or, with `markup`, for a `.brain` file.
pub fn reads_in(src: &str, markup: bool) -> Vec<Read> {
    let mut out = Vec::new();
    if markup {
        for t in markup_tokens(src) {
            reads_of_tokens(src, &t, &mut out);
        }
    } else {
        reads_of_tokens(src, &tokens(src, &LineIndex::new(src), 0, src.len()), &mut out);
    }
    out
}

/// Byte offsets of each global `process.env` in script source, outside comments and strings: where a server route
/// reads the process environment instead of its `ctx.env`.
pub fn process_env_offsets(src: &str) -> Vec<usize> {
    let t = tokens(src, &LineIndex::new(src), 0, src.len());
    (0..t.len())
        .filter(|&i| {
            t[i].is_word("process")
                && !(i > 0 && (t[i - 1].is_punct(".") || t[i - 1].is_punct("?.")))
                && t.get(i + 1).is_some_and(|x| x.is_punct(".") || x.is_punct("?."))
                && t.get(i + 2).is_some_and(|x| x.is_word("env"))
        })
        .map(|i| t[i].span.start as usize)
        .collect()
}

/// `reads` by file name: a `.brain` file is markup, except a `.test.brain`, which is a script.
pub fn reads_of_file(src: &str, file: &str) -> Vec<Read> {
    reads_in(src, file.ends_with(".brain") && !file.ends_with(".test.brain"))
}

/// Keys the app's `.brain`/`.jsbrain` files read, the ones B0721 covers, with whether any read tolerates absence.
/// Framework-managed keys are left out: they are only listed when an app declares them.
pub fn code_reads(root: &Path) -> BTreeMap<String, bool> {
    let mut out: BTreeMap<String, bool> = BTreeMap::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "dist" | "target") {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if (name.ends_with(".brain") || name.ends_with(".jsbrain"))
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                for r in reads_of_file(&text, &name) {
                    if !TOOLING_KEYS.contains(&r.key.as_str()) {
                        *out.entry(r.key).or_insert(false) |= r.guarded;
                    }
                }
            }
        }
    }
    out
}

/// B0722: keys declared in `<root>/.brain_env` that no `.brain`/`.jsbrain` of the app reads.
pub fn unused_keys(root: &Path) -> Vec<Diag> {
    let Ok(src) = std::fs::read_to_string(root.join(FILE)) else { return Vec::new() };
    let f = parse(&src);
    let mut used = HashSet::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') || matches!(name.as_str(), "node_modules" | "dist" | "target") {
                continue;
            }
            if p.is_dir() {
                stack.push(p);
            } else if (name.ends_with(".brain") || name.ends_with(".jsbrain") || name.ends_with(".js") || name.ends_with(".mjs"))
                && let Ok(text) = std::fs::read_to_string(&p)
            {
                used.extend(reads_of_file(&text, &name).into_iter().map(|r| r.key));
                if text.contains(".llm") || text.contains("llm }") {
                    for prefix in ["ANTHROPIC", "OPENAI"] {
                        used.extend(["API_KEY", "MODEL", "BASE_URL"].map(|suffix| format!("{prefix}_{suffix}")));
                    }
                    used.insert("BRAIN_LLM_PROVIDER".to_string());
                }
                // A contract under server/ names a variable as a string (`verify: { secret: 'X' }`), and a literal
                // that equals a declared key is read somewhere; keeping one is harmless, dropping one breaks startup.
                if p.strip_prefix(root).is_ok_and(|rel| rel.starts_with("server")) {
                    for quote in ['\'', '"'] {
                        used.extend(text.split(quote).skip(1).step_by(2).filter(|t| is_key(t)).map(str::to_string));
                    }
                }
            }
        }
    }
    let mut first: HashMap<String, &Entry> = HashMap::new();
    for e in f.shared.iter().chain(f.sections.iter().flat_map(|(_, e)| e.iter())) {
        first.entry(e.key.clone()).or_insert(e);
    }
    let mut keys: Vec<&String> = first.keys().collect();
    keys.sort();
    keys.into_iter()
        // Keys read by the toolchain itself (site URL/name for SEO files, IndexNow), not by app code.
        .filter(|k| !used.contains(*k) && !TOOLING_KEYS.contains(&k.as_str()))
        .map(|k| {
            let e = first[k];
            Diag::new("B0722", FILE, span_at(&src, e.line, e.offset), format!("`{k}` is declared but nothing reads it"), format!("delete `{k}` from every block of .brain_env, or read it with `ctx.env.{k}`")).info()
        })
        .collect()
}

/// Declared and framework-managed environment keys, plus source used only for diagnostic locations.
#[derive(Clone, Debug, Default)]
pub struct EnvInfo {
    pub keys: HashSet<String>,
    /// Where `KEY=` is inserted (end of the shared block, or the file start when there is none).
    pub insert_at: usize,
    pub src_len: usize,
    /// Line index of the env file, to locate the B0721 edit.
    pub src: String,
}

/// Loads `<root>/.brain_env` for the checker.
pub fn load(root: &Path) -> Option<EnvInfo> {
    let src = std::fs::read_to_string(root.join(FILE)).ok()?;
    let f = parse(&src);
    let mut keys = f.keys();
    keys.extend(TOOLING_KEYS.iter().map(|key|(*key).to_owned()));
    Some(EnvInfo { keys, insert_at: f.shared_end, src_len: src.len(), src })
}
