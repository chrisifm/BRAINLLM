//! `brain new` and `brain add`: templates that follow SPEC §1-§3.

use crate::names::{kebab, valid_ident};
use std::fs;
use std::path::{Path, PathBuf};

const TYPES: &[&str] = &["str", "num", "bool", "list", "obj", "fn", "any"];

pub fn new_app(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    new_app_named(dir, &name)
}

/// Creates the app exactly in `dir` (which may exist but must be empty); `name` only names it (title, APP.md).
pub fn new_app_named(dir: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    new_app_mode(dir, name, false)
}

pub fn new_static_app(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    new_static_app_named(dir, &name)
}

pub fn new_static_app_named(dir: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    new_app_mode(dir, name, true)
}

fn new_app_mode(dir: &Path, name: &str, static_export: bool) -> Result<Vec<PathBuf>, String> {
    let name = name.to_string();
    if !valid_ident(&name) {
        return Err(format!("invalid app name `{name}`; fix: use letters, digits and hyphens, starting with a letter"));
    }
    // hidden files (.git, .claude) do not make a folder "taken": an agent often starts in an initialized repo
    if dir.exists() && fs::read_dir(dir).map_err(|e| e.to_string())?.flatten().any(|e| !e.file_name().to_string_lossy().starts_with('.')) {
        return Err(format!("`{}` already exists and is not empty; fix: pick another folder or delete its contents", dir.display()));
    }
    // Validate and merge registrations before writing app files; preserve other MCP servers.
    let registrations = crate::mcp_setup::registrations(dir)?;
    // a random dev-only session key (BRAIN_SECRET in [development]; production gets its own from the host)
    let secret: String = if static_export { String::new() } else {
        let mut b = [0u8; 24];
        if let Ok(mut f) = fs::File::open("/dev/urandom") {
            use std::io::Read;
            let _ = f.read_exact(&mut b);
        }
        b.iter().map(|x| format!("{x:02x}")).collect()
    };
    let fill = |t: &str| t.replace("{{name}}", &name).replace("{{secret}}", &secret);
    let mut text: Vec<(&str, String)> = vec![
        ("app.brain", fill(include_str!("templates/new/app.brain"))),
        (TOKENS_FILE, TOKENS_CSS.into()),
        (crate::design::FILE, {
            let mut baseline=crate::design::baseline(TOKENS_CSS,TOKENS_FILE,None);
            baseline["brandbook"]=crate::brandbook::defaults();
            format!("{}\n",serde_json::to_string_pretty(&baseline).map_err(|_|"could not create design baseline")?)
        }),
        (crate::brandbook::VIEW, crate::brandbook::TEMPLATE.into()),
        // brainVersion: the version this source targets; `brain upgrade` reads it and `--apply` advances it
        ("brain.json", fill(include_str!("templates/new/brain.json")).replace("{{version}}", env!("CARGO_PKG_VERSION"))),
        (".brain_env", fill(include_str!("templates/new/brain_env"))),
        (".brain_env.example", include_str!("templates/new/brain_env.example").into()),
        (".gitignore", "dist/\n.brain/\n.brain_env\nnode_modules/\n.DS_Store\n# Reproducible app documentation; keep authored notes as source.\ndocs/app/*\n!docs/app/notes/\n".into()),
        // the brain version this app was made with, pinned exactly: a global `brain` delegates to it (INTERNALS §23)
        ("package.json", PACKAGE_JSON.replace("{{name}}", &name.to_ascii_lowercase()).replace("{{version}}", env!("CARGO_PKG_VERSION"))),
        ("APP.md", APP_MD.replace("{{name}}", &name)),
        ("AGENTS.md", format!("{AGENTS_MD}\n{}", crate::capabilities::summary())),
        ("CLAUDE.md", "@AGENTS.md\n".into()),
        ("views/home.brain", HOME.into()),
        ("views/about.brain", fill(include_str!("templates/new/about.brain"))),
        ("views/404.brain", include_str!("templates/new/404.brain").into()),
        ("views/_offline.brain", include_str!("templates/new/_offline.brain").into()),
        ("views/_layout.brain", fill(include_str!("templates/new/views/_layout.brain"))),
        ("views/_loading.brain", include_str!("templates/new/views/_loading.brain").into()),
        ("views/_error.brain", include_str!("templates/new/views/_error.brain").into()),
        ("views/403.brain", include_str!("templates/new/views/403.brain").into()),
        ("views/posts/index.brain", include_str!("templates/new/views/posts/index.brain").into()),
        ("views/posts/[id].brain", include_str!("templates/new/views/posts/[id].brain").into()),
        ("views/account/_guard.jsbrain", include_str!("templates/new/views/account/_guard.jsbrain").into()),
        ("views/account/index.brain", include_str!("templates/new/views/account/index.brain").into()),
        ("views/login.brain", include_str!("templates/new/views/login.brain").into()),
        ("views/login.test.brain", include_str!("templates/new/views/login.test.brain").into()),
        ("lib/posts.jsbrain", include_str!("templates/new/lib/posts.jsbrain").into()),
        ("channels/session.jsbrain", include_str!("templates/new/channels/session.jsbrain").into()),
        ("server/auth.jsbrain", include_str!("templates/new/server/auth.jsbrain").into()),
        ("comp/counter.brain", COUNTER.into()),
        ("comp/counter.test.brain", include_str!("templates/new/counter.test.brain").into()),
        ("ui/badge.brain", BADGE.into()),
        ("public/favicon.svg", crate::icons::FAVICON_SVG.into()),
    ];
    if static_export {
        // Select source templates in memory; never create then delete a server-enabled app on disk.
        text.retain(|(path, _)| !matches!(*path, "views/_offline.brain" | "views/_loading.brain" | "views/_error.brain" | "views/403.brain" | "views/posts/index.brain" | "views/posts/[id].brain" | "views/account/_guard.jsbrain" | "views/account/index.brain" | "views/login.brain" | "views/login.test.brain" | "lib/posts.jsbrain" | "channels/session.jsbrain" | "server/auth.jsbrain"));
        for (path, body) in &mut text {
            *body = match *path {
                "brain.json" => {
                    let mut config: serde_json::Value = serde_json::from_str(body).map_err(|_| "invalid static scaffold configuration")?;
                    config["output"] = serde_json::json!("static");
                    config["cache"]["sw"] = serde_json::json!(false);
                    config["cache"]["offline"] = serde_json::json!(false);
                    format!("{}\n", serde_json::to_string_pretty(&config).map_err(|_| "cannot serialize static configuration")?)
                }
                ".brain_env" | ".brain_env.example" => "# Public build-time configuration. No server secret is needed.\nPUBLIC_SITE_URL=https://example.com\n".into(),
                "views/home.brain" => fill(include_str!("templates/static/home.brain")),
                "views/_layout.brain" => fill(include_str!("templates/static/layout.brain")),
                "APP.md" => format!("# {name}\n\nA portable static site built with BRAINLLM. Read `brain guide static`.\n\n1. Replace the page copy and public site URL.\n2. Run `brain check`, `brain test`, then `brain build --static --site https://example.com`.\n3. Preview dist/ with a generic HTTP file server; check nested URLs and navigation.\n4. Upload only the contents of dist/ to a static host.\n"),
                "AGENTS.md" => format!("# Static BRAINLLM site\n\nRead `brain spec` and `brain guide static` before editing. Keep brain.json output set to static.\nUse views/ for routes, comp/ and ui/ for components, content/ for build-time collections, public/ for assets.\nUse plain links and browser state. Dynamic routes must export paths(); load() may run for those build-time pages.\nNever add guards, middleware, server: functions, native backend contracts or live sitemap().\nRun brain check, brain test and brain build --static. Preview the exported dist/ through generic HTTP hosting.\nDeploy dist/ only. Never upload source, .brain_env, node_modules or .brain.\n{}", crate::capabilities::summary()),
                _ => continue,
            };
        }
    }
    // folders without code yet hold only a README: what goes there and the command that creates it (§29)
    let readmes = FOLDERS.iter().filter(|(dir, _)| !static_export || *dir != "server").map(|(d, body)| (format!("{d}/README.md"), body.to_string()));
    let mut written = Vec::new();
    for (rel, body) in text.into_iter().map(|(a, b)| (a.to_string(), b)).chain(readmes).chain(registrations).chain(crate::design::new_basics().into_iter().map(|(path,source)|(path.to_string(),source))) {
        let p = dir.join(&rel);
        fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&p, body).map_err(|e| e.to_string())?;
        written.push(p);
    }
    for (rel, bytes) in [("public/icon-192.png", crate::icons::icon(192)), ("public/icon-512.png", crate::icons::icon(512)), ("public/og.png", crate::icons::og())] {
        let p = dir.join(rel);
        fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&p, bytes).map_err(|e| e.to_string())?;
        written.push(p);
    }
    link_in_nav(dir,"/brandbook","Brandbook");
    Ok(written)
}

/// Folders of the layout that start empty (INTERNALS §29): one README each.
const FOLDERS: &[(&str, &str)] = &[
    ("channels", "# channels/\n\nState shared between components: context keys, stores and buses (one `.jsbrain` each). Create one with `brain add channel <name>`.\n"),
    ("services", "# services/\n\nClient-side services that talk to the outside world (an API client, storage, analytics), provided to components through a channel. Create one with `brain add service <name>`.\n"),
    ("api", "# api/\n\nTyped API contracts: `api('/path', { get: { out: '[Post]' } })` with the request and response shapes. Create one with `brain add api <name>`.\n"),
    ("lib", "# lib/\n\nPure helpers shared by views and components (formatting, parsing, math): one export per `.jsbrain`. Create one with `brain add lib <name>`.\n"),
    ("server", "# server/\n\nServer-only modules (`<meta server>`): database access, secrets, auth. They never reach the browser. Create one with `brain add server <name>`.\n"),
    ("content", "# content/\n\nMarkdown collections with frontmatter (a blog, docs, a changelog), one folder per collection. Create one with `brain add collection <name>`.\n"),
];

