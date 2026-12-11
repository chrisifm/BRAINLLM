//! A value named `t` (an `{#each}` alias, `rows.map(t => t.id)`) is not the i18n `t()`: reading `t.id` must not import
//! brain-i18n into the server module, or a build-time content load becomes request-time and `--static` fails.
use std::path::Path;

fn server_js(source: &str) -> String {
    let options = brain_codegen::Options { runtime: "/@brain/brain.js".into(), ..Default::default() };
    brain_codegen::compile_with(source, Path::new("views/glossary.brain"), &options).unwrap_or_else(|d| panic!("{d:?}")).server_js
}

#[test]
fn a_field_of_a_value_named_t_does_not_import_i18n() {
    let aliased = server_js(
        "<meta seo title=\"Glossary\" description=\"Every term of the notes, with its meaning, in one alphabetical list for readers.\">\n<script>\n  import { entries } from 'brain:content'\n  export async function load() { return { ids: entries('notes').map(t => t.id) } }\n</script>\n<main><h1>Glossary</h1>{#each props.ids as t (t)}<p>{t}</p>{/each}</main>\n",
    );
    assert!(!aliased.contains("brain-i18n"), "{aliased}");
    let translated = server_js(
        "<meta seo title=\"Glossary\" description=\"Every term of the notes, with its meaning, in one alphabetical list for readers.\">\n<script>\n  export async function load() { return { title: t('glossary.title') } }\n</script>\n<main><h1>{props.title}</h1></main>\n",
    );
    assert!(translated.contains("brain-i18n"), "a real t() call still reads the request's locale: {translated}");
}
