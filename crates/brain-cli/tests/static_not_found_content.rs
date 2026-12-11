//! A static site's `views/404.brain` may list build-time content: a `load` that only reads `brain:content` runs once
//! in the build, like any literal page, instead of failing with "dynamic route `*` needs paths()".
use std::process::{Command, Stdio};

fn brain(dir: &std::path::Path, args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_brain")).args(args).current_dir(dir).env("NO_COLOR", "1").stdin(Stdio::null()).output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn a_static_not_found_page_lists_build_time_content() {
    let tmp = std::env::temp_dir().join(format!("b404c-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    assert!(brain(&tmp, &["new", "site", "--static"]).0);
    let dir = tmp.join("site");
    let (ok, out) = brain(&dir, &["add", "collection", "blog"]);
    assert!(ok, "{out}");
    let page = std::fs::read_to_string(dir.join("views/404.brain")).unwrap().replace(
        "<main class=\"page\">",
        "<script>\n  import { page } from 'brain:content'\n  export async function load() {\n    return page('blog', 1)\n  }\n</script>\n\n<main class=\"page\">\n  <ul>{#each props.entries as e (e.slug)}<li><a href={e.url}>{e.title}</a></li>{/each}</ul>",
    );
    std::fs::write(dir.join("views/404.brain"), page).unwrap();
    let (ok, b) = brain(&dir, &["build", "--progress=off", "--site", "https://example.com"]);
    assert!(ok && !b.contains("needs paths()"), "{b}");
    let html = std::fs::read_to_string(dir.join("dist/404.html")).unwrap();
    assert!(html.contains("href=\"/blog/hello-world") && html.contains("Page not found"), "prerendered with its entries: {html}");
    assert!(html.contains("@layer brain,reset") && html.contains("@layer brain{"), "every page carries the framework's mobile base");
    let _ = std::fs::remove_dir_all(&tmp);
}
