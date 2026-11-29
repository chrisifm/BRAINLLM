//! A prerendered page that mounts on load (here it reads `online()`) gets its build-time `load` props from a
//! `<script type="application/json" id="brain-props">` block: its module script is the same on every page of the
//! view, so the static CSP lists one hash for it instead of one per page (an 82 KB header emptied pages over HTTP/2).
mod support;
use std::path::{Path, PathBuf};

const FEED: &str = r#"<meta seo title={`Feed ${props.id}`} description="One feed">
<script>
export async function paths() { return [{ id: 'a' }, { id: 'b' }] }
export async function load(ctx) { return { id: ctx.params.id, note: '<' + '/script><b>x</b>' } }
</script>
<main><h1>Feed {props.id}</h1><p>{props.note}</p><output>{online() ? 'on' : 'off'}</output></main>"#;

fn app() -> PathBuf {
    let d = std::env::temp_dir().join(format!("brain-pack-inline-props-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("views/feed")).unwrap();
    std::fs::write(d.join("app.brain"), "<html lang=\"en\"><head><meta charset=\"utf-8\"><title>App</title></head><body><slot /></body></html>").unwrap();
    std::fs::write(d.join("views/feed/[id].brain"), FEED).unwrap();
    d.canonicalize().unwrap()
}

#[test]
fn pages_of_one_view_share_their_mount_script() {
    if std::process::Command::new(std::env::var("BRAIN_NODE").unwrap_or_else(|_| "node".into())).arg("-v").output().is_err() {
        eprintln!("skipped: no Node");
        return;
    }
    let root = app();
    let rt = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
    let core = brain_min::minify_runtime_core(&std::fs::read_to_string(rt.join("brain.js")).unwrap()).unwrap();
    let r2 = root.clone();
    let compile = move |src: &str, rel: &Path| -> Result<brain_pack::Unit, String> {
        let opts = brain_codegen::Options { dev: false, root: Some(r2.clone()), ..Default::default() };
        let o = brain_codegen::compile_with(src, rel, &opts).map_err(|d| format!("{}: {:?}", rel.display(), d.iter().map(|x| &x.msg).collect::<Vec<_>>()))?;
        Ok(brain_pack::Unit { js: o.js, css: o.css, server_js: o.server_js, server: o.server, server_fns: o.server_fns })
    };
    let r3 = root.clone();
    let server = move |rel: &str| -> Result<(String, String), String> {
        let src = std::fs::read_to_string(r3.join(rel)).map_err(|e| e.to_string())?;
        let opts = brain_codegen::Options { dev: false, root: Some(r3.clone()), ..Default::default() };
        let o = brain_codegen::compile_with(&src, Path::new(rel), &opts).map_err(|_| "compile".to_string())?;
        let f = r3.join(".brain/test-server").join(format!("{}.mjs", rel.replace('/', "_")));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        let code = brain_pack::rewrite_imports(&o.server_js, &mut support::runtime_specifier)?;
        std::fs::write(&f, &code).unwrap();
        Ok((format!("file://{}", f.to_string_lossy().replace('[', "%5B").replace(']', "%5D")), code))
    };
    let input = brain_pack::Input {
        root: root.clone(),
        compile: &compile,
        runtime_core: core,
        runtime_siblings: std::fs::read_dir(&rt)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "js") && !p.ends_with("brain.js") && !p.ends_with("brain-dev.js") && !p.ends_with("brain-inspect.js"))
            .map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).unwrap()))
            .collect(),
        layer_order: String::new(),
        minify: true,
        site: Some("https://example.dev".into()),
        shim: std::fs::read_to_string(rt.join("shim/dom.js")).ok(),
        generator: String::new(),
        server_module: Some(&server),
        cache: Default::default(),
        server_mjs: None,
        progress: None,
        post: None,
    };
    let views = vec![("/feed/:id".to_string(), "views/feed/[id].brain".to_string())];
    let out = brain_pack::build(&input, &views, &|_| vec![], &|_| vec![]).unwrap_or_else(|e| panic!("{e}"));
    let (a, b) = (&out.files["feed/a/index.html"], &out.files["feed/b/index.html"]);
    assert!(a.contains("<h1>Feed a") && a.contains("e.$d=m("), "the page is prerendered and mounts on load: {a}\n{:?}", out.warnings);
    assert!(a.contains("<script type=\"application/json\" id=\"brain-props\">{\"id\":\"a\""), "{a}");
    assert!(a.contains("P=JSON.parse(document.getElementById('brain-props').textContent)"), "the mount reads the block: {a}");
    assert!(!a.contains("\"note\":\"</script>") && a.contains("\\u003c/script\\u003e"), "props are escaped for HTML: {a}");
    let (sa, sb) = (brain_pack::cache::inline_javascript(a), brain_pack::cache::inline_javascript(b));
    assert!(!sa.is_empty() && sa == sb, "one CSP hash serves every page of the view:\n{sa:?}\n{sb:?}");
    let _ = std::fs::remove_dir_all(&root);
}
