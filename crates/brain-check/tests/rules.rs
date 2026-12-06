//! One test per checker rule outside the QA fixtures (B01xx, B02xx, B0302).

use brain_check::{Ctx, Imported};
use brain_parse::ast::{Prop, PropType};
use std::path::Path;

fn codes_with(path: &str, src: &str, ctx: &Ctx) -> Vec<&'static str> {
    let c = brain_parse::parse(src, Path::new(path)).unwrap_or_else(|d| panic!("{:?}", d));
    let d = brain_check::check(&c, ctx);
    for x in &d {
        assert!(!x.fix.is_empty(), "empty fix: {x}");
    }
    // B10xx (overengineering warnings) have their own tests; these snippets leave helpers unused on purpose.
    d.into_iter().map(|d| d.code).filter(|c| !c.starts_with("B10")).collect()
}

fn codes(src: &str) -> Vec<&'static str> {
    codes_with("comp/x.brain", src, &Ctx::default())
}

fn diags(src: &str) -> Vec<brain_lex::Diag> {
    brain_check::check(&brain_parse::parse(src, Path::new("comp/x.brain")).unwrap_or_else(|d| panic!("{:?}", d)), &Ctx::default())
}

// A model used to other frameworks writes `$event`; "declare it as a signal" would send it the wrong way.
#[test]
fn the_magic_event_name_gets_a_fix_that_says_how_a_handler_receives_the_event() {
    for src in ["<script>let v = sig('')</script><input aria-label=\"v\" on:input={v = $event.target.value}>", "<script>let v = sig('')</script><input aria-label=\"v\" on:input={v = event.target.value}>"] {
        let d = diags(src);
        let d = d.iter().find(|d| d.code == "B0111").unwrap_or_else(|| panic!("{d:?}"));
        assert!(d.fix.contains("on:input={(e) =>") && d.fix.contains("first parameter") && !d.fix.contains("sig("), "{}", d.fix);
    }
    let shown = diags("<p>{$event}</p>");
    assert!(shown.iter().any(|d| d.code == "B0111" && d.fix.contains("as a parameter")), "{shown:?}");
    // the parameter itself is a declared name, and an unrelated name keeps the usual fix
    assert!(codes("<script>let v = sig('')</script><input aria-label=\"v\" on:input={(e) => v = e.target.value}>").is_empty());
    let other = diags("<button on:click={zzqq()}>x</button>");
    assert!(other.iter().any(|d| d.code == "B0111" && d.fix.contains("declare it")), "{other:?}");
}

#[test]
fn script_rules() {
    assert_eq!(codes("<script>let n = sig(0)\nconst f = () => this.n</script><p>x</p>"), ["B0102"]);
    assert_eq!(codes("<script>var n = 1</script>{n}"), ["B0103"]);
    assert_eq!(codes("<script>let count = sig(0)</script><p>{cuont}</p>"), ["B0111"]);
    assert_eq!(codes("<script>const r = eval('1')</script>{r}"), ["B0105"]);
    // `fetch` is a known global; in client code it only gets the B1107 nudge towards `api()`.
    assert_eq!(codes("<script>const t = Math.max(1, 2); fetch('/x'); new IntersectionObserver(() => {})</script>{t}"), ["B1107"]);
}

#[test]
fn reactivity_rules() {
    assert_eq!(codes("<script>let n = sig(0)\nlet d = drv(() => n * 2)\nconst f = () => { d = 3 }</script><p>x</p>"), ["B0112"]);
    assert_eq!(codes("<meta props=\"a:num=0\"><script>const f = () => { a = 3 }</script><p>x</p>"), ["B0112"]);
    assert_eq!(codes("<script>let xs = sig([])\nconst add = (x) => xs.push(x)</script><p>x</p>"), ["B0113"]);
    assert_eq!(codes("<script>let u = sig({})\nconst f = () => { u.name = 'a' }</script><p>x</p>"), ["B0113"]);
    assert_eq!(codes("<script>let xs = sig([])</script>{#each xs as it (it.id)}<button on:click={it.done = true}>x</button>{/each}"), ["B0114"]);
    assert_eq!(codes("<script>const f = () => { let n = sig(0) }</script><p>x</p>"), ["B0115"]);
    assert_eq!(codes_with("ui/x.brain", "<script>let n = sig(0)</script>{n}", &Ctx::default()), ["B0116"]);
    assert_eq!(codes("<script>export async function load(ctx) { return {} }</script><p>x</p>"), ["B0117"]);
    assert_eq!(codes("<script>const k = 'x'\nconst f = () => emit(k)</script><p>x</p>"), ["B0118"]);
    // Fine: reassigning sigs, immutable updates, writes inside handlers.
    assert!(codes("<script>let xs = sig([])\nlet n = sig(0)\nconst add = (x) => { xs = [...xs, x]; n++ }</script><button on:click={add(1)}>+</button>").is_empty());
}

