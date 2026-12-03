//! Audit and build step over small in-memory sites.

use brain_seo::{Config, Level, Page, Site, audit, finish};

/// A per-test, per-process scratch directory, emptied first so a crashed earlier run cannot leak files into this one.
fn fresh_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("brain-seo-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

const LONG: &str = "Teams plan their week with this offline task planner. ";

fn page(route: &str, title: &str, desc: &str, body: &str) -> Page {
    let canonical = format!("https://acme.dev{}", if route == "/" { "/" } else { route });
    Page {
        route: route.into(),
        file: if route == "/" {
            "index.html".into()
        } else {
            format!("{}/index.html", route.trim_matches('/'))
        },
        html: format!(
            "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>{title}</title><meta name=\"description\" content=\"{desc}\">\
<link rel=\"canonical\" href=\"{canonical}\"><meta property=\"og:title\" content=\"{title}\"><meta property=\"og:image\" content=\"https://acme.dev/og.png\"></head>\
<body><nav><a href=\"/\">Home</a> <a href=\"/pricing\">Pricing</a> <a href=\"/blog/offline-task-planner\">Blog</a></nav><main>{body}</main></body></html>"
        ),
        ..Page::default()
    }
}

fn cfg() -> Config {
    Config {
        site: Some("https://acme.dev".into()),
        name: Some("Acme".into()),
        ..Config::default()
    }
}

fn good_site() -> Vec<Page> {
    let words = LONG.repeat(40);
    vec![
        page(
            "/",
            "Acme — offline task planner for small teams",
            "Plan the week, assign tasks and track progress offline. Free for small teams of up to ten people.",
            &format!("<h1>Acme</h1><p>{words} See <a href=\"/pricing\">pricing</a>.</p>"),
        ),
        page(
            "/pricing",
            "Pricing — Acme offline task planner for teams",
            "Simple pricing for the offline task planner: free for small teams, one flat price for larger ones.",
            &format!(
                "<h1>Pricing</h1><p>{words} Read the <a href=\"/blog/offline-task-planner\">guide</a>.</p><h2 id=\"faq\">FAQ</h2>"
            ),
        ),
        Page {
            keyword: Some("offline task planner".into()),
            ..page(
                "/blog/offline-task-planner",
                "How an offline task planner keeps teams moving",
                "Why an offline task planner beats a web-only tool when the network drops, with a setup checklist.",
                &format!(
                    "<h1>Why an offline task planner</h1><p>An offline task planner keeps working without network. {words} <a href=\"/pricing#faq\">Questions</a></p>"
                ),
            )
        },
    ]
}

#[test]
fn isolated_output_audit_uses_candidate_pages_without_reading_or_mutating_live_output() {
    let root = fresh_dir("isolated-audit");
    std::fs::write(root.join("brain.json"), r#"{"site":"https://acme.dev","name":"Acme"}"#).unwrap();
    let candidate = root.join("candidate");
    for page in good_site() {
        let path = candidate.join(&page.file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, page.html).unwrap();
    }
    std::fs::create_dir_all(root.join("dist")).unwrap();
    let live = "<a href='/live-output-missing'>Old live output</a>";
    std::fs::write(root.join("dist/index.html"), live).unwrap();
    let (code, out) = brain_seo::audit_output(&root, &candidate);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("live-output-missing") && !out.contains("staleDist"), "{out}");
    assert_eq!(std::fs::read_to_string(root.join("dist/index.html")).unwrap(), live);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_complete_page_scores_100() {
    let c = cfg();
    let pages = good_site();
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    for p in &r.pages {
        assert_eq!(p.score, Some(100), "{}: {:?}", p.route, p.findings);
    }
    assert!(r.ok());
}

#[test]
fn missing_basics_lower_the_score() {
    let c = cfg();
    let mut pages = good_site();
    pages[1].html = pages[1]
        .html
        .replace(
            "<title>Pricing — Acme offline task planner for teams</title>",
            "",
        )
        .replace("<h1>Pricing</h1>", "<h1>A</h1><h1>B</h1><h4>Deep</h4>");
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let p = &r.pages[1];
    let codes: Vec<&str> = p.findings.iter().map(|f| f.code).collect();
    assert!(
        codes.contains(&"B1801") && codes.contains(&"B1805") && codes.contains(&"B1806"),
        "{codes:?}"
    );
    let score = p.score.unwrap();
    assert!(score < 85, "{score}");
    assert!(!r.ok(), "B1801 is an error");
    assert!(r.text().contains("B1801"));
}

#[test]
fn intentional_absolute_external_navigation_can_share_the_site_origin() {
    let c = cfg();
    let mut pages = good_site();
    pages[0].html = pages[0].html.replace("</main>", "<a rel='noopener EXTERNAL' href='https://acme.dev/live-only/'>Live site</a><a rel='external' href='/relative-missing/'>Broken relative</a><a href='https://acme.dev/absolute-missing/'>Broken absolute</a></main>");
    let report = audit(&Site { cfg: &c, pages: &pages, routes: &[], assets: &[], redirects: &[], images: &[], i18n: None });
    let broken: Vec<_> = report.errors().filter(|(_, finding)| finding.code == "B1819").map(|(_, finding)| finding.msg.clone()).collect();
    assert_eq!(broken.len(), 2, "{broken:?}");
    assert!(broken.iter().any(|message| message.contains("/relative-missing/")));
    assert!(broken.iter().any(|message| message.contains("/absolute-missing/")));
    assert!(!broken.iter().any(|message| message.contains("live-only")));
}

#[test]
fn broken_links_and_anchors_are_errors() {
    let c = cfg();
    let mut pages = good_site();
    pages[0].html = pages[0].html.replace("</main>", "<a href=\"/nope\">x</a><a href=\"/pricing#missing\">y</a><a href=\"#top\">up</a><a href=\"/users/7\">u</a><a href=\"https://other.dev/\">ext</a><a href=\"https://acme.dev/pricing\">abs</a></main>");
    let routes = vec!["/users/:id".to_string()];
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &routes,
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let errs: Vec<String> = r
        .errors()
        .map(|(route, f)| format!("{route} {} {}", f.code, f.msg))
        .collect();
    assert_eq!(errs.len(), 2, "{errs:?}");
    assert!(errs[0].contains("B1819") && errs[0].contains("/nope"));
    assert!(errs[1].contains("B1820") && errs[1].contains("missing"));
}

#[test]
fn orphans_duplicates_and_cannibalization() {
    let c = cfg();
    let mut pages = good_site();
    let mut lonely = page(
        "/lonely",
        "Pricing — Acme offline task planner for teams",
        "Unique enough description for the lonely page that nobody links to from anywhere else.",
        "<h1>Lonely</h1>",
    );
    lonely.keyword = Some("Offline Task Planner".into());
    pages.push(lonely);
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let codes = |i: usize| {
        r.pages[i]
            .findings
            .iter()
            .map(|f| f.code)
            .collect::<Vec<_>>()
    };
    assert!(codes(3).contains(&"B1813"), "orphan: {:?}", codes(3));
    assert!(
        codes(3).contains(&"B1814") && codes(1).contains(&"B1814"),
        "duplicate title"
    );
    assert!(
        codes(3).contains(&"B1817") && codes(2).contains(&"B1817"),
        "same keyword"
    );
    assert!(!codes(0).contains(&"B1813"), "home is never an orphan");
}

#[test]
fn keyword_placement() {
    let c = cfg();
    let mut pages = good_site();
    pages[2].keyword = Some("kanban board".into());
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let kw: Vec<&str> = r.pages[2]
        .findings
        .iter()
        .filter(|f| f.code == "B1816")
        .map(|f| f.msg.as_str())
        .collect();
    assert_eq!(
        kw.len(),
        5,
        "title, h1, first paragraph, description and URL: {kw:?}"
    );
    // the description is the snippet: a keyword missing only there is reported, with an exact fix
    let mut pages = good_site();
    pages[2].html = pages[2].html.replace(
        "Why an offline task planner beats a web-only tool",
        "Why working offline beats a web-only tool",
    );
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let kw: Vec<(&str, &str)> = r.pages[2]
        .findings
        .iter()
        .filter(|f| f.code == "B1816" && f.level == Level::Warning)
        .map(|f| (f.msg.as_str(), f.fix.as_str()))
        .collect();
    assert_eq!(
        kw,
        [(
            "focus keyword \"offline task planner\" is not in the description",
            "write the exact words \"offline task planner\" into the `description=` of <meta seo>, worded naturally"
        )]
    );
    // the home page is "/": its URL never carries the query, so it is not asked to
    let mut pages = good_site();
    assert_eq!(pages[0].route, "/");
    pages[0].keyword = Some("kanban board".into());
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let home: Vec<&str> = r.pages[0]
        .findings
        .iter()
        .filter(|f| f.code == "B1816")
        .map(|f| f.msg.as_str())
        .collect();
    assert!(!home.is_empty() && !home.iter().any(|m| m.ends_with("URL")), "{home:?}");
}

#[test]
fn topic_coherence_without_keyword() {
    let c = cfg();
    let words = LONG.repeat(40);
    let body = format!("<h1>Offline task planner</h1><p>{words} See <a href=\"/\">home</a>.</p>");
    let desc = "An offline task planner for small teams: plan the week and track progress without a network.";
    let run = |title: &str, desc: &str, keyword: Option<&str>| {
        let mut pages = good_site();
        pages[1] = Page { keyword: keyword.map(Into::into), ..page("/planner", title, desc, &body) };
        let r = audit(&Site { cfg: &c, pages: &pages, routes: &[], assets: &[], redirects: &[], images: &[], i18n: None });
        r.pages[1]
            .findings
            .iter()
            .filter(|f| f.code == "B1836")
            .map(|f| (f.level, f.msg.clone(), f.fix.clone()))
            .collect::<Vec<_>>()
    };
    let off = run("Home", desc, None);
    assert_eq!(off.len(), 1, "{off:?}");
    assert_eq!(off[0].0, Level::Info);
    assert_eq!(off[0].1, "the title does not name the page topic \"Offline task planner\" (its H1)");
    assert!(off[0].2.contains("`title=`") && off[0].2.contains("\"Offline task planner\""), "{}", off[0].2);
    assert!(run("Offline task planner — Acme", desc, None).is_empty());
    // the description is checked the same way
    let d = run("Offline task planner — Acme", "Plan the week and track progress without a network, free for small teams.", None);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].1.starts_with("the description"));
    // with a keyword, B1816 owns placement and B1836 stays silent
    assert!(run("Home", desc, Some("offline task planner")).is_empty());
}