/// Tokens file that marks the root of an app (SPEC §10).
pub const TOKENS_FILE: &str = "tokens.cssbrain";
/// Previous name; accepted while examples/ and brain-check migrate.
const TOKENS_LEGACY: &str = "tokens.brain.css";

/// An app root has its tokens file or app.brain (an app without tokens yet is still an app).
pub fn is_app_dir(d: &Path) -> bool {
    d.join(TOKENS_FILE).is_file() || d.join(TOKENS_LEGACY).is_file() || d.join("app.brain").is_file()
}

/// App root: the nearest ancestor with `tokens.cssbrain`.
pub fn find_root(from: &Path) -> Option<PathBuf> {
    from.ancestors().find(|d| is_app_dir(d)).map(Path::to_path_buf)
}

/// HIGHEST ancestor with `tokens.cssbrain`: base of `Diag.file` when apps are nested (e.g. examples/invalid).
pub fn outer_root(from: &Path) -> Option<PathBuf> {
    from.ancestors().filter(|d| is_app_dir(d)).last().map(Path::to_path_buf)
}

/// How `brain add` creates one kind of file. Dispatch and usage read the same table, so a kind cannot go unlisted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum AddRoute {
    /// A component or module from a template (`add`).
    Template,
    /// A generated module with its own options (`add_with_options`).
    Generated,
    /// A hook, which brings its own scaffold.
    Hook,
    /// A backend contract (`backend::add_with_admin`), CLI only.
    Backend,
    /// A file that takes no name.
    NoName,
}

pub const ADD_KINDS: &[(&str, AddRoute)] = &[
    ("view", AddRoute::Template), ("comp", AddRoute::Template), ("ui", AddRoute::Template), ("layout", AddRoute::Template),
    ("lib", AddRoute::Template), ("test", AddRoute::Template), ("collection", AddRoute::Template), ("locale", AddRoute::Template),
    ("channel", AddRoute::Generated), ("service", AddRoute::Generated), ("api", AddRoute::Generated), ("type", AddRoute::Generated),
    ("guard", AddRoute::Generated), ("server", AddRoute::Generated), ("hook", AddRoute::Hook),
    ("resource", AddRoute::Backend), ("job", AddRoute::Backend), ("roles", AddRoute::NoName), ("auth", AddRoute::NoName),
];

/// `micro` is the old name of `ui`: it still works and is no longer advertised.
pub fn add_route(kind: &str) -> Option<AddRoute> {
    if kind == "micro" { return Some(AddRoute::Template); }
    ADD_KINDS.iter().find(|(name, _)| *name == kind).map(|(_, route)| *route)
}

fn add_kind_names() -> String {
    ADD_KINDS.iter().map(|(name, _)| *name).collect::<Vec<_>>().join(", ")
}

pub fn add_usage() -> String {
    format!("usage: brain add <kind> <name> [--props \"...\"] [--blank (comp only)]; kinds: {}; `roles` and `auth` take no name", add_kind_names())
}

/// Options shared by the CLI and MCP generators. Flags outside their kind are rejected.
#[derive(Default)]
pub struct AddOptions {
    pub props: String,
    pub blank: bool,
    pub store: Option<String>,
    pub bus: bool,
    pub key: bool,
    pub get: Option<String>,
    pub post: Option<String>,
    pub fields: Option<String>,
}

pub fn add_with_options(root: &Path, kind: &str, name: &str, o: &AddOptions) -> Result<PathBuf, String> {
    if (o.store.is_some() || o.bus || o.key) && kind != "channel"
        || o.blank && kind != "comp"
        || (o.get.is_some() || o.post.is_some()) && kind != "api"
        || o.fields.is_some() && kind != "type"
        || !o.props.is_empty() && !matches!(kind, "view" | "comp" | "ui" | "micro")
    { return Err("options do not match the file kind; fix: use channel store/bus/key, api get/post, type fields, component props or comp blank".into()); }
    let Some(route) = add_route(kind) else { return Err(format!("unknown kind `{kind}`; fix: use {}", add_kind_names())) };
    if matches!(route, AddRoute::Backend | AddRoute::NoName) {
        return Err(format!("kind `{kind}` is created by the `brain add` command; fix: run `brain add {kind}{}`", if route == AddRoute::NoName { "" } else { " <name> --fields \"...\"" }));
    }
    if route == AddRoute::Hook {
        let _writer = crate::edit::writer_lock(root)?;
        let files = crate::hooks_executor::scaffold(name)?;
        let (relative, body) = files.into_iter().next().ok_or("Missing hook template")?;
        let path = root.join(&relative);
        validate_generated(root, &path, &body)?;
        crate::changes::create_source(root, &relative, &body)?;
        return Ok(path);
    }
    if route == AddRoute::Template {
        return if o.blank { add_template(root, kind, name, &o.props, true) }
            else { add(root, kind, name, &o.props) };
    }
    let _writer = crate::edit::writer_lock(root)?;
    if !valid_ident(name) { return Err("invalid name; fix: letters, digits, underscores or hyphens, starting with a letter".into()); }
    let stem = kebab(name);
    let (rel, body) = match kind {
        "channel" => {
            if usize::from(o.store.is_some()) + usize::from(o.bus) + usize::from(o.key) > 1 { return Err("choose only one of --store, --bus or --key".into()); }
            let expr = if let Some(value) = &o.store {
                validate_store(value)?;
                format!("store({value})")
            } else if o.bus { format!("bus('{}')", stem) } else { format!("key('{}')", stem) };
            // `session` is the framework's own channel: the guides and the new-app views read `session.user` from a store
            let plain = o.store.is_none() && !o.bus && !o.key;
            let body = if stem == "session" && plain { include_str!("templates/new/channels/session.jsbrain").to_string() } else { format!("export default {expr}\n") };
            (format!("channels/{stem}.jsbrain"), body)
        }
        "service" => (format!("services/{stem}.jsbrain"), format!("// Import this key, provide its implementation in app.brain, then use it in components.\nexport default key('{stem}')\n")),
        "server" => (format!("server/{stem}.jsbrain"), "<meta server>\n// Server-only helpers. Add functions to this object.\nexport default {}\n".into()),
        "guard" => (format!("views/{stem}/_guard.jsbrain"), "// Deny anonymous access; adapt this condition to the route's authorization rules.\nexport default (ctx) => (ctx.user ? true : deny('Sign in to continue'))\n".into()),
        "api" => {
            if o.get.is_none() && o.post.is_none() { return Err("api needs --get <type> or --post <input>:<output>".into()); }
            let mut methods = Vec::new();
            if let Some(out) = &o.get { validate_shape(root, out)?; methods.push(format!("get: {{ out: '{}' }}", out)); }
            if let Some(post) = &o.post {
                let (input, out) = post.split_once(':').ok_or("--post needs input:output, e.g. User:User")?;
                validate_shape(root, input)?; validate_shape(root, out)?;
                methods.push(format!("post: {{ in: '{input}', out: '{out}' }}"));
            }
            (format!("api/{stem}.jsbrain"), format!("export default api('/{stem}', {{ {} }})\n", methods.join(", ")))
        }
        "type" => {
            if !name.starts_with(|c: char| c.is_ascii_uppercase()) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err("type names must be PascalCase identifiers, e.g. User".into());
            }
            let fields = o.fields.as_ref().filter(|s| !s.trim().is_empty()).ok_or("type needs --fields, e.g. id:num! email:email!")?;
            let mut seen = std::collections::HashSet::new();
            let mut pairs = Vec::new();
            for field in fields.split_whitespace() {
                let (key, shape) = field.split_once(':').ok_or("fields must be name:type pairs")?;
                if !valid_ident(key) || key.contains('-') || !seen.insert(key) || matches!(key, "__proto__" | "constructor" | "prototype") { return Err("invalid or duplicate field name".into()); }
                validate_shape(root, shape)?;
                pairs.push(format!("{key}: '{shape}'"));
            }
            ("types.jsbrain".into(), format!("export const {name} = {{ {} }}\n", pairs.join(", ")))
        }
        _ => unreachable!(),
    };
    let path = root.join(&rel);
    // Refuse directory/file symlinks before reading or writing; the new-file operation is exclusive.
    let mut cursor = root.to_path_buf();
    for part in Path::new(&rel).components() {
        cursor.push(part);
        if fs::symlink_metadata(&cursor).is_ok_and(|m| m.file_type().is_symlink()) { return Err("generator paths cannot cross symlinks".into()); }
    }
    if kind == "type" && path.exists() {
        return append_type(root, &path, name, &body);
    }
    validate_generated(root, &path, &body)?;
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    use std::io::Write;
    let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| format!("cannot create {rel}: {e}; fix: choose a new name"))?;
    file.write_all(body.as_bytes()).map_err(|e| e.to_string())?;
    Ok(path)
}

fn validate_generated(_root: &Path, path: &Path, body: &str) -> Result<(), String> {
    let c = brain_parse::parse(body, path).map_err(|d| format!("invalid generated source: {d:?}"))?;
    let (ctx, _) = brain_check::load_ctx(path, &c);
    let errors: Vec<_> = brain_check::check(&c, &ctx).into_iter().filter(|d| !d.is_warning() && !d.is_info()).collect();
    if errors.is_empty() { Ok(()) } else { Err(format!("generated file does not pass check: {errors:?}")) }
}

