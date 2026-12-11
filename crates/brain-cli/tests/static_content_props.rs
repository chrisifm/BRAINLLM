//! Two `--static` content regressions:
//! - a component attribute spelled like a `brain:content` import (`<List entries={props.entries} />` beside
//!   `import { entries } from 'brain:content'`) is a prop key, not a use: the import stays in `load` and the build
//!   does not fail with "imports `brain:content`: Browser dependency".
//! - a frontmatter list item in quotes keeps its commas: `x: ["a, b", "c"]` is two items, not three.
use std::process::{Command, Stdio};

fn brain(dir: &std::path::Path, args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_brain")).args(args).current_dir(dir).env("NO_COLOR", "1").stdin(Stdio::null()).output().unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn a_prop_named_like_a_content_import_builds_and_quoted_list_items_keep_their_commas() {
    let tmp = std::env::temp_dir().join(format!("bcprops-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    assert!(brain(&tmp, &["new", "site", "--static"]).0);
    let dir = tmp.join("site");
    let (ok, out) = brain(&dir, &["add", "collection", "blog"]);
    assert!(ok, "{out}");
    std::fs::write(
        dir.join("content/blog/quoted.md"),
        "---\ntitle: Quoted list items\ndescription: A note whose list items carry commas inside quotes.\ndate: 2026-01-02\nparts: [\"one, two\", \"three\"]\n---\n\nBody.\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("comp/entry-list.brain"),
        "<meta props=\"entries:list pages:obj?\">\n<ul>{#each props.entries as e (e.slug)}<li><a href={e.url}>{e.title}</a> <span data-parts={e.parts ? e.parts.length : 0}>parts</span></li>{/each}</ul>\n",
    )
    .unwrap();
    let home = std::fs::read_to_string(dir.join("views/home.brain")).unwrap().replacen(
        "<main class=\"page\">",
        "<script>\n  import { entries, page } from 'brain:content'\n  import EntryList from '../comp/entry-list.brain'\n  export async function load() {\n    return { entries: entries('blog'), pages: page('blog', 1) }\n  }\n</script>\n\n<main class=\"page\">\n  <EntryList entries={props.entries} pages={props.pages} />",
        1,
    );
    std::fs::write(dir.join("views/home.brain"), home).unwrap();
    let (ok, b) = brain(&dir, &["build", "--progress=off", "--site", "https://example.com"]);
    assert!(ok && !b.contains("Browser dependency"), "{b}");
    let html = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
    assert!(html.contains("data-parts=\"2\""), "a quoted item keeps its comma: {html}");
    for js in std::fs::read_dir(dir.join("dist")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "js")) {
        assert!(!std::fs::read_to_string(&js).unwrap().contains("brain:content"), "{}", js.display());
    }
    let _ = std::fs::remove_dir_all(&tmp);
}
