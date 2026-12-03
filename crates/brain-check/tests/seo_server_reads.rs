//! B0141: `<meta seo>` values run in the view's server module, which sees imports, `load` props and the literal
//! constants copied there. B0140: a `drv`/`sig` called like a function calls its value.

use brain_check::Ctx;
use std::path::Path;

fn codes(src: &str, want: &str) -> Vec<String> {
    let c = brain_parse::parse(src, Path::new("views/about.brain")).unwrap_or_else(|d| panic!("{d:?}"));
    let d = brain_check::check(&c, &Ctx::default());
    for x in &d {
        assert!(!x.fix.is_empty() && !x.msg.is_empty(), "{x}");
    }
    d.into_iter().filter(|d| d.code == want).map(|d| d.msg).collect()
}

fn view(script: &str, seo: &str) -> String {
    format!("<script>\n{script}\n</script>\n<meta seo title=\"About\" description=\"About us.\" {seo}>\n<main><h1>About</h1></main>")
}

#[test]
fn seo_reads_a_literal_const_and_load_props() {
    let src = view("const P = { name: 'Ada', role: 'Engineer' }", "jsonld={{ '@type': 'Person', name: P.name, jobTitle: P.role }}");
    assert!(codes(&src, "B0141").is_empty(), "a literal const is copied into the server module");
    let shared = brain_check::servershare::shared(&brain_parse::parse(&src, Path::new("views/about.brain")).unwrap());
    assert!(shared.consts.contains("P"), "{shared:?}");
    let src = view("export async function load(ctx) { return { name: 'Ada' } }", "jsonld={{ '@type': 'Person', name: props.name }}");
    assert!(codes(&src, "B0141").is_empty());
}

#[test]
fn seo_reading_a_computed_const_or_state_is_b0141() {
    let src = view("const faq = [1, 2].map((n) => ({ '@type': 'Question', name: String(n) }))", "jsonld={{ '@type': 'FAQPage', mainEntity: faq }}");
    let got = codes(&src, "B0141");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("`faq`"), "{got:?}");
    let src = view("let name = sig('Ada')", "jsonld={{ '@type': 'Person', name }}");
    assert_eq!(codes(&src, "B0141").len(), 1);
}

#[test]
fn a_drv_called_like_a_function_is_b0140() {
    let src = "<script>\nlet path = sig('/about')\nlet enPath = drv(() => '/en' + path)\n</script>\n<a href={enPath()}>English</a>";
    let got = codes(src, "B0140");
    assert_eq!(got.len(), 1, "{got:?}");
    assert!(got[0].contains("`enPath`"), "{got:?}");
    // A drv whose value is a function may be called.
    let src = "<script>\nlet n = sig(1)\nlet pick = drv(() => (x) => x + n)\n</script>\n<p>{pick(2)}</p>";
    assert!(codes(src, "B0140").is_empty());
    let src = "<script>\nlet enPath = drv(() => '/en')\n</script>\n<a href={enPath}>English</a>";
    assert!(codes(src, "B0140").is_empty());
}