#[test]
fn markup_rules() {
    assert_eq!(codes("<script>let xs = sig([])</script><ul>{#each xs as x}<li>{x}</li>{/each}</ul>"), ["B0202"]);
    assert_eq!(codes("<Card />"), ["B0203"]);
    assert_eq!(codes("<script>let d = drv(() => 1)</script><input aria-label=\"x\" bind:value={d} />"), ["B0204"]);
    assert_eq!(codes("<script>let s = sig('')</script><input aria-label=\"x\" bind:text={s} />"), ["B0205"]);
    assert_eq!(codes("<script>let n = sig(0)</script><button on:click>{n}</button>"), ["B0208"]);
    assert_eq!(codes("<p title=\"a\" title=\"b\">x</p>"), ["B0209"]);

    let mut ctx = Ctx::default();
    let prop = |name: &str, optional: bool| Prop { name: name.into(), ty: PropType::Str, optional, default: None, bindable: false, span: Default::default() };
    ctx.imports.insert("./card.brain".into(), Imported::Brain(vec![prop("title", false), prop("sub", true)]));
    let src = "<script>import Card from './card.brain'</script>";
    assert_eq!(codes_with("comp/x.brain", &format!("{src}<Card title=\"a\" titel=\"b\" />"), &ctx), ["B0206"]);
    assert_eq!(codes_with("comp/x.brain", &format!("{src}<Card sub=\"a\" />"), &ctx), ["B0207"]);
    ctx.imports.insert("./card.brain".into(), Imported::Missing);
    assert_eq!(codes_with("comp/x.brain", &format!("{src}<Card />"), &ctx), ["B0119"]);
}

#[test]
fn css_tokens_and_mixins() {
    let ctx = Ctx { tokens: Some(vec![("--space-2".into(), "8px".into())]), ..Ctx::default() };
    assert_eq!(codes_with("comp/x.brain", "<p>x</p><style>p { padding: var(--space-3) }</style>", &ctx), ["B0302"]);
    assert!(codes_with("comp/x.brain", "<p>x</p><style>p { --mine: 1px; padding: var(--space-2) var(--mine) }</style>", &ctx).is_empty());
    assert_eq!(codes("<p>x</p><style>p { @include nope; }</style>"), ["B0303"]);
}