#[test]
fn cli_audit_reads_keywords_from_the_caller() {
    let dir = fresh_dir("cli-keyword");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    std::fs::write(dir.join("brain.json"), r#"{"site":"https://acme.dev"}"#).unwrap();
    // dist/ alone does not know the keyword, so placement is not checked
    let (_, plain) = brain_seo::cli(&dir, &["audit".into()]);
    assert!(!plain.contains("B1816"), "{plain}");
    let (_, with) = brain_seo::cli_with(&dir, &["audit".into()], &|r| (r == "/pricing").then(|| "kanban board".to_string()));
    assert!(with.contains("focus keyword \"kanban board\" is not in the title"), "{with}");
}

#[test]
fn a_per_request_title_and_description_are_not_reported_missing_or_duplicated() {
    let dir = fresh_dir("ssr-bound");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    std::fs::write(dir.join("brain.json"), r#"{"site":"https://acme.dev"}"#).unwrap();
    std::fs::create_dir_all(dir.join("dist/_server/pages")).unwrap();
    let home_title = brain_seo::html::parse(&std::fs::read_to_string(dir.join("dist/index.html")).unwrap()).title.unwrap();
    // the template carries the shell title: the server replaces it with the `load` values on every request
    let template = |t: &str, r: &str| format!("<!doctype html><html lang=\"en\"><head><title>{t}</title><link rel=\"canonical\" href=\"https://acme.dev{r}\"></head><body><main><h1>Compare</h1><a href=\"/\">Home</a></main></body></html>");
    std::fs::write(dir.join("dist/_server/pages/c.html"), template(&home_title, "/compare")).unwrap();
    std::fs::write(dir.join("dist/_server/c.mjs"), "export async function load(ctx) { return {} }\nexport const seo = (props) => ({ \"title\": \"\" + (props.title) + \" · Acme\", \"description\": props.description });\n").unwrap();
    std::fs::write(dir.join("dist/_server/pages/f.html"), template("Fixed", "/fixed")).unwrap();
    std::fs::write(dir.join("dist/_server/f.mjs"), "export const seo = (props) => ({ \"title\": \"Fixed\" });\n").unwrap();
    std::fs::write(dir.join("dist/_server/manifest.json"), r#"{"v":1,"routes":[{"path":"/compare","page":"_server/pages/c.html","server":"_server/c.mjs"},{"path":"/fixed","page":"_server/pages/f.html","server":"_server/f.mjs"}]}"#).unwrap();
    let (_, out) = brain_seo::cli(&dir, &["audit".into()]);
    let section = |route: &str| out.split("\n\n").find(|b| b.starts_with(&format!("{route} —"))).unwrap_or_default().to_string();
    let compare = section("/compare");
    assert!(!compare.is_empty(), "{out}");
    for code in ["B1801", "B1802", "B1803", "B1814"] {
        assert!(!compare.contains(code), "{code}: {compare}");
    }
    assert!(!section("/").contains("/compare"), "{out}");
    // a literal value is in the template and still audited
    assert!(section("/fixed").contains("B1803"), "{out}");
}

#[test]
fn cli_audit_warns_when_a_source_changed_after_the_build() {
    let dir = fresh_dir("cli-stale");
    std::fs::create_dir_all(dir.join("views")).unwrap();
    std::fs::write(dir.join("brain.json"), r#"{"site":"https://acme.dev"}"#).unwrap();
    std::fs::write(dir.join("views/pricing.brain"), "<main></main>").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    for f in ["brain.json", "views/pricing.brain"] {
        std::fs::File::options().write(true).open(dir.join(f)).unwrap().set_modified(old).unwrap();
    }
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    let (_, fresh) = brain_seo::cli(&dir, &["audit".into()]);
    assert!(!fresh.contains("previous build"), "{fresh}");
    let later = std::time::SystemTime::now() + std::time::Duration::from_secs(60);
    std::fs::File::options().write(true).open(dir.join("views/pricing.brain")).unwrap().set_modified(later).unwrap();
    let (_, stale) = brain_seo::cli(&dir, &["audit".into()]);
    assert!(stale.starts_with("warning: dist/ was built before views/pricing.brain changed") && stale.contains("`brain build`"), "{stale}");
    let (_, json) = brain_seo::cli(&dir, &["audit".into(), "--json".into()]);
    assert!(json.contains("\"staleDist\""), "{json}");
}

#[test]
fn noindex_and_canonicalized_pages_are_not_scored() {
    let c = cfg();
    let mut pages = good_site();
    pages[1].html = pages[1]
        .html
        .replace("<head>", "<head><meta name=\"robots\" content=\"noindex\">");
    pages[2].html = pages[2].html.replace(
        "https://acme.dev/blog/offline-task-planner\"",
        "https://acme.dev/pricing\"",
    );
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    assert_eq!((r.pages[1].score, r.pages[1].indexable), (None, false));
    assert_eq!((r.pages[2].score, r.pages[2].indexable), (None, false));
    assert_eq!(r.pages[0].score, Some(100));
}

#[test]
fn heavy_main_image() {
    let c = cfg();
    let mut pages = good_site();
    pages[0].html = pages[0].html.replace(
        "<h1>Acme</h1>",
        "<h1>Acme</h1><img src=\"/hero.png\" alt=\"Team board\">",
    );
    let assets = vec![("hero.png".to_string(), 512 * 1024)];
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &assets,
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let f = r.pages[0]
        .findings
        .iter()
        .find(|f| f.code == "B1821")
        .expect("B1821");
    assert_eq!(f.level, Level::Warning);
    assert!(f.msg.contains("512 KB"));
}

#[test]
fn finish_rewrites_heads_and_generates_files() {
    let dir = fresh_dir("finish");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    std::fs::write(
        dir.join("tokens.cssbrain"),
        ":root { --bg: #f5f5f7; --accent: #0071e3; }",
    )
    .unwrap();
    std::fs::write(dir.join("public/favicon.svg"), "<svg/>").unwrap();
    let mut c = cfg();
    c.google.analytics = Some("G-AB12".into());
    let mut pages = good_site();
    pages[0].html = pages[0]
        .html
        .replace("</main>", "<a href=\"/favicon.svg\">icon</a></main>");
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let names: Vec<&str> = built.files.iter().map(|(p, _)| p.as_str()).collect();
    for f in [
        "robots.txt",
        "sitemap.xml",
        "llms.txt",
        "llms-full.txt",
        "index.md",
        "pricing.md",
        "blog/offline-task-planner.md",
        "manifest.webmanifest",
    ] {
        assert!(names.contains(&f), "{f} missing: {names:?}");
    }
    let g = names
        .iter()
        .find(|n| n.starts_with("_b/g."))
        .expect("google bootstrap");
    assert!(g.ends_with(".js"));
    assert!(
        pages[1]
            .html
            .contains("<link rel=\"alternate\" type=\"text/markdown\" href=\"/pricing.md\">")
    );
    assert!(built.files.iter().any(|(p, c)| p == "pricing.md"
        && c.starts_with("# Pricing\nSource: https://acme.dev/pricing\n")));
    assert!(pages[0].html.contains("<link rel=\"manifest\" href=\"/manifest.webmanifest\"><meta name=\"theme-color\" content=\"#0071e3\">"));
    assert!(pages[0].html.contains("gtag/js?id=G-AB12"));
    assert!(built.csp.iter().any(|(d, _)| *d == "connect-src"));
    assert!(built.report.ok());
    // same input → same bytes (invariant 8)
    let again = finish(&c, &dir, &mut good_site(), &[], &[]).unwrap();
    assert_eq!(built.files[2], again.files[2]);

    // a broken link fails the build
    let mut broken = good_site();
    broken[1].html = broken[1]
        .html
        .replace("</main>", "<a href=\"/gone\">old</a></main>");
    let err = finish(&c, &dir, &mut broken, &[], &[]).err().unwrap();
    assert!(
        err.contains("B1819 /pricing") && err.contains("fix:"),
        "{err}"
    );

    // staging: noindex everywhere, robots blocks all, no sitemap
    let staging = Config {
        staging: true,
        ..cfg()
    };
    let mut pages = good_site();
    let built = finish(&staging, &dir, &mut pages, &[], &[]).unwrap();
    assert!(pages.iter().all(|p| {
        p.html
            .contains("<meta name=\"robots\" content=\"noindex, nofollow\">")
            && p.html.matches("name=\"robots\"").count() == 1
    }));
    assert_eq!(built.files[0].1, format!("{}\nUser-agent: *\nAllow: /\n", brain_lex::branding::HASH));
    assert!(!built.files.iter().any(|(p, _)| p == "sitemap.xml"));
    assert!(built.report.pages.iter().all(|p| p.score.is_none()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn absolute_canonical_without_known_site() {
    let c = Config {
        site: None,
        ..cfg()
    };
    let pages = good_site();
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    assert!(
        r.pages.iter().all(|p| p.indexable),
        "self canonical on an unknown host is still self"
    );
    let docs: Vec<_> = pages
        .iter()
        .map(|p| brain_seo::html::parse(&p.html))
        .collect();
    assert_eq!(
        brain_seo::audit::infer_site(&docs).as_deref(),
        Some("https://acme.dev")
    );
    assert_eq!(
        brain_seo::audit::url_path("https://a.dev/x/?q=1#f"),
        Some("/x/")
    );
}

#[test]
fn finish_adds_structured_data() {
    let dir = fresh_dir("ld");
    std::fs::create_dir_all(&dir).unwrap();
    let mut c = cfg();
    c.organization = Some(brain_seo::config::Organization {
        name: "Acme Inc.".into(),
        logo: None,
        same_as: vec![],
    });
    let mut pages = good_site();
    pages.push(page(
        "/blog",
        "Blog — Acme offline task planner for small teams",
        "Guides, release notes and stories from teams that plan their work offline with Acme.",
        "<h1>Blog</h1><p><a href=\"/blog/offline-task-planner\">Guide</a></p>",
    ));
    pages[1].html = pages[1].html.replace("</main>", "<section faq><details><summary>Is it free?</summary>Yes, up to ten people.</details></section></main>");
    pages[2].article = Some(brain_seo::jsonld::Article {
        headline: "Offline task planner".into(),
        published: Some("2026-10-01".into()),
        author: Some("Ada".into()),
        image: Some("/c.png".into()),
        ..Default::default()
    });
    pages.push(page(
        "*",
        "Page not found — Acme offline task planner",
        "This page does not exist; the home page lists what Acme offers for small teams.",
        "<h1>Page not found</h1><p><a href=\"/\">Home</a></p>",
    ));
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let ld = |i: usize| brain_seo::html::parse(&pages[i].html).jsonld;
    // the not-found page answers any URL: site nodes only, never `*#webpage` or `"url":"*"`
    let missing = ld(pages.len() - 1).join("\n");
    assert!(!missing.contains("*#webpage") && !missing.contains("\"url\":\"*\"") && missing.contains("#website"), "{missing}");
    assert_eq!(
        brain_seo::jsonld::declared_types(&brain_seo::html::parse(&pages[0].html)),
        vec!["WebSite", "Organization", "WebPage"]
    );
    // one @graph per page: WebSite and Organization everywhere, the page and its FAQ as one node
    assert_eq!(
        brain_seo::jsonld::declared_types(&brain_seo::html::parse(&pages[1].html)),
        vec!["WebSite", "Organization", "WebPage", "FAQPage", "BreadcrumbList"]
    );
    assert!(
        ld(1)
            .iter()
            .any(|b| b.contains("\"@graph\"") && b.contains("\"@id\":\"https://acme.dev/pricing#webpage\"") && b.contains("Is it free?"))
    );
    assert!(
        ld(2).join("\n").contains("\"mainEntityOfPage\":{\"@id\":\"https://acme.dev/blog/offline-task-planner#webpage\"}"),
        "{:?}",
        ld(2)
    );
    let post = ld(2).join("\n");
    assert!(
        post.contains("\"BreadcrumbList\"")
            && post.contains("\"name\":\"Blog\"")
            && post.contains("\"BlogPosting\""),
        "{post}"
    );
    // every generated block validates: no B1818 anywhere
    assert!(
        built.report.pages.iter().all(|p| p
            .findings
            .iter()
            .all(|f| f.code != "B1818" || f.level == Level::Info)),
        "{:?}",
        built
            .report
            .pages
            .iter()
            .map(|p| &p.findings)
            .collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn schema_meta_becomes_json_ld() {
    let dir = fresh_dir("schema-meta");
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace(
        "</head>",
        "<meta name=\"schema\" content=\"Article\"></head>",
    );
    pages[1].lastmod = Some("2026-10-01".into());
    finish(&cfg(), &dir, &mut pages, &[], &[]).unwrap();
    let html = &pages[1].html;
    assert!(!html.contains("name=\"schema\""), "{html}");
    let ld = brain_seo::html::parse(html).jsonld.join("\n");
    assert!(
        ld.contains("\"@type\":\"Article\",\"headline\":\"Pricing — Acme offline task planner for teams\"")
            && ld.contains("\"url\":\"https://acme.dev/pricing\"")
            && ld.contains("\"dateModified\":\"2026-10-01\""),
        "{ld}"
    );
    assert_eq!(
        brain_seo::jsonld::declared_types(&brain_seo::html::parse(html))
            .iter()
            .filter(|t| *t == "Article")
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_author_json_ld_is_reported() {
    let c = cfg();
    let mut pages = good_site();
    pages[0].html = pages[0].html.replace("</head>", "<script type=\"application/ld+json\">{\"@context\":\"https://schema.org\",\"name\":\"x\"}</script></head>");
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let f = r.pages[0]
        .findings
        .iter()
        .find(|f| f.code == "B1818")
        .expect("B1818");
    assert_eq!(f.level, Level::Error);
    assert!(!r.ok());
}

#[test]
fn internal_link_suggestions() {
    let c = cfg();
    let mut pages = good_site();
    let mut sync = page(
        "/sync",
        "Conflict-free sync for distributed teams — Acme",
        "How Acme merges edits made offline by several people without conflicts or lost changes.",
        "<h1>Conflict-free sync</h1><p>Edits merge, even inside the offline task planner.</p>",
    );
    sync.keyword = Some("conflict-free sync".into());
    pages.push(sync);
    pages[1].html = pages[1].html.replace(
        "</main>",
        "<p>Every plan includes conflict-free sync across devices.</p></main>",
    );
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let orphan = r.pages[3]
        .findings
        .iter()
        .find(|f| f.code == "B1813")
        .expect("orphan");
    assert_eq!(
        orphan.fix,
        "link it from /pricing (mentions \"conflict-free sync\")"
    );
    let out = r.pages[3]
        .findings
        .iter()
        .find(|f| f.code == "B1812")
        .expect("no links out");
    assert!(
        out.fix
            .starts_with("link from the text to /blog/offline-task-planner"),
        "{}",
        out.fix
    );
}

#[test]
fn mcp_tool_over_a_dist() {
    let dir = fresh_dir("mcp");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    let args = brain_lex::Json::obj([("route", brain_lex::Json::str("/pricing"))]);
    let j = brain_seo::tool("brain_seo_audit", &args, &dir).unwrap();
    let pages = match j.get("pages") {
        Some(brain_lex::Json::Arr(a)) => a.clone(),
        _ => panic!(),
    };
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].get("score"), Some(&brain_lex::Json::Num(100.0)));
    assert_eq!(j.get("ok"), Some(&brain_lex::Json::Bool(true)));
    assert!(
        brain_seo::tool(
            "brain_seo_audit",
            &brain_lex::Json::obj([]),
            &dir.join("nope")
        )
        .unwrap_err()
        .contains("brain build")
    );
    assert!(
        brain_seo::TOOLS
            .iter()
            .all(|(n, d, _)| n.starts_with("brain_seo_") && !d.is_empty())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn percent_encoded_routes() {
    let c = cfg();
    let mut pages = good_site();
    let post = page(
        "/post/b%20c",
        "A post whose slug has a space in the address bar",
        "Routes from paths() arrive percent-encoded; links may use either the raw or the encoded form.",
        "<h1>Post</h1>",
    );
    pages.push(post);
    pages[0].html = pages[0].html.replace(
        "</main>",
        "<a href=\"/post/b c\">raw</a><a href=\"/post/b%20c\">encoded</a></main>",
    );
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    assert!(
        r.errors().next().is_none(),
        "{:?}",
        r.errors().map(|(_, f)| f.msg.clone()).collect::<Vec<_>>()
    );
    assert!(
        r.pages[3].indexable,
        "self canonical with %20 matches the route"
    );
    assert_eq!(
        brain_seo::files::encode_path("/post/b c/\u{e9}"),
        "/post/b%20c/%C3%A9"
    );
    assert_eq!(brain_seo::files::encode_path("/post/b%20c"), "/post/b%20c");
}

#[test]
fn short_titles() {
    let c = cfg();
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace(
        "<title>Pricing — Acme offline task planner for teams</title>",
        "<title>Pricing</title>",
    );
    pages[2].html = pages[2].html.replace(
        "<title>How an offline task planner keeps teams moving</title>",
        "<title>About · Acme</title>",
    );
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    assert!(
        r.pages[1].findings.iter().any(|f| f.code == "B1802"),
        "a bare topic is too short"
    );
    assert!(
        !r.pages[2].findings.iter().any(|f| f.code == "B1802"),
        "topic + site is enough"
    );
}

#[test]
fn finish_with_content_collections() {
    let dir = fresh_dir("content");
    std::fs::create_dir_all(dir.join("content/blog")).unwrap();
    std::fs::write(dir.join("content/blog/offline-first.md"), "---\ntitle: Offline first\ndescription: Why the planner works without network, and what it syncs later.\ndate: 2026-10-01\ntags: [sync]\nauthor: Ada\n---\n# Offline first\n\nText.\n").unwrap();
    std::fs::write(dir.join("content/blog/older.md"), "---\ntitle: Older post\ndescription: An older post about the planner and the first sync engine we shipped.\ndate: 2026-01-05\n---\nOld text.\n").unwrap();
    std::fs::write(
        dir.join("content/blog/draft.md"),
        "---\ntitle: Draft\ndraft: true\n---\nNot yet.\n",
    )
    .unwrap();
    let mut c = cfg();
    c.per_page = 1;
    let listing = |r: &str| {
        page(
            r,
            "Blog — Acme offline task planner for small teams",
            "Guides, release notes and stories from teams that plan their work offline with Acme.",
            "<h1>Blog</h1><p><a href=\"/blog/offline-first\">a</a> <a href=\"/blog/older\">b</a> <a href=\"/blog/page/2\">next</a></p>",
        )
    };
    let mut pages = good_site();
    pages.extend([
        listing("/blog"),
        listing("/blog/page/2"),
        page(
            "/blog/offline-first",
            "Offline first — Acme offline task planner",
            "Why the planner works without network, and what it syncs later.",
            "<h1>Offline first</h1><p><a href=\"/blog\">Blog</a></p>",
        ),
        page(
            "/blog/older",
            "Older post — Acme offline task planner blog",
            "An older post about the planner and the first sync engine we shipped.",
            "<h1>Older post</h1><p><a href=\"/blog\">Blog</a></p>",
        ),
    ]);
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let file = |n: &str| {
        built
            .files
            .iter()
            .find(|(p, _)| p == n)
            .map(|(_, c)| c.clone())
            .unwrap_or_else(|| panic!("{n} missing"))
    };
    let rss = file("blog/rss.xml");
    assert!(
        rss.contains("<title>Offline first</title>")
            && rss.contains("<title>Older post</title>")
            && !rss.contains("Draft")
    );
    assert!(file("blog/atom.xml").contains("<published>2026-10-01T00:00:00Z</published>"));
    assert!(
        file("sitemap.xml").contains(
            "<loc>https://acme.dev/blog/offline-first</loc><lastmod>2026-10-01</lastmod>"
        )
    );
    let blog = pages.iter().find(|p| p.route == "/blog").unwrap();
    assert!(
        blog.html
            .contains("<link rel=\"next\" href=\"https://acme.dev/blog/page/2\">")
            && !blog.html.contains("rel=\"prev\"")
    );
    assert!(blog.html.contains("<link rel=\"alternate\" type=\"application/rss+xml\" title=\"blog\" href=\"/blog/rss.xml\">"));
    let p2 = pages.iter().find(|p| p.route == "/blog/page/2").unwrap();
    assert!(
        p2.html
            .contains("<link rel=\"prev\" href=\"https://acme.dev/blog\">")
            && !p2.html.contains("rel=\"next\"")
    );
    let post = pages
        .iter()
        .find(|p| p.route == "/blog/offline-first")
        .unwrap();
    assert!(
        post.html.contains("\"@type\":\"BlogPosting\"")
            && post.html.contains("\"datePublished\":\"2026-10-01\"")
    );
    assert_eq!(post.lastmod.as_deref(), Some("2026-10-01"));
    assert!(built.report.pages.iter().all(|p| {
        p.findings
            .iter()
            .all(|f| f.code != "B1818" || f.level == Level::Info)
    }));
    // a broken frontmatter fails the build
    std::fs::write(
        dir.join("content/blog/bad.md"),
        "---\ntitle: Bad\ndate: soon\n---\nx\n",
    )
    .unwrap();
    let err = finish(&c, &dir, &mut good_site(), &[], &[]).err().unwrap();
    assert!(
        err.contains("B1823 content/blog/bad.md:3: `date: soon` is not a date"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_module_runs_in_node() {
    let Ok(v) = std::process::Command::new("node").arg("--version").output() else {
        return;
    };
    if !v.status.success() {
        return;
    }
    let mut cols = Vec::new();
    for (i, slug) in ["a", "b", "c"].iter().enumerate() {
        let src = format!(
            "---\ntitle: Post {slug}\ndescription: Description of post {slug} long enough to be a summary.\ndate: 2026-10-0{}\ntags: [Sync Engine]\n---\nBody {slug}.\n",
            i + 1
        );
        let (e, p) = brain_seo::content::parse_entry("blog", &format!("{slug}.md"), &src);
        assert!(p.is_empty(), "{p:?}");
        cols.push(e.unwrap());
    }
    cols.sort_by(|a, b| b.date.cmp(&a.date));
    let module = brain_seo::content::module_js(
        &[brain_seo::content::Collection {
            name: "blog".into(),
            entries: cols,
            ..Default::default()
        }],
        2,
    );
    let script = format!(
        "{module}\nconst out = [entries('blog').map((e) => e.slug).join(), entry('blog', 'b').title, entry('blog', 'zz'), JSON.stringify(pages('blog')), JSON.stringify(page('blog', 2)), tagged('blog', 'sync-engine').length, tags('blog')[0].slug];\ntry {{ entries('news') }} catch (e) {{ out.push(e.message) }}\nconsole.log(JSON.stringify(out))"
    );
    let out = std::process::Command::new("node")
        .args(["--input-type=module", "-e", &script])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let got = String::from_utf8_lossy(&out.stdout);
    assert!(
        got.starts_with(r#"["c,b,a","Post b",null,"[{\"n\":\"2\"}]""#),
        "{got}"
    );
    assert!(
        got.contains(r#"\"n\":2,\"pages\":2,\"prev\":\"/blog\",\"next\":null"#),
        "{got}"
    );
    assert!(
        got.contains(r#",3,"sync-engine","content/news/ does not exist; collections: blog"]"#),
        "{got}"
    );
}

#[test]
fn finish_with_redirects() {
    let dir = fresh_dir("redir");
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::write(dir.join("redirects.json"), r#"[{ "from": "/old-pricing", "to": "/pricing" }, { "from": "/blog/:slug", "to": "/posts/:slug", "status": 308 }]"#).unwrap();
    std::fs::write(dir.join("dist/sitemap.xml"), "<urlset><url><loc>https://acme.dev/</loc></url><url><loc>https://acme.dev/old-pricing</loc></url><url><loc>https://acme.dev/guides/offline-task-planner</loc></url></urlset>").unwrap();
    let c = cfg();
    let mut pages = good_site();
    pages[0].html = pages[0]
        .html
        .replace("</main>", "<a href=\"/old-pricing\">old</a></main>");
    let routes = vec!["/posts/:slug".to_string()];
    let built = finish(&c, &dir, &mut pages, &routes, &[]).unwrap();
    assert_eq!(
        built
            .files
            .iter()
            .find(|(p, _)| p == "_redirects")
            .unwrap()
            .1,
        "/old-pricing /pricing 301\n/blog/:slug /posts/:slug 308\n"
    );
    assert_eq!(built.redirects.len(), 2);
    let w = built
        .warnings
        .iter()
        .find(|w| w.starts_with("B1826"))
        .expect("removed URL warning");
    assert!(
        w.contains("`/guides/offline-task-planner`")
            && w.contains("\"to\": \"/blog/offline-task-planner\""),
        "{w}"
    );
    assert!(
        !built.warnings.iter().any(|w| w.contains("`/old-pricing`")),
        "redirected URLs are not reported"
    );
    let home = &built.report.pages[0];
    assert!(home.findings.iter().any(|f| f.code == "B1825"
        && f.level == Level::Info
        && f.fix == "link `/pricing` directly"));
    assert!(built.report.ok());
    // a rule from a live page fails the build
    std::fs::write(
        dir.join("redirects.json"),
        r#"[{ "from": "/pricing", "to": "/" }]"#,
    )
    .unwrap();
    let err = finish(&c, &dir, &mut good_site(), &[], &[]).err().unwrap();
    assert!(
        err.contains("B1825 redirects.json: `/pricing` is still a page"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finish_adds_hreflang() {
    let dir = std::env::temp_dir().join(format!("brain-seo-i18n-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("i18n")).unwrap();
    for l in ["en", "es"] {
        std::fs::write(dir.join(format!("i18n/{l}.json")), "{}").unwrap();
    }
    std::fs::write(dir.join("i18n/Spanish.json"), "{}").unwrap();
    let c = Config {
        lang: Some("en".into()),
        ..cfg()
    };
    let mut pages = good_site();
    pages.push(page("/es/pricing", "Pricing in the second language — Acme task planner", "Translated pricing page used to check that hreflang links pair it with the default-language page.", "<h1>Pricing (es)</h1><p><a href=\"/pricing\">English</a></p>"));
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let en = &pages[1].html;
    assert!(
        en.contains(
            "<link rel=\"alternate\" hreflang=\"es\" href=\"https://acme.dev/es/pricing\">"
        ) && en.contains("hreflang=\"x-default\" href=\"https://acme.dev/pricing\"")
    );
    assert!(
        pages[3]
            .html
            .contains("hreflang=\"en\" href=\"https://acme.dev/pricing\"")
    );
    assert!(
        !pages[0].html.contains("hreflang"),
        "home exists in one language only"
    );
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.contains("i18n/Spanish.json"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn preview_over_a_dist() {
    let dir = fresh_dir("preview");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    let (code, out) = brain_seo::cli(&dir, &["preview".into(), "/pricing".into()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.starts_with("Search result (desktop)\n  acme.dev \u{203a} pricing\n  Pricing — Acme offline task planner for teams\n"), "{out}");
    assert!(out.contains("Audit: 100/100"));
    let j = brain_seo::tool(
        "brain_seo_preview",
        &brain_lex::Json::obj([("route", brain_lex::Json::str("/nope"))]),
        &dir,
    )
    .unwrap_err();
    assert!(
        j.contains("no built page at `/nope`") && j.contains("/pricing"),
        "{j}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn indexnow_key_file_and_dry_run() {
    let dir = fresh_dir("indexnow");
    std::fs::create_dir_all(&dir).unwrap();
    let c = Config {
        indexnow: true,
        indexnow_key: Some("abcdef0123456789".into()),
        ..cfg()
    };
    let built = finish(&c, &dir, &mut good_site(), &[], &[]).unwrap();
    assert!(
        built
            .files
            .iter()
            .any(|(p, k)| p == "abcdef0123456789.txt" && k == "abcdef0123456789")
    );
    let sm = built
        .files
        .iter()
        .find(|(p, _)| p == "sitemap.xml")
        .unwrap()
        .1
        .clone();
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::write(dir.join("dist/sitemap.xml"), sm).unwrap();
    std::fs::write(
        dir.join("brain.json"),
        r#"{"site":"https://acme.dev","seo":{"indexnow":true}}"#,
    )
    .unwrap();
    // the key comes from .brain_env for the chosen environment (process environment would override it)
    if std::env::var("INDEXNOW_KEY").is_err() {
        let (code, out) = brain_seo::cli(&dir, &["indexnow".into(), "--dry-run".into()]);
        assert_eq!(code, 1);
        assert!(
            out.contains("INDEXNOW_KEY is empty for `production`") && out.contains(".brain_env"),
            "{out}"
        );
        std::fs::write(dir.join(".brain_env"), "[staging]\nINDEXNOW_KEY=stagingkey0123\n\n[production]\nINDEXNOW_KEY=prodkey0123456789\n").unwrap(); // gitleaks:allow -- synthetic environment-selection fixture
        let (code, out) = brain_seo::cli(&dir, &["indexnow".into(), "--dry-run".into()]);
        assert_eq!(code, 0, "{out}");
        assert!(
            out.contains("\"key\":\"prodkey0123456789\"")
                && out.contains("\"keyLocation\":\"https://acme.dev/prodkey0123456789.txt\""),
            "{out}"
        );
        let (_, out) = brain_seo::cli(
            &dir,
            &[
                "indexnow".into(),
                "--dry-run".into(),
                "--env".into(),
                "staging".into(),
            ],
        );
        assert!(out.contains("stagingkey0123"), "{out}");
        assert_eq!(
            Config::load(&dir).unwrap().indexnow_key.as_deref(),
            Some("prodkey0123456789")
        );
        std::fs::remove_file(dir.join(".brain_env")).unwrap();
    }
    let off = finish(
        &Config {
            indexnow: true,
            ..cfg()
        },
        &dir,
        &mut good_site(),
        &[],
        &[],
    )
    .unwrap();
    assert!(
        off.warnings
            .iter()
            .any(|w| w.contains("INDEXNOW_KEY is empty")),
        "{:?}",
        off.warnings
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finish_social_and_ai_layer() {
    let dir = fresh_dir("social");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    let mut small = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    small.extend(800u32.to_be_bytes());
    small.extend(400u32.to_be_bytes());
    std::fs::write(dir.join("public/small.png"), &small).unwrap();
    let j = brain_lex::Json::parse(r#"{"site":"https://acme.dev","name":"Acme","lang":"en","seo":{"ai":"search-only"},
        "social":{"x":"@acme","instagram":"https://www.instagram.com/acme","linkedin":"https://www.linkedin.com/company/acme","facebook":"https://www.facebook.com/acme"}}"#).unwrap();
    let c = Config::from_json(&j).unwrap();
    let mut pages = good_site();
    pages[1].html = pages[1]
        .html
        .replace("https://acme.dev/og.png", "https://acme.dev/small.png");
    pages[2].article = Some(brain_seo::jsonld::Article {
        headline: "Offline task planner".into(),
        published: Some("2026-10-01".into()),
        ..Default::default()
    });
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let home = &pages[0].html;
    for t in [
        "<link rel=\"me\" href=\"https://www.instagram.com/acme\">",
        "<meta name=\"twitter:site\" content=\"@acme\">",
        "<meta property=\"og:site_name\" content=\"Acme\">",
        "<meta property=\"og:locale\" content=\"en_US\">",
        "<meta name=\"twitter:card\" content=\"summary_large_image\">",
        "max-image-preview:large",
    ] {
        assert!(home.contains(t), "{t} missing");
    }
    assert!(home.contains("\"sameAs\":[\"https://x.com/acme\",\"https://www.instagram.com/acme\",\"https://www.linkedin.com/company/acme\",\"https://www.facebook.com/acme\"]"), "Organization from social profiles");
    assert!(
        pages[2]
            .html
            .contains("<meta property=\"og:type\" content=\"article\">")
            && pages[2].html.matches("og:type").count() == 1
    );
    assert!(
        pages[1]
            .html
            .contains("<meta property=\"og:image:width\" content=\"800\">")
    );
    let robots = &built
        .files
        .iter()
        .find(|(p, _)| p == "robots.txt")
        .unwrap()
        .1;
    assert!(
        robots.contains("Content-Signal: search=yes, ai-input=yes, ai-train=no")
            && robots.contains("User-agent: GPTBot")
            && !robots.contains("User-agent: OAI-SearchBot")
    );
    let f = built.report.pages[1]
        .findings
        .iter()
        .find(|f| f.code == "B1827")
        .expect("B1827");
    assert!(f.msg.contains("800x400"));
    let llms = &built.files.iter().find(|(p, _)| p == "llms.txt").unwrap().1;
    assert!(llms.contains("(https://acme.dev/pricing.md)"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finish_renders_social_images() {
    let dir = fresh_dir("og");
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(1200u32.to_be_bytes());
    png.extend(630u32.to_be_bytes());
    let seen = std::cell::RefCell::new(Vec::new());
    let shoot = |j: &brain_seo::og::Job, tpl: &str| {
        assert!(tpl.contains("<meta props=\"title:str"));
        seen.borrow_mut().push(j.props[0].1.clone());
        Ok(png.clone())
    };
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace(
        "<meta property=\"og:image\" content=\"https://acme.dev/og.png\">",
        "",
    );
    let built =
        brain_seo::finish_with_og(&cfg(), &dir, &mut pages, &[], &[], Some(&shoot)).unwrap();
    assert_eq!(
        *seen.borrow(),
        vec!["Pricing — Acme offline task planner for teams".to_string()],
        "only the page without og:image"
    );
    assert_eq!(
        built
            .binary
            .iter()
            .map(|(p, _)| p.as_str())
            .collect::<Vec<_>>(),
        vec!["og/pricing.png"]
    );
    let html = &pages[1].html;
    assert!(html.contains("<meta property=\"og:image\" content=\"https://acme.dev/og/pricing.png\"><meta property=\"og:image:width\" content=\"1200\">"));
    assert_eq!(html.matches("og:image:width").count(), 1);
    assert!(html.contains("<meta name=\"twitter:card\" content=\"summary_large_image\">"));
    let p = built
        .report
        .pages
        .iter()
        .find(|p| p.route == "/pricing")
        .unwrap();
    assert!(
        !p.findings
            .iter()
            .any(|f| f.code == "B1811" || f.code == "B1827"),
        "{:?}",
        p.findings
    );
    assert!(dir.join(".brain/cache/og").read_dir().unwrap().count() == 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn finish_multilingual_site() {
    let dir = fresh_dir("multilang");
    for (l, slug, title) in [
        ("en", "a", "Offline first"),
        ("es", "a", "Offline first in the second language"),
        ("en", "b", "Second post"),
    ] {
        std::fs::create_dir_all(dir.join(format!("content/blog/{l}"))).unwrap();
        std::fs::write(dir.join(format!("content/blog/{l}/{slug}.md")), format!("---\ntitle: {title}\ndescription: A description for {title} that is long enough for a search snippet.\ndate: 2026-10-0{}\n---\nBody.\n", if slug == "a" { 1 } else { 2 })).unwrap();
    }
    let j = brain_lex::Json::parse(r#"{"site":"https://acme.dev","name":"Acme","i18n":{"default":"en","locales":["en","es"]}}"#).unwrap();
    let c = Config::from_json(&j).unwrap();
    let mut pages = good_site();
    pages[1].view = Some("views/pricing.brain".into());
    let mut es = page(
        "/es/precios",
        "Pricing page in the second language — Acme",
        "Translated pricing with a translated slug, paired with the default page by its view file.",
        "<h1>Pricing (es)</h1><p><a href=\"/pricing\">en</a></p>",
    );
    es.view = Some("views/pricing.brain".into());
    es.html = es.html.replace("<html lang=\"en\">", "<html lang=\"es\">");
    pages.push(es);
    for r in ["/blog/a", "/es/blog/a", "/blog/b", "/es/blog/b"] {
        let mut p = page(
            r,
            &format!("Post {r} — Acme offline task planner blog"),
            "A description that is long enough for the search result snippet of this post.",
            "<h1>Post</h1><p><a href=\"/\">home</a></p>",
        );
        p.view = Some("views/blog/[slug].brain".into());
        if r.starts_with("/es/") {
            p.html = p.html.replace("<html lang=\"en\">", "<html lang=\"es\">");
        }
        pages.push(p);
    }
    // a view's literal canonical="/about" rendered for /es/about points at the default version: it becomes its own
    let mut about = page(
        "/es/about",
        "About the team in the second language — Acme",
        "Who builds the offline task planner, rendered from the same view as the default page.",
        "<h1>About (es)</h1><p><a href=\"/\">home</a></p>",
    );
    about.html = about
        .html
        .replace("https://acme.dev/es/about\"", "https://acme.dev/about\"")
        .replace("<html lang=\"en\">", "<html lang=\"es\">");
    assert!(about.html.contains("href=\"https://acme.dev/about\""));
    pages.push(about);
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let by = |r: &str| pages.iter().find(|p| p.route == r).unwrap().html.clone();
    let about = by("/es/about");
    assert!(
        about.contains("<link rel=\"canonical\" href=\"https://acme.dev/es/about\">")
            && about.matches("rel=\"canonical\"").count() == 1,
        "{about}"
    );
    assert!(by("/pricing").contains("<link rel=\"alternate\" hreflang=\"es\" href=\"https://acme.dev/es/precios\"><link rel=\"alternate\" hreflang=\"x-default\" href=\"https://acme.dev/pricing\">"));
    assert!(
        by("/es/precios").contains("<meta property=\"og:locale\" content=\"es_ES\">")
            && by("/es/precios")
                .contains("<meta property=\"og:locale:alternate\" content=\"en_US\">")
    );
    assert!(by("/es/blog/a").contains("hreflang=\"en\" href=\"https://acme.dev/blog/a\""));
    let fb = by("/es/blog/b");
    assert!(
        fb.contains("<meta name=\"robots\" content=\"noindex, follow\">")
            && !fb.contains("hreflang"),
        "fallback is noindex and unpaired"
    );
    assert!(
        !by("/blog/b").contains("hreflang"),
        "the English page has no Spanish twin to point at"
    );
    let file = |n: &str| {
        built
            .files
            .iter()
            .find(|(p, _)| p == n)
            .map(|(_, c)| c.clone())
            .unwrap_or_else(|| panic!("{n} missing"))
    };
    let sm = file("sitemap.xml");
    assert!(sm.contains("xmlns:xhtml=\"http://www.w3.org/1999/xhtml\""));
    assert!(sm.contains("<loc>https://acme.dev/es/precios</loc><xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"https://acme.dev/pricing\"/><xhtml:link rel=\"alternate\" hreflang=\"es\" href=\"https://acme.dev/es/precios\"/><xhtml:link rel=\"alternate\" hreflang=\"x-default\" href=\"https://acme.dev/pricing\"/>"));
    assert!(!sm.contains("/es/blog/b"));
    let es_llms = file("es/llms.txt");
    assert!(
        es_llms.contains("es/precios")
            && !es_llms.contains("(https://acme.dev/pricing")
            && !es_llms.contains("es/blog/b"),
        "{es_llms}"
    );
    assert!(!file("llms.txt").contains("/es/"));
    assert!(
        file("es/blog/rss.xml").contains("Offline first in the second language")
            && !file("es/blog/rss.xml").contains("Second post")
    );
    assert!(
        built
            .warnings
            .iter()
            .any(|w| w.starts_with("B1829") && w.contains("`b` has no es version")),
        "{:?}",
        built.warnings
    );
    // a cross-locale canonical is an error
    let mut bad = good_site();
    let mut es2 = page(
        "/es/precios",
        "Pricing page in the second language — Acme",
        "Translated pricing with a canonical that wrongly points at the default page.",
        "<h1>Pricing (es)</h1>",
    );
    es2.html = es2
        .html
        .replace(
            "https://acme.dev/es/precios\"",
            "https://acme.dev/pricing\"",
        )
        .replace("<html lang=\"en\">", "<html lang=\"fr\">");
    bad.push(es2);
    let i = brain_seo::hreflang::I18n {
        default: "en".into(),
        locales: vec!["en".into(), "es".into()],
    };
    let r = audit(&Site {
        cfg: &c,
        pages: &bad,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: Some(&i),
    });
    let f: Vec<(&str, Level)> = r.pages[3]
        .findings
        .iter()
        .filter(|f| f.code == "B1828")
        .map(|f| (f.msg.as_str(), f.level))
        .collect();
    assert_eq!(f.len(), 2, "{f:?}");
    assert!(f[0].0.contains("canonical points at `/pricing`") && f[0].1 == Level::Error);
    assert!(f[1].0.contains("lang=\"fr\"") && f[1].1 == Level::Warning);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn untranslated_language_versions_are_not_duplicates() {
    let c = cfg();
    let mut pages = good_site();
    let en = pages[1].clone();
    assert_eq!(en.route, "/pricing");
    let mut es = en.clone();
    es.route = "/es/pricing".into();
    es.file = "es/pricing/index.html".into();
    es.html = es
        .html
        .replace(
            "https://acme.dev/pricing\"",
            "https://acme.dev/es/pricing\"",
        )
        .replace("<html lang=\"en\">", "<html lang=\"es\">");
    pages.push(es);
    let i = brain_seo::hreflang::I18n {
        default: "en".into(),
        locales: vec!["en".into(), "es".into()],
    };
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: Some(&i),
    });
    for route in ["/pricing", "/es/pricing"] {
        let p = r.pages.iter().find(|p| p.route == route).unwrap();
        let codes: Vec<&str> = p.findings.iter().map(|f| f.code).collect();
        assert!(
            !codes
                .iter()
                .any(|c| ["B1813", "B1814", "B1815"].contains(c)),
            "{route}: {codes:?}"
        );
    }
    // without i18n the same two pages are plain duplicates
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let p = r.pages.iter().find(|p| p.route == "/es/pricing").unwrap();
    assert!(p.findings.iter().any(|f| f.code == "B1814"));
}

#[test]
fn content_module_switches_locale() {
    let Ok(v) = std::process::Command::new("node").arg("--version").output() else {
        return;
    };
    if !v.status.success() {
        return;
    }
    let dir = fresh_dir("module-locale");
    for (l, slug) in [("en", "a"), ("en", "b"), ("es", "a")] {
        std::fs::create_dir_all(dir.join(format!("content/blog/{l}"))).unwrap();
        std::fs::write(dir.join(format!("content/blog/{l}/{slug}.md")), format!("---\ntitle: {slug} {l}\ndescription: Description long enough to be a summary of this entry.\ndate: 2026-10-01\n---\nText.\n")).unwrap();
    }
    let i = brain_seo::hreflang::I18n {
        default: "en".into(),
        locales: vec!["en".into(), "es".into()],
    };
    let (cols, _) = brain_seo::content::load_i18n(&dir, false, Some(&i));
    let module = brain_seo::content::module_js(&cols, 10);
    let script = format!(
        "{module}\nconst a = entries('blog').map((e) => e.title).join();\n__setLocale('es');\nconst b = entries('blog').map((e) => `${{e.title}}:${{e.fallback}}:${{e.url}}`).join();\nconsole.log(a + '|' + b)"
    );
    let out = std::process::Command::new("node")
        .args(["--input-type=module", "-e", &script])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "a en,b en|a es:false:/es/blog/a,b en:true:/es/blog/b"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn geo_hints_are_info_and_keep_the_score() {
    let c = cfg();
    let pages = good_site();
    let base = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    // the blog post: long opening paragraph, question headings, article without date or author links, no sources
    let r2 = &base.pages[2];
    let codes: Vec<&str> = r2
        .findings
        .iter()
        .filter(|f| f.code.starts_with("B183") && f.code != "B1813")
        .map(|f| f.code)
        .collect();
    assert!(
        codes.contains(&"B1830") && codes.contains(&"B1834"),
        "{codes:?}"
    );
    assert!(
        r2.findings
            .iter()
            .filter(|f| ["B1830", "B1831", "B1832", "B1833", "B1834"].contains(&f.code))
            .all(|f| f.level == Level::Info)
    );
    assert_eq!(r2.score, Some(100), "GEO hints never lower the score");
    let mut pages = good_site();
    pages[2].html = pages[2].html.replace("</head>", "<script type=\"application/ld+json\">{\"@context\":\"https://schema.org\",\"@type\":\"BlogPosting\",\"headline\":\"H\",\"author\":{\"@type\":\"Person\",\"name\":\"Ada\"}}</script></head>")
        .replace("</main>", "<h2>Is it free?</h2><p>Yes.</p><h2>Does it sync?</h2><p>Yes.</p></main>");
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let msgs: Vec<String> = r.pages[2]
        .findings
        .iter()
        .filter(|f| ["B1831", "B1832", "B1833"].contains(&f.code))
        .map(|f| format!("{} {}", f.code, f.msg))
        .collect();
    assert!(
        msgs.iter()
            .any(|m| m.starts_with("B1831 2 question headings")),
        "{msgs:?}"
    );
    // FAQ rich results are gone from Google (2026-05-07): the rationale sells FAQPage to answer engines and Bing
    let why = brain_seo::audit::CATALOG.iter().find(|c| c.0 == "B1831").unwrap().2;
    assert!(why.contains("Bing") && why.contains("2026-05-07") && !why.contains("rich result,"), "{why}");
    assert!(
        msgs.iter().any(|m| m == "B1832 the article shows no date")
            && msgs
                .iter()
                .any(|m| m == "B1832 the article JSON-LD has no dateModified"),
        "{msgs:?}"
    );
    assert!(
        msgs.iter().any(|m| m == "B1833 Ada has no profile links"),
        "{msgs:?}"
    );
    // with a date, a profile and a source the hints go away
    let j = brain_lex::Json::parse(r#"{"authors":{"Ada":{"url":"https://ada.dev","sameAs":["https://www.linkedin.com/in/ada"]}}}"#).unwrap();
    let with_authors = Config {
        authors: Config::from_json(&j).unwrap().authors,
        ..cfg()
    };
    let a = brain_seo::jsonld::Article {
        headline: "H".into(),
        published: Some("2026-10-01".into()),
        author: Some("Ada".into()),
        ..Default::default()
    };
    let ld = brain_seo::jsonld::article(&with_authors, "/blog/x", &a).stringify();
    assert!(ld.contains("\"author\":{\"@type\":\"Person\",\"name\":\"Ada\",\"url\":\"https://ada.dev\",\"sameAs\":[\"https://www.linkedin.com/in/ada\"]}"), "{ld}");
}

#[test]
fn finish_videos_and_news() {
    let dir = fresh_dir("video");
    std::fs::create_dir_all(dir.join("content/news")).unwrap();
    std::fs::write(dir.join("content/news/launch.md"), "---\ntitle: Acme launches offline sync\ndescription: Today Acme ships offline sync for every team plan, with conflict-free merges.\ndate: 2026-10-12\n---\nText.\n").unwrap();
    let j = brain_lex::Json::parse(r#"{"site":"https://acme.dev","name":"Acme","lang":"en","seo":{"news":{"name":"Acme News","collections":["news"]}}}"#).unwrap();
    let c = Config::from_json(&j).unwrap();
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace("</main>", "<video poster=\"/thumbs/demo.jpg\" title=\"Product demo\" data-duration=\"PT1M30S\" data-upload-date=\"2026-10-01\" controls><source src=\"/demo.mp4\" type=\"video/mp4\"></video><video src=\"/no-poster.mp4\"></video></main>");
    pages.push(page(
        "/news/launch",
        "Acme launches offline sync — Acme News",
        "Today Acme ships offline sync for every team plan, with conflict-free merges.",
        "<h1>Acme launches offline sync</h1><p><a href=\"/\">home</a></p>",
    ));
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let html = &pages[1].html;
    assert!(
        html.contains("\"@type\":\"VideoObject\",\"name\":\"Product demo\"")
            && html.contains("\"contentUrl\":\"https://acme.dev/demo.mp4\"")
            && html.contains("\"duration\":\"PT1M30S\"")
    );
    let file = |n: &str| {
        built
            .files
            .iter()
            .find(|(p, _)| p == n)
            .map(|(_, c)| c.clone())
            .unwrap_or_else(|| panic!("{n} missing"))
    };
    let sm = file("sitemap.xml");
    assert!(sm.contains("xmlns:video=") && sm.contains("<video:thumbnail_loc>https://acme.dev/thumbs/demo.jpg</video:thumbnail_loc><video:title>Product demo</video:title>") && sm.contains("<video:duration>90</video:duration>"));
    assert!(!sm.contains("no-poster"), "videos without poster stay out");
    let news = file("sitemap-news.xml");
    assert!(news.contains("<loc>https://acme.dev/news/launch</loc><news:news><news:publication><news:name>Acme News</news:name><news:language>en</news:language></news:publication><news:publication_date>2026-10-12</news:publication_date><news:title>Acme launches offline sync</news:title>"), "{news}");
    assert!(file("robots.txt").contains("Sitemap: https://acme.dev/sitemap-news.xml"));
    let p = built
        .report
        .pages
        .iter()
        .find(|p| p.route == "/pricing")
        .unwrap();
    assert!(
        p.findings.iter().any(|f| f.code == "B1835"
            && f.msg.contains("/no-poster.mp4")
            && f.level == Level::Info)
    );
    assert!(
        Config::from_json(
            &brain_lex::Json::parse(r#"{"seo":{"news":{"collections":["news"]}}}"#).unwrap()
        )
        .unwrap_err()
        .contains("needs a `name`")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn audit_uses_the_origin_of_the_build() {
    let dir = fresh_dir("origin");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    // brain.json names another origin (legacy "site"); the build used https://acme.dev
    std::fs::write(dir.join("brain.json"), r#"{"site":"https://old.example"}"#).unwrap();
    let (code, out) = brain_seo::cli(&dir, &["audit".into()]);
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains("/pricing — 100/100") && !out.contains("noindex"),
        "{out}"
    );
    // a canonical on another host is reported, not silently skipped
    let c = cfg();
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace(
        "https://acme.dev/pricing\"",
        "https://example.com/pricing\"",
    );
    let r = audit(&Site {
        cfg: &c,
        pages: &pages,
        routes: &[],
        assets: &[],
        redirects: &[],
        images: &[],
        i18n: None,
    });
    let f = r.pages[1]
        .findings
        .iter()
        .find(|f| f.code == "B1809")
        .expect("B1809");
    assert!(f.msg.contains("outside https://acme.dev") && f.level == Level::Warning);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_without_pages_publishes_no_feed() {
    let dir = fresh_dir("nopages");
    std::fs::create_dir_all(dir.join("content/guides")).unwrap();
    std::fs::write(dir.join("content/guides/first.md"), "---\ntitle: First guide\ndescription: A guide whose template view does not exist yet, so no page is built for it.\ndate: 2026-10-13\n---\nText.\n").unwrap();
    let c = Config {
        news: Some(brain_seo::config::News {
            name: "Acme".into(),
            collections: vec!["guides".into()],
        }),
        ..cfg()
    };
    let built = finish(&c, &dir, &mut good_site(), &[], &[]).unwrap();
    assert!(
        !built.files.iter().any(|(p, _)| p.starts_with("guides/")),
        "no feed for entries without pages"
    );
    let news = &built
        .files
        .iter()
        .find(|(p, _)| p == "sitemap-news.xml")
        .unwrap()
        .1;
    assert!(!news.contains("/guides/first"), "{news}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn not_found_page_canonical_must_be_a_url() {
    let dir = fresh_dir("notfound");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, p.html).unwrap();
    }
    std::fs::write(dir.join("dist/404.html"), "<!doctype html><html lang=\"en\"><head><title>Page not found · Acme</title><meta name=\"robots\" content=\"noindex\"><link rel=\"canonical\" href=\"*\"></head><body><main><h1>Not found</h1><p><a href=\"/\">Home</a></p></main></body></html>").unwrap();
    let (_, out) = brain_seo::cli(&dir, &["audit".into()]);
    assert!(
        out.contains("* — noindex") && out.contains("warning B1809: canonical `*` is not a URL"),
        "{out}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn og_and_redirects_commands() {
    let dir = fresh_dir("cmds");
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace(
        "<meta property=\"og:image\" content=\"https://acme.dev/og.png\">",
        "",
    );
    for p in &pages {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, &p.html).unwrap();
    }
    let (code, out) = brain_seo::cli(&dir, &["og".into()]);
    assert!(
        out.contains("template: built-in")
            && out.contains("/pricing — generated at the next `brain build`: /og/pricing.png"),
        "{out}"
    );
    assert!(
        out.contains("/ — https://acme.dev/og.png (not found in dist/ or public/)"),
        "{out}"
    );
    assert_eq!(code, 0, "generated images count as covered");
    std::fs::write(
        dir.join("redirects.json"),
        r#"[{"from":"/old-pricing","to":"/pricing"},{"from":"/gone","to":"/nowhere"}]"#,
    )
    .unwrap();
    let (code, out) = brain_seo::cli(&dir, &["redirects".into()]);
    assert_eq!(code, 1);
    assert!(
        out.contains("error B1825: `/gone` redirects to `/nowhere`"),
        "{out}"
    );
    std::fs::write(
        dir.join("redirects.json"),
        r#"[{"from":"/old-pricing","to":"/pricing"}]"#,
    )
    .unwrap();
    let j = brain_seo::tool("brain_seo_redirects", &brain_lex::Json::obj([]), &dir).unwrap();
    assert_eq!(
        j.get("nginx").and_then(brain_lex::Json::as_str),
        Some("location = /old-pricing { return 301 /pricing; }\n")
    );
    assert!(
        brain_seo::tool("brain_seo_og", &brain_lex::Json::obj([]), &dir)
            .unwrap()
            .get("pages")
            .is_some()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dist_audit_accepts_server_routes() {
    let dir = fresh_dir("ssr");
    let mut pages = good_site();
    pages[0].html = pages[0].html.replace(
        "</main>",
        "<a href=\"/account\">Account</a><a href=\"/users/7\">User</a></main>",
    );
    for p in &pages {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, &p.html).unwrap();
    }
    let (code, out) = brain_seo::cli(&dir, &["audit".into()]);
    assert_eq!(
        code, 1,
        "without the server manifest the SSR links look broken: {out}"
    );
    std::fs::create_dir_all(dir.join("dist/_server")).unwrap();
    std::fs::write(dir.join("dist/_server/manifest.json"), r#"{"v":1,"routes":[{"path":"/account","rx":"^/account/?$"},{"path":"/users/:id","rx":"^/users/([^/]+)/?$"}],"notFound":"_server/pages/x.html"}"#).unwrap();
    let (code, out) = brain_seo::cli(&dir, &["audit".into()]);
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("B1819"), "{out}");
    assert_eq!(
        brain_seo::server_routes(&dir.join("dist")),
        vec!["/account".to_string(), "/users/:id".into()]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ssr_templates_are_audited_by_their_head_only() {
    let dir = fresh_dir("ssrhead");
    for p in good_site() {
        let f = dir.join("dist").join(&p.file);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, &p.html).unwrap();
    }
    std::fs::create_dir_all(dir.join("dist/_server/pages")).unwrap();
    std::fs::write(dir.join("dist/_server/pages/login.html"), "<!doctype html><html lang=\"en\"><head><title>Sign in to the offline task planner · Acme</title><meta name=\"description\" content=\"Sign in to your Acme account to plan the week and sync your team's tasks offline.\"><link rel=\"canonical\" href=\"https://acme.dev/login\"><meta property=\"og:title\" content=\"Sign in\"><meta property=\"og:image\" content=\"https://acme.dev/og.png\"></head><body><div id=\"brain-view\"></div></body></html>").unwrap();
    std::fs::write(dir.join("dist/_server/manifest.json"), r#"{"routes":[{"path":"/login","page":"_server/pages/login.html"},{"path":"/users/:id","page":"_server/pages/u.html"}]}"#).unwrap();
    let (_, out) = brain_seo::cli(&dir, &["audit".into()]);
    let login = out
        .split("\n\n")
        .find(|b| b.starts_with("/login"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        !login.contains("B1805") && !login.contains("B1808"),
        "body checks skipped for SSR templates: {login}"
    );
    assert!(
        login.contains("B1813"),
        "orphan check still applies: {login}"
    );
    assert!(
        !out.contains("/users/:id —"),
        "parameterized SSR routes are not audited as pages"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn base_path_prefixes_absolute_urls_only() {
    let dir = fresh_dir("base");
    std::fs::create_dir_all(dir.join("content/blog")).unwrap();
    std::fs::write(dir.join("content/blog/a.md"), "---\ntitle: A post\ndescription: A post that lives under the base path of the site, used to check feed URLs.\ndate: 2026-10-01\n---\nSee [pricing](/pricing).\n").unwrap();
    let j = brain_lex::Json::parse(r#"{"base":"app","name":"Acme"}"#).unwrap();
    let mut c = Config::from_json(&j).unwrap();
    assert_eq!(c.base, "/app/");
    c.site = Some("https://acme.dev".into());
    assert_eq!(
        (
            c.abs("/pricing"),
            c.strip_base("/app/pricing"),
            c.strip_base("/app"),
            c.strip_base("/application")
        ),
        (
            "https://acme.dev/app/pricing".into(),
            "/pricing",
            "/",
            "/application"
        )
    );
    let mut pages: Vec<Page> = good_site()
        .into_iter()
        .map(|mut p| {
            p.html = p
                .html
                .replace("https://acme.dev/", "https://acme.dev/app/")
                .replace("https://acme.dev/app/og.png", "https://acme.dev/og.png");
            p
        })
        .collect();
    pages.push(page(
        "/blog/a",
        "A post under the base path — Acme blog",
        "A post that lives under the base path of the site, used to check feed URLs.",
        "<h1>A post</h1><p><a href=\"/app/pricing\">pricing</a></p>",
    ));
    pages.last_mut().unwrap().html = pages
        .last()
        .unwrap()
        .html
        .replace("https://acme.dev/blog/a\"", "https://acme.dev/app/blog/a\"");
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let file = |n: &str| {
        built
            .files
            .iter()
            .find(|(p, _)| p == n)
            .map(|(_, c)| c.clone())
            .unwrap_or_else(|| panic!("{n} missing"))
    };
    assert!(file("sitemap.xml").contains("<loc>https://acme.dev/app/pricing</loc>"));
    assert!(file("robots.txt").contains("Sitemap: https://acme.dev/app/sitemap.xml"));
    assert!(file("llms.txt").contains("(https://acme.dev/app/pricing.md)"));
    assert!(file("blog/rss.xml").contains("<link>https://acme.dev/app/blog/a</link>"));
    let m = file("manifest.webmanifest");
    assert!(
        m.contains("\"start_url\":\"/app/\"") && m.contains("\"scope\":\"/app/\""),
        "{m}"
    );
    assert!(
        pages[0].html.contains("\"url\":\"https://acme.dev/app/\""),
        "WebSite JSON-LD under the base"
    );
    assert!(
        built
            .report
            .pages
            .iter()
            .all(|p| p.indexable || p.route == "/blog/a"),
        "canonicals with the base still match their routes"
    );
    assert!(
        built.report.errors().next().is_none(),
        "links written with the base resolve: {:?}",
        built
            .report
            .errors()
            .map(|(_, f)| f.msg.clone())
            .collect::<Vec<_>>()
    );
    assert!(
        built.warnings.iter().any(|w| w.contains("robots.txt")),
        "{:?}",
        built.warnings
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn blog_posting_image_falls_back_to_the_social_card() {
    let dir = fresh_dir("ld-og");
    let mut pages = good_site();
    pages[2].article = Some(brain_seo::jsonld::Article {
        headline: "Offline task planner".into(),
        published: Some("2026-10-01".into()),
        author: Some("Ada".into()),
        ..Default::default()
    });
    let built = finish(&cfg(), &dir, &mut pages, &[], &[]).unwrap();
    let post = brain_seo::html::parse(&pages[2].html).jsonld.join("\n");
    assert!(
        post.contains("\"image\":\"https://acme.dev/og.png\""),
        "{post}"
    );
    assert!(
        built.report.pages[2]
            .findings
            .iter()
            .all(|f| !f.msg.contains("has no `image`")),
        "{:?}",
        built.report.pages[2].findings
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The site feed is written whenever a page links it, even when every indexable page is nested (no root section).
#[test]
fn site_feed_exists_without_top_level_pages() {
    let dir = fresh_dir("feed-nested");
    let mut pages = good_site();
    for p in pages.iter_mut().filter(|p| !p.route.starts_with("/blog/")) {
        p.html = p.html.replace("<head>", "<head><meta name=\"robots\" content=\"noindex\">");
    }
    let built = finish(&cfg(), &dir, &mut pages, &[], &[]).unwrap();
    let file = |n: &str| built.files.iter().find(|(p, _)| p == n).map(|(_, c)| c.clone());
    let feed = file("rss.xml").expect("rss.xml is linked from every page, so it must exist");
    assert!(feed.contains("<link>https://acme.dev/blog/offline-task-planner</link>"), "{feed}");
    assert!(pages.iter().all(|p| p.html.contains("href=\"/rss.xml\"")));
    let m = file("sections.json").unwrap();
    assert!(m.contains("\"feed\":\"https://acme.dev/rss.xml\""), "{m}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paginated_listing_pairs_hreflang_by_page() {
    // S03: one listing view renders /blog, /blog/page/2 and their Spanish twins (page 2 under a translated slug); each
    // page gets self + reciprocal alternates of its own page number, in the head and in the sitemap
    let dir = fresh_dir("hreflang-pages");
    let j = brain_lex::Json::parse(r#"{"site":"https://acme.dev","name":"Acme","i18n":{"default":"en","locales":["en","es"]}}"#).unwrap();
    let c = Config::from_json(&j).unwrap();
    let mut pages = good_site();
    for r in ["/blog", "/blog/page/2", "/es/blog", "/es/articulos/pagina/2"] {
        let mut p = page(
            r,
            &format!("Blog listing {r} — Acme offline task planner"),
            "A description that is long enough for the search result snippet of this listing page.",
            "<h1>Blog</h1><p><a href=\"/\">home</a></p>",
        );
        p.view = Some("views/blog/index.brain".into());
        if r.starts_with("/es/") {
            p.html = p.html.replace("<html lang=\"en\">", "<html lang=\"es\">");
        }
        pages.push(p);
    }
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    let by = |r: &str| pages.iter().find(|p| p.route == r).unwrap().html.clone();
    let alt = |l: &str, r: &str| format!("<link rel=\"alternate\" hreflang=\"{l}\" href=\"https://acme.dev{r}\">");
    for (en, es) in [("/blog", "/es/blog"), ("/blog/page/2", "/es/articulos/pagina/2")] {
        let want = format!("{}{}{}", alt("en", en), alt("es", es), alt("x-default", en));
        for r in [en, es] {
            let h = by(r);
            assert!(h.contains(&want), "{r}: {h}");
            assert_eq!(h.matches("hreflang=").count(), 3, "{r}: one group only");
        }
    }
    assert!(!by("/blog/page/2").contains("href=\"https://acme.dev/es/blog\""), "page 2 never points to page 1");
    assert!(!by("/es/articulos/pagina/2").contains("hreflang=\"en\" href=\"https://acme.dev/blog\""));
    let sm = built.files.iter().find(|(n, _)| n == "sitemap.xml").map(|(_, c)| c.clone()).unwrap();
    assert!(sm.contains("<loc>https://acme.dev/es/articulos/pagina/2</loc><xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"https://acme.dev/blog/page/2\"/><xhtml:link rel=\"alternate\" hreflang=\"es\" href=\"https://acme.dev/es/articulos/pagina/2\"/>"), "{sm}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn indexnow_traverses_a_sitemap_index() {
    // S02: a split sitemap is an index; IndexNow reads its local children, never sends the child sitemap URLs as pages
    let dir = fresh_dir("indexnow-index");
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::write(dir.join("brain.json"), r#"{"site":"https://acme.dev","seo":{"indexnow":true}}"#).unwrap();
    std::fs::write(dir.join(".brain_env"), "[production]\nINDEXNOW_KEY=prodkey0123456789\n").unwrap(); // gitleaks:allow -- synthetic fixture key
    let set = |range: std::ops::Range<usize>| {
        let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for i in range {
            o.push_str(&format!("  <url><loc>https://acme.dev/p/{i}</loc></url>\n"));
        }
        o + "</urlset>\n"
    };
    let index = |kids: &[&str]| {
        let mut o = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<sitemapindex xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\">\n");
        for k in kids {
            o.push_str(&format!("  <sitemap><loc>{k}</loc></sitemap>\n"));
        }
        o + "</sitemapindex>\n"
    };
    std::fs::write(dir.join("dist/sitemap.xml"), index(&["https://acme.dev/sitemap-1.xml", "https://acme.dev/sitemap-2.xml"])).unwrap();
    std::fs::write(dir.join("dist/sitemap-1.xml"), set(0..50_000)).unwrap();
    std::fs::write(dir.join("dist/sitemap-2.xml"), set(49_999..50_001)).unwrap(); // one duplicate across children
    if std::env::var("INDEXNOW_KEY").is_ok() {
        return;
    }
    let (code, out) = brain_seo::cli(&dir, &["indexnow".into(), "--dry-run".into()]);
    assert_eq!(code, 0, "{}", &out[..out.len().min(400)]);
    assert!(!out.contains("sitemap-1.xml") && !out.contains("sitemap-2.xml"), "child sitemaps are not pages");
    assert!(out.contains("\"https://acme.dev/p/0\"") && out.contains("\"https://acme.dev/p/50000\""));
    assert_eq!(out.matches("https://acme.dev/p/49999\"").count(), 1, "deduplicated");
    assert_eq!(out.matches("POST https://api.indexnow.org/indexnow").count(), 6, "10 000 URLs per request");
    // a missing child, or one outside the site, is an actionable failure
    std::fs::remove_file(dir.join("dist/sitemap-2.xml")).unwrap();
    let (code, out) = brain_seo::cli(&dir, &["indexnow".into(), "--dry-run".into()]);
    assert_eq!(code, 1);
    assert!(out.contains("sitemap-2.xml") && out.contains("fix:"), "{out}");
    std::fs::write(dir.join("dist/sitemap.xml"), index(&["https://acme.dev/../secret.xml"])).unwrap();
    let (code, out) = brain_seo::cli(&dir, &["indexnow".into(), "--dry-run".into()]);
    assert_eq!(code, 1);
    assert!(out.contains("fix:"), "{out}");
    std::fs::write(dir.join("dist/sitemap.xml"), index(&["https://other.example/sitemap-1.xml"])).unwrap();
    let (code, out) = brain_seo::cli(&dir, &["indexnow".into(), "--dry-run".into()]);
    assert_eq!(code, 1);
    assert!(out.contains("other.example") && out.contains("fix:"), "{out}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn declared_icon_in_public_becomes_the_page_icon() {
    // zero config: public/favicon.svg (or an icon PNG) is linked as the page icon when the page links none
    let dir = fresh_dir("icon-default");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    std::fs::write(dir.join("public/favicon.svg"), "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1 1\"/>").unwrap();
    std::fs::write(dir.join("public/icon-192.png"), [0x89u8, b'P', b'N', b'G']).unwrap();
    let mut pages = good_site();
    pages[1].html = pages[1].html.replace("</head>", "<link rel=\"icon\" href=\"/own.png\"></head>");
    finish(&cfg(), &dir, &mut pages, &[], &[]).unwrap();
    assert!(pages[0].html.contains("<link rel=\"icon\" href=\"/favicon.svg\" type=\"image/svg+xml\">"), "{}", pages[0].html);
    assert!(pages[0].html.contains("<link rel=\"apple-touch-icon\" href=\"/icon-192.png\">"), "{}", pages[0].html);
    assert_eq!(pages[1].html.matches("rel=\"icon\"").count(), 1, "a page's own icon wins: {}", pages[1].html);
    assert!(pages[1].html.contains("/own.png"));
    // nothing declared, nothing linked
    let bare = fresh_dir("icon-none");
    let mut pages = good_site();
    finish(&cfg(), &bare, &mut pages, &[], &[]).unwrap();
    assert!(!pages[0].html.contains("rel=\"icon\""));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&bare);
}

fn focus_page(route: &str, title: &str, h1: &str, body: &str) -> Page {
    Page {
        route: route.into(),
        file: format!("{}/index.html", route.trim_matches('/')),
        html: format!("<!doctype html><html lang=\"en\"><head><title>{title}</title></head><body><main><h1>{h1}</h1>{body}</main></body></html>"),
        ..Page::default()
    }
}

fn focus_report(terms: &[&str], pages: &[Page]) -> brain_seo::audit::Report {
    let cfg = Config { site: Some("https://acme.dev".into()), focus: terms.iter().map(|t| t.to_string()).collect(), ..Config::default() };
    audit(&Site { cfg: &cfg, pages, routes: &[], assets: &[], redirects: &[], images: &[], i18n: None })
}

#[test]
fn focus_terms_match_across_case_and_accents_and_report_their_numbers() {
    let pages = [
        focus_page("/", "Dise\u{f1}o gr\u{e1}fico para equipos", "Inicio", "<p><a href=\"/diseno-grafico\">dise\u{f1}o gr\u{e1}fico</a></p>"),
        focus_page("/diseno-grafico", "DISENO GRAFICO, la gu\u{ed}a", "Dise\u{f1}o Gr\u{e1}fico", "<p>Una gu\u{ed}a.</p>"),
        focus_page("/elsewhere", "Something else entirely", "Something else", "<p>About dise\u{f1}o gr\u{e1}fico.</p>"),
        focus_page("/detalle", "Un detalle sin relacion", "Detalle", "<p>Nada del tema.</p>"),
    ];
    let r = focus_report(&["Dise\u{f1}o Gr\u{e1}fico"], &pages);
    let t = &r.focus[0];
    assert_eq!(t.hubs, ["/diseno-grafico"]);
    assert_eq!((t.mentions, t.inbound, t.anchors_with_term), (3, 1, 1));
    assert_eq!(t.unlinked, ["/elsewhere"], "/detalle does not mention the term and owes it nothing");
    let codes: Vec<&str> = r.site.iter().map(|f| f.code).collect();
    assert_eq!(codes, ["B1865"]);
    assert_eq!(r.site[0].level, brain_seo::Level::Info);
    assert!(r.errors().next().is_none(), "focus findings never block");
    assert!(r.text().contains("focus \"Dise") && r.to_json().stringify().contains("mentionsWithoutLink"));
    assert_eq!(focus_report(&[], &pages).focus, []);
}

#[test]
fn no_focus_message_promises_ranking() {
    for (code, title, why, _) in brain_seo::audit::CATALOG.iter().filter(|c| ("B1861".."B1867").contains(&c.0)) {
        let all = format!("{code} {title} {why}").to_lowercase();
        assert!(!all.contains("rank") || all.contains("not "), "{all}");
    }
}

#[test]
fn a_term_in_nearly_every_title_is_braked_and_never_an_error() {
    let body = "<p>Text.</p>";
    let pages: Vec<Page> = ["/", "/a", "/b", "/c", "/d"].iter().map(|r| focus_page(r, &format!("Task planner {r}"), "Page", body)).collect();
    let r = focus_report(&["task planner"], &pages);
    assert!(r.site.iter().any(|f| f.code == "B1866" && f.msg.contains("5 of 5")), "{:?}", r.site);
    assert!(r.errors().next().is_none());
}

#[test]
fn intentional_external_links_never_count_as_inbound_for_a_local_focus_hub() {
    let home = focus_page("/", "Home", "Home", "<a rel='external' href='https://acme.dev/small-teams'>Small teams</a>");
    let hub = focus_page("/small-teams", "Small teams guide", "Small teams", "A useful guide for small teams.");
    let report = focus_report(&["small teams"], &[home, hub]);
    assert_eq!(report.focus[0].inbound, 0);
    assert!(report.site.iter().any(|finding| finding.code == "B1865"));
}

#[test]
fn a_server_template_can_be_a_hub_because_its_h1_is_unknown() {
    let mut hub = focus_page("/small-teams", "Small teams guide", "x", "");
    hub.html = "<!doctype html><html lang=\"en\"><head><title>Small teams guide</title></head><body></body></html>".into();
    hub.ssr = true;
    let r = focus_report(&["small teams"], &[focus_page("/", "Small teams home", "Home", ""), hub]);
    assert_eq!(r.focus[0].hubs, ["/small-teams"]);
}

#[test]
fn seo_focus_reads_a_list_and_rejects_anything_else() {
    let read = |s: &str| Config::from_json(&brain_lex::Json::parse(s).unwrap());
    assert_eq!(read(r#"{"seo":{"focus":["a b","c"]}}"#).unwrap().focus, ["a b", "c"]);
    assert!(read(r#"{"seo":{"focus":["a","b","c","d"]}}"#).is_ok(), "over the limit is a finding, not a config error");
    assert!(read(r#"{"seo":{"focus":"a"}}"#).unwrap_err().contains("seo.focus"));
    assert!(read(r#"{"seo":{"focus":[""]}}"#).is_err());
}

#[test]
fn the_url_register_names_what_disappeared_and_what_is_new() {
    let dir = std::env::temp_dir().join(format!("brain-seo-register-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(brain_seo::register_read(&dir), None, "no file, no register: it is opt-in");
    std::fs::write(dir.join(brain_seo::REGISTER), "# comment\n/a\n\n/old\n/moved\n").unwrap();
    let list = brain_seo::register_read(&dir).unwrap();
    assert_eq!(list, ["/a", "/old", "/moved"]);
    let rules = brain_seo::redirects::parse(r#"[{ "from": "/moved", "to": "/a" }]"#).unwrap();
    assert_eq!(brain_seo::register_gone(&list, &|p| p == "/a", &rules), ["/old"], "a redirect keeps the URL working");
    let cfg = Config::default();
    let pages = [focus_page("/a", "Page a", "A", ""), focus_page("/b", "Page b", "B", "")];
    assert_eq!(brain_seo::register_new(&cfg, &pages, &list), ["/b"]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_later_page_with_its_canonical_at_page_one_is_an_error() {
    let later = |canonical: &str| Page {
        route: "/blog/page/2".into(),
        file: "blog/page/2/index.html".into(),
        html: format!("<!doctype html><html lang=\"en\"><head><title>Blog, second page</title><link rel=\"canonical\" href=\"https://acme.dev{canonical}\"></head><body><main><h1>Blog</h1></main></body></html>"),
        ..Page::default()
    };
    let level = |canonical: &str| {
        let r = focus_report(&[], &[later(canonical)]);
        r.pages[0].findings.iter().find(|f| f.code == "B1872").map(|f| f.level)
    };
    assert_eq!(level("/blog"), Some(brain_seo::Level::Error));
    assert_eq!(level("/blog/page/2"), None, "its own canonical is the right answer");
}

// A view's literal `canonical="/pricing/"` disagreed with the sitemap (`/pricing`), and under `trailingSlash: always`
// the sitemap listed URLs that redirect. The page's own canonical and its sitemap entry now follow the policy.
#[test]
fn self_canonical_and_sitemap_follow_the_trailing_slash_policy() {
    use brain_seo::redirects::{Policy, Slash};
    for (slash, want) in [(Slash::Never, "https://acme.dev/pricing"), (Slash::Ignore, "https://acme.dev/pricing"), (Slash::Always, "https://acme.dev/pricing/")] {
        let dir = fresh_dir("slash");
        let mut c = cfg();
        c.redirect_policy = Policy { slash, host: None };
        let mut pages = good_site();
        for written in ["https://acme.dev/pricing", "https://acme.dev/pricing/", "/pricing/"] {
            pages[1].html = pages[1].html.replace("<link rel=\"canonical\" href=\"https://acme.dev/pricing\">", &format!("<link rel=\"canonical\" href=\"{written}\">"));
            let mut ps = pages.clone();
            let built = finish(&c, &dir, &mut ps, &[], &[]).unwrap();
            let canonical = brain_seo::html::parse(&ps[1].html).link("canonical").map(str::to_string);
            let expect = if written.starts_with('/') { want.trim_start_matches("https://acme.dev") } else { want };
            assert_eq!(canonical.as_deref(), Some(expect), "{slash:?} {written}");
            let sitemap = &built.files.iter().find(|(p, _)| p == "sitemap.xml").expect("sitemap").1;
            assert!(sitemap.contains(&format!("<loc>{want}</loc>")), "{slash:?}: {sitemap}");
            let ld = brain_seo::html::parse(&ps[1].html).jsonld.join("\n");
            assert!(ld.contains(&format!("\"@id\":\"{want}#webpage\"")), "{slash:?}: {ld}");
            // the home page keeps its form
            assert!(sitemap.contains("<loc>https://acme.dev/</loc>"), "{sitemap}");
            pages[1].html = ps[1].html.replace(&format!("href=\"{expect}\""), "href=\"https://acme.dev/pricing\"");
        }
        // a canonical that names another page is that page's business, not this one's
        let mut ps = good_site();
        ps[1].html = ps[1].html.replace("href=\"https://acme.dev/pricing\"", "href=\"https://acme.dev/plans/\"");
        finish(&c, &dir, &mut ps, &[], &[]).unwrap();
        assert_eq!(brain_seo::html::parse(&ps[1].html).link("canonical"), Some("https://acme.dev/plans/"));
    }
    assert_eq!(Policy { slash: Slash::Always, host: None }.path_form("/feed.xml"), "/feed.xml");
    assert_eq!(Policy { slash: Slash::Always, host: None }.path_form("/a?x=1"), "/a/?x=1");
    assert_eq!(Policy { slash: Slash::Never, host: None }.path_form("/"), "/");
}

#[test]
fn a_per_request_template_gets_the_website_and_webpage_graph_with_the_route_pattern() {
    let dir = fresh_dir("server-graph");
    let c = cfg();
    let mut ps = good_site();
    let built = finish(&c, &dir, &mut ps, &[], &[]).unwrap();
    let template = "<!doctype html><html lang=\"en\"><head><title>Acme</title><link rel=\"canonical\" href=\"https://acme.dev/items/:slug\"></head><body><div id=\"brain-view\"><!--brain:ssr--></div></body></html>";
    let out = built.server_head.apply(&c, "/items/:slug", template);
    let ld = brain_seo::html::parse(&out).jsonld.join("\n");
    assert!(ld.contains("\"@type\":\"WebSite\""), "{ld}");
    assert!(ld.contains("\"@id\":\"https://acme.dev/items/:slug#webpage\""), "{ld}");
    assert!(ld.contains("\"url\":\"https://acme.dev/items/:slug\""), "{ld}");
    // the shell title is not the page's name, and the breadcrumb needs names only prerendered pages have
    assert!(!ld.contains("\"name\":\"Acme\",\"isPartOf\"") && !ld.contains("BreadcrumbList") && !ld.contains("\"breadcrumb\""), "{ld}");
    let webpage = ld.split("#webpage\"").nth(1).unwrap_or("");
    assert!(!webpage.split('}').next().unwrap_or("").contains("\"name\""), "{ld}");
    // a template that already carries its own graph is left alone
    let again = built.server_head.apply(&c, "/items/:slug", &out);
    assert_eq!(brain_seo::html::parse(&again).jsonld.len(), brain_seo::html::parse(&out).jsonld.len());
    // not-found and error templates are not URLs
    assert_eq!(built.server_head.apply(&c, "*", template), template);
}

#[test]
fn an_authored_llms_txt_in_public_is_kept() {
    let dir = fresh_dir("llms-authored");
    std::fs::create_dir_all(dir.join("public")).unwrap();
    std::fs::write(dir.join("public/llms.txt"), "# Acme\n> written by hand\n").unwrap();
    let j = brain_lex::Json::parse(r#"{"site":"https://acme.dev","name":"Acme","lang":"en"}"#).unwrap();
    let c = Config::from_json(&j).unwrap();
    let mut pages = good_site();
    let built = finish(&c, &dir, &mut pages, &[], &[]).unwrap();
    assert!(!built.files.iter().any(|(p, _)| p == "llms.txt"), "the generated llms.txt would replace public/llms.txt");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn paths_another_server_answers_are_not_checked_as_build_output() {
    let j = brain_lex::Json::parse(r#"{"site":"https://acme.dev","name":"Acme","lang":"en","seo":{"external":["/api/"]}}"#).unwrap();
    let c = Config::from_json(&j).unwrap();
    assert_eq!(c.external, ["/api/"]);
    let mut pages = good_site();
    pages[0].html = pages[0].html.replace("</main>", "<a href='https://acme.dev/api/v1/x.json'>API</a><a href='/api'>API root</a><a href='/apis-missing/'>Broken</a></main>");
    let report = audit(&Site { cfg: &c, pages: &pages, routes: &[], assets: &[], redirects: &[], images: &[], i18n: None });
    let broken: Vec<_> = report.errors().filter(|(_, finding)| finding.code == "B1819").map(|(_, finding)| finding.msg.clone()).collect();
    assert_eq!(broken.len(), 1, "{broken:?}");
    assert!(broken[0].contains("/apis-missing/"), "{broken:?}");
    // the fix names the setting that declares such paths
    assert!(report.errors().filter(|(_, f)| f.code == "B1819").all(|(_, f)| f.fix.contains("seo.external")));
    for bad in [r#"{"seo":{"external":["api/"]}}"#, r#"{"seo":{"external":["//cdn.example/"]}}"#, r#"{"seo":{"external":"/api/"}}"#] {
        assert!(Config::from_json(&brain_lex::Json::parse(bad).unwrap()).is_err(), "{bad}");
    }
}

#[test]
fn a_page_now_rendered_per_request_is_not_reported_as_removed() {
    let dir = fresh_dir("redir-ssr");
    std::fs::create_dir_all(dir.join("dist")).unwrap();
    std::fs::write(dir.join("dist/sitemap.xml"), "<urlset><url><loc>https://acme.dev/plans</loc></url><url><loc>https://acme.dev/items/7</loc></url></urlset>").unwrap();
    let c = cfg();
    let mut pages = good_site();
    let routes = vec!["/plans".to_string(), "/items/:id".to_string()];
    let built = finish(&c, &dir, &mut pages, &routes, &[]).unwrap();
    let removed: Vec<&String> = built.warnings.iter().filter(|w| w.starts_with("B1826")).collect();
    assert!(!removed.iter().any(|w| w.contains("`/plans`")), "{removed:?}");
    // a pattern does not prove one URL still answers
    assert!(removed.iter().any(|w| w.contains("`/items/7`")), "{removed:?}");
}
