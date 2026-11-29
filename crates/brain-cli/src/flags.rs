//! Unknown flags are errors. A flag nobody reads looks like it took effect: `brain test --port 5280` once read the
//! value as a path, found no tests and reported green. Commands that parse their arguments strictly are not listed.

/// Accepted by every listed command.
const GLOBAL: &[&str] = &["--json", "--quiet", "-q", "--progress"];

/// `(command, flags that take a value, switches)`.
pub(crate) const TABLE: &[(&str, &[&str], &[&str])] = &[
    ("new", &[], &["--backend", "--static"]),
    ("add", &["--props", "--store", "--get", "--post", "--fields", "--policy"], &["--bus", "--key", "--admin-ui", "--blank"]),
    ("check", &[], &[]),
    ("fix", &[], &["--force"]),
    ("doctor", &["--timeout"], &["--fix", "--force", "--viewer", "--no-browser"]),
    ("build", &["--site", "--ext", "--env"], &["--report", "--strict", "--static"]),
    ("run", &["--port", "--host", "--base", "--inspect-port", "--env"], &["--mock", "--profile", "--no-inspect", "--no-trace", "--backend"]),
    ("dev", &["--port", "--host", "--base", "--inspect-port", "--env"], &["--mock", "--profile", "--no-inspect", "--no-trace", "--backend"]),
    ("test", &["--timeout"], &["--heap", "--viewer"]),
    ("e2e", &["--timeout"], &["--heap", "--viewer"]),
    ("explain", &[], &[]),
    ("map", &["--view", "--comp", "--reads", "--limit", "--cursor"], &[]),
    ("card", &[], &[]),
    ("split", &[], &[]),
    ("spec", &["--topic"], &["--all"]),
    ("guide", &[], &[]),
    ("capabilities", &[], &[]),
    ("schema", &[], &[]),
    ("theme", &[], &["--list"]),
    ("i18n", &[], &["--missing"]),
    ("seo", &["--since", "--env", "--url", "--sample", "--path", "--delay-ms", "--from"], &["--dry-run", "--expect-noindex", "--write"]),
    ("lighthouse", &["--preset", "--chrome-flags"], &["--expect-noindex"]),
    ("stop", &[], &[]),
    ("reload", &[], &[]),
    ("status", &[], &[]),
    ("version", &[], &[]),
    ("find", &["--kind", "--limit", "--cursor"], &["--watch"]),
    ("symbols", &["--kind", "--limit", "--cursor"], &["--watch"]),
    ("refs", &["--kind", "--limit", "--cursor"], &["--watch"]),
    ("lib", &[], &[]),
    ("history", &["--request"], &[]),
    ("integration", &["--version"], &[]),
    ("deps", &["--request", "--file"], &[]),
    ("feedback", &["--request"], &[]),
    ("quality", &[], &[]),
    ("edge", &["--url", "--provider", "--request"], &[]),
    ("deploy", &["--request", "--url"], &[]),
    ("release-check", &["--env", "--url"], &[]),
    ("design", &["--request"], &[]),
    ("manifest", &["--request"], &[]),
    ("bench", &["--url", "--requests"], &[]),
    ("adopt", &[], &["--audit"]),
    ("connect", &[], &[]),
    (
        "backend",
        &[
            "--env", "--port", "--origin", "--from", "--to", "--user", "--email", "--provider", "--name", "--scopes", "--expires-days", "--daily",
            "--monthly", "--status", "--resource", "--before", "--limit", "--days", "--accept", "--only", "--file", "--url", "--path",
        ],
        &["--apply", "--with-workers", "--system", "--create-db", "--include-null"],
    ),
    ("data", &["--env", "--resource", "--limit", "--request"], &["--apply", "--include-null"]),
    ("jobs", &["--env", "--payload", "--key", "--priority", "--delay", "--id", "--concurrency"], &["--once"]),
    ("analytics", &["--env", "--since", "--days", "--viewed", "--min-views", "--within", "--not-viewed", "--tracked", "--signed-in", "--limit", "--user"], &["--csv"]),
    ("media", &["--env", "--owner", "--limit", "--offset"], &[]),
];