fn validate_shape(root: &Path, shape: &str) -> Result<(), String> {
    // Supported schema tokens only; quotes, code and additional declarations can never enter a template.
    let plain = shape.strip_suffix('!').unwrap_or(shape);
    let plain = plain.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(plain);
    let valid = matches!(plain, "str" | "num" | "bool" | "email" | "url" | "date" | "obj" | "list" | "any")
        || brain_check::types::exported(root).is_some_and(|names| names.contains(plain));
    if !valid { return Err(format!("unsupported or undeclared schema `{shape}`; fix: use a primitive or an existing types.jsbrain export")); }
    Ok(())
}

fn validate_store(value: &str) -> Result<(), String> {
    use brain_parse::ast::{Expr, ObjProp, Stmt};
    fn safe_key(key: &brain_parse::ast::PropKey) -> bool {
        use brain_parse::ast::PropKey;
        match key {
            PropKey::Ident(i) => !matches!(i.name.as_str(), "__proto__" | "constructor" | "prototype"),
            PropKey::Str { value, .. } => !matches!(value.as_str(), "__proto__" | "constructor" | "prototype"),
            PropKey::Num { .. } => true,
            PropKey::Computed(_) => false,
        }
    }
    fn literal(e: &Expr) -> bool {
        match e {
            Expr::Str { .. } | Expr::Num { .. } | Expr::Bool { .. } | Expr::Null(_) => true,
            Expr::Unary { op: "-", arg, .. } => matches!(arg.as_ref(), Expr::Num { .. }),
            Expr::Array { elems, .. } => elems.iter().all(|e| e.as_ref().is_some_and(literal)),
            Expr::Object { props, .. } => props.iter().all(|p| matches!(p, ObjProp::KeyValue { key, value, .. } if safe_key(key) && literal(value))),
            _ => false,
        }
    }
    if value.len() > 65536 { return Err("store initializer exceeds 64 KiB".into()); }
    let c = brain_parse::parse(&format!("export default {value}"), Path::new("channels/validate.jsbrain")).map_err(|_| "--store must be a literal object")?;
    match c.script.as_slice() {
        [Stmt::ExportDefault { expr: Expr::Object { .. }, .. }] if matches!(&c.script[0], Stmt::ExportDefault { expr, .. } if literal(expr)) => Ok(()),
        _ => Err("--store must be a literal object, with no functions, references or extra statements".into()),
    }
}

fn append_type(root: &Path, path: &Path, name: &str, body: &str) -> Result<PathBuf, String> {
    use std::io::{Read, Write};
    // Kernel-owned lock releases even if the generating agent is killed; no stale sidecar can block future work.
    let mut file = fs::OpenOptions::new().read(true).append(true).open(path).map_err(|e| e.to_string())?;
    file.try_lock().map_err(|_| "another type generator is active; retry after it finishes")?;
    if file.metadata().map_err(|e| e.to_string())?.len() > 1024 * 1024 { return Err("types.jsbrain exceeds generator limit".into()); }
    let mut previous = String::new();
    file.read_to_string(&mut previous).map_err(|e| e.to_string())?;
    let parsed = brain_parse::parse(&previous, path).map_err(|_| "fix existing types.jsbrain before adding another type")?;
    if brain_check::scope::top_bindings(&parsed).contains_key(name) { return Err(format!("type `{name}` already exists")); }
    let next = format!("{previous}\n{body}");
    validate_generated(root, path, &next)?;
    file.write_all(format!("\n{body}").as_bytes()).map_err(|e| e.to_string())?;
    Ok(path.to_path_buf())
}

pub fn add(root: &Path, kind: &str, name: &str, props: &str) -> Result<PathBuf, String> {
    add_template(root, kind, name, props, false)
}

fn add_template(root: &Path, kind: &str, name: &str, props: &str, blank: bool) -> Result<PathBuf, String> {
    let _writer = crate::edit::writer_lock(root)?;
    match kind {
        "test" => return add_test(root, name),
        "layout" => return add_layout(root, name),
        "lib" => return add_lib(root, name),
        "collection" => return add_collection(root, name),
        "locale" => return add_locale(root, name, &_writer),
        _ => {}
    }
    let dir = match kind {
        "view" => "views",
        "comp" => "comp",
        "ui" | "micro" => "ui",
        _ => return Err(format!("unknown kind `{kind}`; fix: use {}", add_kind_names())),
    };
    // views take a route path (`about`, `users/[id]`, `404`, `blog/index`); components a single name
    let stem = if kind == "view" {
        view_path(name)?
    } else if valid_ident(name) {
        kebab(name)
    } else {
        return Err(format!("invalid name `{name}`; fix: letters, digits and hyphens, starting with a letter"));
    };
    let props = validate_props(props)?;
    let rel = format!("{dir}/{stem}.brain");
    let path = root.join(&rel);
    if path.exists() {
        return Err(format!("`{}` already exists; fix: pick another name or edit the file", path.display()));
    }
    // the same name the compiler gives the component (`views/users/[id].brain` → UsersId)
    let comp = brain_parse::component_name(Path::new(&rel));
    let class = kebab(&comp);
    let meta = if props.is_empty() { String::new() } else { format!("<meta props=\"{props}\">\n\n") };
    // every declared prop is rendered once (a placeholder to replace): a generated file passes check with no B1005
    let tokens = split_props(&props)?;
    let names: Vec<&str> = tokens.iter().filter_map(|p| p.split(':').next()).filter(|n| !n.is_empty()).collect();
    let uses = if names.is_empty() { String::new() } else { format!("  <p>{}</p>\n", names.iter().map(|n| format!("{{{n}}}")).collect::<Vec<_>>().join(" · ")) };
    let route = crate::map::route_of(&rel);
    let body = match kind {
        "view" if stem == "brandbook" && props.is_empty() => crate::brandbook::TEMPLATE.into(),
        "view" => {
            // a guard keeps the page out of search (B0505): no query or canonical to declare
            let guarded = Path::new(&rel).ancestors().skip(1).any(|d| root.join(d).join("_guard.jsbrain").is_file());
            view_body(&meta, &uses, &class, &comp, route.as_deref(), &stem, guarded)
        }
        "comp" if blank => format!("{meta}<div class=\"{class}\">\n{uses}  <slot />\n</div>\n"),
        "comp" => format!(
            "{meta}<script>\n  let open = sig(false)\n  let query = sig('')\n</script>\n\n<section class=\"{class}\">\n  <button type=\"button\" on:click={{open = !open}}>{comp}</button>\n  <label>Search <input bind:value={{query}} placeholder=\"Type to filter\"></label>\n{uses}  {{#if open}}<slot />{{/if}}\n</section>\n\n<style>\n  .{class} {{ display: grid; gap: var(--space-2); }}\n</style>\n"
        ),
        _ => format!("{meta}<span class=\"{class}\">{}<slot /></span>\n\n<style>\n  .{class} {{ display: inline-flex; }}\n</style>\n", names.iter().map(|n| format!("{{{n}}} ")).collect::<String>()),
    };
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&path, body).map_err(|e| e.to_string())?;
    // a component or static view is born with its colocated test (SPEC: `*.test.brain` next to it); a dynamic view
    // needs its route's props, layouts only wrap a slot and lib/ has no markup, so those are left to `brain add test`
    if kind != "view" || route.as_deref().is_some_and(|r| !r.contains(':') && r != "*") {
        write_test(root, &path)?;
    }
    // static routes go into the main nav (dynamic ones are reached from a list; the 404 from anywhere); a view behind a
    // guard is noindex (B0505), cannot be an orphan for search, and stays out of the public menu (account, admin)
    let guarded = kind == "view" && Path::new(&rel).ancestors().skip(1).any(|d| root.join(d).join("_guard.jsbrain").is_file());
    if let Some(r) = route.filter(|r| !r.contains(':') && r != "*" && r != "/" && !guarded) {
        let label = r.rsplit('/').next().filter(|x| !x.is_empty()).map(nav_label).unwrap_or_else(|| comp.clone());
        link_in_nav(root, &r, &label);
    }
    Ok(path)
}

/// `Users/[id]` → `users/[id]`; each segment is a kebab name, a number (`404`) or a `[param]`.
fn view_path(name: &str) -> Result<String, String> {
    let segs: Vec<String> = name.trim_matches('/').split('/').map(|s| if s.starts_with('[') { s.to_string() } else { kebab(s) }).collect();
    let ok = |s: &str| match s.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
        Some(p) => valid_ident(p.trim_start_matches("...")),
        None => !s.is_empty() && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !s.starts_with('-'),
    };
    match segs.iter().find(|s| !ok(s)) {
        Some(bad) => Err(format!("invalid view path segment `{bad}` in `{name}`; fix: lowercase words, numbers or a `[param]`, e.g. `users/[id]`")),
        None => Ok(segs.join("/")),
    }
}

