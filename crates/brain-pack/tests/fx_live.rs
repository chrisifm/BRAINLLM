//! A prerendered view without `load` whose effect sets its state must mount on load: as an island it waited for the
//! first user event and stayed in its initial state (reported on 0.10.51 with a view that read localStorage in fx).
use std::path::{Path, PathBuf};

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn prerendered_view_without_load_runs_its_effect_on_load() {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let scratch = Scratch(
        std::env::temp_dir().join(format!("brain-pack-fx-live-{}-{stamp}", std::process::id())),
    );
    let root = &scratch.0;
    std::fs::create_dir_all(root.join("views")).unwrap();
    std::fs::write(root.join("app.brain"),
        "<html lang=\"en\"><head><meta charset=\"utf-8\"><title>Saved</title></head><body><slot /></body></html>").unwrap();
    std::fs::write(root.join("views/index.brain"),
        "<meta seo title=\"Saved\" description=\"A view without load that reads browser state in an effect.\" robots=\"noindex\">\n<script>\nlet ready = sig(false)\nfx(() => { ready = true })\n</script>\n<main>{#if ready}<p>ok</p>{:else}<p>loading</p>{/if}</main>").unwrap();
    let runtime = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../runtime");
    let siblings = std::fs::read_dir(&runtime)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            path.extension().is_some_and(|ext| ext == "js")
                && !["brain.js", "brain-dev.js", "brain-inspect.js"]
                    .iter()
                    .any(|name| path.ends_with(name))
        })
        .map(|path| {
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(path).unwrap(),
            )
        })
        .collect();
    let compile = |source: &str, path: &Path| {
        let options = brain_codegen::Options {
            dev: false,
            root: Some(root.clone()),
            ..Default::default()
        };
        let output = brain_codegen::compile_with(source, path, &options)
            .map_err(|diags| format!("{}: {diags:?}", path.display()))?;
        assert!(output.js.contains("fx("), "an effect is never folded inline: {}", output.js);
        Ok(brain_pack::Unit {
            js: output.js,
            css: output.css,
            server_js: output.server_js,
            server: output.server, server_fns: output.server_fns,
        })
    };
    let input = brain_pack::Input {
        root: root.clone(),
        compile: &compile,
        runtime_core: brain_min::minify_runtime_core(
            &std::fs::read_to_string(runtime.join("brain.js")).unwrap(),
        )
        .unwrap(),
        runtime_siblings: siblings,
        layer_order: String::new(),
        minify: true,
        site: None,
        shim: std::fs::read_to_string(runtime.join("shim/dom.js")).ok(),
        generator: String::new(),
        server_module: None,
        cache: Default::default(),
        server_mjs: None,
        progress: None,
        post: None,
    };
    let output = brain_pack::build(
        &input,
        &[("/".into(), "views/index.brain".into())],
        &|_| vec![],
        &|_| vec![],
    )
    .unwrap();
    let html = &output.files["index.html"];
    assert!(html.contains("e.$d=m("), "a view whose effect runs at script time must mount on load: {html}");
    assert!(!html.contains("import{h}"), "the effect must not wait for island activation: {html}");
    assert!(!html.contains("brain-zero-js"), "the effect needs the view's JavaScript: {html}");
}
