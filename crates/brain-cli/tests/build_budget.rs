//! Budgets are a build gate, including JSON/progress-off output modes.
use std::process::{Command, Stdio};
use std::path::Path;
use brain_mcp::Json;
fn run(root: &Path, args: &[&str], expected: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_brain")).args(args).current_dir(root).stdin(Stdio::null()).output().unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    assert_eq!(out.status.success(), expected, "{args:?}: {stdout} {}", String::from_utf8_lossy(&out.stderr));
    if expected { stdout } else { stdout + &String::from_utf8_lossy(&out.stderr) }
}
#[test]
fn build_budget_measures_output_and_fails_when_route_exceeds_it() {
    let root = std::env::temp_dir().join(format!("brain-budget-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    run(&root, &["new", "app"], true);
    let app = root.join("app");
    let config = std::fs::read_to_string(app.join("brain.json")).unwrap();
    let set_budget = |budget: &str| {
        let Json::Obj(mut entries) = Json::parse(&config).unwrap() else { panic!("object config") };
        entries.retain(|(name,_)| name != "budget");
        entries.push(("budget".into(), Json::parse(budget).unwrap()));
        std::fs::write(app.join("brain.json"), Json::Obj(entries).stringify()).unwrap();
    };
    set_budget(r#"{"viewKB":100000}"#);
    let out = Json::parse(run(&app, &["build", "--json", "--progress=off"], true).trim()).unwrap();
    let Json::Arr(rows) = out.get("report").unwrap() else { panic!("report array") };
    for row in rows {
        let route = row.get("route").unwrap().as_str().unwrap();
        // Exact emitted HTML transfer bytes, including the raw fallback when gzip is absent.
        let rel = if route == "/" { "index.html".into() } else { format!("{}/index.html", route.trim_matches('/')) };
        let path = app.join("dist").join(rel);
        if !path.exists() { continue; }
        let raw = std::fs::metadata(&path).unwrap().len();
        let gz = std::fs::metadata(format!("{}.gz", path.display())).map(|m| m.len()).unwrap_or(raw);
        assert_eq!(row.get("htmlGz"), Some(&Json::Num(gz.min(raw) as f64)));
    }
    set_budget(r#"{"viewKB":0}"#);
    assert!(run(&app, &["build", "--json", "--progress=off"], false).contains("budget.viewKB exceeded on /"));
    // Only over budget: dist/ is complete, and the exit code (4, not 2) lets a deploy script tell it apart.
    let over = Command::new(env!("CARGO_BIN_EXE_brain")).args(["build", "--progress=off"]).current_dir(&app).stdin(Stdio::null()).output().unwrap();
    assert_eq!(over.status.code(), Some(4), "{}", String::from_utf8_lossy(&over.stderr));
    assert!(app.join("dist/index.html").exists());
    set_budget(r#"{"mountMs":16}"#);
    assert!(run(&app, &["build", "--progress=off"], false).contains("requires browser measurements"));
    set_budget(r#"{"heapMB":20}"#);
    assert!(run(&app, &["build", "--progress=off"], false).contains("requires browser measurements"));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_site_outside_the_socket_origins_is_named_with_its_environment() {
    let root = std::env::temp_dir().join(format!("brain-socket-origin-cli-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    run(&root, &["new", "app"], true);
    let app = root.join("app");
    let config = std::fs::read_to_string(app.join("brain.json")).unwrap();
    let config = config.replacen('{', "{\"backend\":{\"origins\":[\"https://listed.dev\"],\"sockets\":{\"allowedOrigins\":[\"https://listed.dev\"]}},", 1);
    std::fs::write(app.join("brain.json"), config).unwrap();
    let out = run(&app, &["build", "--site", "https://other.dev", "--progress=off"], false);
    assert!(out.contains("https://other.dev") && out.contains("https://listed.dev") && out.contains("`production` build"), "{out}");
}

/// `staticOutput.compression: "fast"` only changes how long a build takes: a page its fast gzip puts over budget.viewKB
/// is measured and served with the smallest gzip, so a budget the `small` build passes never fails in `fast`.
#[test]
fn fast_compression_never_fails_a_budget_the_small_build_passes() {
    let root = std::env::temp_dir().join(format!("brain-budget-fast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    run(&root, &["new", "site", "--static"], true);
    let app = root.join("site");
    // long repetitive markup, where a bounded lazy parse compresses worse than the optimal one
    let home = std::fs::read_to_string(app.join("views/home.brain")).unwrap();
    let rows: String = (0..800).map(|i| format!("  <p>Lesson {i} repeats the same short note about subject {} of the course.</p>\n", i % 7)).collect();
    std::fs::write(app.join("views/home.brain"), home.replacen("</main>", &format!("{rows}</main>"), 1)).unwrap();
    let config = std::fs::read_to_string(app.join("brain.json")).unwrap();
    let set = |compression: &str, view_kb: f64| {
        let Json::Obj(mut entries) = Json::parse(&config).unwrap() else { panic!("object config") };
        entries.retain(|(name, _)| name != "budget" && name != "staticOutput");
        entries.push(("staticOutput".into(), Json::Obj(vec![("compression".into(), Json::str(compression))])));
        entries.push(("budget".into(), Json::Obj(vec![("viewKB".into(), Json::Num(view_kb))])));
        std::fs::write(app.join("brain.json"), Json::Obj(entries).stringify()).unwrap();
    };
    // the small build's exact view total, from its own budget message
    set("small", 0.0);
    let out = run(&app, &["build", "--progress=off"], false);
    let at = out.find("budget.viewKB exceeded on /: ").unwrap_or_else(|| panic!("{out}")) + "budget.viewKB exceeded on /: ".len();
    let small: f64 = out[at..].split(' ').next().unwrap().parse().unwrap();
    set("small", small / 1024.0);
    run(&app, &["build", "--progress=off"], true);
    set("fast", small / 1024.0);
    run(&app, &["build", "--progress=off"], true);
    // what the report measures is what is served
    let out = Json::parse(run(&app, &["build", "--json", "--progress=off"], true).trim()).unwrap();
    let Json::Arr(rows) = out.get("report").unwrap() else { panic!("report array") };
    let home = rows.iter().find(|r| r.get("route").and_then(Json::as_str) == Some("/")).unwrap();
    let gz = std::fs::metadata(app.join("dist/index.html.gz")).unwrap().len();
    assert_eq!(home.get("htmlGz"), Some(&Json::Num(gz as f64)));
    std::fs::remove_dir_all(root).unwrap();
}