/// `Err` names the first flag the command does not know and what it does accept. A `--` ends the flags.
pub(crate) fn check(args: &[String]) -> Result<(), String> {
    let Some((command, rest)) = args.split_first() else { return Ok(()) };
    if command=="data" && rest.first().is_some_and(|arg|arg=="backfill") { return Ok(()) } // strict backfill parser owns its flags
    // The command catalog is a union; a reviewed request belongs only to the strict backfill subcommand.
    if command=="data" && rest.iter().take_while(|arg|arg.as_str()!="--").any(|arg|arg=="--request" || arg.starts_with("--request=")) { return Err("--request belongs to brain data backfill; ordinary data commands do not accept it".into()); }

    let Some((_, valued, switches)) = TABLE.iter().find(|(name, ..)| name == command) else { return Ok(()) };
    let mut tokens = rest.iter();
    while let Some(token) = tokens.next() {
        if token == "--" {
            break;
        }
        // a lone `-` and a negative number are values
        if !token.starts_with('-') || token.len() < 2 || token[1..].starts_with(|c: char| c.is_ascii_digit()) {
            continue;
        }
        let (name, inline) = token.split_once('=').map_or((token.as_str(), false), |(name, _)| (name, true));
        if valued.contains(&name) || name == "--progress" {
            if !inline {
                if tokens.next().is_none_or(|value| {
                    let next = value.split('=').next().unwrap_or(value);
                    value == "--" || valued.contains(&next) || switches.contains(&next) || GLOBAL.contains(&next)
                }) {
                    return Err(format!("missing value for `{name}` in brain {command}; fix: pass its value immediately after the flag"));
                }
            }
        } else if *command == "seo" && name == "--site" {
            // the audit reads dist/: its absolute URLs were fixed when it was built, a flag here could not change them
            return Err("unknown flag `--site` for brain seo: it audits dist/, whose URLs were made absolute when it was built; fix: `brain build --site https://your-domain` (or set PUBLIC_SITE_URL in .brain_env) and audit again, or `brain seo audit --url https://your-domain` for the deployed site".into());
        } else if !switches.contains(&name) && !GLOBAL.contains(&name) {
            let known: Vec<&str> = valued.iter().chain(switches.iter()).copied().collect();
            let accepted = if known.is_empty() { "it takes no flags besides --json".to_string() } else { format!("it accepts {}", known.join(", ")) };
            return Err(format!("unknown flag `{name}` for brain {command}; fix: {accepted} (`brain {command} --help` prints its usage)"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(args: &[&str]) -> Result<(), String> {
        check(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    /// Commands the documentation shows must parse; a flag added to a command but not to `TABLE` stops working silently.
    #[test]
    fn seo_site_points_at_the_build_that_fixes_the_domain() {
        for args in [&["seo", "audit", "--site", "https://example.dev"][..], &["seo", "--site=https://example.dev"]] {
            let e = run(args).unwrap_err();
            assert!(e.contains("brain build --site https://your-domain") && e.contains("--url"), "{e}");
        }
    }

    #[test]
    fn backfill_request_metadata_does_not_broaden_other_data_commands() {
        assert!(run(&["data","backfill","labels","--env","development","--apply","--request","plan.json"]).is_ok());
        assert!(run(&["data","defaults","--","--request"]).is_ok());
        for operation in ["defaults","prepare","maintain"] {
            assert!(run(&["data",operation,"--request","plan.json"]).is_err());
            assert!(run(&["data",operation,"--request=plan.json"]).is_err());
        }
    }

    #[test]
    fn every_flag_the_documentation_shows_is_accepted() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut files = vec![root.join("SPEC.md"), root.join("docs/BACKEND.md"), root.join("docs/DEPLOYMENT.md")];
        for dir in ["crates/brain-cli/guides", "docs/backend"] {
            for entry in std::fs::read_dir(root.join(dir)).unwrap() {
                files.push(entry.unwrap().path());
            }
        }
        let mut wrong = vec![];
        for file in files {
            let Ok(text) = std::fs::read_to_string(&file) else { continue };
            for mention in text.split("brain ").skip(1) {
                let end = mention.find(['`', '\n', '|', ';', '&', '#']).unwrap_or(mention.len());
                let words: Vec<&str> = mention[..end].split_whitespace().collect();
                let Some((command, rest)) = words.split_first() else { continue };
                let Some((_, valued, switches)) = TABLE.iter().find(|(name, ..)| name == command) else { continue };
                for word in rest.iter().filter(|w| w.starts_with("--")) {
                    let name = word.split('=').next().unwrap();
                    if !valued.contains(&name) && !switches.contains(&name) && !GLOBAL.contains(&name) {
                        wrong.push(format!("{}: brain {command} {name}", file.display()));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "documented flags missing from TABLE:\n{}", wrong.join("\n"));
    }

    #[test]
    fn an_unknown_flag_is_named_with_what_the_command_accepts() {
        let error = run(&["test", "--port", "5280"]).unwrap_err();
        assert!(error.contains("`--port`") && error.contains("--timeout"), "{error}");
        assert!(run(&["check", "-x"]).unwrap_err().contains("takes no flags"));
    }

    #[test]
    fn known_flags_values_and_the_end_of_flags_pass() {
        for args in [
            &["test", "comp", "--timeout", "5", "--heap", "--json"][..],
            &["test", "--timeout=5"],
            &["doctor", "--timeout", "240"],
            &["doctor", "--fix", "--timeout=120"],
            &["run", "--mock=seed", "--port=5180", "--progress=off"],
            &["add", "comp", "x", "--props", "--looks-like-a-flag"],
            &["find", "x", "--", "--anything"],
            &["seo", "indexnow", "--dry-run", "--since", "2026-01-01"],
            &["backend", "approve-contract", "--only", "items", "--apply"],
            &["backend", "approve-contract", "--only=items", "--json"],
            &["map", "-1"],
            &["changes", "--anything"],
        ] {
            assert_eq!(run(args), Ok(()), "{args:?}");
        }
    }
}