#[test]
fn diag_json_is_spec_shape() {
    let c = brain_parse::parse("<script>const f = () => this.n</script><p>x</p>", Path::new("comp/counter.brain")).unwrap();
    let all = brain_check::check(&c, &Ctx::default());
    let d = all.iter().find(|d| d.code == "B0102").unwrap();
    assert!(d.to_json().starts_with(r#"{"code":"B0102","file":"comp/counter.brain","line":1,"col":25,"msg":"#), "{}", d.to_json());
}

#[test]
fn contrast_resolves_color_mix_and_rejects_unverifiable() {
    let ctx = Ctx { tokens: Some(vec![("--fg".into(), "#1a1a1a".into()), ("--accent".into(), "#0071e3".into()), ("--on".into(), "#ffffff".into())]), ..Ctx::default() };
    let c = |css: &str| codes_with("comp/x.brain", &format!("<p>x</p><style>p {{ {css} }}</style>"), &ctx);
    assert_eq!(c("background: var(--accent); color: color-mix(in srgb, var(--fg), #000 40%)"), ["B0408"]);
    assert_eq!(c("background: var(--accent); color: currentColor"), ["B0408"]);
    assert!(c("background: var(--accent); color: color-mix(in srgb, var(--on) 60%, #fff)").is_empty());
    assert!(c("background: var(--accent); color: var(--on)").is_empty());
    let src = "<p>x</p><style>p { background: var(--accent); color: color-mix(in srgb, var(--fg), #000 40%) }</style>";
    let comp = brain_parse::parse(src, Path::new("comp/x.brain")).unwrap();
    let d = &brain_check::check(&comp, &ctx)[0];
    assert!(d.msg.contains("(#101010)") && d.msg.contains("4.05:1"), "{}", d.msg);
}

#[test]
fn each_key_fix_depends_on_item_shape() {
    let fix = |src: &str| {
        let c = brain_parse::parse(src, Path::new("comp/x.brain")).unwrap();
        brain_check::check(&c, &Ctx::default()).remove(0).fix
    };
    assert!(fix("<script>let perks = sig(['a'])</script><ul>{#each perks as perk}<li>{perk}</li>{/each}</ul>").contains("key by value: `{#each perks as perk (perk)}`"));
    assert!(fix("<script>let us = sig([])</script><ul>{#each us as u}<li>{u.name}</li>{/each}</ul>").contains("(u.id)"));
}

#[test]
fn scrim_token_for_old_apps_and_synonyms() {
    // #164: `--scrim` is new in the scaffold; an older tokens file gets told what to add, never another token.
    let old = Ctx { tokens: Some(vec![("--fg".into(), "#1a1a1a".into()), ("--bg".into(), "#f5f5f7".into())]), ..Ctx::default() };
    let c = brain_parse::parse("<div class=\"v\">x</div><style>.v { background: var(--scrim); }</style>", Path::new("comp/x.brain")).unwrap();
    let d = brain_check::check(&c, &old);
    let b = d.iter().find(|d| d.code == "B0302").expect("B0302");
    assert!(b.edits.is_empty() && b.fix.contains("--scrim: rgb(15 23 42 / .45)"), "{b:?}");
    // With the token, a synonym normalizes to it.
    let new = Ctx { tokens: Some(vec![("--scrim".into(), "rgb(15 23 42 / .45)".into())]), ..Ctx::default() };
    let c = brain_parse::parse("<div class=\"v\">x</div><style>.v { background: var(--overlay); }</style>", Path::new("comp/x.brain")).unwrap();
    let d = brain_check::check(&c, &new);
    let b = d.iter().find(|d| d.code == "B0302").expect("B0302");
    assert!(b.is_info() && b.edits[0].text == "--scrim", "{b:?}");
}

#[test]
fn dead_scoped_css() {
    let b0307 = |css: &str| codes(&format!("<div class=\"a\"><p>x</p></div><style>{css}</style>")).into_iter().filter(|c| *c == "B0307").count();
    // Out of reach of `@scope ([data-b]) to ([data-b])`.
    assert_eq!(b0307("main { margin: 0 }"), 1);
    assert_eq!(b0307(".a body { margin: 0 }"), 1);
    assert_eq!(b0307("@media (min-width: 40em) { body { margin: 0 } }"), 1);
    assert_eq!(b0307(":where(html) p { margin: 0 }"), 1);
    assert_eq!(b0307(":scope ~ p { margin: 0 }"), 1);
    assert_eq!(b0307(".a { & span { margin: 0 } }"), 1);
    // Leading `body` at the top level is B0301 only.
    assert_eq!(codes("<p>x</p><style>body { margin: 0 }</style>"), ["B0301"]);
    // Live selectors.
    assert_eq!(b0307("div.a > p:not(main):nth-child(2n+1), :scope > p, [data-x=\"body\"] p { margin: 0 }"), 0);
    assert_eq!(b0307(":where(.a) p:is(p, div) { margin: 0 }"), 0);
    assert_eq!(b0307("@keyframes f { from { opacity: 0 } to { opacity: 1 } }"), 0);
    // `{@html}` writes unknown tags: no absent-tag warning.
    assert!(!codes("<script>import { sanitize } from 'brain'\nconst h = '<b>x</b>'</script><div>{@html sanitize(h)}</div><style>b { margin: 0 }</style>").contains(&"B0307"));
}

#[test]
fn navigation_through_location() {
    let diags = |src: &str| {
        let c = brain_parse::parse(src, Path::new("views/login.brain")).unwrap();
        brain_check::check(&c, &Ctx::default())
    };
    let d = diags("<script>\n  const go = () => location.assign('/account')\n</script>\n<button on:click={go}>Go</button>\n");
    let b: Vec<_> = d.iter().filter(|d| d.code == "B0129").collect();
    assert_eq!(b.len(), 1, "{d:?}");
    assert_eq!(b[0].edits[0].text, "navigate('/account')");
    let d = diags("<script>\n  const go = () => { window.location.href = `/post/${1}` }\n  const back = () => location.replace('/')\n</script>\n<button on:click={go}>Go</button><button on:click={back}>Back</button>\n");
    let t: Vec<&str> = d.iter().filter(|d| d.code == "B0129").map(|d| d.edits[0].text.as_str()).collect();
    assert_eq!(t, ["navigate(`/post/${1}`)", "navigate('/', { replace: true })"]);
    // External URLs and protocol-relative ones are fine; navigate/route need no import.
    let d = diags("<script>\n  const go = () => location.assign('https://x.dev')\n  const r = route()\n  const n = () => navigate('/account')\n</script>\n<button on:click={go}>{r.params.id}</button><button on:click={n}>A</button>\n");
    assert!(d.iter().all(|d| d.code == "B0501"), "{d:?}");
}

#[test]
fn navigation_through_location_after_sign_out_keeps_the_reload() {
    let diags = |src: &str| {
        let c = brain_parse::parse(src, Path::new("views/account.brain")).unwrap();
        brain_check::check(&c, &Ctx::default())
    };
    // A full reload is what drops client state after a sign-out: warn, but never rewrite it to a client navigation.
    for src in [
        "<script>\n  server: async function logout(ctx) { ctx.session.clear(); return true }\n  const out = async () => {\n    await logout()\n    location.assign('/')\n  }\n</script>\n<button on:click={out}>Out</button>\n",
        "<script>\n  server: async function signOut(ctx) { ctx.session.clear(); return true }\n  const out = () => signOut().then(() => { window.location.href = '/' })\n</script>\n<button on:click={out}>Out</button>\n",
        "<script>\n  server: async function log_out(ctx) { ctx.session.clear(); return true }\n</script>\n<button on:click={async () => { await log_out(); location.replace('/') }}>Out</button>\n",
    ] {
        let d = diags(src);
        let b: Vec<_> = d.iter().filter(|d| d.code == "B0129").collect();
        assert_eq!(b.len(), 1, "{d:?}");
        assert!(b[0].edits.is_empty(), "no automatic edit after a sign-out: {:?}", b[0]);
        assert!(b[0].fix.contains("sign-out"), "the fix names the reason: {:?}", b[0].fix);
    }
    // Another handler in the same file still gets its exact edit.
    let d = diags("<script>\n  server: async function logout(ctx) { ctx.session.clear(); return true }\n  const out = async () => { await logout() }\n  const go = () => location.assign('/account')\n</script>\n<button on:click={out}>Out</button><button on:click={go}>Go</button>\n");
    let b: Vec<_> = d.iter().filter(|d| d.code == "B0129").collect();
    assert_eq!(b.len(), 1, "{d:?}");
    assert_eq!(b[0].edits[0].text, "navigate('/account')");
}

#[test]
fn replacing_form_fields() {
    let diags = |src: &str| {
        let c = brain_parse::parse(src, Path::new("comp/job-form.brain")).unwrap();
        brain_check::check(&c, &Ctx::default())
    };
    let d = diags("<script>\n  let f = form({ title: 'str!' }, { submit: async (v) => v })\n  mounted(() => { f.v = { title: 'Draft' } })\n</script>\n<form on:submit={f.submit}><input aria-label=\"Title\" bind:value={f.v.title}><button>Save</button></form>\n");
    let b: Vec<_> = d.iter().filter(|d| d.code == "B0133").collect();
    assert_eq!(b.len(), 1, "{d:?}");
    assert_eq!(b[0].edits[0].text, "f.reset({ title: 'Draft' })");
    let d = diags("<script>\n  let f = form({ title: 'str!' }, { submit: async (v) => v })\n  const clear = () => { f.err = {} }\n</script>\n<form on:submit={f.submit}><input aria-label=\"Title\" bind:value={f.v.title}><button on:click={clear}>Save</button></form>\n");
    let b: Vec<_> = d.iter().filter(|d| d.code == "B0133").collect();
    assert!(b.len() == 1 && b[0].edits.is_empty(), "{d:?}");
    // writing one field, f.reset() and an unrelated `x.v = …` are fine
    let d = diags("<script>\n  let f = form({ title: 'str!' }, { submit: async (v) => v })\n  let box = { v: 1 }\n  mounted(() => { f.v.title = 'Draft'; f.reset({ title: 'Draft' }); box.v = 2 })\n</script>\n<form on:submit={f.submit}><input aria-label=\"Title\" bind:value={f.v.title}><button>Save</button></form>\n");
    assert!(!d.iter().any(|d| d.code == "B0133"), "{d:?}");
}

fn a11y(src: &str) -> Vec<&'static str> {
    codes(src).into_iter().filter(|c| c.starts_with("B041")).collect()
}

#[test]
fn link_without_accessible_name() {
    assert_eq!(a11y("<a href=\"/cart\"></a>"), ["B0411"]);
    assert_eq!(a11y("<a href=\"/cart\">   </a>"), ["B0411"]);
    assert_eq!(a11y("<a href=\"/cart\"><span></span></a>"), ["B0411"]);
    assert_eq!(a11y("<a href=\"/cart\"><img src=\"/cart.svg\" alt=\"\"></a>"), ["B0411"]);
    // an icon link with aria-label, link text, an expression or an image with alt all have a name
    assert!(a11y("<a href=\"/cart\" aria-label=\"Cart\"><span class=\"i\"></span></a>").is_empty());
    assert!(a11y("<a href=\"/cart\" aria-labelledby=\"cart-label\"></a>").is_empty());
    assert!(a11y("<a href=\"/cart\">Cart</a>").is_empty());
    assert!(a11y("<script>let n = sig('Cart')</script><a href=\"/cart\">{n}</a>").is_empty());
    assert!(a11y("<a href=\"/\"><img src=\"/acme.svg\" alt=\"Acme home\"></a>").is_empty());
    // an anchor without href is not a link
    assert!(a11y("<a id=\"top\"></a>").is_empty());
}

#[test]
fn generic_link_text() {
    for t in ["click here", "Here", "Read more", "read more…", "More", "link", "Learn more →", "  learn   more. "] {
        assert_eq!(a11y(&format!("<a href=\"/pricing\">{t}</a>")), ["B0412"], "{t}");
    }
    assert_eq!(a11y("<a href=\"/pricing\"><strong>Read more</strong></a>"), ["B0412"]);
    // aria-label overrides the visible text; a descriptive or dynamic text is fine
    assert!(a11y("<a href=\"/pricing\" aria-label=\"Read more about pricing\">Read more</a>").is_empty());
    assert!(a11y("<a href=\"/pricing\">Read the pricing guide</a>").is_empty());
    assert!(a11y("<a href=\"/pricing\">More plans</a>").is_empty());
    assert!(a11y("<script>let t = sig('x')</script><a href=\"/pricing\">Read more {t}</a>").is_empty());
}

#[test]
fn alt_text_that_describes_nothing() {
    for alt in ["hero.png", "IMG_2041.JPG", "photo of team.jpeg", "banner.webp", "logo.svg", "shot.avif", "a.gif", "image", "Photo", "picture", "logo", "icon", "img"] {
        assert_eq!(a11y(&format!("<img src=\"/x.png\" alt=\"{alt}\">")), ["B0413"], "{alt}");
    }
    assert!(a11y("<img src=\"/x.png\" alt=\"\">").is_empty());
    assert!(a11y("<img src=\"/x.png\" alt=\"Acme logo\">").is_empty());
    assert!(a11y("<img src=\"/x.png\" alt=\"The team at the offsite\">").is_empty());
    assert!(a11y("<img src=\"/x.png\" alt=\".png files explained\">").is_empty());
    assert!(brain_check::poor_alt("hero.png") && !brain_check::poor_alt("") && !brain_check::poor_alt("Hero banner"));
}

#[test]
fn iframe_without_title() {
    assert_eq!(a11y("<iframe src=\"https://maps.example.com/embed\"></iframe>"), ["B0414"]);
    assert!(a11y("<iframe src=\"https://maps.example.com/embed\" title=\"Map of our office\"></iframe>").is_empty());
    assert!(a11y("<iframe src=\"https://maps.example.com/embed\" aria-label=\"Map of our office\"></iframe>").is_empty());
}

#[test]
fn video_without_captions() {
    assert_eq!(a11y("<video controls src=\"/demo.mp4\"></video>"), ["B0415"]);
    assert_eq!(a11y("<video src=\"/demo.mp4\" autoplay></video>"), ["B0415"]);
    assert_eq!(a11y("<video controls muted src=\"/demo.mp4\"></video>"), ["B0415"]);
    assert_eq!(a11y("<video controls src=\"/demo.mp4\"><track kind=\"chapters\" src=\"/c.vtt\"></video>"), ["B0415"]);
    assert!(a11y("<video controls src=\"/demo.mp4\"><track kind=\"captions\" src=\"/demo.vtt\" srclang=\"en\" label=\"English\"></video>").is_empty());
    assert!(a11y("<video controls src=\"/demo.mp4\"><track kind=\"subtitles\" src=\"/demo.vtt\" srclang=\"en\" label=\"English\"></video>").is_empty());
    // a muted autoplay loop without controls is decorative
    assert!(a11y("<video autoplay muted loop playsinline src=\"/bg.mp4\"></video>").is_empty());
}

// The build and the server write every title and tag before `</head>`; a shell without it loses them with no error.
#[test]
fn an_app_shell_without_head_is_reported() {
    let ctx = Ctx::default();
    assert_eq!(codes_with("app.brain", "<html><body><slot /></body></html>", &ctx), ["B0940"]);
    assert_eq!(codes_with("app.brain", "<slot />", &ctx), ["B0940"]);
    assert!(codes_with("app.brain", "<html><head><title>a</title></head><body><slot /></body></html>", &ctx).is_empty());
    assert!(codes_with("comp/x.brain", "<p>x</p>", &ctx).is_empty());
}

#[test]
fn prop_default_with_an_undeclared_name_is_b0111_and_says_to_quote_text() {
    let src = "<meta props=\"kind:str=complaint\">\n<p>{kind}</p>\n";
    let c = brain_parse::parse(src, Path::new("comp/x.brain")).unwrap();
    let d = brain_check::check(&c, &Ctx::default());
    let hit = d.iter().find(|d| d.code == "B0111").unwrap_or_else(|| panic!("{d:?}"));
    assert!(hit.fix.contains("kind:str='complaint'"), "{}", hit.fix);
    assert!(!codes("<meta props=\"kind:str='complaint' n:num=1 a:list=[]\">\n<p>{kind}{n}{a.length}</p>\n").contains(&"B0111"));
}

// B0901 used to suggest `untrack(…)`, which app authors cannot call (B0111). Its fix names only primitives that
// exist, and the suggested shape checks clean.
#[test]
fn b0901_fix_suggests_only_declared_primitives_and_its_shape_checks_clean() {
    let d = diags("<script>let n = sig(0)\nfx(() => {\n  n = n + 1\n})</script><p>{n}</p>");
    let d = d.iter().find(|d| d.code == "B0901").unwrap_or_else(|| panic!("{d:?}"));
    assert!(!d.fix.contains("untrack(") && d.fix.contains("watch("), "{}", d.fix);
    let loop2 = diags("<script>let a = sig(0)\nlet b = sig(0)\nfx(() => { a = b + 1 })\nfx(() => { b = a + 1 })</script><p>{a}{b}</p>");
    let d = loop2.iter().find(|d| d.code == "B0901").unwrap_or_else(|| panic!("{loop2:?}"));
    assert!(!d.fix.contains("untrack("), "{}", d.fix);
    assert!(codes("<script>let n = sig(0)\nlet src = sig(0)\nwatch(() => src, () => {\n  n = n + 1\n})</script><p>{n}</p><button on:click={() => src++}>go</button>").is_empty());
}

#[test]
fn effect_reading_a_const_declared_below() {
    let diags = |src: &str| {
        let c = brain_parse::parse(src, Path::new("comp/keys.brain")).unwrap();
        brain_check::check(&c, &Ctx::default())
    };
    // B0134: the effect runs during the script, before `key` is initialized
    let d = diags("<script>\n  fx(() => { addEventListener('keydown', key); return () => removeEventListener('keydown', key) })\n  const key = (e) => {}\n</script>\n<p>hi</p>\n");
    let b: Vec<_> = d.iter().filter(|d| d.code == "B0134").collect();
    assert_eq!(b.len(), 1, "{d:?}");
    assert!(!d.iter().any(|d| d.code == "B0111"), "addEventListener is a Web global: {d:?}");
    // `immediate` runs the callback during the script, and the source getter always does
    for bad in [
        "<script>\n  let q = sig(0)\n  watch(() => q, () => { saved = 1 }, { immediate: true })\n  let saved = sig(0)\n</script>\n<p>{saved}{q}</p>\n",
        "<script>\n  watch(() => q, () => {})\n  let q = sig(0)\n</script>\n<p>{q}</p>\n",
    ] {
        let d = diags(bad);
        assert_eq!(d.iter().filter(|d| d.code == "B0134").count(), 1, "{bad}: {d:?}");
    }
    // declared above, a hoisted function, or a parameter of the same name: fine
    for ok in [
        "<script>\n  const key = (e) => {}\n  fx(() => { addEventListener('keydown', key); return () => removeEventListener('keydown', key) })\n</script>\n<p>hi</p>\n",
        "<script>\n  fx(() => { addEventListener('keydown', key); return () => removeEventListener('keydown', key) })\n  function key(e) {}\n</script>\n<p>hi</p>\n",
        "<script>\n  fx(() => [1].map((key) => key))\n  const key = 2\n</script>\n<p>{key}</p>\n",
        // a `watch` callback waits for a change and a nested listener runs later: both read after the declaration
        "<script>\n  let q = sig(0)\n  watch(() => q, () => { saved = 1 })\n  let saved = sig(0)\n</script>\n<p>{saved}{q}</p>\n",
        "<script>\n  let q = sig(0)\n  fx(() => { q; addEventListener('keydown', () => key()) })\n  const key = () => {}\n</script>\n<p>{q}</p>\n",
    ] {
        let d = diags(ok);
        assert!(!d.iter().any(|d| d.code == "B0134"), "{ok}: {d:?}");
    }
}

#[test]
fn importing_what_a_module_does_not_export() {
    let check = |src: &str| {
        let c = brain_parse::parse(src, Path::new("comp/probe.brain")).unwrap();
        let mut ctx = Ctx::default();
        ctx.module_exports.insert("../lib/route-helper.jsbrain".into(), (vec!["currentTab".into()], false));
        brain_check::check(&c, &ctx).into_iter().filter(|d| d.code == "B0135").collect::<Vec<_>>()
    };
    // B0135: a default import of a module with only named exports is undefined (a static build fails to link)
    let d = check("<script>\n  import H from '../lib/route-helper.jsbrain'\n  const tab = drv(() => H.currentTab())\n</script>\n<p>{tab}</p>\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].fix.contains("import { currentTab }"), "{d:?}");
    assert_eq!(check("<script>\n  import { currentTab, nope } from '../lib/route-helper.jsbrain'\n</script>\n<p>{currentTab()}{nope}</p>\n").len(), 1);
    for ok in [
        "<script>\n  import { currentTab } from '../lib/route-helper.jsbrain'\n</script>\n<p>{currentTab()}</p>\n",
        "<script>\n  import * as H from '../lib/route-helper.jsbrain'\n</script>\n<p>{H.currentTab()}</p>\n",
    ] {
        assert!(check(ok).is_empty(), "{ok}");
    }
}

#[test]
fn a_parameter_named_like_a_helper_hides_it() {
    let b0139 = |path: &str, src: &str| {
        let c = brain_parse::parse(src, Path::new(path)).unwrap();
        brain_check::check(&c, &Ctx::default()).into_iter().filter(|d| d.code == "B0139").collect::<Vec<_>>()
    };
    // B0139: `text.fold` on a parameter named `text` reads the string, not the helper
    let d = b0139("server/slug.jsbrain", "<meta server>\nexport const slugify = (text) => text.fold(text).toLowerCase()\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].msg.contains("`text.fold"), "{}", d[0].msg);
    let d = b0139("lib/slug.jsbrain", "export function slugify(text) {\n  return text.fuzzy(text, [])\n}\n");
    assert_eq!(d.len(), 1, "{d:?}");
    // the parameter's own string methods, another name and the helper itself are fine
    for ok in [
        "export const slugify = (text) => text.trim().toLowerCase()\n",
        "export const slugify = (value) => text.fold(value)\n",
    ] {
        assert!(b0139("lib/slug.jsbrain", ok).is_empty(), "{ok}: {:?}", b0139("lib/slug.jsbrain", ok));
    }
}

#[test]
fn fx_starting_browser_only_work_during_ssr() {
    let b0136 = |src: &str| {
        let c = brain_parse::parse(src, Path::new("comp/step.brain")).unwrap();
        brain_check::check(&c, &Ctx::default()).into_iter().filter(|d| d.code == "B0136").collect::<Vec<_>>()
    };
    // B0136: navigate() and a server function inside a top-level fx run while the page renders on the server
    for bad in [
        "<script>\n  fx(() => { navigate('/next', { replace: true }) })\n</script>\n<p>hi</p>\n",
        "<script>\n  server: async function save(ctx, x) { return x }\n  fx(() => { save({}) })\n</script>\n<p>hi</p>\n",
        "<script>\n  let list = sig([])\n  server: async function fetchList(ctx) { return [] }\n  const refresh = async () => { list = await fetchList() }\n  fx(() => { refresh() })\n</script>\n<p>{list.length}</p>\n",
    ] {
        let d = b0136(bad);
        assert_eq!(d.len(), 1, "{bad}: {d:?}");
        assert!(d[0].fix.contains("mounted"), "{d:?}");
    }
    // mounted(), an event handler and a listener nested inside fx run only in the browser
    for ok in [
        "<script>\n  mounted(() => { navigate('/next') })\n</script>\n<p>hi</p>\n",
        "<script>\n  server: async function save(ctx) { return 1 }\n</script>\n<button on:click={() => save()}>Save</button>\n",
        "<script>\n  fx(() => { const go = () => navigate('/next'); addEventListener('popstate', go); return () => removeEventListener('popstate', go) })\n</script>\n<p>hi</p>\n",
        // the guard B0136 recommends: the rest of the fx runs only in the browser
        "<script>\n  fx(() => {\n    if (typeof location === 'undefined') return\n    if (location.pathname === '/') navigate('/start')\n  })\n</script>\n<p>hi</p>\n",
        "<script>\n  let path = sig('')\n  fx(() => {\n    if (typeof location === 'undefined' || !path) return\n    navigate(path)\n  })\n</script>\n<p>hi</p>\n",
    ] {
        assert!(b0136(ok).is_empty(), "{ok}: {:?}", b0136(ok));
    }
    // a guard that is not the server's, or navigate() before the guard, still runs during SSR
    for bad in [
        "<script>\n  let ready = sig(false)\n  fx(() => {\n    if (!ready) return\n    navigate('/next')\n  })\n</script>\n<p>hi</p>\n",
        "<script>\n  fx(() => {\n    navigate('/next')\n    if (typeof location === 'undefined') return\n  })\n</script>\n<p>hi</p>\n",
        "<script>\n  fx(() => {\n    if (typeof location !== 'undefined') return\n    navigate('/next')\n  })\n</script>\n<p>hi</p>\n",
        // the SSR shim defines window, so this guard does not stop the fx on the server
        "<script>\n  fx(() => {\n    if (typeof window === 'undefined') return\n    navigate('/next')\n  })\n</script>\n<p>hi</p>\n",
    ] {
        assert_eq!(b0136(bad).len(), 1, "{bad}: {:?}", b0136(bad));
    }
}

#[test]
fn fx_reading_browser_globals_during_ssr() {
    let b0136 = |src: &str| {
        let c = brain_parse::parse(src, Path::new("comp/prefs.brain")).unwrap();
        brain_check::check(&c, &Ctx::default()).into_iter().filter(|d| d.code == "B0136").collect::<Vec<_>>()
    };
    // B0136: a browser-only global read as the top-level fx runs throws while the page renders on the server
    for (bad, name) in [
        ("<script>\n  let theme = sig('light')\n  fx(() => { const saved = localStorage.getItem('theme'); if (saved) theme = saved })\n</script>\n<p>{theme}</p>\n", "localStorage"),
        ("<script>\n  let n = sig(0)\n  fx(() => { sessionStorage.setItem('n', String(n)) })\n</script>\n<p>{n}</p>\n", "sessionStorage"),
        ("<script>\n  let dark = sig(false)\n  fx(() => { dark = matchMedia('(prefers-color-scheme: dark)').matches })\n</script>\n<p>{dark}</p>\n", "matchMedia"),
        ("<script>\n  let n = sig(0)\n  const tick = () => { n = n + 1 }\n  fx(() => { const id = requestAnimationFrame(tick); return () => cancelAnimationFrame(id) })\n</script>\n<p>{n}</p>\n", "requestAnimationFrame"),
        ("<script>\n  let seen = sig(false)\n  fx(() => { if (localStorage.getItem('seen')) seen = true })\n</script>\n<p>{seen}</p>\n", "localStorage"),
        ("<script>\n  let wide = sig(false)\n  fx(() => { wide = window.matchMedia('(min-width: 800px)').matches })\n</script>\n<p>{wide}</p>\n", "window.matchMedia"),
        ("<script>\n  let box = ref()\n  let shown = sig(false)\n  fx(() => { const io = new IntersectionObserver((e) => { shown = e[0].isIntersecting }); return () => io.disconnect() })\n</script>\n<p bind:ref={box}>{shown}</p>\n", "IntersectionObserver"),
        ("<script>\n  let y = sig(0)\n  fx(() => y = scrollY)\n</script>\n<p>{y}</p>\n", "scrollY"),
    ] {
        let d = b0136(bad);
        assert_eq!(d.len(), 1, "{bad}: {d:?}");
        assert!(d[0].msg.contains(&format!("`{name}`")), "{bad}: {d:?}");
        assert!(d[0].fix.contains("mounted") && d[0].fix.contains("typeof"), "{d:?}");
        assert_eq!(d[0].level, brain_parse::Severity::Warning, "{d:?}");
    }
    // Not at once (callback, branch, after an early return, inside try), guarded, optional, local or client-only
    for ok in [
        "<script>\n  let n = sig(0)\n  mounted(() => { n = Number(localStorage.getItem('n') || 0) })\n</script>\n<p>{n}</p>\n",
        "<script>\n  let n = sig(0)\n  fx(() => { const save = () => localStorage.setItem('n', String(n)); addEventListener('pagehide', save); return () => removeEventListener('pagehide', save) })\n</script>\n<p>{n}</p>\n",
        "<script>\n  let open = sig(false)\n  fx(() => { if (open) localStorage.setItem('open', '1') })\n</script>\n<p>{open}</p>\n",
        "<script>\n  let open = sig(false)\n  fx(() => { if (!open) return; const h = requestAnimationFrame(() => { open = true }); return () => cancelAnimationFrame(h) })\n</script>\n<p>{open}</p>\n",
        "<script>\n  let n = sig(0)\n  fx(() => { try { localStorage.setItem('n', String(n)) } catch (e) { log(e) } })\n</script>\n<p>{n}</p>\n",
        "<script>\n  let n = sig(0)\n  fx(() => { if (typeof localStorage === 'undefined') return; localStorage.setItem('n', String(n)) })\n</script>\n<p>{n}</p>\n",
        "<script>\n  const browser = typeof window !== 'undefined'\n  let n = sig(0)\n  fx(() => { sessionStorage.setItem('n', String(n)) })\n</script>\n<p>{n} {browser}</p>\n",
        "<script>\n  let n = sig(0)\n  fx(() => { n = Number(globalThis.localStorage?.getItem('n') || 0) })\n</script>\n<p>{n}</p>\n",
        "<script>\n  let wide = sig(false)\n  fx(() => { wide = globalThis.matchMedia ? matchMedia('(min-width: 800px)').matches : false })\n</script>\n<p>{wide}</p>\n",
        "<script>\n  let location = sig('home')\n  fx(() => { log(location) })\n</script>\n<p>{location}</p>\n",
        "<meta client height=\"320px\">\n<script>\n  let n = sig(0)\n  fx(() => { n = Number(localStorage.getItem('n') || 0) })\n</script>\n<p>{n}</p>\n",
    ] {
        assert!(b0136(ok).is_empty(), "{ok}: {:?}", b0136(ok));
    }
}

#[test]
fn fx_querying_the_document_before_mount_says_to_use_mounted() {
    let b0201 = |src: &str| diags(src).into_iter().filter(|d| d.code == "B0201").collect::<Vec<_>>();
    // A layout's fx runs while mount builds it: neither its nodes nor the view's are in the page yet
    let d = b0201("<script>\n  fx(() => { for (const v of document.querySelectorAll('video')) v.play() })\n</script>\n<slot />\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].msg.contains("before the component's nodes") && d[0].fix.contains("mounted("), "{d:?}");
    // A listener nested in the fx runs later, once the page is there: the generic B0201 text
    let d = b0201("<script>\n  fx(() => { const on = () => document.querySelector('#out'); addEventListener('click', on); return () => removeEventListener('click', on) })\n</script>\n<p id=\"out\">x</p>\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].msg.starts_with("direct access to `document`"), "{d:?}");
}

#[test]
fn view_reading_props_without_load() {
    let b0137 = |path: &str, src: &str| {
        let c = brain_parse::parse(src, Path::new(path)).unwrap();
        brain_check::check(&c, &Ctx::default()).into_iter().filter(|d| d.code == "B0137").collect::<Vec<_>>()
    };
    // B0137: `props` is what load() returns; without load it is {} and `props.items.find` throws while rendering
    let d = b0137("views/x.brain", "<ul>{#each props.items as i (i)}<li>{i}</li>{/each}</ul>\n<p>{props.title}</p>\n");
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].fix.contains("export async function load"), "{d:?}");
    // with load(), in a layout or the error page, and in a component: no warning
    assert!(b0137("views/x.brain", "<script>\n  export async function load(ctx) { return { items: [] } }\n</script>\n<ul>{#each props.items as i (i)}<li>{i}</li>{/each}</ul>\n").is_empty());
    assert!(b0137("views/_error.brain", "<p>{props.message} {props.rid}</p>\n").is_empty());
    assert!(b0137("comp/card.brain", "<meta props=\"title:str\">\n<p>{title}</p>\n").is_empty());
}

#[test]
fn declared_twice_or_hiding_an_import_in_load() {
    let codes = |src: &str| {
        let c = brain_parse::parse(src, Path::new("views/x.brain")).unwrap();
        brain_check::check(&c, &Ctx::default()).into_iter().map(|d| d.code).filter(|c| *c == "B0138" || *c == "B0139").collect::<Vec<_>>()
    };
    // B0138: the emitted server module would throw SyntaxError and the route answers 500
    assert_eq!(codes("<script>\n  export async function load() { const a = 1; const a = 2; return { a } }\n</script>\n<p>{props.a}</p>\n"), ["B0138"]);
    // B0139: a local named like an import hides it in the whole block
    assert_eq!(codes("<script>\n  import steps from '../server/steps.jsbrain'\n  export async function load() { const steps = steps.forRun(1); return { steps } }\n</script>\n<p>{props.steps}</p>\n"), ["B0139"]);
    // separate blocks and a renamed local are fine
    assert!(codes("<script>\n  import steps from '../server/steps.jsbrain'\n  export async function load() { const list = steps.forRun(1); if (list) { const a = 1 } else { const a = 2 } return { list } }\n</script>\n<p>{props.list}</p>\n").is_empty());
}