fn view_body(meta: &str, uses: &str, class: &str, comp: &str, route: Option<&str>, stem: &str, guarded: bool) -> String {
    let style = format!("\n<style>\n  .{class} {{ padding: var(--space-4); }}\n</style>\n");
    match route {
        Some("*") => format!(
            "{meta}<meta seo title=\"Page not found\" description=\"The page you are looking for does not exist or was moved. Go back to the home page.\" robots=\"noindex\">\n\n<main class=\"{class}\">\n  <h1>Page not found</h1>\n  <p><a href=\"/\">Back to the home page</a></p>\n{uses}</main>\n{style}"
        ),
        Some(r) if r.contains(':') => {
            // dynamic route: load() receives the params; with paths() it is prerendered, without it served by SSR
            let params: Vec<&str> = r.split('/').filter_map(|s| s.strip_prefix(':')).collect();
            let fields = params.iter().map(|p| format!("{p}: ctx.params.{p}")).collect::<Vec<_>>().join(", ");
            let shown = params.iter().map(|p| format!("{{props.{p}}}")).collect::<Vec<_>>().join(" · ");
            format!(
                "{meta}<meta seo title=\"{comp}\" description=\"TODO: describe this page in one sentence (70 to 155 characters).\">\n\n<script>\n  export async function load(ctx) {{\n    return {{ {fields} }}\n  }}\n</script>\n\n<main class=\"{class}\">\n  <h1>{comp} {shown}</h1>\n{uses}</main>\n{style}"
            )
        }
        Some(r) => {
            let title = crate::names::pascal(r.rsplit('/').next().filter(|x| !x.is_empty()).unwrap_or(stem));
            // B0502: the page names its search query; the title is the starting point the author refines
            let (keyword, canonical) = if guarded { (String::new(), String::new()) } else { (format!("keyword=\"{title}\" "), format!(" canonical=\"{r}\"")) };
            format!(
                "{meta}<meta seo {keyword}title=\"{title}\" description=\"TODO: describe {title} in one sentence (70 to 155 characters).\"{canonical}>\n\n<main class=\"{class}\">\n  <h1>{title}</h1>\n  <p>TODO: write this page and link related pages, e.g. the <a href=\"/\">home page</a>.</p>\n{uses}</main>\n{style}"
            )
        }
        None => format!("{meta}<main class=\"{class}\">\n  <h1>{comp}</h1>\n{uses}</main>\n{style}"),
    }
}

/// `brain add layout <folder>` → `views/<folder>/_layout.brain` (`.` = the root of views/): wraps every view below.
fn add_layout(root: &Path, dir: &str) -> Result<PathBuf, String> {
    let dir = dir.trim_matches('/');
    let rel = if dir.is_empty() || dir == "." { "views/_layout.brain".to_string() } else { format!("views/{}/_layout.brain", view_path(dir)?) };
    let path = root.join(&rel);
    if path.exists() {
        return Err(format!("`{rel}` already exists; fix: edit it"));
    }
    let class = kebab(&brain_parse::component_name(Path::new(&rel))).trim_start_matches('-').to_string();
    let class = if class.is_empty() { "layout".to_string() } else { class };
    let body = format!("<section class=\"{class}\">\n  <slot />\n</section>\n\n<style>\n  .{class} {{ display: grid; gap: var(--space-4); }}\n</style>\n");
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&path, body).map_err(|e| e.to_string())?;
    Ok(path)
}

/// `brain add locale <code>` (§37): declares the language in brain.json (creating the `i18n` block with `en` as the
/// default when there is none) and writes `i18n/<code>.json` with the default locale's keys and texts, so the site
/// works at once and B1402 lists every text still to translate.
fn add_locale(root: &Path, code: &str, writer: &std::fs::File) -> Result<PathBuf, String> {
    if !brain_check::i18n::valid_locale(code) {
        return Err(format!("`{code}` is not a language tag; fix: e.g. es, pt-BR, ar"));
    }
    let bj = root.join("brain.json");
    let src = fs::read_to_string(&bj).unwrap_or_else(|_| "{}\n".into());
    let (default, locales) = brain_pack::read_i18n(root).unwrap_or_else(|| ("en".into(), vec!["en".into()]));
    if locales.iter().any(|l| l == code) {
        return Err(format!("`{code}` is already in brain.json i18n.locales; fix: translate i18n/{code}.json"));
    }
    let list = locales.iter().chain(std::iter::once(&code.to_string())).map(|l| format!("\"{l}\"")).collect::<Vec<_>>().join(", ");
    let block = format!("\"i18n\": {{ \"default\": \"{default}\", \"locales\": [{list}] }}");
    let out = match src.find("\"i18n\"") {
        // replace the existing block (from its key to the end of its object)
        Some(i) => {
            let open = i + src[i..].find('{').ok_or("brain.json: `i18n` is not an object")?;
            let mut depth = 0;
            let mut end = open;
            for (k, ch) in src[open..].char_indices() {
                match ch {
                    '{' => depth += 1,
                    '}' => {
                        depth -= 1;
                        if depth == 0 {
                            end = open + k + 1;
                            break;
                        }
                    }
                    _ => {}
                }
            }
            format!("{}{block}{}", &src[..i], &src[end..])
        }
        None => match src.find('{') {
            Some(o) => {
                let rest = src[o + 1..].trim_start();
                let comma = if rest.starts_with('}') { "" } else { "," };
                format!("{}{{\n  {block}{comma}{}", &src[..o], &src[o + 1..])
            }
            None => format!("{{\n  {block}\n}}\n"),
        },
    };
    fs::write(&bj, out).map_err(|e| e.to_string())?;
    let dir = root.join("i18n");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let def_file = dir.join(format!("{default}.json"));
    if !def_file.exists() {
        fs::write(&def_file, "{\n}\n").map_err(|e| e.to_string())?;
    }
    let path = dir.join(format!("{code}.json"));
    let fresh = !path.exists();
    // the first extra language: the fixed text of the templates moves to keys (B1403's edits: `{t('key')}` in the
    // markup, the text in the default file), so the app stays clean; the new file then starts as a copy to translate
    if locales.len() == 1 {
        crate::run_fix_only_with_writer(Some(root.to_path_buf()), Some(&["B1403"]), &mut |_, _| {}, writer)?;
    }
    if fresh || fs::read_to_string(&path).is_ok_and(|t| t.trim() == "{}" || t.trim() == "{\n}") {
        let mut copy = fs::read_to_string(&def_file).unwrap_or_else(|_| "{\n}\n".into());
        // English added to a site in another language: the framework's own texts (form.*, error_state.*) are known
        // in English, so they arrive translated instead of as a copy of the default language.
        let english = |l: &str| l == "en" || l.starts_with("en-");
        if english(code) && !english(&default) {
            copy = brain_check::i18n::with_framework_english(&copy);
        }
        fs::write(&path, copy).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

/// `brain add collection <name>` (INTERNALS §33): `content/<name>/hello-world.md` plus the four views that read it
/// through `brain:content` — the listing (`/<name>`), its pages (`/<name>/page/<n>`), each entry (`/<name>/<slug>`) and
/// each tag (`/<name>/tag/<tag>`) — all prerendered with `paths()`, and a nav link. Passes SEO's minimum untouched.
fn add_collection(root: &Path, name: &str) -> Result<PathBuf, String> {
    if !valid_ident(name) {
        return Err(format!("invalid name `{name}`; fix: letters, digits and hyphens, starting with a letter"));
    }
    let name = kebab(name);
    let title = {
        let mut c = name.replace('-', " ").chars().collect::<Vec<_>>();
        if let Some(f) = c.first_mut() {
            *f = f.to_ascii_uppercase();
        }
        c.into_iter().collect::<String>()
    };
    // the entry's author: the first one declared in brain.json (its BlogPosting then has `author`); none → no line
    let author = fs::read_to_string(root.join("brain.json"))
        .ok()
        .and_then(|t| brain_mcp::Json::parse(&t).ok())
        .and_then(|j| match j.get("authors") {
            Some(brain_mcp::Json::Obj(kv)) => kv.first().map(|(n, _)| format!("author: {n}\n")),
            _ => None,
        })
        .unwrap_or_default();
    let files: Vec<(String, &str)> = vec![
        (format!("content/{name}/hello-world.md"), COLLECTION_MD),
        (format!("views/{name}/index.brain"), COLLECTION_INDEX),
        (format!("views/{name}/page/[n].brain"), COLLECTION_PAGE),
        (format!("views/{name}/[slug].brain"), COLLECTION_ENTRY),
        (format!("views/{name}/tag/[tag].brain"), COLLECTION_TAG),
    ];
    if let Some((f, _)) = files.iter().find(|(f, _)| root.join(f).exists()) {
        return Err(format!("`{f}` already exists; fix: pick another collection name"));
    }
    for (f, body) in &files {
        let p = root.join(f);
        fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
        fs::write(&p, body.replace("{{author}}", &author).replace("{{name}}", &name).replace("{{Title}}", &title)).map_err(|e| e.to_string())?;
    }
    link_in_nav(root, &format!("/{name}"), &title);
    Ok(root.join(&files[1].0))
}

const COLLECTION_MD: &str = r#"---
title: First entry of {{Title}}
description: The first entry of {{Title}}. Write in Markdown below the frontmatter; the page, its feed item and its sitemap date come from this file.
date: 2026-10-13
tags: [welcome]
{{author}}---
This entry lives in `content/{{name}}/hello-world.md`. Add more `.md` files next to it: each one becomes a page at
`/{{name}}/<file name>`, joins the listing and the tag pages, and appears in the RSS and Atom feeds.

## Frontmatter

`title` and `description` are required. `date`, `updated`, `tags`, `cover`, `author` and `draft: true` are optional.
"#;

const COLLECTION_INDEX: &str = r#"<meta seo keyword="{{Title}}" title="{{Title}}" description="Every entry of {{Title}}, newest first, with a short summary, its date and its tags. Each title opens the full entry.">

<script>
  import { page } from 'brain:content'
  export async function load() {
    return page('{{name}}', 1)
  }
</script>

<main class="page">
  <h1>{{Title}}</h1>
  <ul class="entries">
    {#each props.entries as e (e.slug)}
      <li>
        <h2><a href={e.url}>{e.title}</a></h2>
        <p>{e.description}</p>
        {#if e.date}<time datetime={e.date}>{e.date}</time>{/if}
      </li>
    {/each}
  </ul>
  {#if props.next}<p><a href={props.next} rel="next">Older entries</a></p>{/if}
</main>

<style>
  .entries { display: grid; gap: var(--space-5); padding: 0; list-style: none; }
  h2 { margin: 0; font-size: 1.25rem; }
  time { color: var(--muted); font-size: .875rem; }
</style>
"#;

const COLLECTION_PAGE: &str = r#"<meta seo title={`{{Title}}, page ${props.n}`} description={`Page ${props.n} of ${props.pages} of {{Title}}: older entries with their summaries, dates and tags, newest first.`}>

<script>
  import { page, pages } from 'brain:content'
  export function paths() {
    return pages('{{name}}')
  }
  export async function load(ctx) {
    return page('{{name}}', ctx.params.n)
  }
</script>

<main class="page">
  <h1>{{Title}}, page {props.n}</h1>
  <ul class="entries">
    {#each props.entries as e (e.slug)}
      <li>
        <h2><a href={e.url}>{e.title}</a></h2>
        <p>{e.description}</p>
      </li>
    {/each}
  </ul>
  <nav aria-label="Pages">
    {#if props.prev}<a href={props.prev} rel="prev">Newer entries</a>{/if}
    {#if props.next}<a href={props.next} rel="next">Older entries</a>{/if}
  </nav>
</main>

<style>
  .entries { display: grid; gap: var(--space-5); padding: 0; list-style: none; }
  h2 { margin: 0; font-size: 1.25rem; }
  nav { display: flex; gap: var(--space-4); }
</style>
"#;

const COLLECTION_ENTRY: &str = r#"<meta seo title={props.entry.title} description={props.entry.description}>

<script>
  import { entries, entry } from 'brain:content'
  export function paths() {
    return entries('{{name}}').map((e) => ({ slug: e.slug }))
  }
  export async function load(ctx) {
    return { entry: entry('{{name}}', ctx.params.slug) }
  }
</script>

<main class="page">
  <article>
    <h1>{props.entry.title}</h1>
    <p class="meta">
      {#if props.entry.date}<time datetime={props.entry.date}>{props.entry.date}</time>{/if}
      <span>{props.entry.readingMinutes} min read</span>
    </p>
    {@html sanitize(props.entry.html)}
    {#if props.entry.tags.length}
      <p>Tags:
        {#each props.entry.tags as t (t)}
          <a href={`/{{name}}/tag/${t.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`}>{t}</a>
        {/each}
      </p>
    {/if}
  </article>
  <p><a href="/{{name}}">All entries of {{Title}}</a></p>
</main>

<style>
  .meta { display: flex; gap: var(--space-3); color: var(--muted); font-size: .875rem; }
</style>
"#;

const COLLECTION_TAG: &str = r#"<meta seo title={`{{Title}} tagged ${props.tag}`} description={`Every entry of {{Title}} tagged ${props.tag}, newest first, with a short summary of each one and a link to read it in full.`}>

<script>
  import { tags, tagged } from 'brain:content'
  export function paths() {
    return tags('{{name}}').map((t) => ({ tag: t.slug }))
  }
  export async function load(ctx) {
    const t = tags('{{name}}').find((x) => x.slug === ctx.params.tag)
    return { tag: t ? t.tag : ctx.params.tag, entries: tagged('{{name}}', ctx.params.tag) }
  }
</script>

<main class="page">
  <h1>Tagged {props.tag}</h1>
  <ul class="entries">
    {#each props.entries as e (e.slug)}
      <li><a href={e.url}>{e.title}</a> · {e.description}</li>
    {/each}
  </ul>
  <p><a href="/{{name}}">All entries of {{Title}}</a></p>
</main>

<style>
  .entries { display: grid; gap: var(--space-3); padding-left: var(--space-5); }
</style>
"#;

/// `brain add lib <name>` → `lib/<name>.jsbrain`: logic without markup, a single default export (B0124).
fn add_lib(root: &Path, name: &str) -> Result<PathBuf, String> {
    if !valid_ident(name) {
        return Err(format!("invalid name `{name}`; fix: letters, digits and hyphens, starting with a letter"));
    }
    let rel = format!("lib/{}.jsbrain", kebab(name));
    let path = root.join(&rel);
    if path.exists() {
        return Err(format!("`{rel}` already exists; fix: edit it"));
    }
    let body = format!("// {}: helpers shared by views and components. One export per module: add functions to this object.\nexport default {{}}\n", kebab(name));
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    fs::write(&path, body).map_err(|e| e.to_string())?;
    Ok(path)
}

/// The nav text of a route segment, as a reader sees it: `send-story` → `Send story`, `faq` → `Faq`.
fn nav_label(seg: &str) -> String {
    let words = seg.split(['-', '_']).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    let mut c = words.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A new view is linked from the main nav (before `</nav>`) of `views/_layout.brain`, or of `app.brain` in an app that
/// keeps it there, so it is never born orphaned (SEO B1813).
fn link_in_nav(root: &Path, href: &str, label: &str) {
    let has_nav = |p: &Path| fs::read_to_string(p).is_ok_and(|s| s.contains("<nav") && s.contains("</nav>"));
    let layout = root.join("views/_layout.brain");
    let app = if has_nav(&layout) { layout } else { root.join("app.brain") };
    let Ok(src) = fs::read_to_string(&app) else { return };
    if src.contains(&format!("href=\"{href}\"")) {
        return;
    }
    let Some(nav) = src.find("<nav") else { return };
    let Some(close) = src[nav..].find("</nav>").map(|i| nav + i) else { return };
    let indent = src[..close].rsplit('\n').next().filter(|l| l.trim().is_empty()).map_or("", |l| l);
    let out = format!("{}  <a href=\"{href}\">{label}</a>\n{indent}{}", &src[..close], &src[close..]);
    let _ = fs::write(&app, out);
}

/// `brain add test <name>`: `<dir>/<name>.test.brain` next to the component (comp/, ui/ or views/).
fn add_test(root: &Path, name: &str) -> Result<PathBuf, String> {
    let file = format!("{}.brain", kebab(name));
    let comp = ["comp", "ui", "views"].iter().map(|d| root.join(d).join(&file)).find(|p| p.is_file()).ok_or_else(|| {
        format!("no component `{file}` in comp/, ui/ or views/; fix: create it first with `brain add comp {name}`")
    })?;
    write_test(root, &comp)
}

/// `<file>.test.brain` next to `comp`: mounts it and expects it to render.
/// The shape a component reads from an `obj` prop, as a test sample: `hist.rows.length` → `{ rows: [] }`, so the
/// generated test does not throw on `{}` before the author fills in real data. Text-level and conservative: a field
/// used with an array method or in `{#each}` is `[]`, one with `toFixed` is `0`, one read deeper is an object, the
/// rest `'Example'`.
fn obj_sample(name: &str, source: &str) -> String {
    #[derive(Default)]
    struct Shape { list: bool, num: bool, fields: std::collections::BTreeMap<String, Shape> }
    const LIST: &[&str] = &["length", "map", "filter", "forEach", "slice", "some", "every", "find", "findIndex", "reduce", "join", "includes", "at", "flatMap", "indexOf", "sort", "toSorted", "entries"];
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let mut root = Shape::default();
    let bytes: Vec<char> = source.chars().collect();
    let mut i = 0;
    while i < bytes.len() {
        let starts = bytes[i..].iter().take(name.chars().count()).copied().eq(name.chars());
        if !starts || (i > 0 && (ident(bytes[i - 1]) || bytes[i - 1] == '.')) {
            i += 1;
            continue;
        }
        let mut j = i + name.chars().count();
        let mut chain: Vec<String> = Vec::new();
        loop {
            let k = if bytes.get(j) == Some(&'?') && bytes.get(j + 1) == Some(&'.') { j + 2 } else if bytes.get(j) == Some(&'.') { j + 1 } else { break };
            let st = k;
            let mut e = k;
            while e < bytes.len() && ident(bytes[e]) { e += 1 }
            if e == st { break }
            chain.push(bytes[st..e].iter().collect());
            j = e;
        }
        if chain.is_empty() && j < bytes.len() && ident(bytes[j]) { i += 1; continue }
        let each = source[..source.char_indices().nth(i).map_or(0, |(b, _)| b)].trim_end().ends_with("{#each");
        let mut at = &mut root;
        for (n, seg) in chain.iter().enumerate() {
            if LIST.contains(&seg.as_str()) { at.list = true; break }
            if matches!(seg.as_str(), "toFixed" | "toPrecision") { at.num = true; break }
            at = at.fields.entry(seg.clone()).or_default();
            if n + 1 == chain.len() && each { at.list = true }
        }
        i = j.max(i + 1);
    }
    fn show(s: &Shape) -> String {
        if s.list { return "[]".into() }
        if s.num { return "0".into() }
        if s.fields.is_empty() { return "'Example'".into() }
        format!("{{ {} }}", s.fields.iter().map(|(k, v)| format!("{k}: {}", show(v))).collect::<Vec<_>>().join(", "))
    }
    if root.list { "[]".into() } else if root.fields.is_empty() { "{}".into() } else { show(&root) }
}

fn write_test(root: &Path, comp: &Path) -> Result<PathBuf, String> {
    let file = comp.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
    let path = comp.with_extension("test.brain");
    if path.exists() {
        return Err(format!("`{}` already exists; fix: edit it", path.display()));
    }
    let comp_name = brain_parse::component_name(&comp.strip_prefix(root).unwrap_or(comp).to_path_buf());
    let source = fs::read_to_string(comp).map_err(|_| "cannot generate a test without its component; fix: create the component first")?;
    let parsed = brain_parse::parse(&source, comp.strip_prefix(root).unwrap_or(comp)).map_err(|_| "cannot read the component props; fix: correct its syntax before generating a test")?;
    use brain_parse::ast::PropType;
    let required: Vec<String> = parsed.props.iter().filter(|prop| !prop.optional && prop.default.is_none()).map(|prop| {
        let sample = match prop.ty {
            PropType::Str | PropType::Any => "'Example'",
            PropType::Num => "0", PropType::Bool => "false", PropType::List => "[]",
            PropType::Obj => return format!("{}: {}", prop.name, obj_sample(&prop.name, &source)), PropType::Fn => "() => {}",
        };
        format!("{}: {sample}", prop.name)
    }).collect();
    let props = if required.is_empty() { "{}".into() } else { format!("{{ {} }}", required.join(", ")) };
    let note = if required.is_empty() { "" } else { "    // Replace type samples with representative data for nested object/list contracts.\n" };
    let body = format!(
        "<script>\n  import {comp_name} from './{file}'\n\n  test('renders', async () => {{\n{note}    await mount({comp_name}, {props})\n    expect(count('*') > 0).toBeTruthy()\n  }})\n</script>\n"
    );
    fs::write(&path, body).map_err(|e| e.to_string())?;
    Ok(path)
}

/// Validates `name:type[?][=default] ...` (SPEC §1) and returns it normalized.
pub fn validate_props(props: &str) -> Result<String, String> {
    let mut out = Vec::new();
    for p in split_props(props)? {
        let p = p.as_str();
        let (decl, default) = p.split_once('=').map_or((p, None), |(a, b)| (a, Some(b)));
        let Some((name, ty)) = decl.split_once(':') else {
            return Err(format!("prop `{p}` has no type; fix: `{decl}:str` (types: {})", TYPES.join(" ")));
        };
        // `type`, then `~` (bindable: the child may write it), then `?` (optional): the order `<meta props>` parses.
        let optional = ty.ends_with('?');
        let rest = ty.trim_end_matches('?');
        let bindable = rest.ends_with('~');
        let written = rest.trim_end_matches('~');
        // The usual JS/TS names an LLM reaches for are written as the SPEC type (`arr` → `list`), never rejected.
        let base = match written {
            "arr" | "array" => "list",
            "string" => "str",
            "number" => "num",
            "boolean" => "bool",
            "object" => "obj",
            "function" => "fn",
            other => other,
        };
        let canonical = format!("{base}{}{}", if bindable { "~" } else { "" }, if optional { "?" } else { "" });
        if written.contains(['~', '?']) || ty.matches('?').count() > 1 || ty.matches('~').count() > 1 {
            return Err(format!("`{p}`: write the marks after the type, `~` before `?`; fix: `{name}:{}{}{}`", base.trim_matches(['~', '?']), if ty.contains('~') { "~" } else { "" }, if ty.contains('?') { "?" } else { "" }));
        }
        if !TYPES.contains(&base) {
            return Err(format!("unknown type `{base}` in `{p}`; fix: use one of {} (add `~` for a bindable prop, `?` for an optional one)", TYPES.join(" ")));
        }
        let mark = if bindable { "~" } else { "" };
        if optional && default.is_some() {
            return Err(format!("`{p}`: a prop with a default is already optional; fix: `{name}:{base}{mark}={}`", default.unwrap_or("")));
        }
        if !valid_ident(name) || name.contains('-') {
            return Err(format!("invalid prop name `{name}`; fix: camelCase, starting with a letter"));
        }
        out.push(match default {
            Some(d) => format!("{name}:{canonical}={}", attr_safe_default(base, d)),
            None => format!("{name}:{canonical}"),
        });
    }
    Ok(out.join(" "))
}

/// Splits `--props` on whitespace outside quotes and brackets: `label:str='Copy prompt'` stays one prop.
fn split_props(props: &str) -> Result<Vec<String>, String> {
    let (mut out, mut cur, mut quote, mut depth, mut escaped) = (Vec::new(), String::new(), None::<char>, 0i32, false);
    for c in props.chars() {
        match quote {
            Some(_) if escaped => {
                escaped = false;
                cur.push(c);
            }
            Some(q) => {
                if c == '\\' {
                    escaped = true;
                } else if c == q {
                    quote = None;
                }
                cur.push(c);
            }
            None if c.is_whitespace() && depth == 0 => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            None => {
                match c {
                    '\'' | '"' | '`' => quote = Some(c),
                    '[' | '{' | '(' => depth += 1,
                    ']' | '}' | ')' => depth -= 1,
                    _ => {}
                }
                cur.push(c);
            }
        }
    }
    if let Some(q) = quote {
        return Err(format!("unclosed {q} in --props `{}`; fix: close the quote, e.g. `label:str='Copy prompt'`", props.trim()));
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Ok(out)
}

/// The props land inside `<meta props="…">`: a double-quoted text default becomes single-quoted, and a bare word for a
/// `str` prop (`label:str=Copy`, which would compile to an undeclared name, B0111) becomes the quoted text.
fn attr_safe_default(base: &str, d: &str) -> String {
    let single = |text: &str| format!("'{}'", text.replace('\'', "\\'"));
    if d.len() >= 2 && d.starts_with('"') && d.ends_with('"') {
        return single(&d[1..d.len() - 1]);
    }
    let bare_word = d.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && d.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-')
        && !matches!(d, "true" | "false" | "null" | "undefined");
    if base == "str" && bare_word {
        return single(d);
    }
    d.to_string()
}

const TOKENS_CSS: &str = include_str!("templates/tokens.cssbrain");

/// Welcome page: hero, the starter prompt for any LLM and a copy button (white-glass starter theme).
const HOME: &str = include_str!("templates/home.brain");

const COUNTER: &str = r#"<meta props="start:num=0 label:str='Clicks'">

<script>
  let n = sig(start)
  let dbl = drv(() => n * 2)
  fx(() => log(n))
</script>

<button on:click={n++} class:hot={n > 10}>{label}: {n} × 2 = {dbl}</button>

<style>
  button { padding: var(--space-2) var(--space-4); border-radius: var(--radius); &.hot { color: var(--bad); } }
</style>
"#;

const BADGE: &str = r#"<span class="badge"><slot /></span>

<style>
  .badge { padding: 0 var(--space-2); border-radius: var(--radius); background: var(--accent); color: var(--on-accent); font-size: .75em; }
</style>
"#;

/// For any agent that opens the project (Claude Code, Codex, Cursor…): what to read and which loop to follow.
pub(crate) const AGENTS_MD: &str = r#"# AGENTS.md — app BRAINLLM
For an npm-created app, prefix shell commands below with `npx` (for example `npx brain spec`). A source installation provides a global `brain` command.
Before each kind of task run `brain guide <topic>` (the playbook: steps, verify commands, common mistakes, example):
`start` first, then `brandbook` `views` `data` `forms` `server` `backend` `analytics` `seo` `a11y` `webmcp` `tests` `i18n` `performance`. After a framework upgrade: `brain guide whats-new` and `brain guide migrate`. Every reference page ships with the binary: `brain guide docs`.
1. Before writing code read `brain spec` (or `brain spec --topic <topic>`); what is not there does not exist.
2. Start with `docs/app/index.md` (generated app docs: routes, components, data, backend, env, SEO; `brain build` refreshes them, `brain docs` regenerates them on demand and `brain docs --check` reports stale pages; add prose only in `docs/app/notes/<page>.md`). Read `brain map --json` to see existing routes, components, props and modules; import only what it lists. To use a component read `brain card <name>` (its contract), never its body; `brain map --reads cart.total` lists who reads a store field. A component over 150 lines gets B1010: run the `brain split` it suggests.
3. Maintain `/brandbook` alongside every brand, content or UI change. Read `brain guide brandbook`; edit only public editorial decisions in `design.brain.json.brandbook.sections`, with explicit status/evidence and concrete voice examples. The owned view placeholder derives live tokens and UI inventory at check/dev/build time. Never invent approval, analytics, research, contact data or legal claims.
4. Every UI change MUST follow `design.brain.json` and the native token stylesheet. First run `brain design --json`, `brain design check --json` and `brain manifest --json`; reuse project components through their contracts and explicit imports. Extend the foundation through revision-checked design plans; never install a CSS framework, fetch fonts automatically, duplicate existing primitives or bypass the baseline with arbitrary colors/spacing. Build mobile first, then verify tablet/desktop, safe areas, 16px inputs, 44px touch targets, keyboard/focus, reduced motion and permission/loading/error/empty/success/disabled states. Regenerate `brain design gallery --json` after adding UI contracts.
4. Create files with `brain add view|comp|ui <name> --props "…"` and complete them; do not write them from scratch.
5. Loop: edit → `brain check --json` → apply `brain fix`, then each remaining error's `fix` → repeat until `[]`.
6. A diag with `"stuck": true` failed the same way 3 checks in a row: stop patching, read its `explain` (why + correct example) or `brain explain <code>`, and rewrite that part.
7. SEO: every indexable view names its search query in `<meta seo keyword="…">`. Pick the query first; put it in the title, H1, first sentence and description.
8. Done means `brain doctor` exits 0 (check + tests + accessibility + leaks). Not before; never claim a task done with doctor failing.
9. `brain run` serves the app and prints one `impact {…}` line per save: new/fixed diagnostics and Δ bytes per view. Per-environment values (API URLs, tokens) go in `.brain_env` through MCP `brain_env_set {key, section, value}`; `brain_env_keys` lists the keys, never the values. MCP is preconfigured in `.mcp.json` (Claude Code) and `.cursor/mcp.json` (Cursor), using the local npm binary. Install dependencies first (`npm install`); restart the client, approve the project server if prompted, and verify `brain_spec` and `brain_map` appear in its tool list. With a source-only installation, change the registration command to `brain` and args to `["mcp"]`. Other clients need their own MCP registration; the CLI remains available. Prefer structured output where supported. Inspect the exit status and result; unified exit codes are still planned.
10. For concurrent edits use `brain changes read|lease|plan|apply` (or MCP `brain_changes`), not independent overwrites. `brain context` and `brain preflight` provide focused static evidence and preventive diagnostics. `brain lib list` discovers built-in helpers without dependency setup.
11. Tests run in owned headless Chrome (`brain test`, `brain doctor`); no browser extension is required. Only when the user asks for it, run them in a connected Claude Viewer/Codex Viewer: `brain e2e probe --json`, then `brain test --viewer` (or `brain e2e run --json`); with several connected profiles set private BRAIN_VIEWER_PROFILE. An opted-in Viewer run that fails is a failure, never replaced by a headless result. Either way, reproduce the entire flow (permission, load, error, empty, success, disabled; URL/back-forward; responsive; network; console) and record actual evidence.
12. Optional Claude Code edit feedback: `brain agent setup --hooks` (checks after source edits; no tests, downloads or auto-fixes). For experimental backend resources/jobs, inspect `brain backend schema --json` and `brain card resource:<name>` / `brain card job:<name>` before editing; `brain run` starts that backend only with `--backend`. `brain add auth` adds signup, login and account pages to an existing app.

## Edit risk (locate → risk → change → verify)
Before editing a shared component, route, resource or `tokens.cssbrain`, run `brain risk <target> --json` (MCP `brain_risk`). Read `score`, `level` and `factors`; run every command in `requiredChecks` after the edit. Above `medium`, add the missing test it names before changing behaviour. `brain preflight <target>` returns the same static risk in `risks`.
"#;

const PACKAGE_JSON: &str = r#"{
  "name": "{{name}}",
  "private": true,
  "type": "module",
  "scripts": {
    "dev": "brain run",
    "build": "brain build",
    "doctor": "brain doctor",
    "start": "brain start"
  },
  "dependencies": {
    "@christianirack/brainllm": "{{version}}"
  }
}
"#;

const APP_MD: &str = r#"# {{name}}

BRAINLLM app. Rules: `brain spec` · check: `brain check --json` · development: `brain run` · production: `brain build`.

| Path | What goes there |
|---|---|
| `app.brain` | static document shell: `<head>`, site `<meta seo>`, skip link |
| `views/_layout.brain` | wraps every view: nav (every view is linked from it), session line |
| `views/` | routes (`about.brain` → `/about`, `404.brain`, `_offline.brain`); may export `load` |
| `comp/` · `ui/` | stateful components (with a colocated `.test.brain`) · stateless micro components |
| `channels/` `services/` `api/` `lib/` `server/` `content/` | see each README and its `brain add` command |
| `public/` | files served as is (icons, og.png); referenced ones get a content hash at build |
| `tokens.cssbrain` | design tokens: a `var(--x)` that does not exist is a compile error |
| `brain.json` | name, site URL, cache, SEO minimum score, budgets |
| `.brain_env` | variables per environment (never committed; `.brain_env.example` lists the keys) |

## Phases
- [ ] Describe the app in one paragraph (replace this list with your own phases)
- [ ] Views and navigation
- [ ] Data and server functions
- [ ] Tests and `brain doctor` exit 0
- [ ] `brain build` and deploy
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("brain-cli-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn blank_components_keep_props_tests_and_existing_files_without_example_state() {
        let app = tmp("blank-components");
        new_app(&app).unwrap();
        let options = AddOptions { props: "title:str count:num=0".into(), blank: true, ..Default::default() };
        let path = add_with_options(&app, "comp", "ContentPanel", &options).unwrap();
        let source = fs::read_to_string(&path).unwrap();
        assert!(source.contains("<slot />") && source.contains("{title}") && source.contains("{count}"));
        assert!(!source.contains("<script>") && !source.contains("<button") && !source.contains("<input") && !source.contains("<style>"));
        let (diags, _) = crate::compiler::check(&source, Path::new("comp/content-panel.brain"), &path);
        assert!(diags.is_empty(), "{}", crate::compiler::Diag::list_to_json(&diags));
        let test = fs::read_to_string(path.with_extension("test.brain")).unwrap();
        assert!(test.contains("title: 'Example'") && !test.contains("count: 0"));
        assert!(add_with_options(&app, "comp", "ContentPanel", &options).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), source);
        for kind in ["view", "ui", "channel", "locale", "auth", "resource"] {
            assert!(add_with_options(&app, kind, "rejected", &AddOptions { blank: true, ..Default::default() }).is_err(), "{kind}");
        }
        assert!(!app.join("views/rejected.brain").exists() && !app.join("channels/rejected.jsbrain").exists());
        fs::remove_dir_all(app).unwrap();
    }

    #[test]
    fn added_views_get_readable_nav_labels_and_guarded_ones_stay_out() {
        let app = tmp("nav-labels");
        new_app(&app).unwrap();
        add(&app, "view", "send-story", "").unwrap();
        add(&app, "view", "account/story-admin", "").unwrap(); // views/account/ has the starter's _guard.jsbrain
        let nav = fs::read_to_string(app.join("views/_layout.brain")).unwrap();
        assert!(nav.contains("<a href=\"/send-story\">Send story</a>"), "{nav}");
        assert!(!nav.contains("/account/story-admin"), "a guarded (noindex) view stays out of the public nav: {nav}");
        assert_eq!(nav_label("faq"), "Faq");
        fs::remove_dir_all(app).unwrap();
    }

    #[test]
    fn new_then_add() {
        let app = tmp("demo");
        let files = new_app(&app).unwrap();
        assert_eq!(files.len(), 55);
        assert!(app.join("design.brain.json").is_file());
        assert!(app.join("ui/card.brain").is_file());
        assert!(app.join("ui/header.brain").is_file());
        assert!(app.join("AGENTS.md").is_file());
        assert!(fs::read_to_string(app.join("AGENTS.md")).unwrap().contains("brain guide <topic>"));
        assert!(app.join("app.brain").is_file() && !app.join("index.html").exists());
        assert!(new_app(&app).is_err(), "must not overwrite a non-empty folder");
        assert_eq!(find_root(&app.join("views")), Some(app.clone()));
        let p = add(&app, "comp", "UserCard", "user:obj active:bool=false").unwrap();
        assert!(p.ends_with("comp/user-card.brain"));
        let body = fs::read_to_string(&p).unwrap();
        assert!(body.starts_with("<meta props=\"user:obj active:bool=false\">"));
        assert!(add(&app, "comp", "UserCard", "").is_err());
        fs::remove_dir_all(&app).unwrap();
    }

    #[test]
    fn generated_tests_supply_required_metadata_types_and_leave_defaults_and_optional_props_alone() {
        let app = tmp("required-test-props");
        new_app(&app).unwrap();
        let component = add(&app, "comp", "RequiredProps", "label:str count:num active:bool items:list options:obj done:fn data:any optional:str? defaulted:num=42").unwrap();
        let test = fs::read_to_string(component.with_extension("test.brain")).unwrap();
        assert!(test.contains("{ label: 'Example', count: 0, active: false, items: [], options: {}, done: () => {}, data: 'Example' }"), "{test}");
        assert!(!test.contains("optional:") && !test.contains("defaulted:"));
        assert!(brain_parse::parse(&test, Path::new("comp/required-props.test.brain")).is_ok());
        let missing = app.join("comp/missing.brain");
        assert!(write_test(&app, &missing).is_err());
        assert!(!missing.with_extension("test.brain").exists());
        fs::remove_dir_all(app).unwrap();
    }

    /// What the CLI generates must pass its own `brain check`: the LLM copies the example's defects (QA, Phase 0).
    #[test]
    fn templates_pass_check() {
        let app = tmp("clean");
        new_app(&app).unwrap();
        add(&app, "view", "settings", "id:num?").unwrap();
        let shell = fs::read_to_string(app.join("views/_layout.brain")).unwrap();
        assert!(shell.contains("<a href=\"/settings\">Settings</a>\n  </nav>"), "the new view is in the nav: {shell}");
        add(&app, "comp", "UserCard", "user:obj active:bool=false").unwrap();
        assert!(app.join("comp/user-card.test.brain").is_file(), "brain add comp creates its colocated test");
        add(&app, "micro", "chip", "label:str").unwrap();
        let mut files = Vec::new();
        crate::brain_files(&app, &mut files);
        files.retain(|f| !f.to_string_lossy().ends_with(".test.brain")); // tests are not components (brain check skips them too)
        assert_eq!(files.len(), 30, "app.brain + the scaffold's views/components (including brandbook) + 3 added");
        for f in &files {
            let src = fs::read_to_string(f).unwrap();
            let rel = f.strip_prefix(&app).unwrap();
            let (diags, _) = crate::compiler::check(&src, rel, f);
            assert!(diags.is_empty(), "{}: {}", rel.display(), crate::compiler::Diag::list_to_json(&diags));
        }
        fs::remove_dir_all(&app).unwrap();
    }

    #[test]
    fn module_generators_validate_and_preserve_files() {
        let root = tmp("modules"); new_app(&root).unwrap();
        let make = |kind, name, o| add_with_options(&root, kind, name, &o).unwrap_or_else(|e| panic!("{kind} {name}: {e}"));
        make("type", "User", AddOptions { fields: Some("id:num! email:email!".into()), ..Default::default() });
        let original = fs::read_to_string(root.join("types.jsbrain")).unwrap();
        make("type", "Order", AddOptions { fields: Some("id:num!".into()), ..Default::default() });
        assert!(fs::read_to_string(root.join("types.jsbrain")).unwrap().starts_with(&original));
        make("channel", "cart", AddOptions { store: Some("{items:[], count:0}".into()), ..Default::default() });
        make("channel", "events", AddOptions { bus: true, ..Default::default() });
        make("channel", "theme", AddOptions::default());
        make("service", "payments", AddOptions::default());
        make("server", "users-db", AddOptions::default());
        make("guard", "admin", AddOptions::default());
        make("api", "users", AddOptions { get: Some("[User]".into()), post: Some("User:User".into()), ..Default::default() });
        assert!(add_with_options(&root, "api", "users", &AddOptions { get: Some("list".into()), ..Default::default() }).is_err());
        assert!(add_with_options(&root, "type", "User", &AddOptions { fields: Some("id:num!".into()), ..Default::default() }).is_err());
        assert!(fs::read_to_string(root.join("api/users.jsbrain")).unwrap().contains("'[User]'"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn module_generators_reject_untrusted_options_without_writing() {
        let root = tmp("module-invalid"); new_app(&root).unwrap();
        for value in ["run()", "{}; export default {}", "{x: fetch('/private')}", "{[run()]:1}", "{__proto__:{}}", "{nested:{constructor:1}}"] {
            assert!(add_with_options(&root, "channel", "bad", &AddOptions { store: Some(value.into()), ..Default::default() }).is_err(), "{value}");
        }
        for name in ["../outside", "x/y", "..", "/tmp/escape"] {
            assert!(add_with_options(&root, "server", name, &AddOptions::default()).is_err());
        }
        assert!(add_with_options(&root, "service", "bad", &AddOptions { bus: true, ..Default::default() }).is_err());
        assert!(add_with_options(&root, "channel", "bad", &AddOptions { bus: true, key: true, ..Default::default() }).is_err());
        assert!(add_with_options(&root, "api", "bad", &AddOptions { get: Some("NoSuchType".into()), ..Default::default() }).is_err());
        assert!(add_with_options(&root, "type", "Bad", &AddOptions { fields: Some("x:num x:str".into()), ..Default::default() }).is_err());
        assert!(!root.join("channels/bad.jsbrain").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn module_type_lock_is_nonblocking_and_released() {
        let root = tmp("module-lock"); new_app(&root).unwrap();
        add_with_options(&root, "type", "First", &AddOptions { fields: Some("id:num!".into()), ..Default::default() }).unwrap();
        let lock = fs::OpenOptions::new().read(true).write(true).open(root.join("types.jsbrain")).unwrap();
        lock.try_lock().unwrap();
        let options = AddOptions { fields: Some("id:num!".into()), ..Default::default() };
        assert!(add_with_options(&root, "type", "Second", &options).unwrap_err().contains("active"));
        // Explicit: a process another test is forking holds a copy of this descriptor until its exec, and a plain close
        // leaves the lock with that copy.
        lock.unlock().unwrap();
        drop(lock);
        add_with_options(&root, "type", "Second", &options).unwrap();
        assert!(!root.join(".brain-add-type.lock").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn module_generator_refuses_symlink_directories() {
        let root = tmp("module-symlink"); new_app(&root).unwrap();
        fs::remove_dir_all(root.join("services")).unwrap();
        std::os::unix::fs::symlink(root.join("lib"), root.join("services")).unwrap();
        assert!(add_with_options(&root, "service", "escape", &AddOptions::default()).unwrap_err().contains("symlinks"));
        assert!(!root.join("lib/escape.jsbrain").exists());
        fs::remove_dir_all(root).unwrap();
    }

    /// Every reasonable text/background pair of the scaffold tokens passes B0408 (QA: the LLM could not find a valid pair).
    #[test]
    fn scaffold_tokens_contrast() {
        // Exactly the names from SPEC.md §CSS: the LLM only knows those.
        for t in ["space-1", "space-2", "space-3", "space-4", "space-5", "space-6", "radius", "font", "fg", "muted", "bg", "surface", "line", "accent", "on-accent", "ok", "bad", "radius-sm", "radius-lg", "glass", "glass-edge", "shadow", "scrim"] {
            assert!(TOKENS_CSS.contains(&format!("--{t}:")), "missing --{t}");
        }
        assert!(!TOKENS_CSS.contains("--sp-"));
        let tok = |name: &str| {
            let start = TOKENS_CSS.find(&format!("--{name}:")).unwrap() + name.len() + 3;
            let v = TOKENS_CSS[start..].split(';').next().unwrap().trim();
            brain_check::parse_hex(v).unwrap_or_else(|| panic!("--{name} is not hex: {v}"))
        };
        // every text token on every surface it can sit on; --line is a border, but body text (fg, muted) still
        // passes on it because a muted hint inside a bordered chip lands there (QA gate regression, #164)
        let text = ["fg", "muted", "accent", "ok", "bad"];
        let mut pairs: Vec<(&str, &str)> = text.iter().flat_map(|t| [(*t, "bg"), (*t, "surface")]).collect();
        pairs.extend([("fg", "line"), ("muted", "line"), ("on-accent", "accent"), ("on-accent", "ok"), ("on-accent", "bad")]);
        for (fg, bg) in pairs {
            let r = brain_check::contrast_ratio(tok(fg), tok(bg));
            assert!(r >= 4.5, "--{fg} on --{bg}: {r:.2}");
        }
    }

    #[test]
    fn new_app_in_exact_folder() {
        let dir = tmp("exact");
        fs::create_dir_all(dir.join(".git")).unwrap();
        new_app_named(&dir, "habits").unwrap();
        assert!(dir.join("app.brain").is_file(), "the app root is `dir` itself");
        assert!(fs::read_to_string(dir.join("app.brain")).unwrap().contains("<title>habits</title>"));
        assert!(new_app_named(&dir, "habits").unwrap_err().contains("not empty"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn props_errors_have_fix() {
        assert!(validate_props("n:int").unwrap_err().contains("fix"));
        assert!(validate_props("n").unwrap_err().contains("n:str"));
        assert_eq!(validate_props(" a:num=0  b:str? ").unwrap(), "a:num=0 b:str?");
        assert!(validate_props("a:bool?=false").unwrap_err().contains("a:bool=false"));
        // SPEC: `value:str~` is a bindable prop; `~` goes before `?` and before a default, as `<meta props>` parses it.
        assert_eq!(validate_props("value:str~ open:bool~=false note:str~?").unwrap(), "value:str~ open:bool~=false note:str~?");
        assert!(validate_props("value:str?~").unwrap_err().contains("value:str~?"));
        assert!(validate_props("value:str~~").is_err());
        assert!(validate_props("v:bool~?=false").unwrap_err().contains("v:bool~=false"));
        // Quoted defaults keep their spaces and land single-quoted inside `<meta props="…">`.
        assert_eq!(validate_props("text:str label:str='Copy prompt'").unwrap(), "text:str label:str='Copy prompt'");
        assert_eq!(validate_props("label:str=\"Copy\"").unwrap(), "label:str='Copy'");
        assert_eq!(validate_props("label:str=Copy").unwrap(), "label:str='Copy'");
        assert_eq!(validate_props("n:num=0 tags:list=['a b', 'c']").unwrap(), "n:num=0 tags:list=['a b', 'c']");
        assert!(validate_props("label:str='Copy").unwrap_err().contains("unclosed"));
    }

    /// A component generated with a bindable prop passes its own check (the prop is accepted by `<meta props>`).
    #[test]
    fn add_comp_with_a_bindable_prop() {
        let app = tmp("bindable");
        new_app(&app).unwrap();
        let p = add(&app, "comp", "Captcha", "value:str~").unwrap();
        let body = fs::read_to_string(&p).unwrap();
        assert!(body.starts_with("<meta props=\"value:str~\">"), "{body}");
        let c = brain_parse::parse(&body, Path::new("comp/captcha.brain")).unwrap();
        assert!(c.props.iter().any(|p| p.name == "value" && p.bindable));
        let (ctx, _) = brain_check::load_ctx(&p, &c);
        let errors: Vec<_> = brain_check::check(&c, &ctx).into_iter().filter(|d| !d.is_warning()).collect();
        assert!(errors.is_empty(), "{errors:?}");
        fs::remove_dir_all(&app).unwrap();
    }
}

#[cfg(test)]
mod prop_type_aliases {
    #[test]
    fn js_type_names_become_the_spec_types() {
        assert_eq!(super::validate_props("items:arr rows:array~ n:number? on:function").unwrap(), "items:list rows:list~ n:num? on:fn");
        assert_eq!(super::validate_props("tags:list=[]").unwrap(), "tags:list=[]");
        assert!(super::validate_props("x:widget").is_err());
    }
}

#[cfg(test)]
mod obj_samples {
    #[test]
    fn an_obj_prop_sample_follows_what_the_component_reads() {
        let src = "<meta props=\"hist:obj\">\n<p>{hist.rows.length} {hist.title} {hist.stats?.avg.toFixed(1)}</p>\n{#each hist.items as it}<i>{it}</i>{/each}";
        assert_eq!(super::obj_sample("hist", src), "{ items: [], rows: [], stats: { avg: 0 }, title: 'Example' }");
        assert_eq!(super::obj_sample("user", "<meta props=\"user:obj\">\n<p>hi</p>"), "{}");
        assert_eq!(super::obj_sample("u", "<p>{users.length} {u}</p>"), "{}", "a longer name that starts with it is not it");
    }
}
