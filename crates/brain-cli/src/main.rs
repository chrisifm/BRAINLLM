//! `brain`: the single BRAINLLM CLI. Arguments are parsed by hand (no dependencies).

// Every stderr line of this crate is one write (`brain_lex::write_stderr_line`); this shadows the standard macro.
macro_rules! eprintln {
    () => { brain_lex::write_stderr_line("") };
    ($($arg:tt)*) => { brain_lex::write_stderr_line(&format!($($arg)*)) };
}

#[cfg(unix)]
mod browser;
mod port_claim;
mod trace;
mod startup_config;
#[cfg(unix)]
mod shot;
mod seo_routes;
mod card;
mod brand;
mod brandbook;
mod edit;
mod budget;
mod build_assessment;
mod static_export;
mod static_audit;
mod build_error;
use build_error::BuildError;
#[cfg(unix)]
mod preview;
mod impact;
#[cfg(unix)]
mod cdp;
mod compiler;
mod env;
mod guide;
mod docs;
mod icons;
pub(crate) mod map;
mod mcp;
mod mcp_setup;
mod http_observer;
mod operator_tools;
mod tooling_bench;
mod adoption_audit;
mod tooling_connect;
mod practices;
mod agent;
mod backend;
mod backfill;
mod backend_conform;
mod db_audit;
mod resource_admin;
mod analytics;
mod native_vitals;
mod google_setup;
mod api_key_config;
mod webhook_config;
mod origin_check;
mod list_options;
mod lighthouse;
mod asset_check;
mod release_check;
mod deploy_check;
mod edge_plan;
mod seo_live;
mod seo_diff;
mod view_links;
mod platform_config;
mod route_executor;
mod hooks_executor;
mod backend_diff;
mod changes;
mod intelligence;
mod risk;
mod recipes;
mod releases;
mod upgrade;
mod migrate;
mod agent_cli;
mod libraries;
mod search;
mod optimization_feedback;
mod feedback;
mod flags;
mod design;
mod manifests;
mod history;
mod integrations;
mod quality;
mod quality_views;
mod deployment;
mod viewer;
mod dependencies;
mod names;
mod scaffold;
mod term;
mod spec;
#[cfg(unix)]
mod og;
#[cfg(unix)]
mod start;
#[cfg(unix)]
pub(crate) mod testrun;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

include!(concat!(env!("OUT_DIR"), "/runtime_files.rs"));

pub(crate) const USAGE: &str = "brain — the BRAINLLM toolchain (every command accepts --json)

main:
  brain --version                    prints the version (also -V, --json)
  brain seo <audit|links|preview R>  SEO audit of the built site (score per page, B18xx findings)
  brain seo preview /route --url <origin> [--json]  inspect one live HTML response
  brain seo diff --from <sitemap.xml|URL> [--json]  read-only migration coverage against dist/
  brain seo urls [--write]           the committed list of published URLs: a listed one that disappears fails the build
  brain seo audit --url <origin> [--expect-noindex]     the same audit over a running site, with its sitemap, status codes and headers
  brain lighthouse <url>             Lighthouse scores and Core Web Vitals, checked against lighthouse.minScores
  brain new <app> [--static | --backend]        creates the app (app.brain, tokens.cssbrain, views/, comp/, ui/, AGENTS.md); --backend adds accounts on the native backend
  brain run [--port 5180] [--backend] [--base /app/] [--mock[=seed]] [--profile] [--no-trace] [--inspect-port N | --no-inspect]  dev server with hot reload; the debugger on port+1; --backend also runs `brain backend serve`
  brain build [--site https://…] [--report] [--strict] [--static] [--ext web|brain]   production (--report: bytes per page before/after each pass; --strict: a page shipped without its content or a route left out fails the build)
  brain preview [--port 4173]         temporary local preview of dist/; Ctrl+C to stop
  brain doctor [--fix] [--timeout 60] [--no-browser] everything at once: check + tests + overengineering + leaks; exit ≠ 0 on any error (--no-browser: no Chrome, tests or leaks; a partial report, not a ship gate)
  brain start [--port 3000] [--instances N] [--install]   serves dist/ in production (static or server.mjs)
  brain stop | reload | status [path] control the selected project (zero-downtime reload)

granular:
  brain changes <operation> <json>   leased revision-checked file plans and commits
  brain graph | context <task> | why <target> | preflight
  brain recipe [list|name <json>] [--apply]  generated CRUD/auth flows: a preview, or written with --apply (never overwrites)
  brain find <query> | symbols <file> | refs <name> [--watch]  native AST index
  brain lib list | lib new <name>    discover native functions or create a pure project helper
  brain upgrade [--from V] [--to V] [--dry-run|--apply] [--no-doctor]  migration report from the app's recorded version to this compiler (--apply runs the safe codemods)
  brain upgrade <exact-version>      preview package pin changes and remaining decisions
  brain capabilities                 what an app can use, generated from the compiler's own tables (docs/CAPABILITIES.md)
  brain add <kind> <name> [--props \"a:num=0 b:str?\"] [--blank (comp only)]   creates a file from its template; `brain add` lists every kind
  brain check [path]                 errors and warnings with an exact fix
  brain explain <code>               what a diagnostic code means, why, and a minimal correct example
  brain fix [path] [--force]         applies the mechanical fixes inside path and checks again; without a path, no
                                     info-level normalizations; files with uncommitted changes are skipped unless --force
  brain edit <operation> <file> ...  checked AST edits: add-prop, remove-prop, rename, move, extract
  brain shot [route] [--text] [--baseline name] [--update-baseline]  Chrome screenshot and accessibility outline
  brain test [path] [--timeout 60] [--heap] [--viewer]   *.test.brain in headless Chrome + accessibility audit (+ leaks); --viewer opts in to Claude/Codex Viewer
  brain trace [<requestId>|issues] [--since 5m] [--failed] [--module m] [--limit n] [--json]  what `brain run` captured: requests, errors, CSP, sockets, queries
  brain map                          project graph: routes, components and props, modules, tests, tokens
  brain spec [--topic X] [--all]     the spec for the LLM (topics: files script markup channels css a11y tests cli)
  brain guide [topic] [--json]       playbooks per task: start views data forms server backend analytics seo a11y webmcp tests i18n performance; whats-new; migrate; docs/<path>
  brain schema                       JSON Schema of brain.json
  brain i18n --missing [--json]      per language: keys missing (exit 1) and texts still in the default language
  brain theme <preset> | --list      writes tokens.cssbrain from a preset (glass, dark, paper, contrast)
  brain docs [--check] [--out dir]   app docs generated from source (docs/app/*.md; kept fresh by brain build)
  brain card <comp>                  a component's contract (props, emits, slots, reads/writes, size, status)
  brain split <comp> <sel> <Name>    extract that subtree into a new component (refused if check fails)
  brain feedback query|watch         bounded compiler events for agents (watch: NDJSON)
  brain agent setup [--hooks]        project MCP registration and optional Claude Code edit feedback
  brain jobs <enqueue|status|work|stats|prune>  persistent Postgres jobs; workers run server/jobs handlers (`stats` alone lists every queue)
  brain jobs enqueue <queue> --payload '<json>' [--key K] [--priority N] [--delay S]  the payload is JSON in --payload, e.g. brain jobs enqueue order_receipts --payload '{\"order_id\":\"A-17\"}'
  brain design [blueprint|query|check|seed|configure|gallery]  project-owned Design System
  brain manifest query|refresh|practices  bounded component contracts, revisions and real compiler practice records
  brain bench --url <URL> [--requests 3]  bounded anonymous HTTP observations (not browser or cache-state measurement)
  brain adopt --audit [source-directory]  read-only legacy frontend inventory
  brain connect                      probe an owned local MCP child and print a client configuration proposal
  brain quality [refresh]             persistent agent improvement JSON/Markdown/panel
  brain history [operation]           project tasks, evidence and proposed lessons
  brain integration list|add|update   reviewed official SDK adapters (preview)
  brain deps analyze|preview|fetch    dependency evidence and explicit pinned CDN acquisition
  brain deploy config pm2|nginx|github-pages  guarded deployment configuration preview
  brain db audit [--env development] [--limit 50] [--json]  observe this database/role read-only
  brain google setup [--env production] [--json]  read-only Google bridge review plan
  brain edge plan|check|audit|apply [--url <origin>] [--provider cloudflare] [--request plan.json] [--json]  bounded delivery review; explicit reviewed provider apply
  brain deploy check --url <origin>   what only the live server shows: doubled headers, proxy, /health
  brain release-check [--env production] [--url <origin>] [--json]  one gate before a release: doctor, secrets, build output, SEO and the live checks
  brain media setup-gcs|list|cleanup  private media provisioning/library/owned cleanup
  brain e2e probe|run                 opt-in Claude/Codex Viewer scenarios plus AX/heap gates
  brain backend conform --url <origin> [--path /route] [--json]  bounded anonymous GET/HEAD JSON contract observations
  brain backend <serve|migrate|approve-contract|capabilities|schema|bootstrap-admin|keys|logs>  experimental Rust/Postgres resource API (loopback); serve --with-workers also runs the queues
  brain data backfill <name> --env <name> [--limit 100] [--apply --request plan.json] [--json]  deterministic checkpointed operator backfill
  brain data defaults [--resource <name>] [--limit <1..10000>] [--include-null] [--apply] preview or fill missing declared defaults in bounded batches
  brain data prepare|maintain [--apply] after an import or periodically: statistics on declared filters, lz4 storage, vacuum, warm-up and a buffers-per-row gate; prepare also rewrites stored rows
  brain vitals report --env development --days 7 --json  read-only native document-performance aggregates
  brain analytics <report|funnel|segment>  usage reports over the behavior events the backend stores
  brain risk <name> [--measure]       what changing a symbol can break, with its evidence
  brain mcp [--profile full|minimal|backend]  the same commands as MCP tools over stdio
";

mod auth_setup;
mod capabilities;

/// `BRAIN_ENV_ONLY=file` (generated PM2 file): a supervisor's environment holds other apps' secrets and stale settings
/// such as `NODE_OPTIONS`. Only the system's own variables and `BRAIN_ENV_KEEP` survive, so `.brain_env` decides the rest.
fn apply_env_policy() {
    if std::env::var("BRAIN_ENV_ONLY").as_deref() != Ok("file") {
        return;
    }
    let keep = std::env::var("BRAIN_ENV_KEEP").unwrap_or_default();
    let kept = |key: &str| matches!(key, "PATH" | "HOME" | "USER" | "LOGNAME" | "SHELL" | "LANG" | "TZ" | "TMPDIR" | "NODE_ENV" | "BRAIN_ENV_ONLY" | "BRAIN_ENV_KEEP") || key.starts_with("LC_") || keep.split(',').any(|k| k == key);
    for (key, _) in std::env::vars_os() {
        if !key.to_str().is_some_and(kept) {
            // SAFETY: first statement of `main`, before any thread exists.
            unsafe { std::env::remove_var(&key) };
        }
    }
}

fn main() -> ExitCode {
    apply_env_policy();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // INTERNALS §25: a crash is a diagnosis too. Outside the MCP server (which must outlive a failing tool), an
    // internal panic prints where it happened and the next command to run, and exits with code 3.
    if args.first().map(String::as_str) != Some("mcp") {
        std::panic::set_hook(Box::new(|info| {
            let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
            let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            // `print!` panics on a closed pipe (`brain spec | head -1`): the reader has what it wanted, so end quietly
            if closed_pipe(&msg) { std::process::exit(0); }
            eprintln!("error: internal brain error{at}: {msg}");
            eprintln!("  next: run `brain doctor` to see the app state; if it repeats, report it with the command and this message");
            std::process::exit(3);
        }));
    }
    if let Some(code) = command_help(&args) {
        return code;
    }
    if let Err(error) = flags::check(&args) {
        if want_json(&args) { println!("{}", error_json(&error)) } else { eprintln!("error: {error}") }
        return ExitCode::from(2);
    }
    let res = match args.first().map(String::as_str) {
        Some("--version") | Some("-V") | Some("version") => {
            let v = env!("CARGO_PKG_VERSION");
            if want_json(&args) {
                println!("{}", brain_mcp::Json::obj([("schemaVersion", brain_mcp::Json::Num(1.0)), ("name", brain_mcp::Json::str("brain")), ("version", brain_mcp::Json::str(v)), ("compilerVersion", brain_mcp::Json::str(brain_codegen::blocks::COMPILER_VERSION))]).stringify());
            } else {
                println!("brain {v}");
            }
            return ExitCode::SUCCESS;
        }
        Some("new") => cmd_new(&args[1..]),
        Some("add") => cmd_add(&args[1..]),
        Some("changes") | Some("graph") | Some("context") | Some("why") | Some("preflight") | Some("recipe") | Some("risk") => return agent_cli::entry(&args),
        Some("find") | Some("symbols") | Some("refs") => search::run(&args),
        Some("lib") => libraries::run(&args),
        Some("capabilities") => capabilities::render().map(|text| print!("{text}")),
        Some("history") => history_command(&args),
        Some("integration") => integration_command(&args),
        Some("deps") => {
            app_root().and_then(|root| {
                let op=args.get(1).map(String::as_str).unwrap_or("analyze");
                let mut request:serde_json::Value=serde_json::from_str(&flag(&args,"--request").unwrap_or_else(||"{}".into())).map_err(|_|"dependency request must be JSON")?;
                if let Some(file)=flag(&args,"--file") {request["file"]=serde_json::json!(file);}
                println!("{}",dependencies::query(&root,op,&request)?);Ok(())
            })
        },
        Some("e2e") => {
            if args.get(1).map(String::as_str)==Some("probe") {viewer::probe().map(|value|println!("{value}"))}
            else if args.get(1).map(String::as_str)==Some("run") {
                #[cfg(unix)] {let mut rest=args[2..].to_vec(); if !rest.iter().any(|a|a=="--viewer") {rest.push("--viewer".into());} return cmd_test(&rest);}
                #[cfg(not(unix))] {Err("E2E needs a supported local browser runner".into())}
            } else {Err("usage: brain e2e probe | brain e2e run [file-or-folder] [--json]".into())}
        },
        Some("feedback") => {
            app_root().and_then(|root| {
                let request=serde_json::from_str(&flag(&args,"--request").unwrap_or_else(||"{}".into())).map_err(|_|"feedback request must be JSON")?;
                match args.get(1).map(String::as_str).unwrap_or("query") {
                    "query" => println!("{}",feedback::query(&root,&request)?),
                    "watch" => {let result=feedback::watch(&root,&request,&mut std::io::stdout().lock())?;println!("{}",serde_json::json!({"type":"feedback-complete","cursor":result}));},
                    _ => return Err("usage: brain feedback query|watch [--request '<json>']; watch emits bounded NDJSON".into()),
                }
                Ok(())
            })
        },
        Some("quality") => {
            app_root().and_then(|root| {
                let mut value=if args.get(1).map(String::as_str)==Some("refresh") {quality::refresh(&root)?} else {quality::query(&root,&serde_json::json!({}))?};
                // evidence written by another compiler version is refreshed once so the report matches the installed one
                if value["freshness"]["frameworkStale"]==true && quality::refresh(&root).is_ok() {value=quality::query(&root,&serde_json::json!({}))?;}
                println!("{value}");Ok(())
            })
        },
        Some("release-check") => {
            let (code, out) = match app_root() {
                Ok(root) => release_check::run(&root, &args[1..]),
                Err(error) => (2, format!("error: {error}")),
            };
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("bench" | "adopt" | "connect") => return tooling_command(&args[0], &args[1..]),
        Some("db") => return db_audit::entry(&args[1..]),
        Some("google") => return google_setup::entry(&args[1..]),
        Some("edge") => { let (code, out) = edge_plan::command(app_root(), &args[1..], want_json(&args)); if code != 0 && !want_json(&args) { eprintln!("{out}"); } else { println!("{out}"); } return ExitCode::from(code); },
        Some("deploy") if args.get(1).map(String::as_str) == Some("check") => {
            let (code, out) = deploy_check::run(app_root().ok().as_deref(), &args[2..]);
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("deploy") => {
            app_root().and_then(|root| {
                if args.get(1).map(String::as_str)!=Some("config") {return Err("usage: brain deploy config pm2|nginx|github-pages --request '<json>' (preview only) | brain deploy check --url <origin>".into());}
                let target=args.get(2).ok_or("deployment target is required")?;
                let request=serde_json::from_str(&flag(&args,"--request").unwrap_or_else(||"{}".into())).map_err(|_|"deployment request must be JSON")?;
                println!("{}",deployment::preview(&root,target,&request)?);Ok(())
            })
        },
        Some("design") | Some("manifest") => project_metadata(&args),
        Some("upgrade") => return cmd_upgrade(&args[1..]),
        Some("backend") if args.get(1).is_some_and(|value| value == "conform") => {
            let (code, out) = backend_conform::run(&args[2..]);
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("backend") => backend::run(&args[1..]),
        Some("data") if args.get(1).is_some_and(|arg|arg=="backfill") => return backfill::entry(&args[2..]),
        Some("data") => backend::run(&args),
        Some("jobs") => backend::jobs(&args[1..]),
        Some("analytics") => analytics::run(&args[1..]),
        Some("vitals") => native_vitals::run(&args[1..]),
        Some("media") => backend::media(&args[1..]),
        Some("agent") => {
            if args.get(1).map(String::as_str) != Some("setup") || args.iter().skip(2).any(|s| !matches!(s.as_str(), "--hooks" | "--json")) {
                Err("usage: brain agent setup [--hooks] [--json]".into())
            } else {
                app_root().and_then(|r| agent::setup(&r,args.iter().any(|s|s=="--hooks"))).map(|files| println!("{}", serde_json::json!({"schemaVersion":1,"files":files,"restartClient":true})))
            }
        },
        Some("check") => return cmd_check(&args[1..]),
        // JSON Schema of brain.json (editor autocomplete/validation): `brain schema > brain.schema.json`
        // §27: the design tokens of the app from a preset (all text pairs pass AA; `contrast` passes AAA)
        Some("theme") => {
            let presets: Vec<(String, String)> = runtime_files().into_iter().filter_map(|(n, src)| n.strip_prefix("themes/").and_then(|x| x.strip_suffix(".cssbrain")).map(|x| (x.to_string(), src))).collect();
            match args.get(1).map(String::as_str) {
                None | Some("--list") => {
                    println!("{}", presets.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join("\n"));
                    Ok(())
                }
                Some(p) => match presets.iter().find(|(n, _)| n == p) {
                    Some((_, src)) => app_root().and_then(|r| std::fs::write(r.join("tokens.cssbrain"), src).map_err(|e| e.to_string())).map(|_| println!("tokens.cssbrain ← {p}")),
                    None => Err(format!("unknown theme `{p}`; fix: one of {}", presets.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "))),
                },
            }
        }
        // §37: what each language still lacks — keys missing in a locale file (exit 1) and texts identical to the
        // default locale's (untranslated, listed only)
        Some("i18n") => app_root().and_then(|r| {
            let Some(i) = brain_check::i18n::load(&r) else { return Err("this app has one language; fix: `brain add locale es` adds another".into()) };
            let def = i.default_file().map(|f| f.entries.clone()).unwrap_or_default();
            let mut missing_any = false;
            let mut per: Vec<(String, brain_mcp::Json)> = Vec::new();
            let mut text = String::new();
            for l in i.locales.iter().filter(|l| **l != i.default) {
                let mine = i.file(l).map(|f| f.entries.clone()).unwrap_or_default();
                let missing: Vec<&String> = def.keys().filter(|k| !mine.contains_key(*k)).collect();
                let same: Vec<&String> = def.iter().filter(|(k, (v, _, _))| mine.get(*k).is_some_and(|(w, _, _)| w == v)).map(|(k, _)| k).collect();
                missing_any |= !missing.is_empty();
                text.push_str(&format!("{l}: {} missing, {} untranslated{}\n", missing.len(), same.len(), if missing.is_empty() && same.is_empty() { " ✓" } else { "" }));
                for k in &missing {
                    text.push_str(&format!("  missing  i18n/{l}.json  {k}\n"));
                }
                for k in &same {
                    text.push_str(&format!("  same as {}  i18n/{l}.json  {k}\n", i.default));
                }
                let arr = |v: &[&String]| brain_mcp::Json::Arr(v.iter().map(|k| brain_mcp::Json::str(k.as_str())).collect());
                per.push((l.clone(), brain_mcp::Json::obj([("missing", arr(&missing)), ("untranslated", arr(&same))])));
            }
            if want_json(&args) {
                println!("{}", brain_mcp::Json::obj([("default", brain_mcp::Json::str(&i.default)), ("locales", brain_mcp::Json::Obj(per))]).stringify());
            } else {
                print!("{text}");
            }
            if missing_any { Err("some locales lack keys; fix: add them (`brain fix` copies the default text) and translate".into()) } else { Ok(()) }
        }),
        Some("schema") => {
            print!("{}", include_str!("../schema/brain.schema.json"));
            Ok(())
        }
        Some("spec") => {
            let all = args.iter().any(|a| a == "--all");
            let text = match flag(&args[1..], "--topic") {
                Some(t) => spec::topic(&t, all),
                None => Ok(if all { spec::SPEC_ALL.to_string() } else { spec::served() }),
            };
            text.map(|t| {
                if want_json(&args) {
                    println!("{}", brain_mcp::Json::obj([("spec", brain_mcp::Json::str(t))]).stringify())
                } else {
                    print!("{t}")
                }
            })
        }
        // task playbooks (what to do, in which order, how to verify), embedded from crates/brain-cli/guides/
        Some("guide") => {
            let topic = positional(&args[1..], &[]).into_iter().next();
            if want_json(&args) {
                guide::json(topic.as_deref()).map(|j| println!("{}", j.stringify()))
            } else {
                guide::text(topic.as_deref()).map(|t| print!("{t}"))
            }
        }
        // `dev` is a hidden alias of `run`: it is the name a model guesses from Vite/Next.
        Some("run") | Some("dev") => cmd_dev(&args[1..]),
        Some("doctor") => return cmd_doctor(&args[1..]),
        Some("docs") => return docs::cmd(&args[1..]),
        Some("fix") => return cmd_fix(&args[1..]),
        Some("explain") => cmd_explain(&args[1..]),
        Some("edit") => cmd_edit(&args[1..]),
        #[cfg(unix)]
        Some("shot") => {
            let result = app_root().and_then(|root| shot::run(&root,&args[1..]));
            return match result {
                Ok(j) => {
                    if args.iter().any(|a| a == "--text") && !want_json(&args) {
                        if let Some(brain_mcp::Json::Arr(shots)) = j.get("shots") { for shot in shots { println!("{}", shot.get("text").and_then(brain_mcp::Json::as_str).unwrap_or("")); } }
                    } else { println!("{}",j.stringify()); }
                    if j.get("ok") == Some(&brain_mcp::Json::Bool(true)) {ExitCode::SUCCESS} else {ExitCode::FAILURE}
                },
                Err(e) => { if want_json(&args) {println!("{}",error_json(&e))} else {eprintln!("error: {e}")}; ExitCode::from(2) }
            };
        },
        #[cfg(unix)]
        Some("preview") => app_root().and_then(|r| preview::run(&r, &args[1..])),
        // §43: one component's contract, and extracting a subtree into a new component
        Some("card") => match args.get(1) {
            Some(c) => app_root().and_then(|r| card::card(&r, c)).map(|j| println!("{}", j.stringify())),
            None => Err("usage: brain card <component>  (a name or file from `brain map`)".into()),
        },
        Some("split") => match (args.get(1), args.get(2), args.get(3)) {
            (Some(c), Some(sel), Some(name)) => app_root().and_then(|r| card::split(&r, c, sel, name, &mut |_, _| {})).map(|j| println!("{}", j.stringify())),
            _ => Err("usage: brain split <component> \"<selector>\" <NewName>  (e.g. brain split views/shop.brain \"li.row\" CartRow)".into()),
        },
        #[cfg(unix)]
        Some("start") => return cmd_start(&args[1..]),
        #[cfg(unix)]
        Some(c @ ("stop" | "reload" | "status")) => {
            let r = control_root(c, &args[1..]).and_then(|root| start::send(&root, c));
            return match r {
                Ok(j) => {
                    let ok = !j.contains("\"ok\":false");
                    println!("{j}");
                    if ok { ExitCode::SUCCESS } else { ExitCode::FAILURE }
                }
                Err(e) => {
                    if want_json(&args) { println!("{}", error_json(&e)) } else { eprintln!("error: {e}") }
                    ExitCode::from(1)
                }
            };
        }
        Some("lighthouse") => {
            let (code, out) = lighthouse::run(app_root().ok().as_deref(), &args[1..]);
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("seo") if args.get(1).is_some_and(|arg| arg == "diff") => {
            let (code, out) = seo_diff::run(app_root().ok().as_deref(), &args[1..]);
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("seo") if args[1..].iter().any(|a| a == "--url" || a.starts_with("--url=")) => {
            let (code, out) = seo_live::run(app_root().ok().as_deref(), &args[1..]);
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("seo") => {
            // brain seo <audit|links|preview <route>|indexnow> [--json]: brain-seo over dist/
            let (code, out) = match app_root() {
                Ok(root) => {
                    // `keyword` is not rendered: read it from the view of each route, as the build does
                    let mut views = Vec::new();
                    brain_files(&root.join("views"), &mut views);
                    let by_route: HashMap<String, String> = views
                        .iter()
                        .filter_map(|f| {
                            let rel = f.strip_prefix(&root).ok()?.to_string_lossy().replace('\\', "/");
                            let route = map::route_of(&rel)?;
                            let src = std::fs::read_to_string(f).ok()?;
                            let c = brain_parse::parse(&src, Path::new(&rel)).ok()?;
                            Some((route, brain_check::seo::view_info(&c).keyword?))
                        })
                        .collect();
                    brain_seo::cli_with(&root, &args[1..], &|r| by_route.get(r).cloned())
                }
                Err(e) => (2, e),
            };
            println!("{out}");
            return ExitCode::from(code.clamp(0, 255) as u8);
        }
        Some("mcp") => {
            // processes started from the MCP server (dev server, tests) print plain text: stdout is the protocol
            // SAFETY: set before any thread is spawned
            unsafe { std::env::set_var("BRAIN_MCP", "1") };
            let profile = flag(&args[1..],"--profile").unwrap_or("full".into());
            if args.iter().skip(1).any(|s|s.starts_with("--") && s!="--profile" && !s.starts_with("--profile=")) {
                Err("usage: brain mcp [--profile full|minimal|backend]".into())
            } else {mcp::run_profile(&profile)}
        }
        Some("test") => return cmd_test(&args[1..]),
        Some("trace") => app_root().and_then(|root| trace::run(&root, &args[1..])),
        Some("map") => app_root().and_then(|r| {
            // filters and pages (§43): --view <route|file>, --comp <name>, --reads <key>, --limit N, --cursor N
            let num = |k: &str| flag(&args[1..], k).map(|v| v.parse::<usize>().map_err(|_| format!("{k} must be a number")));
            let q = map::Query { view: flag(&args[1..], "--view"), comp: flag(&args[1..], "--comp"), reads: flag(&args[1..], "--reads"), limit: num("--limit").transpose()?, cursor: num("--cursor").transpose()?.unwrap_or(0) };
            let plain = q.view.is_none() && q.comp.is_none() && q.reads.is_none() && q.limit.is_none() && q.cursor == 0;
            if args.iter().any(|a| a == "--json") {
                println!("{}", map::query(&r, &q).stringify())
            } else if plain {
                print!("{}", map::text(&map::build(&r)))
            } else {
                println!("{}", map::query(&r, &q).stringify())
            }
            Ok(())
        }),
        Some("build") => return build_exit(&args[1..]),
        Some("-h") | Some("--help") | Some("help") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`; fix: run `brain help`")),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        // a command that reports its own write failure (`?` on a `writeln!`) ends as quietly as a `print!` does
        Err(e) if closed_pipe(&e) => ExitCode::SUCCESS,
        Err(e) => {
            if args.iter().any(|a| a == "--json") {
                println!("{}", error_json(&e));
            } else {
                eprintln!("error: {e}");
            }
            ExitCode::from(if backend::failed_on_configuration() { backend::CONFIG_EXIT } else { 2 })
        }
    }
}

fn tooling_command(command: &str, args: &[String]) -> ExitCode {
    let result = match command {
        "bench" => tooling_bench::run(args),
        "adopt" => adoption_audit::run(args),
        "connect" => {
            if !positional(args, &[]).is_empty() { Err("usage: brain connect [--json]".into()) }
            else { app_root().and_then(|root| std::env::current_exe().map_err(|_| "cannot resolve current brain executable".to_string()).and_then(|exe|tooling_connect::run(&root,&exe))) }
        },
        _ => Err("unknown tooling command".into()),
    };
    match result {
        Ok(value) => { let code = if value["ok"] == false {1} else {0}; println!("{value}"); ExitCode::from(code) },
        Err(error) => { if want_json(args) {println!("{}",error_json(&error));} else {eprintln!("error: {error}");} ExitCode::from(2) },
    }
}

/// The text of a write to a pipe whose reader left, as `print!` panics with it and as an `io::Error` displays it.
fn closed_pipe(message: &str) -> bool {
    message.contains("Broken pipe (os error 32)")
}

/// The `USAGE` lines of one command. A line is `  brain a <x> | b | c   description`: each `|` at the top level of the
/// command part opens an alternative, so `brain stop | reload | status` answers to the three.
fn usage_of(command: &str) -> String {
    let command = match command { "dev" => "run", "version" => "--version", other => other };
    let mut lines = Vec::new();
    for line in USAGE.lines().filter(|l| l.starts_with("  brain ")) {
        let spec = line.trim_start().split("  ").next().unwrap_or_default();
        let names = spec.split(" | ").map(|alternative| alternative.trim_start_matches("brain ").split(' ').next().unwrap_or_default());
        if names.into_iter().any(|name| name == command) {
            lines.push(line.trim_start());
        }
    }
    lines.join("\n")
}

/// `brain <command> --help` (anywhere before a `--`) and `brain help <command>`: the usage and nothing else, before
/// any command can act on the other arguments. An unknown command falls through to its own error.
fn command_help(args: &[String]) -> Option<ExitCode> {
    let first = args.first()?;
    let asked = args[1..].iter().take_while(|a| *a != "--").any(|a| a == "--help" || a == "-h");
    let command = match first.as_str() {
        "help" | "--help" | "-h" => args.get(1)?,
        _ if asked => first,
        _ => return None,
    };
    #[cfg(unix)]
    if command == "start" {
        print!("{START_USAGE}");
        return Some(ExitCode::SUCCESS);
    }
    let usage = usage_of(command);
    if usage.is_empty() {
        return None;
    }
    if want_json(args) {
        println!("{}", serde_json::json!({"schemaVersion":1,"command":command,"usage":usage}));
    } else {
        println!("{usage}");
    }
    Some(ExitCode::SUCCESS)
}

const UPGRADE_USAGE: &str = "usage: brain upgrade [--from <version>] [--to <version>] [--dry-run|--apply] [--json] [--no-doctor] | brain upgrade <exact-version> [--json] (package pin preview)";

/// `brain upgrade`: the migration report (migrate.rs), or the package-pin preview when an exact version is the first
/// argument. Exit 0 = nothing left to do, 1 = manual steps or a failing gate remain, 2 = the command could not run.
fn cmd_upgrade(args: &[String]) -> ExitCode {
    let json = want_json(args);
    let fail = |e: String| {
        if json { println!("{}", error_json(&e)) } else { eprintln!("error: {e}") }
        ExitCode::from(2)
    };
    if let Some(target) = args.first().filter(|a| !a.starts_with('-')) {
        if args.iter().skip(1).any(|a| a != "--json") {
            return fail(UPGRADE_USAGE.into());
        }
        return match app_root().and_then(|r| upgrade::preview(&r, target)) {
            Ok(v) => { println!("{v}"); ExitCode::SUCCESS }
            Err(e) => fail(e),
        };
    }
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--from" | "--to" if args.get(i + 1).is_some_and(|v| !v.starts_with('-')) => i += 1,
            a if a.starts_with("--from=") || a.starts_with("--to=") => {}
            "--dry-run" | "--apply" | "--json" | "--no-doctor" => {}
            _ => return fail(UPGRADE_USAGE.into()),
        }
        i += 1;
    }
    let apply = args.iter().any(|a| a == "--apply");
    if apply && args.iter().any(|a| a == "--dry-run") {
        return fail(format!("--apply and --dry-run exclude each other; {UPGRADE_USAGE}"));
    }
    let opts = migrate::Options { from: flag(args, "--from"), to: flag(args, "--to"), apply, doctor: !args.iter().any(|a| a == "--no-doctor") };
    match app_root().and_then(|r| migrate::run(&r, &opts)) {
        Ok(report) => {
            if json { println!("{report}") } else { print!("{}", migrate::markdown(&report)) }
            if report["ok"] == serde_json::json!(true) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
        Err(e) => fail(e),
    }
}

pub(crate) fn compatibility(root: Option<&Path>) -> brain_mcp::Json {
    use brain_mcp::Json;
    let data=brain_check::browser_compat::dataset_metadata();
    let target=root.and_then(|r|std::fs::read_to_string(r.join("brain.json")).ok()).and_then(|s|Json::parse(&s).ok()).and_then(|j|j.get("targets").and_then(Json::as_str).map(str::to_string)).unwrap_or_else(||"baseline-widely".into());
    let target=if target.len()<=32 && (matches!(target.as_str(),"baseline-widely"|"baseline-newly") || target.strip_prefix("baseline-").is_some_and(|s|s.len()==4 && s.bytes().all(|b|b.is_ascii_digit()))) {target}else{"invalid".into()};
    Json::obj([("target",Json::str(target)),("source",Json::str(data.source)),("published",Json::str(data.published)),("dataSha256",Json::str(data.data_sha256)),("archiveIntegrity",Json::str(data.archive_integrity)),("globalsSha256",Json::str(data.globals_sha256)),("license",Json::str(data.license)),("browsers",Json::Arr(data.browsers.iter().copied().map(Json::str).collect())),("features",Json::Num(data.features as f64)),("exactPaths",Json::Num(data.exact_paths as f64)),("receiverMembers",Json::Num(data.receiver_members as f64)),("rawKeys",Json::Num(data.raw_compat_keys as f64)),("unclassifiedKeys",Json::Num(data.unclassified_keys as f64)),("runtimeProof",Json::Bool(false)),("lowering",Json::Bool(false)),("coverage",Json::str("Known static declarations and guards; counts describe dataset entries, not complete source coverage"))])
}

pub(crate) fn versioned(mut value: serde_json::Value) -> serde_json::Value {
    if let Some(object) = value.as_object_mut() { object.insert("schemaVersion".into(),serde_json::json!(1)); }
    value
}

/// `"<msg>; fix: <fix>"` → `{"error": msg, "fix": fix}` (same msg/fix pair as Diag).
pub(crate) fn error_json(e: &str) -> String {
    let (msg, fix) = e.split_once("; fix: ").unwrap_or((e, ""));
    brain_mcp::Json::obj([("error", brain_mcp::Json::str(msg)), ("fix", brain_mcp::Json::str(fix))]).stringify()
}

fn want_json(args: &[String]) -> bool {
    args.iter().any(|a| a == "--json")
}

/// Value of `--flag v` or `--flag=v`.
fn flag(args: &[String], name: &str) -> Option<String> {
    let eq = format!("{name}=");
    args.iter().enumerate().find_map(|(i, a)| {
        if a == name {
            args.get(i + 1).cloned()
        } else {
            a.strip_prefix(&eq).map(str::to_string)
        }
    })
}

/// Positional arguments (without flags or their values).
fn positional(args: &[String], valued: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    let mut skip = false;
    let mut ended = false;
    for a in args {
        if ended {
            out.push(a.clone());
        } else if skip {
            skip = false;
        } else if a == "--" {
            ended = true;
        } else if a == "-q" {
            continue;
        } else if a.starts_with("--") {
            skip = valued.contains(&a.as_str()) || a == "--progress";
        } else {
            out.push(a.clone());
        }
    }
    out
}

pub(crate) fn cwd() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub(crate) fn app_root() -> Result<PathBuf, String> {
    scaffold::find_root(&cwd()).ok_or_else(|| "not inside a BRAINLLM app (tokens.cssbrain is missing); fix: `brain new <app> [--static | --backend]` or cd into its folder".into())
}

/// Explicit lifecycle targets never fall back to the current app on an invalid path.
#[cfg(unix)]
fn control_root(command: &str, args: &[String]) -> Result<PathBuf, String> {
    let paths = positional(args, &[]);
    let path = match paths.as_slice() {
        [] => return app_root(),
        [path] => Path::new(path),
        _ => return Err(format!("usage: brain {command} [path] [--json]; fix: pass at most one project directory")),
    };
    let directory = std::fs::canonicalize(path)
        .map_err(|_| format!("project directory `{}` does not exist or cannot be read; fix: pass an existing BRAINLLM project directory", path.display()))?;
    if !directory.is_dir() {
        return Err("the lifecycle target must be a directory; fix: pass the project root or one of its subdirectories".into());
    }
    scaffold::find_root(&directory).ok_or_else(|| "the target is not inside a BRAINLLM app (tokens.cssbrain is missing); fix: pass the project root or one of its subdirectories".into())
}

fn cmd_new(args: &[String]) -> Result<(), String> {
    let [name] = <[String; 1]>::try_from(positional(args, &[])).map_err(|_| "usage: brain new <app> [--static | --backend]".to_string())?;
    let dir = cwd().join(&name);
    let static_export = args.iter().any(|a| a == "--static");
    if static_export && args.iter().any(|a| a == "--backend") {
        return Err("--static and --backend are incompatible; fix: choose a static site or a server app".into());
    }
    let mut files = if static_export { scaffold::new_static_app(&dir)? } else { scaffold::new_app(&dir)? };
    let backend_report = if args.iter().any(|a| a == "--backend") { Some(auth_setup::add(&dir)?) } else { None };
    if let Some(report) = &backend_report {
        files.extend(report["written"].as_array().into_iter().flatten().filter_map(|f| f.as_str()).map(|f| dir.join(f)).filter(|f| !files.contains(f)).collect::<Vec<_>>());
    }
    let rels: Vec<String> = files.iter().map(|f| f.strip_prefix(&dir).unwrap_or(f).display().to_string()).collect();
    if want_json(args) {
        let j = brain_mcp::Json::obj([
            ("app", brain_mcp::Json::str(dir.display().to_string())),
            ("files", brain_mcp::Json::Arr(rels.iter().map(brain_mcp::Json::str).collect())),
        ]);
        println!("{}", j.stringify());
        return Ok(());
    }
    for r in rels {
        println!("+ {r}");
    }
    if let Some(report) = backend_report {
        println!("\ndone: cd {name}, then:");
        for step in report["next"].as_array().into_iter().flatten().filter_map(|n| n.as_str()) {
            println!("  {step}");
        }
        return Ok(());
    }
    println!("\ndone: cd {name} && brain run");
    Ok(())
}

fn cmd_edit(args: &[String]) -> Result<(), String> {
    if args.iter().any(|a| a.starts_with("--") && a != "--json") { return Err("unknown brain edit flag; fix: use positional operation arguments and optional --json".into()); }
    let values: Vec<&str> = args.iter().filter(|a| *a != "--json").map(String::as_str).collect();
    let op = match values.as_slice() {
        ["add-prop", _, declaration] => edit::Operation::AddProp { declaration: (*declaration).into() },
        ["remove-prop", _, name] => edit::Operation::RemoveProp { name: (*name).into() },
        ["rename", _, name] => edit::Operation::Rename { name: (*name).into() },
        ["move", _, to] => edit::Operation::Move { to: (*to).into() },
        ["extract", _, selector, name] => edit::Operation::Extract { selector: (*selector).into(), name: (*name).into() },
        _ => return Err("usage: brain edit add-prop <file> <declaration> | remove-prop <file> <prop> | rename <file> <NewName> | move <file> <destination> | extract <file> <selector> <NewName>".into()),
    };
    let result = edit::apply(&app_root()?, values[1], op, &mut |_, _| {})?;
    println!("{}", result.stringify());
    Ok(())
}

fn cmd_add(args: &[String]) -> Result<(), String> {
    let pos = positional(args, &["--props", "--store", "--get", "--post", "--fields", "--policy"]);
    if args.iter().any(|arg| arg == "--blank") && pos.first().is_none_or(|kind| kind != "comp") {
        return Err("--blank is only supported by brain add comp; fix: omit it for other file kinds".into());
    }
    if pos.len() == 1 && scaffold::add_route(&pos[0]) == Some(scaffold::AddRoute::NoName) {
        if pos[0] == "auth" {
            let report = auth_setup::add(&app_root()?)?;
            if want_json(args) { println!("{report}"); } else { auth_setup::print(&report); }
            return Ok(());
        }
        println!("+ {}", backend::add_roles(&app_root()?)?);
        return Ok(());
    }
    let [kind, name] = <[String; 2]>::try_from(pos).map_err(|_| scaffold::add_usage())?;
    let root = app_root()?;
    if scaffold::add_route(&kind) == Some(scaffold::AddRoute::Backend) {
        if args.iter().any(|a|a.starts_with("--") && !matches!(a.as_str(),"--fields"|"--policy"|"--json"|"--admin-ui") && !a.starts_with("--fields=") && !a.starts_with("--policy=")) {return Err("resource/job accepts only --fields, --admin-ui and --json".into())}
        let report = backend::add_with_policy(&root, &kind, &name, &flag(args,"--fields").unwrap_or_default(), args.iter().any(|a| a == "--admin-ui"), flag(args,"--policy").as_deref())?;
        println!("{report}"); return Ok(());
    }
    let options = scaffold::AddOptions {
        props: flag(args, "--props").unwrap_or_default(), store: flag(args, "--store"),
        blank: args.iter().any(|arg| arg == "--blank"),
        bus: args.iter().any(|a| a == "--bus"), key: args.iter().any(|a| a == "--key"),
        get: flag(args, "--get"), post: flag(args, "--post"), fields: flag(args, "--fields"),
    };
    let p = scaffold::add_with_options(&root, &kind, &name, &options)?;
    let rel = p.strip_prefix(&root).unwrap_or(&p).display().to_string();
    if want_json(args) {
        println!("{}", brain_mcp::Json::obj([("file", brain_mcp::Json::str(rel))]).stringify());
    } else {
        println!("+ {rel}");
    }
    Ok(())
}

fn brain_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || name == "dist" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            brain_files(&p, out);
        } else if p.extension().is_some_and(|e| e == "brain") {
            out.push(p);
        }
    }
}

/// Checks supported BRAINLLM source files under `target` (file or folder; defaults to the app root).
/// `Diag.file` is relative to the outermost root (highest ancestor with `tokens.cssbrain`); when walking a
/// folder, sub-apps (subfolders with their own `tokens.cssbrain`) are skipped and checked separately.
pub(crate) fn run_check(target: Option<PathBuf>) -> Result<(usize, Vec<compiler::Diag>), String> {
    run_check_base(target).map(|(n, d, _)| (n, d))
}

/// Like `run_check`, plus the base folder that `Diag.file` is relative to.
pub(crate) fn run_check_base(target: Option<PathBuf>) -> Result<(usize, Vec<compiler::Diag>, PathBuf), String> {
    let target = match target {
        Some(t) => std::path::absolute(&t).map_err(|e| e.to_string())?,
        None => app_root()?,
    };
    if let Some(app) = scaffold::find_root(&target) { brain_pack::cache::validate_public(&app)?; }
    let mut files = Vec::new();
    if target.is_file() {
        if !target.extension().is_some_and(|ext| ext == "brain" || ext == "jsbrain" || ext == "cssbrain") {
            return Err(format!("`{}` is not a BRAINLLM source; fix: pass a .brain, .jsbrain or .cssbrain file, or an app directory", target.display()));
        }
        files.push(target.clone())
    } else if target.is_dir() {
        brain_files_app(&target, &target, &mut files)
    } else {
        return Err(format!("`{}` does not exist; fix: pass the path of a .brain file or of the app", target.display()));
    }
    let base = scaffold::outer_root(&target).unwrap_or_else(|| if target.is_file() { target.parent().unwrap_or(Path::new(".")).to_path_buf() } else { target.clone() });
    let mut diags = Vec::new();
    for f in &files {
        let rel = f.strip_prefix(&base).unwrap_or(f);
        let src = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
        diags.extend(compiler::check(&src, rel, f).0);
    }
    // the app's .brain_env (B0724 malformed line, B0723 secret-shaped PUBLIC_*): keys only, never values
    if target.is_dir() {
        if let Some(app) = scaffold::find_root(&target) {
            diags.extend(env::check(&app));
            if app.join(design::FILE).is_file() { diags.extend(brandbook::missing(&app)); }
            let contract_errors = match backend::inspect(&app) {
                Ok(_) => backend::startup_contract_errors(&app),
                Err(message) => vec![message],
            };
            for message in contract_errors {
                // A handler holding a secret is already B0773, on the same file and with the real fix.
                if message.contains("detected secret literal") && diags.iter().any(|d| d.code == "B0773" && message.starts_with(&format!("{}:", d.file))) {
                    continue;
                }
                // Contract errors start with the file that names the problem and may end with their own fix.
                let (text, fix) = message.split_once("; fix: ").unwrap_or((message.as_str(), "inspect `brain backend schema --json`; fix the named literal schema, explicit policy or hook/job contract, then run brain check again"));
                let file = text.split_whitespace().next().map(|at| at.trim_end_matches(':')).filter(|at| at.starts_with("server/") || *at == "brain.json").unwrap_or("server/");
                let mut diag = compiler::Diag::new("B0735", file, brain_parse::Span::default(), text.to_string(), fix.to_string());
                diag.line=1;diag.col=1;diags.push(diag);
            }
            // links nothing answers (B0776) and titles that repeat the site name (B0777), before any build
            diags.extend(view_links::check(&app));
            // declared origins and the origins a page calls (B0744, B0745, B0746)
            diags.extend(origin_check::check(&app));
            // literal list options the resource does not declare, which the backend answers 422 on every call (B0815)
            diags.extend(list_options::check(&app));
            for (code, file, message, fix) in backend::role_warnings(&app).into_iter().chain(backend::job_warnings(&app)) {
                let mut diag = compiler::Diag::new(code, &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            for (file, message) in backend::handler_bundle_problems(&app) {
                let (text, fix) = message.split_once("; fix: ").unwrap_or((message.as_str(), "keep the imported graph server-compatible; move browser-only helpers into browser modules"));
                let mut diag = compiler::Diag::new("B0792", &file, brain_parse::Span::default(), text.to_string(), fix.to_string());
                diag.line=1;diag.col=1;diags.push(diag);
            }
            for (file, message) in route_executor::gateway_conflicts(&app) {
                let mut diag = compiler::Diag::new("B0750", &file, brain_parse::Span::default(), message,
                    "give the route a path nothing else answers (for example /hooks/payments), or move the page or file; brain run and brain start proxy declared routes on the site's own origin");
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0749: every row of a resource with a state-like field is public; advisory, never a contract error
            for (file, message, fix) in backend::row_exposure(&app) {
                let mut diag = compiler::Diag::new("B0749", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0794: a unique value the first signed-in writer takes from everybody else; advisory
            for (file, message, fix) in backend::claimable_unique_warnings(&app) {
                let mut diag = compiler::Diag::new("B0794", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0797: a field named like an internal that every reader receives; advisory, the name is only a hint
            for (file, message, fix) in backend::public_field_warnings(&app) {
                let mut diag = compiler::Diag::new("B0797", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0808: a role that updates rows it cannot read; advisory
            for (file, message, fix) in backend::blind_update_warnings(&app) {
                let mut diag = compiler::Diag::new("B0808", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0809: an operation step that confirms rows its role cannot read; advisory
            for (file, message, fix) in backend::operation_reach_warnings(&app) {
                let mut diag = compiler::Diag::new("B0809", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0813: a debit whose subject the caller chooses; advisory
            for (file, message, fix) in backend::debit_subject_warnings(&app) {
                let mut diag = compiler::Diag::new("B0813", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0812: a server route reading process.env, or a key declared only for production; advisory
            for (file, line, col, message, fix) in route_executor::env_warnings(&app) {
                let mut diag = compiler::Diag::new("B0812", &file, brain_parse::Span::default(), message, fix);
                diag.line=line;diag.col=col;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B1709: one page's files registering the same tool, which no single file can see
            for (file, tool, other, view) in brain_check::webmcp::duplicates(&app) {
                let mut diag = compiler::Diag::new("B1709", &file, brain_parse::Span::default(), format!("tool `{tool}` is also registered by {other}, and {view} loads both, so the browser refuses the second"), "give each tool a name unique on the page, or render one of the two components");
                diag.line=1;diag.col=1;diags.push(diag);
            }
            // B0790: a route or webhook secret serve disables or refuses without; names only, never values
            for (file, message, fix) in backend::secret_warnings(&app) {
                let mut diag = compiler::Diag::new("B0790", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // B0770: a bucket that never listed its types; serve refuses it too
            for (file, message, fix) in backend::bucket_type_errors(&app) {
                let mut diag = compiler::Diag::new("B0770", &file, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diags.push(diag);
            }
            // backend settings the server would refuse at startup (B0751): names only, never values
            for (message, fix) in backend::config_diagnostics(&app) {
                let mut diag = compiler::Diag::new("B0751", env::FILE, brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // platform.trustProxy (B0784): a public range, or none behind the proxy a loopback backend implies
            for (message, fix, _) in platform_config::proxy_findings(&app, env::value(&app, "production", "PUBLIC_SITE_URL").as_deref()) {
                let mut diag = compiler::Diag::new("B0784", "server/platform.jsbrain", brain_parse::Span::default(), message, fix);
                diag.line=1;diag.col=1;diag.level=brain_parse::Severity::Warning;diags.push(diag);
            }
            // Explicit frontend route constraints share the pack and redirect validators (B1880).
            for (file,result) in [("brain.json",brain_pack::routes::check_constraints(&app)),("redirects.json",brain_seo::redirects::check_constraints(&app))] {
                if let Err(message)=result {
                    let (msg,fix)=message.split_once("; fix: ").unwrap_or((message.as_str(),"use unique parameters and bounded deterministic ASCII patterns"));
                    let mut diag=compiler::Diag::new("B1880",file,brain_parse::Span::default(),msg.to_string(),fix.to_string());
                    diag.line=1;diag.col=1;diags.push(diag);
                }
            }
            // brain.json `server` (B0707): body, time and rate limits shared by brain run and the production server
            if let Err(message) = brain_pack::read_server_limits(&app) {
                let (msg, fix) = message.split_once("; fix: ").unwrap_or((message.as_str(), "set whole numbers in range"));
                let mut diag = compiler::Diag::new("B0707", "brain.json", brain_parse::Span::default(), msg.to_string(), fix.to_string());
                diag.line=1;diag.col=1;diags.push(diag);
            }
            // the language files, once per app (B1401 invalid JSON, B1402 untranslated, B1404 placeholders, B1405 locale)
            if let Some(i18n) = brain_check::i18n::load(&app) {
                diags.extend(brain_check::i18n::check_locales(&i18n));
            }
            // content collections (§33): broken frontmatter, missing title/description… with file:line (B1823/B1824)
            if app.join("content").is_dir() {
                for p in brain_seo::content::load(&app, true).1 {
                    let mut d = compiler::Diag::new(p.code, &p.file, brain_parse::Span { line: p.line as u32, col: 1, ..Default::default() }, p.msg, p.fix);
                    d.level = if p.error { brain_parse::Severity::Error } else { brain_parse::Severity::Warning };
                    diags.push(d);
                }
            }
        }
    }
    if let Some(app) = scaffold::find_root(&target) {
        apply_lint(&app, &mut diags);
    }
    track_stuck(&base, &diags);
    Ok((files.len(), diags, base))
}

/// `brain.json` → `"lint": {<code>: "off" | "info" | "warning" | "error"}` (INTERNALS §20): the quality families
/// (B09xx loops, B10xx dead code, B11xx async, B12xx compatibility, B13xx practices) can be lowered or turned off;
/// optional WebMCP B1706/7/8 advice accepts off/info/warning only. Security and tool contracts cannot be lowered.
fn apply_lint(app: &Path, diags: &mut Vec<compiler::Diag>) {
    let Some(rules) = lint_rules(app) else { return };
    diags.retain_mut(|d| {
        let Some((_, lvl)) = rules.iter().find(|(c, _)| c == d.code) else { return true };
        if !lint_adjustable(d.code) {
            return true;
        }
        let level = if practices::nudge(d.code) { practices::nudge_level(d.code,Some(lvl.as_str()),d.level.as_str()) } else { lvl.as_str() };
        d.level = match level {
            "off" => return false,
            "info" => brain_parse::Severity::Info,
            "warning" => brain_parse::Severity::Warning,
            _ => brain_parse::Severity::Error,
        };
        true
    });
}

pub(crate) fn lint_rules(app: &Path) -> Option<Vec<(String, String)>> {
    let j = brain_mcp::Json::parse(&std::fs::read_to_string(app.join("brain.json")).ok()?).ok()?;
    match j.get("lint")? {
        brain_mcp::Json::Obj(m) => Some(m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect()),
        _ => None,
    }
}

/// `brain.json` → `"fallback": {"text": "…", "retry": "…"}`: app-wide fallback text and Retry label (§42); `"error"` is read by fallback_error.
pub(crate) fn fallback_texts(app: &Path) -> (Option<String>, Option<String>) {
    let Some(j) = std::fs::read_to_string(app.join("brain.json")).ok().and_then(|s| brain_mcp::Json::parse(&s).ok()) else { return (None, None) };
    let Some(f) = j.get("fallback") else { return (None, None) };
    let text = |k: &str| -> Option<String> { f.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty()).map(|v| v.chars().take(200).collect()) };
    (text("text"), text("retry"))
}

/// brain.json `"fallback": {"error": "…"}`: the toast text for a failed handler (trimmed, ≤200 chars).
pub(crate) fn fallback_error(app: &Path) -> Option<String> {
    let j = std::fs::read_to_string(app.join("brain.json")).ok().and_then(|s| brain_mcp::Json::parse(&s).ok())?;
    j.get("fallback")?.get("error")?.as_str().map(str::trim).filter(|v| !v.is_empty()).map(|v| v.chars().take(200).collect())
}

fn lint_adjustable(code: &str) -> bool {
    practices::adjustable(code)
}

/// Stuck-loop protection (INTERNALS §25): how many fix attempts each diagnostic (code + place) has survived. An attempt
/// is a check after its file changed: re-running check on an untouched file (CI, fixtures) is not a failed fix.
/// Stored in `.brain/stuck.json` as `{key: [count, file hash]}`; a diagnostic that disappears is forgotten.
fn stuck_key(d: &compiler::Diag) -> String {
    format!("{}|{}|{}|{}", d.code, d.file, d.line, d.col)
}

fn track_stuck(root: &Path, diags: &[compiler::Diag]) {
    use brain_mcp::Json;
    let file = root.join(".brain/stuck.json");
    let prev = std::fs::read_to_string(&file).ok().and_then(|s| Json::parse(&s).ok()).unwrap_or(Json::Obj(vec![]));
    let mut kv: Vec<(String, Json)> = Vec::new();
    for d in diags.iter().filter(|d| !d.is_warning()) {
        let k = stuck_key(d);
        if kv.iter().any(|(x, _)| *x == k) {
            continue;
        }
        let hash = std::fs::read(root.join(&d.file)).map(|b| brain_pack::content_hash(&String::from_utf8_lossy(&b))).unwrap_or_default();
        let n = match prev.get(&k) {
            // same bytes as last time: nobody tried a fix, the count stays
            Some(Json::Arr(a)) if a.get(1).and_then(Json::as_str) == Some(hash.as_str()) => a.first().and_then(|n| if let Json::Num(n) = n { Some(*n) } else { None }).unwrap_or(1.0),
            Some(Json::Arr(a)) => a.first().and_then(|n| if let Json::Num(n) = n { Some(*n) } else { None }).unwrap_or(0.0) + 1.0,
            Some(Json::Num(n)) => *n + 1.0,
            _ => 1.0,
        };
        kv.push((k, Json::Arr(vec![Json::Num(n), Json::str(hash)])));
    }
    let _ = std::fs::create_dir_all(root.join(".brain"));
    let _ = std::fs::write(&file, Json::Obj(kv).stringify());
}

/// Fix attempts recorded for `d` (`[count, hash]`; a bare number from older state files).
fn stuck_n(counts: &brain_mcp::Json, d: &compiler::Diag) -> f64 {
    use brain_mcp::Json;
    match counts.get(&stuck_key(d)) {
        Some(Json::Num(n)) => *n,
        Some(Json::Arr(a)) => match a.first() {
            Some(Json::Num(n)) => *n,
            _ => 0.0,
        },
        _ => 0.0,
    }
}

/// A diagnostic is stuck when it survived 3 consecutive checks at the same place (= 2 rounds of fixing failed).
fn stuck_counts() -> brain_mcp::Json {
    app_root()
        .ok()
        .and_then(|r| std::fs::read_to_string(r.join(".brain/stuck.json")).ok())
        .and_then(|s| brain_mcp::Json::parse(&s).ok())
        .unwrap_or(brain_mcp::Json::Obj(vec![]))
}

/// `brain fix`: applies the `Diag.edits` (mechanical fixes from COMPILER), checks again and repeats until
/// nothing applicable is left (max. 10 rounds). Per file it applies non-overlapping edits together; if they overlap,
/// it applies the first Diag's and leaves the rest for the next round.
/// `run_fix_only` (every code unless `only`) is the unscoped form for generators and migrations, which write files
/// they own; `run_fix_scoped` is what people and agents run. `before_write` gets each file about to be overwritten.
///
/// Limited to the diagnostics whose code is in `only` (`None` = every code).
pub(crate) fn run_fix_only(target: Option<PathBuf>, only: Option<&[&str]>, before_write: &mut dyn FnMut(&Path, &str)) -> Result<brain_mcp::Json, String> {
    let target = absolute_target(target)?;
    let lock_root = scaffold::outer_root(&target.clone().unwrap_or_else(cwd));
    let _writer = lock_root.as_ref().map(|root|edit::writer_lock(root)).transpose()?;
    run_fix_only_body(target, only, before_write, None)
}
/// Internal generator continuation. The caller keeps this exact project's writer/lease guard alive.
pub(crate) fn run_fix_only_with_writer(target: Option<PathBuf>, only: Option<&[&str]>, before_write: &mut dyn FnMut(&Path, &str), _writer: &std::fs::File) -> Result<brain_mcp::Json, String> {
    run_fix_only_body(target, only, before_write, None)
}
/// `brain fix` as a person or an agent runs it (CLI, MCP, `doctor --fix`), where the files may hold someone else's
/// work: with a target it writes only inside it; without one it leaves info-level normalizations alone (unless
/// `all_levels`: `doctor --fix` applies every mechanical edit); and it never writes a file that had uncommitted changes
/// before it started, unless `force` (those files are listed in `skipped`).
pub(crate) fn run_fix_scoped(target: Option<PathBuf>, force: bool, all_levels: bool, before_write: &mut dyn FnMut(&Path, &str)) -> Result<brain_mcp::Json, String> {
    let target = absolute_target(target)?;
    let lock_root = scaffold::outer_root(&target.clone().unwrap_or_else(cwd));
    let _writer = lock_root.as_ref().map(|root|edit::writer_lock(root)).transpose()?;
    let start = match &target {
        Some(t) => std::path::absolute(t).map_err(|e| e.to_string())?,
        None => app_root()?,
    };
    let mut dirty = if force { std::collections::HashSet::new() } else { dirty_files(&start) };
    // A file named as the target is the author's request: written even with uncommitted changes. The guard is for
    // files a folder or a whole-project run reaches without being asked.
    if start.is_file() {
        dirty.remove(&canonical(&start));
    }
    let scope = FixScope { inside: target.as_ref().map(|_| canonical(&start)), dirty, skip_info: target.is_none() && !all_levels };
    run_fix_only_body(target, None, before_write, Some(&scope))
}

/// A relative target (`brain fix comp/x.brain`) failed with "No such file or directory": the project lock walked up
/// from a relative path. Every fix entry point works from the absolute path.
fn absolute_target(target: Option<PathBuf>) -> Result<Option<PathBuf>, String> {
    target.map(|t| std::path::absolute(&t).map_err(|e| e.to_string())).transpose()
}

const OUTSIDE: &str = "outside the target";

struct FixScope {
    /// The target the user named: nothing outside it is written.
    inside: Option<PathBuf>,
    /// Files with uncommitted changes (or untracked) when the run started: they may hold someone else's work. A file
    /// named as the target is not in it.
    dirty: std::collections::HashSet<PathBuf>,
    /// Leave info-level normalizations alone (`brain fix` without a target).
    skip_info: bool,
}

/// The real path, also for a file an edit is about to create (its folder exists, or an ancestor does).
fn canonical(p: &Path) -> PathBuf {
    if let Ok(c) = p.canonicalize() {
        return c;
    }
    match (p.parent(), p.file_name()) {
        (Some(d), Some(n)) => canonical(d).join(n),
        _ => p.to_path_buf(),
    }
}

/// Every file git reports as changed or untracked in the repository that holds `at` (empty outside a repository).
fn dirty_files(at: &Path) -> std::collections::HashSet<PathBuf> {
    let dir = if at.is_dir() { at } else { at.parent().unwrap_or(at) };
    let git = |args: &[&str]| std::process::Command::new("git").arg("-C").arg(dir).args(args).stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output().ok().filter(|o| o.status.success()).map(|o| o.stdout);
    let (Some(top), Some(status)) = (git(&["rev-parse", "--show-toplevel"]), git(&["status", "--porcelain=v1", "-z", "--untracked-files=all"])) else { return Default::default() };
    let top = PathBuf::from(String::from_utf8_lossy(&top).trim());
    let mut out = std::collections::HashSet::new();
    let mut items = status.split(|b| *b == 0).filter(|i| !i.is_empty());
    while let Some(item) = items.next() {
        if item.len() < 4 {
            continue;
        }
        out.insert(canonical(&top.join(String::from_utf8_lossy(&item[3..]).as_ref())));
        // A rename or copy is followed by its original path.
        if matches!(item[0], b'R' | b'C') {
            items.next();
        }
    }
    out
}

fn run_fix_only_body(target: Option<PathBuf>, only: Option<&[&str]>, before_write: &mut dyn FnMut(&Path, &str), scope: Option<&FixScope>) -> Result<brain_mcp::Json, String> {
    use brain_mcp::Json;
    let mut applied: Vec<Json> = Vec::new();
    let mut skipped: Vec<(String, &'static str)> = Vec::new();
    // Why a file is not written in a scoped run (`None` = it may be written).
    let refuse = |path: &Path| -> Option<&'static str> {
        let s = scope?;
        let real = canonical(path);
        if s.inside.as_ref().is_some_and(|t| !real.starts_with(t)) {
            return Some(OUTSIDE);
        }
        s.dirty.contains(&real).then_some("has uncommitted changes from before this run (commit them or pass --force)")
    };
    for _round in 0..10 {
        let (_, diags, base) = run_check_base(target.clone())?;
        let mut by_file: Vec<(String, Vec<&compiler::Diag>)> = Vec::new();
        // Without a target a scoped run fixes problems, not style: info-level normalizations wait for a target.
        let wanted = |d: &&compiler::Diag| !(scope.is_some_and(|s| s.skip_info) && d.is_info());
        for d in diags.iter().filter(|d| !d.edits.is_empty() && only.is_none_or(|o| o.contains(&d.code))).filter(wanted) {
            if let Some(why) = refuse(&base.join(&d.file)) {
                if !skipped.iter().any(|(f, _)| *f == d.file) {
                    skipped.push((d.file.clone(), why));
                }
                continue;
            }
            match by_file.iter_mut().find(|(f, _)| *f == d.file) {
                Some((_, v)) => v.push(d),
                None => by_file.push((d.file.clone(), vec![d])),
            }
        }
        if by_file.is_empty() {
            break;
        }
        let mut changed = false;
        for (file, ds) in by_file {
            let path = base.join(&file);
            // an edit may create its file (B1401: a declared locale without i18n/<loc>.json)
            let src = match std::fs::read_to_string(&path) {
                Ok(s) => s,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
                Err(e) => return Err(format!("{}: {e}", path.display())),
            };
            // Identical edits from different diagnostics (two views adding the same key to a locale file) apply once.
            let mut all: Vec<brain_parse::Edit> = Vec::new();
            for e in ds.iter().flat_map(|d| d.edits.iter()) {
                if !all.iter().any(|x| x.start == e.start && x.end == e.end && x.text == e.text) {
                    all.push(e.clone());
                }
            }
            // B0721 from two files may disagree (`X=` and `X?=`): one line per key, and a tolerant read makes it optional.
            if file == env::FILE {
                let key = |t: &str| t.trim().split('=').next().unwrap_or("").trim_end_matches('?').to_string();
                all.sort_by_key(|e| !e.text.contains("?="));
                let mut keys = std::collections::HashSet::new();
                all.retain(|e| keys.insert(key(&e.text)));
            }
            let (out, used): (Option<String>, Vec<&&compiler::Diag>) = match compiler::Diag::apply(&src, &all) {
                Some(o) => (Some(o), ds.iter().collect()),
                None => (compiler::Diag::apply(&src, &ds[0].edits), vec![&ds[0]]),
            };
            let Some(out) = out else { continue };
            if out != src {
                before_write(&path, &src);
                if let Some(d) = path.parent() {
                    std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
                }
                std::fs::write(&path, &out).map_err(|e| format!("{}: {e}", path.display()))?;
                changed = true;
                for d in used {
                    applied.push(Json::obj([
                        ("code", Json::str(d.code)),
                        ("file", Json::str(&d.file)),
                        ("line", Json::Num(d.line as f64)),
                        ("fix", Json::str(&d.fix)),
                    ]));
                }
            }
        }
        if !changed {
            break;
        }
    }
    // The template follows the edits above; a `only` run was asked for specific codes.
    if only.is_none() || only.is_some_and(|o| o.contains(&"B0727")) {
        let app = target.as_deref().map(|p| std::path::absolute(p).unwrap_or(p.to_path_buf())).and_then(|p| scaffold::find_root(&p)).or_else(|| if target.is_none() { app_root().ok() } else { None });
        let refused = app.as_ref().and_then(|a| refuse(&a.join(env::EXAMPLE)));
        if let Some(why) = refused {
            // Outside the target is simply not this run's business; a dirty example that needs the update is reported.
            if why != OUTSIDE && app.as_deref().and_then(env::stale_example).is_some() {
                skipped.push((env::EXAMPLE.to_string(), why));
            }
        } else if let Some(app) = app
            && env::sync_example(&app, before_write)?
        {
            applied.push(Json::obj([("code", Json::str("B0727")), ("file", Json::str(env::EXAMPLE)), ("line", Json::Num(1.0)), ("fix", Json::str("updated with the current keys (no values); commit it"))]));
        }
    }
    let (_, remaining) = run_check(target)?;
    let errors = remaining.iter().filter(|d| !d.is_warning()).count();
    let mut out = vec![
        ("applied", Json::Arr(applied)),
        ("errors", Json::Num(errors as f64)),
        ("remaining", Json::parse(&diags_json(&remaining)).unwrap_or(Json::Arr(vec![]))),
    ];
    if scope.is_some() {
        out.push(("skipped", Json::Arr(skipped.iter().map(|(f, why)| Json::obj([("file", Json::str(f)), ("reason", Json::str(*why))])).collect())));
    }
    Ok(Json::Obj(out.into_iter().map(|(k, v)| (k.to_string(), v)).collect()))
}

fn cmd_fix(args: &[String]) -> ExitCode {
    let force = args.iter().any(|a| a == "--force");
    match run_fix_scoped(positional(args, &[]).first().map(PathBuf::from), force, false, &mut |_, _| {}) {
        Err(e) => {
            if want_json(args) { println!("{}", error_json(&e)) } else { eprintln!("error: {e}") }
            ExitCode::from(2)
        }
        Ok(j) => {
            let errors = match j.get("errors") { Some(brain_mcp::Json::Num(n)) => *n as usize, _ => 0 };
            if want_json(args) {
                println!("{}", j.stringify());
            } else {
                if let Some(brain_mcp::Json::Arr(a)) = j.get("applied") {
                    for d in a {
                        let s = |k: &str| d.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                        println!("✓ {} {} — {}", s("code"), s("file"), s("fix"));
                    }
                    if let Some(brain_mcp::Json::Arr(k)) = j.get("skipped") {
                        for d in k {
                            let s = |key: &str| d.get(key).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                            eprintln!("skipped {}: {}", s("file"), s("reason"));
                        }
                    }
                    eprintln!("{} fix(es) applied; {errors} error(s) left{}", a.len(), if errors > 0 { ": fix them with the `fix` from `brain check`" } else { "" });
                }
            }
            if errors == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
        }
    }
}

/// Like `brain_files`, but does not descend into sub-apps (folders with their own `tokens.cssbrain`).
fn brain_files_app(top: &Path, dir: &Path, out: &mut Vec<PathBuf>) {
    if dir != top && scaffold::is_app_dir(dir) {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().unwrap_or_default().to_string_lossy();
        if name.starts_with('.') || name == "dist" || name == "node_modules" {
            continue;
        }
        if p.is_dir() {
            brain_files_app(top, &p, out);
        } else if p.extension().is_some_and(|e| e == "brain" || e == "jsbrain" || e == "cssbrain") && !name.ends_with(".test.brain") {
            out.push(p);
        }
    }
}

/// Diagnostics as JSON; a stuck one also carries `stuck: true` and `explain` (title, why, minimal correct example),
/// so the agent gets new information instead of the same message again.
pub(crate) fn diags_json(diags: &[compiler::Diag]) -> String {
    use brain_mcp::Json;
    let counts = stuck_counts();
    let Ok(Json::Arr(items)) = Json::parse(&compiler::Diag::list_to_json(diags)) else { return compiler::Diag::list_to_json(diags) };
    let out: Vec<Json> = items
        .into_iter()
        .zip(diags)
        .map(|(j, d)| {
            let stuck = stuck_n(&counts, d) >= 3.0;
            match (j, stuck) {
                (Json::Obj(mut kv), true) => {
                    kv.push(("stuck".into(), Json::Bool(true)));
                    if let Ok(e) = explain_json(d.code) {
                        kv.push(("explain".into(), e));
                    }
                    Json::Obj(kv)
                }
                (j, _) => j,
            }
        })
        .collect();
    Json::Arr(out).stringify()
}

fn cmd_check(args: &[String]) -> ExitCode {
    let identity = brand::Session::start(args, "Checking your frontend against its contract.");
    let json = args.iter().any(|a| a == "--json");
    let paths = positional(args, &[]);
    let inputs = if paths.is_empty() { vec![None] } else { paths.into_iter().map(|path| Some(PathBuf::from(path))).collect() };
    let checked = inputs.into_iter().try_fold((0, Vec::new()), |(count, mut diagnostics), target| {
        let (files, found) = run_check(target)?;
        diagnostics.extend(found);
        Ok::<_, String>((count + files, diagnostics))
    });
    let (n, diags) = match checked {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    if json {
        println!("{}", diags_json(&diags));
    } else {
        let counts = stuck_counts();
        for d in &diags {
            let kind = if d.is_warning() { "warning" } else { "error" };
            println!("{}:{}:{} {kind} {} {}\n  fix: {}", d.file, d.line, d.col, d.code, d.msg, d.fix);
            if stuck_n(&counts, d) >= 3.0 {
                if let Ok(e) = explain_json(d.code) {
                    let s = |k: &str| e.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                    println!("  stuck: same error here for 3 checks. why: {}\n  correct example: {}", s("why"), s("example"));
                }
            }
        }
        let w = diags.iter().filter(|d| d.is_warning()).count();
        eprintln!("{n} file(s), {} error(s), {w} warning(s)", diags.len() - w);
    }
    identity.finish(if diags.iter().all(|d| d.is_warning()) { "Check complete. Ready for your next idea." } else { "Issues found. Review the diagnostics and suggested fixes." });
    // Warnings (today B0201) are reported but do not fail.
    if diags.iter().all(|d| d.is_warning()) { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

/// Chunks of earlier builds still inside their day of grace, with the moment each stopped being produced kept in
/// `.brain/stale-chunks.json`: a chunk's own mtime says when it was written, which can be long before it went stale.
fn previous_chunks(root: &Path, dist: &Path, current: &dyn Fn(&str) -> bool) -> std::collections::BTreeSet<String> {
    const GRACE_SECS: u64 = 24 * 60 * 60;
    let ledger = root.join(".brain/stale-chunks.json");
    let known: std::collections::BTreeMap<String, u64> = std::fs::read_to_string(&ledger).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let mut fresh = std::collections::BTreeMap::new();
    for folder in ["_b", "_server"] {
        let mut stack = vec![dist.join(folder)];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                let rel = path.strip_prefix(dist).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                if current(&rel) {
                    continue;
                }
                let since = known.get(&rel).copied().unwrap_or(now);
                if now.saturating_sub(since) < GRACE_SECS {
                    fresh.insert(rel, since);
                }
            }
        }
    }
    let _ = std::fs::create_dir_all(root.join(".brain"));
    let _ = std::fs::write(&ledger, serde_json::to_string(&fresh).unwrap_or_default());
    fresh.into_keys().collect()
}

pub(crate) struct BuildReport {
    pub static_export: bool,
    pub files: Vec<String>,
    pub warnings: Vec<String>,
    pub ledger: Vec<brain_mcp::Json>,
    pub build_cache: brain_mcp::Json,
    pub optimizations: Vec<brain_mcp::Json>,
    /// route → [js raw, js min, js gz, css, css gz, html, html gz]
    pub report: Vec<(String, [usize; 8])>,
    /// route → its largest JS/CSS files, compressed, named by source when known (largest first)
    pub heaviest: Vec<(String, Vec<(String, usize)>)>,
    /// dist files written by this build / left untouched because their bytes did not change
    pub written: usize,
    pub unchanged: usize,
    /// build signature (`build <sig>`, also in --json)
    pub signature: String,
    /// lowest and highest SEO score of the indexable pages
    pub seo: Option<(u32, u32)>,
    /// observations of this build only; never part of `dist/` or of the signature
    pub metrics: brain_metrics::Report,
}

/// Build bundled production assets, prerendered pages and SEO, honoring the project output policy.
pub(crate) fn run_build(root: &Path, site: Option<String>) -> Result<BuildReport, BuildError> {
    run_build_with(root, site, "production", None)
}

/// `run_build` reporting its phases to the terminal view (`brain build`; MCP and tests pass None).
pub(crate) fn run_build_with(root: &Path, site: Option<String>, env_name: &str, progress: Option<&term::Progress>) -> Result<BuildReport, BuildError> {
    run_build_assessed_with(root, site, env_name, progress)?.into_report()
}

// An assessment retains fresh output and measured payloads when only the budget fails. Normal builds still
// require into_report(); doctor can audit that exact output while keeping its build gate red.
fn run_build_assessed_with(root: &Path, site: Option<String>, env_name: &str, progress: Option<&term::Progress>) -> Result<build_assessment::Assessment, BuildError> {
    run_build_mode(root, site, env_name, progress, false)
}

fn run_build_mode(root: &Path, site: Option<String>, env_name: &str, progress: Option<&term::Progress>, force_static: bool) -> Result<build_assessment::Assessment, BuildError> {
    run_build_mode_to(root, site, env_name, progress, force_static, &root.join("dist"))
}

fn run_build_mode_to(root: &Path, site: Option<String>, env_name: &str, progress: Option<&term::Progress>, force_static: bool, dist: &Path) -> Result<build_assessment::Assessment, BuildError> {
    let static_export = static_export::enabled(root, force_static)?;
    if static_export { static_export::validate(root)?; }
    let metrics = brain_metrics::Build::new();
    let _observed = brain_metrics::attach(&metrics);
    // environment (§36): PUBLIC_* become constants; a key with no value in it stops the build (B0720)
    env::select(root, env_name);
    // any error in the file stops the build too (B0724 malformed line, B0723 secret-shaped PUBLIC_*)
    let mut empty: Vec<compiler::Diag> = env::check(root).into_iter().filter(|d| !d.is_warning()).collect();
    empty.extend(env::empty(root, env_name));
    if !empty.is_empty() {
        let message = empty.iter().map(build_error::line).collect::<Vec<_>>().join("\n");
        return Err(BuildError { message, phase: "env", diagnostics: empty });
    }
    // the site URL: --site > PUBLIC_SITE_URL of the environment > brain.json "site" (legacy)
    let explicit = site.is_some();
    let site = site.or_else(|| declared_site(root, env_name));
    if let Some(s) = &site
        && !(s.starts_with("https://") || s.starts_with("http://"))
    {
        return Err(format!("`--site {s}` must be absolute; fix: `--site https://{s}`").into());
    }
    // B0736: a placeholder origin from .brain_env/brain.json is "no site" outside development (an explicit --site is
    // the author's intent): no sitemap, no robots Sitemap line, no absolute URL pointing at it
    let placeholder = site.clone().filter(|s| !explicit && env_name != "development" && env::placeholder_origin(s));
    let site = if placeholder.is_some() { None } else { site };
    let mut rep = BuildReport { static_export, files: vec![], warnings: vec![], ledger: vec![], build_cache:brain_mcp::Json::Null, optimizations:vec![], report: vec![], heaviest: vec![], written: 0, unchanged: 0, signature: String::new(), seo: None, metrics: brain_metrics::Report::default() };
    // the native linter (INTERNALS §20): the same diagnostics as `brain check`; errors stop the build with a summary,
    // warnings are listed with their count (info stays in `brain check`)
    if let Some(p) = progress {
        p.event("check", 0, 0)
    }
    brain_metrics::phase("check", 0);
    let (_, diags, _) = run_check_base(Some(root.to_path_buf()))?;
    let failed = diags.iter().filter(|d| !d.is_warning()).count();
    let warns = diags.iter().filter(|d| d.level == brain_parse::Severity::Warning).count();
    if failed > 0 {
        let errors: Vec<compiler::Diag> = diags.into_iter().filter(|d| !d.is_warning()).collect();
        return Err(BuildError::with("check", errors, &format!("build stopped: {failed} error(s), {warns} warning(s); fix them (`brain check` lists the same) and build again")));
    }
    rep.warnings.extend(diags.iter().filter(|d| d.level == brain_parse::Severity::Warning).map(build_error::line));
    std::fs::create_dir_all(dist).map_err(|e| e.to_string())?;
    // robots.txt, sitemap.xml, llms.txt, manifest and the head rewrite come from brain-seo's finish (inside bundle)
    bundle(root, dist, site.as_deref(), env_name, &mut rep, progress)?;
    rep.warnings.extend(asset_check::check(dist));
    for (route, view) in seo_routes::unlisted(root) {
        // a static host already reports the route as left out of dist/
        if !rep.warnings.iter().any(|w| w.starts_with(&format!("{view}: dynamic route"))) {
            rep.warnings.push(seo_routes::warning(&route, &view));
        }
    }
    rep.warnings.extend(seo_routes::empty_sitemap(&dist));
    if let Some(p) = &placeholder {
        let live: Vec<String> = std::fs::read_to_string(dist.join("_server/manifest.json")).ok().and_then(|s| brain_mcp::Json::parse(&s).ok())
            .and_then(|m| m.get("routes").and_then(|r| if let brain_mcp::Json::Arr(a) = r { Some(a) } else { None }).map(|a| a.iter().filter(|r| r.get("sitemap") == Some(&brain_mcp::Json::Bool(true))).filter_map(|r| r.get("path").and_then(brain_mcp::Json::as_str).map(str::to_string)).collect()))
            .unwrap_or_default();
        let skipped = if live.is_empty() { String::new() } else { format!("; the sitemap() routes {} are not listed either", live.join(", ")) };
        rep.warnings.push(format!("B0736 .brain_env:1:1 the {env_name} site URL {p} is {}, so the build publishes no sitemap.xml, no robots.txt Sitemap line and no absolute URL{skipped}; fix: set PUBLIC_SITE_URL in the [{env_name}] section of .brain_env (or `brain build --site https://your-domain`)", env::no_site_kind(p)));
    }
    let edited = compiler::changed_during_build();
    if !edited.is_empty() {
        rep.warnings.push(format!("{} changed while this build ran, so the output may mix revisions; fix: build again", edited.join(", ")));
    }
    rep.metrics = metrics.finish();
    let (budget_error, budget_warnings) = match budget::enforce(root, &rep.report, &budget::document(env_name, site.is_some())) {
        Ok(near) => (None, near),
        Err(e) => (Some(budget::with_heaviest(&e, &rep.heaviest)), vec![]),
    };
    rep.warnings.extend(budget_warnings.iter().cloned());
    if budget_error.is_none() {
        let feedback:serde_json::Value=serde_json::from_str(&build_json(&rep).stringify()).map_err(|_| "build feedback serialization failed".to_string())?;
        if quality::record_build(root,&feedback).is_err() {rep.warnings.push("Build succeeded but private quality feedback could not be stored; inspect brain quality refresh".into());}
    }
    Ok(build_assessment::Assessment { report: rep, budget_error, budget_warnings })
}

/// Production hash length per file: 4 base36 chars, 5 for every file whose 4-char hash collides with another's.
fn scope_width(keys: &[String], hash: impl Fn(&str,usize)->String) -> Result<usize,String> {
    for width in 4..=12 {
        let mut seen=std::collections::HashSet::new();
        if keys.iter().all(|key|seen.insert(hash(key,width))) {return Ok(width);}
    }
    Err("component scope collision at the maximum supported hash width; rename one component path before building".into())
}
fn hash_lengths(root: &Path) -> Result<HashMap<String, usize>,String> {
    let mut files = Vec::new();
    brain_files(root, &mut files);
    let mut identities=std::collections::BTreeSet::new();
    let mut rels=Vec::new();
    for file in files {
        let rel=file.strip_prefix(root).unwrap_or(&file).to_string_lossy().replace('\\',"/");
        let source=map::read_source(root,&rel)?;
        if [brandbook::VIEW,"views/brandbook/index.brain"].contains(&rel.as_str()) {
            let prepared = brandbook::prepare(&source,Path::new(&rel),root).map_err(|d|format!("{}:{}:{} {} {}; fix: {}",d.file,d.line,d.col,d.code,d.msg,d.fix))?;
            identities.insert(brain_codegen::component_scope_key(&rel,&prepared.source));
        } else { identities.insert(brain_codegen::component_scope_key(&rel,&source)); }
        rels.push(rel);
    }
    for (name,source) in RUNTIME.iter().filter(|(name,_)|name.starts_with("ui/") && name.ends_with(".brain")) {
        identities.insert(brain_codegen::component_scope_key(name,source));
        rels.push(name.to_string());
    }
    // One width also covers inline children: their parent and child scopes cannot diverge.
    let width=scope_width(&identities.into_iter().collect::<Vec<_>>(),brain_codegen::component_hash_len)?;
    Ok(rels.into_iter().map(|rel|(rel,width)).collect())
}

/// `views/a/b.brain` → its `_layout.brain` chain from the outside in (the build's route table).
pub(crate) fn layouts_of(root: &Path, view: &str) -> Vec<String> {
    brain_pack::routes::layouts_of(root, view)
}

/// Parallel cold start (INTERNALS §28): compiles every `.brain`/`.jsbrain` on `std::thread` workers into the
/// persistent cache, so the bundler's sequential graph walk only reads cache hits. Errors are ignored here: the
/// bundler reports them when it reaches the file.
fn prewarm(root: &Path, lens: &HashMap<String, usize>) {
    let mut files = Vec::new();
    brain_files(root, &mut files);
    let jobs: Vec<(PathBuf, String, usize)> = files
        .into_iter()
        .filter(|f| !f.to_string_lossy().ends_with(".test.brain"))
        .map(|f| {
            let rel = f.strip_prefix(root).unwrap_or(&f).to_string_lossy().replace('\\', "/");
            let len = lens.get(&rel).copied().unwrap_or(4);
            (f, rel, len)
        })
        .collect();
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get()).min(jobs.len().max(1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    let metrics = brain_metrics::current();
    std::thread::scope(|sc| {
        for _ in 0..workers {
            sc.spawn(|| {
                let _observed = metrics.as_ref().map(brain_metrics::worker);
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some((f, rel, len)) = jobs.get(i) else { break };
                    if let Ok(src) = std::fs::read_to_string(f) {
                        let _ = compiler::compile_hash(&src, Path::new(rel), root, false, *len);
                    }
                }
            });
        }
    });
}

/// Bundles the app into `dist/` with brain-pack: minified chunks with content hashes, CSS per view, one page per
/// static route, the runtime core with its short export names (`RUNTIME_MAP`).
/// `brain.json` → `"cache": { "http", "sw", "offline", "precacheKB" }` (INTERNALS §35); everything on by default.
pub(crate) fn cache_cfg(root: &Path) -> Result<brain_pack::cache::CacheCfg, String> {
    use brain_mcp::Json;
    let mut c = brain_pack::cache::CacheCfg::default();
    let Ok(src) = std::fs::read_to_string(root.join("brain.json")) else { return Ok(c) };
    let j = Json::parse(&src).map_err(|e| format!("brain.json: {e}; fix: make it valid JSON"))?;
    let Some(cache) = j.get("cache") else { return Ok(c) };
    let flag = |k: &str, d: bool| -> Result<bool, String> {
        match cache.get(k) {
            None => Ok(d),
            Some(Json::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("brain.json: cache.{k} must be true or false")),
        }
    };
    c.http = flag("http", true)?;
    c.sw = flag("sw", true)?;
    c.offline = flag("offline", true)?;
    c.data = flag("data", true)?;
    match cache.get("precacheKB") {
        None => {}
        Some(Json::Num(n)) if *n >= 0.0 => c.precache_kb = *n as usize,
        Some(_) => return Err("brain.json: cache.precacheKB must be a number of KB (default 2048)".into()),
    }
    c.update_prompt = match cache.get("update") {
        None => false,
        Some(Json::Str(s)) if s == "auto" => false,
        Some(Json::Str(s)) if s == "prompt" => true,
        Some(_) => return Err("brain.json: cache.update must be \"auto\" (default) or \"prompt\" (wait for applyUpdate())".into()),
    };
    match cache.get("routes") {
        None => {}
        Some(Json::Arr(list)) if list.len() <= 32 => {
            for r in list {
                let text = |k: &str| -> Result<Option<String>, String> {
                    match r.get(k) {
                        None => Ok(None),
                        Some(Json::Str(s)) => Ok(Some(s.clone())),
                        Some(Json::Num(n)) if *n >= 0.0 && n.fract() == 0.0 => Ok(Some(format!("{n}"))),
                        Some(_) => Err(format!("brain.json: cache.routes {k} must be a string such as \"10m\"")),
                    }
                };
                let (Some(Json::Str(m)), Some(Json::Str(st))) = (r.get("match"), r.get("strategy")) else {
                    return Err("brain.json: every cache.routes entry needs \"match\" and \"strategy\" strings".into());
                };
                let entries = match r.get("maxEntries") {
                    None => None,
                    Some(Json::Num(n)) => Some(*n),
                    Some(_) => return Err("brain.json: cache.routes maxEntries must be a number".into()),
                };
                c.routes.push(brain_pack::cache::sw_route(m, st, entries, text("maxAge")?.as_deref(), text("timeout")?.as_deref())?);
            }
        }
        Some(_) => return Err("brain.json: cache.routes must be an array of at most 32 { match, strategy } entries".into()),
    }
    Ok(c)
}

/// The SEO attributes of a view, read once per source revision: many generated pages share one view.
fn seo_view_info(root: &Path, view: &str) -> Option<std::sync::Arc<brain_check::seo::ViewSeo>> {
    let src = std::fs::read_to_string(root.join(view)).ok()?;
    let reused = std::cell::Cell::new(true);
    let fact = brain_metrics::memo(format!("seo-view:{view}"), |known: &(String, Option<std::sync::Arc<brain_check::seo::ViewSeo>>)| known.0 == src, || {
        reused.set(false);
        let info = brain_parse::parse(&src, Path::new(view)).ok().map(|c| std::sync::Arc::new(brain_check::seo::view_info(&c)));
        (src.clone(), info)
    });
    brain_metrics::count(if reused.get() { brain_metrics::Counter::SeoViewParsesReused } else { brain_metrics::Counter::SeoViewParses }, 1);
    fact.1.clone()
}

/// The environment's site URL: PUBLIC_SITE_URL of that environment, else brain.json "site" (legacy).
fn declared_site(root: &Path, env_name: &str) -> Option<String> {
    env::value(root, env_name, "PUBLIC_SITE_URL").or_else(|| {
        let j = brain_mcp::Json::parse(&std::fs::read_to_string(root.join("brain.json")).ok()?).ok()?;
        j.get("site")?.as_str().filter(|s| !s.is_empty()).map(str::to_string)
    })
}

/// Returns (route, HTML) of every built page.
fn bundle(root: &Path, dist: &Path, site: Option<&str>, env_name: &str, rep: &mut BuildReport, progress: Option<&term::Progress>) -> Result<Vec<(String, String)>, BuildError> {
    let failed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    bundle_files(root, dist, site, env_name, rep, progress, failed.clone()).map_err(|message| {
        let mut diagnostics: Vec<compiler::Diag> = std::mem::take(&mut *failed.lock().unwrap_or_else(|e| e.into_inner()));
        if diagnostics.is_empty() {
            return BuildError::from(message);
        }
        diagnostics.sort_by(|a, b| (&a.file, a.line, a.col, a.code).cmp(&(&b.file, b.line, b.col, b.code)));
        diagnostics.dedup();
        BuildError::with("compile", diagnostics, "build stopped: `brain check` does not reach these files; fix them and build again")
    })
}

fn bundle_files(root: &Path, dist: &Path, site: Option<&str>, env_name: &str, rep: &mut BuildReport, progress: Option<&term::Progress>, failed: std::sync::Arc<std::sync::Mutex<Vec<compiler::Diag>>>) -> Result<Vec<(String, String)>, String> {
    let on_phase = |phase: &str, done: usize, total: usize| {
        brain_metrics::phase(phase, total.max(done));
        if let Some(p) = progress {
            p.event(phase, done, total)
        }
    };
    let rt = runtime_files();
    let shim = rt.iter().find(|(n, _)| n == "shim/dom.js").map(|(_, b)| b.clone());
    let core_src = rt.iter().find(|(n, _)| n == "brain.js").map(|(_, b)| b.clone()).ok_or("runtime brain.js is not embedded")?;
    let core = brain_min::minify_runtime_core(&core_src)?;
    let siblings: Vec<(String, String)> =
        rt.into_iter()
            // runtime modules, plus the built-in ui/ kit (compiled by brain-pack like an app component) and RUNTIME's
            // runaway probe for the build (shim/probe.js, B0907; never served)
            .filter(|(n, _)| (n.ends_with(".js") && !n.contains('/') && n != "brain-dev.js" && n != "brain-inspect.js" && n != "brain-trace.js" && n != "brain-why.js" && n != "brain-mock.js" && n != "brain-overlay.js" && n != "brain-observe.js") || (n.starts_with("ui/") && n.ends_with(".brain")) || n == "shim/probe.js")
            .collect();
    on_phase("check", 0, 0);
    let lens = hash_lengths(root)?;
    let _ = analytics::write_map(root); // .brain/analytics/elements.json: element ids → file:line, never deployed
    brain_metrics::phase("compile", 0);
    prewarm(root, &lens);
    let r2 = root.to_path_buf();
    let compile = move |src: &str, rel: &Path| -> Result<brain_pack::Unit, String> {
        let key = rel.to_string_lossy().replace('\\', "/");
        let len = lens.get(&key).copied().unwrap_or(4);
        let o = compiler::compile_hash(src, rel, &r2, false, len).map_err(|ds| {
            failed.lock().unwrap_or_else(|e| e.into_inner()).extend(ds.iter().cloned());
            format!("{key} does not compile: {}; fix: run `brain check`", ds.iter().map(|d| format!("{} {}", d.code, d.msg)).collect::<Vec<_>>().join("; "))
        })?;
        Ok(brain_pack::Unit { js: o.js, css: o.css, server_js: o.server_js, server: o.server, server_fns: o.server_fns })
    };
    // Server modules for build-time evaluation (paths, load on paths() routes, seo, head): server_js with its
    // relative imports pointing at the server modules of the files it imports, under .brain/build/server/.
    fn server_module(root: &Path, rel: &str, compile: &dyn Fn(&str, &Path) -> Result<brain_pack::Unit, String>, depth: u32) -> Result<(String, String), String> {
        if depth > 32 {
            return Err(format!("server imports nested too deep (cycle?) in {rel}"));
        }
        let disk = root.join(rel);
        let code = if rel.ends_with(".js") {
            std::fs::read_to_string(&disk).map_err(|e| format!("{rel}: {e}"))?
        } else {
            let src = std::fs::read_to_string(&disk).map_err(|e| format!("{rel}: {e}"))?;
            let u = compile(&src, Path::new(rel))?;
            if u.server_js.trim().is_empty() { u.js } else { u.server_js }
        };
        let dir = disk.parent().unwrap_or(root).to_path_buf();
        let code = brain_pack::rewrite_specifiers(&code, &dir, &mut |abs| {
            let abs = abs.canonicalize().map_err(|e| format!("{}: {e}", abs.display()))?;
            let root = root.canonicalize().unwrap_or(root.to_path_buf());
            match abs.strip_prefix(&root) {
                Ok(r) if abs.extension().is_some_and(|e| e == "brain" || e == "jsbrain") => server_module(&root, &r.to_string_lossy().replace('\\', "/"), compile, depth + 1).map(|(u, _)| u),
                _ => Ok(brain_serve::load::file_url(&abs)),
            }
        })?;
        // runtime imports (`/@brain/brain-ch.js`, a client module evaluated at build time) → the embedded runtime
        // written next to the server modules, so Node can load them
        let code = brain_pack::rewrite_imports(&code, &mut |spec| {
            // content collections (§33): written once per build by `bundle` (write_content_module)
            if spec == "brain:content" {
                return Ok(Some(brain_serve::load::file_url(&root.join(".brain/build/server/_rt/content.mjs"))));
            }
            let Some(name) = spec.strip_prefix("/@brain/") else { return Ok(None) };
            let rt = runtime_files();
            if !rt.iter().any(|(n, _)| n == name) {
                return Ok(None);
            }
            // the runtime modules import each other (`./brain.js`): write them all side by side
            let dir = root.join(".brain/build/server/_rt");
            for (n, src) in rt.iter().filter(|(n, _)| n.ends_with(".js") && !n.contains('/')) {
                let f = dir.join(n);
                if std::fs::read_to_string(&f).ok().as_deref() != Some(src.as_str()) {
                    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
                    std::fs::write(&f, src).map_err(|e| e.to_string())?;
                }
            }
            Ok(Some(brain_serve::load::file_url(&dir.join(name))))
        })?;
        let out = root.join(".brain/build/server").join(format!("{rel}.mjs"));
        std::fs::create_dir_all(out.parent().unwrap()).map_err(|e| e.to_string())?;
        if std::fs::read_to_string(&out).ok().as_deref() != Some(code.as_str()) {
            std::fs::write(&out, &code).map_err(|e| e.to_string())?;
        }
        Ok((brain_serve::load::file_url(&out), code))
    }
    // `brain:content` for paths()/load()/seo() at build time: the collections of content/, drafts only in staging
    {
        let cfg = brain_seo::Config::load(root)?.with_env(root, env_name);
        let (cols, _) = brain_seo::content::load(root, cfg.staging);
        let f = root.join(".brain/build/server/_rt/content.mjs");
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(&f, brain_seo::content::module_js(&cols, cfg.per_page)).map_err(|e| e.to_string())?;
    }
    let srv = |rel: &str| server_module(root, rel, &compile, 0);
    // SEO step (INTERNALS §32/§33): brain-seo rewrites every head and writes robots, sitemap, llms, manifest, feeds
    // staging outside production and INDEXNOW_KEY from the selected .brain_env section (process env wins)
    let mut seo_cfg = brain_seo::Config::load(root)?.with_env(root, env_name);
    if let Some(s) = site {
        seo_cfg.site = Some(brain_seo::config::origin(s)?);
    }
    if seo_cfg.name.is_none() {
        seo_cfg.name = env::value(root, env_name, "PUBLIC_SITE_NAME");
    }
    seo_cfg.built_with = seo_cfg.compiler_branding.then(||(format!("BRAINLLM {}", env!("CARGO_PKG_VERSION")), brain_pack::HOME.into(), brain_pack::REPO.into()));
    let seo_range: std::cell::Cell<Option<(u32, u32)>> = std::cell::Cell::new(None);
    let mut all_views = Vec::new();
    brain_files(&root.join("views"), &mut all_views);
    let routes: Vec<String> = all_views
        .iter()
        .filter_map(|f| map::route_of(&f.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/")))
        .filter(|r| r != "*")
        .collect();
    #[cfg(unix)]
    let shooter = og::Shooter::new(root);
    let post = |pages: &mut [brain_pack::Page], assets: &[(String, u64)]| -> Result<brain_pack::PostOut, String> {
        // a page rendered per request exists too, also under its language prefix
        let routes: Vec<String> = routes.iter().cloned().chain(pages.iter().filter(|p| p.file.starts_with("_server/") && !p.route.starts_with('!')).map(|p| p.route.clone())).collect();
        let mut sp: Vec<brain_seo::Page> = pages
            .iter()
            .filter(|p| !p.file.starts_with("_server/"))
            .map(|p| {
                let info = seo_view_info(root, &p.view);
                let text = |k: &str| {
                    info.as_ref()?.attrs.iter().find(|(a, _)| a == k).and_then(|(_, v)| match v {
                        brain_check::seo::SeoValue::Text(t) => Some(t.clone()),
                        _ => None,
                    })
                };
                brain_seo::Page {
                    route: p.route.clone(),
                    file: p.file.clone(),
                    html: p.html.clone(),
                    lastmod: p.lastmod.clone().or_else(||text("lastmod")).filter(|value|!value.trim().is_empty()),
                    keyword: info.as_ref().and_then(|i| i.keyword.clone()),
                    article: None,
                    view: Some(p.view.clone()),
                    ssr: false,
                    request_seo: vec![],
                }
            })
            .collect();
        // a page behind a guard is out of the index (x-robots-tag): search and social tags would only add weight
        let guarded = |view: &str| Path::new(view).ancestors().skip(1).any(|dir| root.join(dir).join("_guard.jsbrain").is_file());
        let mut list_cfg = seo_cfg.clone();
        list_cfg.server_pages = pages.iter().filter(|p| p.file.starts_with("_server/") && seo_routes::listable(root, &p.route, &p.view) && !guarded(&p.view)).map(|p| (p.route.clone(), p.html.clone())).collect();
        // social images: views/_og.brain (or brain-seo's template) rendered in headless Chrome, cached by brain-seo
        #[cfg(unix)]
        let built = {
            let shoot = |job: &brain_seo::og::Job, tpl: &str| shooter.shoot(&job.props, tpl);
            brain_seo::finish_with_og(&list_cfg, root, &mut sp, &routes, assets, Some(&shoot))?
        };
        #[cfg(not(unix))]
        let built = brain_seo::finish(&list_cfg, root, &mut sp, &routes, assets)?;
        for s in &sp {
            if let Some(p) = pages.iter_mut().find(|p| p.file == s.file) {
                p.html = s.html.clone();
            }
        }
        for p in pages.iter_mut().filter(|p| p.file.starts_with("_server/") && !guarded(&p.view)) {
            p.html = built.server_head.apply(&seo_cfg, &p.route, &p.html);
        }
        if seo_cfg.credit && seo_cfg.compiler_branding {
            let credit = format!(
                "<p data-brain-credit style=\"padding:8px 16px calc(8px + env(safe-area-inset-bottom));text-align:right;font:12px system-ui\">By <a href=\"{}\" rel=\"nofollow\">BRAINLLM</a> {}</p>",
                brain_pack::HOME,
                env!("CARGO_PKG_VERSION")
            );
            for p in pages.iter_mut() {
                if let Some(end) = p.html.rfind("</body>") {
                    p.html.insert_str(end, &credit);
                }
            }
        }
        let scores: Vec<u32> = built.report.pages.iter().filter_map(|p| p.score).collect();
        seo_range.set(scores.iter().min().zip(scores.iter().max()).map(|(a, b)| (*a, *b)));
        // redirects.json → host configs (BUILD #219): brain-pack folds these fragments into nginx/Caddy (with the base)
        // and the server manifest, then drops them from dist/
        let mut files = built.files;
        if !built.redirects.is_empty() {
            files.push(("_brain/redirects.nginx".into(), brain_seo::redirects::nginx(&built.redirects)));
            files.push(("_brain/redirects.caddy".into(), brain_seo::redirects::caddy(&built.redirects)));
        }
        // §33: rules + trailing-slash/canonical-host policy, one hop in server.mjs
        if !built.redirects.is_empty() || !built.policy.is_default() {
            files.push(("_server/redirects.json".into(), brain_seo::redirects::server_json_with(&built.redirects, &built.policy).stringify()));
        }
        Ok(brain_pack::PostOut { site: seo_cfg.site.clone(), files, binary: built.binary, warnings: built.warnings, csp: built.csp.iter().map(|(d, o)| (d.to_string(), o.to_string())).collect() })
    };
    let mut cache = cache_cfg(root)?;
    // empty = brain.json "ext" (brain-pack reads it), else web
    cache.ext = BUILD_EXT.get().cloned().unwrap_or_default();
    if rep.static_export {
        if cache.ext == "brain" { return Err("static output requires --ext web; fix: remove --ext brain / BRAIN_EXT=brain".into()); }
        cache.ext = "web".into();
    }
    let offline = cache.offline;
    cache.sw_template = runtime_files().into_iter().find(|(n, _)| n == "sw/brain-sw.js").map(|(_, s)| s);
    let input = brain_pack::Input {
        server_module: Some(&srv),
        cache,
        server_mjs: runtime_files().into_iter().find(|(n, _)| n == "server/server.mjs").map(|(_, s)| s),
        progress: Some(&on_phase),
        post: Some(&post),
        root: root.to_path_buf(),
        compile: &compile,
        runtime_core: core,
        runtime_siblings: siblings,
        layer_order: head_prepend(),
        minify: true,
        site: site.map(str::to_string),
        shim,
        generator: if seo_cfg.compiler_branding {format!("BRAINLLM {}", env!("CARGO_PKG_VERSION"))}else{String::new()},
    };
    let mut files = Vec::new();
    brain_files(&root.join("views"), &mut files);
    let views: Vec<(String, String)> = files
        .iter()
        .filter_map(|f| {
            let rel = f.strip_prefix(root).ok()?.to_string_lossy().replace('\\', "/");
            map::route_of(&rel).map(|route| (route, rel))
        })
        // the offline page exists only when the offline layer is on (cache.offline)
        .chain((offline && root.join("views/_offline.brain").is_file()).then(|| ("/_offline".to_string(), "views/_offline.brain".to_string())))
        .collect();
    // static `<meta seo>` text values (the fallback when a view has no evaluated seo(props)), read by the parser
    let seo_of = |v: &str| -> Vec<(String, String)> {
        let Some(info) = seo_view_info(root, v) else { return Vec::new() };
        info.attrs
            .iter()
            .filter_map(|(k, val)| match val {
                brain_check::seo::SeoValue::Text(t) => Some((k.clone(), t.clone())),
                brain_check::seo::SeoValue::Expr(_) => None,
            })
            .collect()
    };
    // A placeholder origin is "no site" for SEO (B0736), never for sockets: their exact allow-list is the author's own
    // declaration, so `brain build` and `brain doctor` judge the same value.
    let declared = site.map(str::to_string).or_else(|| declared_site(root, env_name));
    let site = declared.as_deref();
    let socket_settings: backend::SocketSettings = backend::socket_settings(root, site, None)?;
    let mut socket_options = socket_settings.build_options(site).map_err(|e| format!("{e}. This `{env_name}` build took the site from --site or PUBLIC_SITE_URL in the [{env_name}] section of .brain_env"))?;
    socket_options.static_export = rep.static_export;
    socket_options.native_vitals = native_vitals::build_options(root, env_name)?;
    socket_options.native_routes = route_executor::gateway_routes(root)?;
    socket_options.trust_proxy = platform_config::trust_proxy(root);
    socket_options.access = platform_config::access(root);
    let out = brain_pack::build_with_options(&input, &views, &|v| layouts_of(root, v), &seo_of, &socket_options)?;
    for path in out.files.keys().chain(out.binary.keys()) {
        brain_pack::validate_output_path(path)?;
        let mut at = dist.to_path_buf();
        for component in std::iter::once("").chain(path.split('/')) {
            if !component.is_empty() { at.push(component); }
            match std::fs::symlink_metadata(&at) {
                Ok(meta) if meta.file_type().is_symlink() => return Err("dist/ contains a symbolic link on an output path; fix: replace it with an ordinary output directory/file and rebuild".into()),
                Ok(_) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(_) => return Err("cannot inspect dist/ output path; fix: check its permissions".into()),
            }
        }
    }
    if rep.static_export { static_export::check_destinations(dist, out.files.keys().chain(out.binary.keys()))?; }
    let previous_branding=std::fs::read_to_string(dist.join("brain-build.json")).ok().and_then(|source|brain_mcp::Json::parse(&source).ok()).is_none_or(|old|old.get("compilerBranding")!=Some(&brain_mcp::Json::Bool(false)));
    let branding_changed=previous_branding!=seo_cfg.compiler_branding;
    // write only what changed and drop stale hashed chunks: an unchanged rebuild touches no file
    on_phase("write", 0, out.files.len() + out.binary.len());
    let (mut written, mut unchanged) = (0, 0);
    let mut write_if_changed = |f: &Path, bytes: &[u8]| -> Result<(), String> {
        if std::fs::read(f).ok().as_deref() == Some(bytes) {
            unchanged += 1;
            return Ok(());
        }
        written += 1;
        std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
        std::fs::write(f, bytes).map_err(|e| format!("{}: {e}", f.display()))
    };
    for (path, content) in &out.files {
        write_if_changed(&dist.join(path), content.as_bytes())?;
        rep.files.push(format!("dist/{path}"));
    }
    for (path, bytes) in &out.binary {
        write_if_changed(&dist.join(path), bytes)?;
    }
    rep.written = written;
    rep.unchanged = unchanged;
    // dist/ is pure build output: anything this build did not produce (a sitemap from another environment, removed
    // pages) is deleted, so a deploy never ships leftovers. Hashed chunks are the exception: a running server and open
    // tabs still load the previous build's, so each one stays for a day after it stopped being produced.
    fn sweep(dir: &Path, dist: &Path, keep: &dyn Fn(&str) -> bool) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|kind| kind.is_dir()) {
                sweep(&p, dist, keep);
                let _ = std::fs::remove_dir(&p); // only succeeds when empty
            } else {
                let rel = p.strip_prefix(dist).unwrap_or(&p).to_string_lossy().replace('\\', "/");
                if !keep(&rel) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
    // Only deployment builds own old-chunk grace; an isolated doctor build must not reset that ledger.
    let graced = if branding_changed || rep.static_export || dist != root.join("dist") { std::collections::BTreeSet::new() } else { previous_chunks(root, dist, &|rel| out.files.contains_key(rel) || out.binary.contains_key(rel)) };
    let keep = |rel: &str| out.files.contains_key(rel) || out.binary.contains_key(rel) || graced.contains(rel);
    sweep(dist, dist, &keep);
    rep.report = out
        .report
        .iter()
        .map(|r| (r.route.clone(), [r.js_raw, r.js_min, r.js_gz, r.css, r.css_gz, r.html, r.html_gz, r.html_shared]))
        .collect();
    rep.heaviest = out.report.iter().map(|r| (r.route.clone(), r.heaviest.clone())).collect();
    rep.ledger = out.ledger.iter().map(|page|brain_mcp::Json::parse(&page.to_json())).collect::<Result<Vec<_>,_>>()?;
    rep.build_cache=brain_mcp::Json::parse(&out.build_cache.to_json())?;
    // warn only for removals at verified app-source declarations the author can clean (not runtime tree-shaking,
    // generated helpers or bindings that server: functions keep in the server bundle)
    let mut cleanup = false;
    for item in &out.optimizations {
        let mut detail:serde_json::Value=serde_json::from_str(&item.detail).map_err(|_|"optimizer returned invalid structured feedback")?;
        detail["sourceFile"]=serde_json::json!(item.source);
        detail["stage"]=serde_json::json!(item.stage);
        detail["originalSourceHash"]=serde_json::json!(item.original_source_hash);
        if item.stage=="module-minify" && detail["facts"].is_array() {
            optimization_feedback::annotate(root,&item.source,&mut detail)?;
            cleanup |= optimization_feedback::actionable(&detail);
        }
        rep.optimizations.push(brain_mcp::Json::parse(&detail.to_string())?);
    }
    if cleanup {
        rep.warnings.push("Production removed unused bindings; inspect optimizations in brain build --json and clean the original source using the reported verified locations".into());
    }
    if out.build_cache.corrupt>0 || out.build_cache.unsafe_paths>0 {rep.warnings.push("Build cache entries were recomputed or bypassed; inspect buildCache for corruption, unsafe paths or skipped writes".into());}
    rep.warnings.extend(out.warnings);
    rep.signature = out.signature;
    rep.seo = seo_range.get();
    Ok(out.pages.into_iter().map(|p| (p.route, p.html)).collect())
}

/// Timings vary per run and stay out of everything hashed or written to `dist/`; the counters are the executed work.
fn metrics_json(m: &brain_metrics::Report) -> brain_mcp::Json {
    use brain_mcp::Json;
    let rounded = |ms: f64| Json::Num((ms * 100.0).round() / 100.0);
    Json::obj([
        ("scope", Json::str("this build only; cpuMs covers threads of this process, not child processes such as the prerender runtime or a headless browser")),
        ("wallMs", rounded(m.wall_ms)),
        (
            "stages",
            Json::Arr(m.stages.iter().map(|s| Json::obj([("name", Json::str(s.name)), ("wallMs", rounded(s.wall_ms)), ("cpuMs", rounded(s.cpu_ms)), ("items", Json::Num(s.items as f64))])).collect()),
        ),
        ("counters", Json::Obj(m.counters.iter().map(|(k, v)| (k.to_string(), Json::Num(*v as f64))).collect())),
    ])
}

pub(crate) fn build_json(r: &BuildReport) -> brain_mcp::Json {
    use brain_mcp::Json;
    let keys = ["jsRaw", "jsMin", "jsGz", "css", "cssGz", "html", "htmlGz"];
    Json::obj([
        ("schemaVersion",Json::Num(1.0)),
        ("build", Json::str(&r.signature)),
        ("outputMode", Json::str(if r.static_export { "static" } else { "auto" })),
        ("files", Json::Arr(r.files.iter().map(Json::str).collect())),
        ("warnings", Json::Arr(r.warnings.iter().map(Json::str).collect())),
        ("ledger", Json::Arr(r.ledger.clone())),
        ("buildCache",r.build_cache.clone()),
        ("optimizations",Json::Arr(r.optimizations.clone())),
        ("metrics", metrics_json(&r.metrics)),
        (
            "report",
            Json::Arr(
                r.report
                    .iter()
                    .map(|(route, n)| {
                        let mut kv = vec![("route".to_string(), Json::str(route))];
                        kv.extend(keys.iter().zip(n).map(|(k, v)| (k.to_string(), Json::Num(*v as f64))));
                        Json::Obj(kv)
                    })
                    .collect(),
            ),
        ),
    ])
}

/// `brain build --ext web|brain` (#26): the published file names; flag > `BRAIN_EXT` > brain.json `"ext"` > `web`.
static BUILD_EXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// `brain build`: a failure with `--json` reports the phase and the typed diagnostics that stopped it.
fn build_exit(args: &[String]) -> ExitCode {
    match cmd_build(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if closed_pipe(&e.message) => ExitCode::SUCCESS,
        Err(e) => {
            if want_json(args) {
                println!("{}", e.json(app_root().ok().as_deref()));
            } else {
                eprintln!("error: {}", e.message);
            }
            // 4: dist/ is complete and only over budget.viewKB (deployable on purpose); 2: no usable output.
            ExitCode::from(if e.phase == build_assessment::BUDGET_PHASE { 4 } else { 2 })
        }
    }
}

/// One `brain build` per app at a time: two agents building the same folder overwrote each other's dist/ and .brain/.
/// `.brain/build.lock` (created exclusively) holds the owner's pid; a second build waits for it, takes over a lock whose
/// owner is gone (a crashed build) and gives up after 10 minutes with the file to inspect.
struct BuildLock(PathBuf);

impl BuildLock {
    const WAIT: std::time::Duration = std::time::Duration::from_secs(600);

    fn acquire(root: &Path) -> Result<BuildLock, String> {
        let dir = root.join(".brain");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join("build.lock");
        let started = std::time::Instant::now();
        let mut told = false;
        loop {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    use std::io::Write;
                    let _ = writeln!(f, "{}", std::process::id());
                    return Ok(BuildLock(path));
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let owner = std::fs::read_to_string(&path).unwrap_or_default().trim().parse::<u32>().ok();
                    let age = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default();
                    if owner.is_some_and(|pid| !Self::alive(pid)) || age >= Self::WAIT {
                        let _ = std::fs::remove_file(&path);
                        continue;
                    }
                    if started.elapsed() >= Self::WAIT {
                        return Err(format!("another `brain build` of this app still holds {} after {} s; fix: wait for it to finish, or delete that file if no build is running", path.display(), started.elapsed().as_secs()));
                    }
                    if !told {
                        eprintln!("waiting for another `brain build` of this app{} to finish…", owner.map(|p| format!(" (pid {p})")).unwrap_or_default());
                        told = true;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(250));
                }
                Err(e) => return Err(format!("{}: {e}", path.display())),
            }
        }
    }

    #[cfg(unix)]
    fn alive(pid: u32) -> bool {
        // signal 0 only checks: EPERM means the process exists under another user
        let delivered = unsafe { libc::kill(pid as libc::pid_t, 0) } == 0;
        delivered || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
    }

    #[cfg(not(unix))]
    fn alive(_pid: u32) -> bool {
        // no cheap liveness probe here: a lock is taken over only once it is WAIT old
        true
    }
}

impl Drop for BuildLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn cmd_build(args: &[String]) -> Result<(), BuildError> {
    let identity = brand::Session::start(args, "Turning your frontend into browser-ready output.");
    if let Some(e) = flag(args, "--ext").or_else(|| std::env::var("BRAIN_EXT").ok().filter(|v| !v.is_empty())) {
        if e != "web" && e != "brain" {
            return Err(format!("invalid --ext `{e}`; fix: `--ext web` (.html/.js/.css, the default) or `--ext brain` (.brain/.jsbrain/.cssbrain)").into());
        }
        let _ = BUILD_EXT.set(e);
    }
    let mode = term::detect(args, term::stderr_tty(), &term::env_var);
    let root = app_root()?;
    let _lock = BuildLock::acquire(&root)?;
    let mut pr = term::Progress::new(mode, term::utf8(&term::env_var));
    if mode == term::Mode::Rich {
        eprintln!("{}", term::header(pr.paint(), &format!("build · {}", root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())));
    }
    let res = if args.iter().any(|a| a == "--static") { run_build_mode(&root, flag(args, "--site"), &env::name(args, "production"), Some(&pr), true).and_then(|a| a.into_report().map_err(BuildError::from)) } else { run_build_with(&root, flag(args, "--site"), &env::name(args, "production"), Some(&pr)) };
    pr.end();
    let rep = match res {
        Ok(rep) => rep,
        Err(error) => { identity.finish("Build stopped. Resolve the diagnostic and try again."); return Err(error); }
    };
    identity.finish(if rep.static_export { "Static build complete. Upload the contents of dist/ to an HTTP static host." } else { "Build complete. Your intent, compiled." });
    if docs::enabled(&root) {
        match docs::write(&root, docs::DEFAULT_OUT) {
            Ok((_, updated)) if !updated.is_empty() => eprintln!("docs: updated {}", updated.join(", ")),
            Ok(_) => {}
            Err(e) => eprintln!("warning: brain docs: {e}"),
        }
    }
    let strict = strict_build_failure(args, &rep.warnings).map_err(BuildError::from);
    if want_json(args) {
        println!("{}", build_json(&rep).stringify());
        return strict;
    }
    if args.iter().any(|a| a == "--report") {
        println!("{:<24} {:>9} {:>9} {:>8} {:>8} {:>8} {:>8}", "page", "js raw", "js min", "js gz", "css", "css gz", "html gz");
        for (route, n) in &rep.report {
            println!("{route:<24} {:>9} {:>9} {:>8} {:>8} {:>8} {:>8}", n[0], n[1], n[2], n[3], n[4], n[6]);
            if let Some((_, files)) = rep.heaviest.iter().find(|(r, files)| r == route && !files.is_empty()) {
                println!("  largest: {}", budget::list_heaviest(files));
            }
        }
    }
    for w in &rep.warnings {
        eprintln!("{}", pr.paint().warn(&format!("warning: {w}")));
    }
    if mode != term::Mode::Off {
        let views: Vec<term::ViewSize> = rep.report.iter().map(|(r, n)| term::ViewSize { route: r.clone(), js_gz: n[2], css_gz: n[4], html_gz: n[6].saturating_sub(n[7]) }).collect();
        let budget = budget_view_bytes(&root);
        let s = term::Summary { views: &views, budget, written: rep.written, unchanged: rep.unchanged, signature: Some(&rep.signature).filter(|s| !s.is_empty()).map(String::as_str), seo: rep.seo, took: pr.elapsed(), warnings: rep.warnings.len() };
        print!("{}", term::summary(pr.paint(), &s));
    }
    strict
}

/// A warning that means `dist/` is not what the source describes: a page without its prerendered HTML or a route left out.
fn degrades_output(warning: &str) -> bool {
    ["prerender skipped", "prerender threw", "component failed during prerender", "left out of dist/"].iter().any(|n| warning.contains(n))
}

/// `brain build --strict`: the output stays on disk for inspection and the exit code stops the release that wanted all of it.
fn strict_build_failure(args: &[String], warnings: &[String]) -> Result<(), String> {
    let empty: Vec<&str> = warnings.iter().map(String::as_str).filter(|w| w.contains(brain_pack::EMPTY_LISTED_PAGE)).collect();
    if !empty.is_empty() {
        return Err(format!("the build would publish empty pages: {}; fix: make the data `load` reads reachable during the build, or list these pages with sitemap() and render them per request", empty.join("; ")));
    }
    let degraded: Vec<&str> = warnings.iter().map(String::as_str).filter(|w| degrades_output(w)).collect();
    if degraded.is_empty() || !args.iter().any(|a| a == "--strict") {
        return Ok(());
    }
    Err(format!("--strict: the build is incomplete: {}; fix: resolve these warnings, or build without --strict to accept this output", degraded.join("; ")))
}

/// `brain start [--port N] [--host H] [--instances N] [--max-memory 300M] [--env production] [--install]`.
#[cfg(unix)]
const START_USAGE: &str = "usage: brain start [--port 3000] [--host 127.0.0.1] [--instances 1] [--max-memory 300M] [--env production]
       brain start --install [same flags]   write a systemd unit / launchd plist for this app
       brain stop | reload | status [path] [--json]

Serves dist/ in production: static apps from Rust, apps with dist/server.mjs under a supervisor (zero-downtime
reload, restart with backoff, crash-loop exit 1, /_health, RSS limit, logs/app.log). Environment: PORT, HOST,
BRAIN_INSTANCES, BRAIN_MAX_MEMORY, BRAIN_NODE.
";

#[cfg(unix)]
fn cmd_start(args: &[String]) -> ExitCode {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print!("{START_USAGE}");
        return ExitCode::SUCCESS;
    }
    // an unknown flag is an error: `brain start --hepl` must never start serving
    const VALUED: &[&str] = &["--port", "--host", "--instances", "--max-memory", "--env", "--health-ms", "--rss-ms", "--backoff-ms"];
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let name = a.split('=').next().unwrap_or(a);
        if VALUED.contains(&name) {
            i += if a.contains('=') { 1 } else { 2 };
            continue;
        }
        if a == "--install" || a == "--json" {
            i += 1;
            continue;
        }
        eprintln!("error: unknown argument `{a}` for brain start; fix: run `brain start --help`");
        return ExitCode::from(2);
    }
    let run = || -> Result<i32, String> {
        let root = app_root()?;
        if args.iter().any(|a| a == "--install") {
            let rest: Vec<String> = args.iter().filter(|a| *a != "--install").cloned().collect();
            println!("{}", start::install(&root, &rest.join(" "))?);
            return Ok(0);
        }
        let num = |k: &str, env: &str, d: &str| flag(args, k).or_else(|| std::env::var(env).ok()).unwrap_or_else(|| d.to_string());
        let environment = env::name(args, "production");
        let declared = port_claim::declared(args, &root, &environment)?;
        let host = num("--host", "HOST", "127.0.0.1");
        if let Some(port) = declared {
            port_claim::claim(&root, &host, port)?;
        }
        let port = declared.unwrap_or(3000);
        let o = start::Opts {
            host,
            port,
            instances: num("--instances", "BRAIN_INSTANCES", "1").parse().map_err(|_| "invalid --instances".to_string())?,
            max_rss_kb: start::parse_mem(&num("--max-memory", "BRAIN_MAX_MEMORY", "300M")).ok_or("invalid --max-memory; fix: e.g. 300M or 1G")?,
            env: environment,
            health_ms: num("--health-ms", "BRAIN_HEALTH_MS", "10000").parse().unwrap_or(10_000),
            rss_ms: num("--rss-ms", "BRAIN_RSS_MS", "5000").parse().unwrap_or(5_000),
            backoff_ms: num("--backoff-ms", "BRAIN_BACKOFF_MS", "100").parse().unwrap_or(100),
        };
        start::start(&root, &o)
    };
    match run() {
        Ok(c) => ExitCode::from(c as u8),
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

/// `brain.json` → `"budget": { "viewKB": N }` in bytes (gz bytes per view, INTERNALS §16). A fractional limit keeps its
/// fraction, so the report marks a route over budget exactly when the build gate fails it.
fn budget_view_bytes(root: &Path) -> Option<usize> {
    let j = brain_mcp::Json::parse(&std::fs::read_to_string(root.join("brain.json")).ok()?).ok()?;
    match j.get("budget")?.get("viewKB")? {
        brain_mcp::Json::Num(n) if *n > 0.0 => Some((*n * 1024.0) as usize),
        _ => None,
    }
}

pub(crate) fn compile_fn(root: PathBuf, dev: bool) -> brain_serve::CompileFn {
    // Block-level incremental compile (INTERNALS §28): compare the file's blocks with the last compile of the same
    // path. No change → previous output; style only → recompile CSS (no codegen); anything else → full compile
    // (through the persistent content cache).
    // + the PUBLIC_* constants it was compiled with: a changed .brain_env makes every file compile again
    type Last = (brain_codegen::blocks::Blocks, String, String, String, Vec<PathBuf>, Vec<(String, String)>, Option<Vec<String>>, brain_lex::ServerMetadata);
    let last: Arc<std::sync::Mutex<HashMap<PathBuf, Last>>> = Arc::default();
    Arc::new(move |src: &str, path: &Path| {
        use brain_codegen::blocks::{blocks, change, compile_style, Change};
        let rel = path.strip_prefix(&root).unwrap_or(path);
        let b = blocks(src, rel);
        let to_json = |ds: Vec<compiler::Diag>| ds.iter().map(compiler::Diag::to_json).collect::<Vec<_>>();
        // clone out first: an `if let` keeps the MutexGuard alive for its whole block (re-locking inside deadlocked)
        let prev = last.lock().unwrap().get(path).cloned();
        let public = env::public();
        if let Some((ob, js, css, server_js, deps, _, stamps, server)) = prev.filter(|p| p.5 == public && p.6.is_some() && compiler::dependency_hashes(&p.4) == p.6) {
            match change(&ob, &b) {
                Change::None => return Ok(brain_serve::Compiled { js, css, deps, server_js, server }),
                Change::Style => {
                    let opts = brain_codegen::Options { dev, root: Some(root.clone()), ..Default::default() };
                    let css = compile_style(src, rel, &opts).map_err(to_json)?;
                    let mut cache = last.lock().unwrap();
                    cache.remove(path);
                    let size = js.len() + css.len() + server_js.len();
                    if size <= 1024 * 1024 {
                        let bytes: usize = cache.values().map(|v| v.1.len() + v.2.len() + v.3.len()).sum();
                        if cache.len() >= 256 || bytes.saturating_add(size) > 64 * 1024 * 1024 { cache.clear(); }
                        cache.insert(path.to_path_buf(), (b, js.clone(), css.clone(), server_js.clone(), deps.clone(), public.clone(), stamps, server.clone()));
                    }
                    return Ok(brain_serve::Compiled { js, css, deps, server_js, server });
                }
                _ => {}
            }
        }
        let o = compiler::compile(src, rel, &root, dev).map_err(to_json)?;
        let stamps = compiler::dependency_hashes(&o.deps);
        let mut cache = last.lock().unwrap();
        // This optional optimization must not retain every compiled output for an arbitrarily large app.
        let bytes: usize = cache.values().map(|v| v.1.len() + v.2.len() + v.3.len()).sum();
        let size = o.js.len() + o.css.len() + o.server_js.len();
        if cache.len() >= 256 || bytes.saturating_add(size) > 64 * 1024 * 1024 { cache.clear(); }
        if size <= 1024 * 1024 {
            cache.insert(path.to_path_buf(), (b, o.js.clone(), o.css.clone(), o.server_js.clone(), o.deps.clone(), public, stamps, o.server.clone()));
        }
        Ok(brain_serve::Compiled { js: o.js, css: o.css, deps: o.deps, server_js: o.server_js, server: o.server })
    })
}

pub(crate) fn head_prepend() -> String {
    format!("<style>{}{}</style>", brain_css::LAYER_ORDER, brain_css::BASE)
}

pub(crate) fn runtime_files() -> Vec<(String, String)> {
    RUNTIME.iter().map(|(n, b)| (n.to_string(), b.to_string())).collect()
}

#[cfg(not(unix))]
fn cmd_test(_: &[String]) -> ExitCode {
    eprintln!("error: `brain test` needs a unix system (CDP pipe); fix: run it on macOS or Linux");
    ExitCode::from(2)
}

/// Shared project startup: one fixed native authority, no ambient sidecar retargeting.
/// The inspector keeps the legacy start_dev path because it is not an app gateway.
pub(crate) fn start_project_dev(
    mut options: brain_serve::Options,
    compile: brain_serve::CompileFn,
    watch: bool,
    on_event: Option<brain_serve::EventFn>,
    environment: &str,
) -> Result<brain_serve::Dev, String> {
    let root = options.root.clone();
    let site = env::value(&root, environment, "PUBLIC_SITE_URL");
    let settings = backend::socket_settings(&root, site.as_deref(), None)?;
    let fixed_backend = env::value(&root, environment, "BRAIN_BACKEND_URL");
    let native = match fixed_backend.as_deref() {
        Some(target) => {
            let routes_root = root.clone();
            let mut proxy = brain_serve::NativeProxy::new(target)?.sockets(settings.enabled()).routes(Arc::new(move || {
                route_executor::gateway_routes(&routes_root).unwrap_or_default().into_iter().map(|(path, headers)| brain_serve::NativeRoute { path, headers }).collect()
            }));
            if let Some(origins) = &settings.allowed_origins { proxy = proxy.socket_origins(origins.clone())?; }
            Some(proxy)
        }
        None if settings.enabled() => return Err("Native sockets require fixed BRAIN_BACKEND_URL in the selected environment; configure the backend or disable backend.sockets".into()),
        None => None,
    };
    let previous = options.env.take();
    options.env = Some(Arc::new(move || {
        let mut values = previous.as_ref().map(|loader| loader()).unwrap_or_default();
        // Other environment edits remain live. Changing native authority requires
        // an explicit server restart, even when it was absent at startup.
        values.retain(|(name, _)| name != "BRAIN_BACKEND_URL");
        if let Some(target) = &fixed_backend { values.push(("BRAIN_BACKEND_URL".into(), target.clone())); }
        values
    }));
    let mut dev = brain_serve::start_dev_with_native_proxy(options, compile, watch, on_event, native)
        .map_err(|error| format!("Cannot start the owned frontend gateway: {error}"))?;
    if settings.enabled() {
        let port = dev.addr.port();
        let alias = dev.addr.ip().is_loopback().then(|| settings.loopback_alias(&dev.url(), port)).flatten();
        if let Some(alias) = &alias {
            eprintln!("Open {alias}: it is the origin listed in brain.json backend.sockets.allowedOrigins, and live sockets from {} would be refused (B0743)", dev.url());
        } else if let Err(error) = settings.frontend_enabled(&dev.url()) {
            dev.stop();
            return Err(format!("{error}; selected port {port} was stopped; fix: declare this origin in brain.json backend.sockets.allowedOrigins, or start `brain run` with an allowed --host/--port"));
        }
    }
    Ok(dev)
}

/// Test servers stay ephemeral unless native sockets require a declared exact origin.
#[cfg(unix)]
fn project_test_address(root: &Path) -> Result<(String, u16), String> {
    let site = env::value(root, "development", "PUBLIC_SITE_URL");
    let settings = backend::socket_settings(root, site.as_deref(), None)?;
    if !settings.enabled() { return Ok(("127.0.0.1".into(), 0)); }
    let fix = "Native socket tests require development PUBLIC_SITE_URL with an exact HTTP loopback address and declared port; configure 127.0.0.1 or [::1] in backend origins and sockets.allowedOrigins";
    let site = site.ok_or(fix)?;
    let url = reqwest::Url::parse(&site).map_err(|_| fix)?;
    if url.scheme() != "http" || !url.username().is_empty() || url.password().is_some() {
        return Err(fix.into());
    }
    let host = match url.host_str().unwrap_or("") {
        // `brain new` writes localhost; the server binds its loopback address and the browser opens `browser_url`.
        "127.0.0.1" | "localhost" => "127.0.0.1".to_string(),
        "[::1]" | "::1" => "::1".to_string(),
        _ => return Err(fix.into()),
    };
    let port = url.port_or_known_default().filter(|port| *port != 0).ok_or(fix)?;
    settings.frontend_enabled(&brain_backend::links::origin(&site).ok_or(fix)?)?;
    Ok((host, port))
}

/// The address a browser must open: the running server's own, or the declared `localhost` spelling of it, because the
/// handshake compares the exact Origin. The allowlist stays as written.
pub(crate) fn browser_url(root: &Path, environment: &str, dev: &brain_serve::Dev) -> String {
    let url = dev.url();
    if !dev.addr.ip().is_loopback() {
        return url;
    }
    let site = env::value(root, environment, "PUBLIC_SITE_URL");
    let Ok(settings) = backend::socket_settings(root, site.as_deref(), None) else { return url };
    match settings.loopback_alias(&url, dev.addr.port()) {
        Some(alias) => url.replacen(&format!("http://{}", dev.addr), &alias, 1),
        None => url,
    }
}

/// A run that executed no test proves nothing: a path that selects no file (the whole app having none is fine), or
/// files that declare no `test()`.
#[cfg(unix)]
pub(crate) fn nothing_ran(target: Option<&Path>, reports: &[testrun::FileReport]) -> Option<String> {
    if reports.is_empty() {
        return target.map(|t| format!("no *.test.brain files under `{}`; fix: pass a folder that holds tests, or nothing to run every test", t.display()));
    }
    let declared = reports.iter().any(|r| r.load_error.is_some() || !r.tests.is_empty());
    (!declared).then(|| format!("no test ran: {} declares no `test()`; fix: add `test('name', async () => {{ … }})` to it", reports.iter().map(|r| r.file.as_str()).collect::<Vec<_>>().join(", ")))
}

/// The origin of this app's live `brain run` on `port` (`.brain/dev.json`), when it can host the test page: it answers
/// the dev ping at the root, which a server under a base path does not. The address is the declared one, because the
/// socket handshake compares the exact Origin.
#[cfg(unix)]
fn running_dev(root: &Path, host: &str, port: u16) -> Option<String> {
    use std::io::{Read, Write};
    let info = brain_mcp::Json::parse(&std::fs::read_to_string(dev_json_path(root)).ok()?).ok()?;
    if !matches!(info.get("port"), Some(brain_mcp::Json::Num(p)) if *p == f64::from(port)) {
        return None;
    }
    let site = env::value(root, "development", "PUBLIC_SITE_URL")?;
    let origin = brain_backend::links::origin(&site)?;
    let mut socket = std::net::TcpStream::connect((host, port)).ok()?;
    socket.set_read_timeout(Some(std::time::Duration::from_secs(2))).ok()?;
    write!(socket, "GET /@brain/ping HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n").ok()?;
    let mut answer = String::new();
    socket.read_to_string(&mut answer).ok()?;
    (answer.starts_with("HTTP/1.1 200") && answer.ends_with("\r\n\r\nok")).then_some(origin)
}

/// Runs the selected app tests in headless Chrome.
#[cfg(unix)]
pub(crate) fn run_tests(target: Option<PathBuf>, timeout: u64) -> Result<Vec<testrun::FileReport>, String> {
    // Absolute: with a relative path, find_root would return "" as the root.
    let target = target.map(|t| std::path::absolute(&t).unwrap_or(t));
    if let Some(t) = &target {
        if !t.exists() {
            return Err(format!("`{}` does not exist; fix: pass a *.test.brain file or a folder that holds them, or nothing to run every test", t.display()));
        }
        if t.is_file() && !t.to_string_lossy().ends_with(".test.brain") {
            return Err(format!("`{}` is not a test file; fix: pass its *.test.brain file (`brain add test <name>` creates one)", t.display()));
        }
    }
    let root = target
        .as_deref()
        .map(scaffold::find_root)
        .unwrap_or_else(|| app_root().ok())
        .ok_or("not inside a BRAINLLM app (tokens.cssbrain is missing); fix: cd into the app or pass its path")?;
    let mut files = Vec::new();
    match &target {
        Some(t) if t.is_file() => files.push(t.canonicalize().unwrap_or(t.clone())),
        Some(t) => testrun::test_files(t, &mut files),
        None => testrun::test_files(&root, &mut files),
    }
    let root = root.canonicalize().unwrap_or(root);
    let files: Vec<PathBuf> = files.into_iter().map(|f| f.canonicalize().unwrap_or(f)).collect();
    if files.is_empty() {
        return Ok(vec![]);
    }
    testrun::preflight(&root, &files)?;
    let (host, port) = project_test_address(&root)?;
    // native sockets fix the port, so the app's own `brain run` may already hold it: test against that server
    if port != 0 && std::net::TcpStream::connect((host.as_str(), port)).is_ok() {
        let Some(base) = running_dev(&root, &host, port) else {
            return Err(format!("port {port}, the one PUBLIC_SITE_URL declares for native socket tests, is held by another process; fix: find it with `lsof -nP -iTCP:{port} -sTCP:LISTEN` and stop it. A running `brain run` of this app is reused on its own, unless it serves under a base path"));
        };
        eprintln!("brain test: using the running `brain run` of this app at {base}");
        return testrun::run(&base, &root, &files, std::time::Duration::from_secs(timeout));
    }
    let opts = brain_serve::Options { root: root.clone(), host, port, head_prepend: head_prepend(), runtime: runtime_files(), env: Some(env::loader(&root, "development")), base: "/".into(), diagnose: None, problems: None, upstream: None, mock: None };
    let dev = start_project_dev(opts, compile_fn(root.clone(), true), false, None, "development").map_err(|error| format!("could not start the test server: {error}"))?;
    testrun::run(&browser_url(&root, "development", &dev), &root, &files, std::time::Duration::from_secs(timeout))
}

#[cfg(unix)]
fn cmd_test(args: &[String]) -> ExitCode {
    let json = want_json(args);
    let refuse = |e: String| {
        if json { println!("{}", error_json(&e)) } else { eprintln!("error: {e}") }
        ExitCode::from(2)
    };
    let timeout = match flag(args, "--timeout").map(|t| t.parse::<u64>()) {
        Some(Ok(seconds)) => seconds,
        None => 60,
        Some(Err(_)) => return refuse("--timeout must be a number of seconds; fix: e.g. `--timeout 60`".into()),
    };
    let paths = positional(args, &["--timeout"]);
    if paths.len() > 1 {
        return refuse(format!("brain test takes one path, got {}; fix: run it once per path, or pass their folder", paths.len()));
    }
    let target = paths.first().map(PathBuf::from);
    let t0 = std::time::Instant::now();
    // --heap: an instance alive after its test unmounted, or an fx timer/listener without cleanup, fails the file (§9)
    testrun::set_heap(args.iter().any(|a| a == "--heap"));
    testrun::set_viewer(testrun::viewer_requested(args, std::env::var("BRAIN_VIEWER").ok().as_deref()));
    let reports = match run_tests(target.clone(), timeout) {
        Ok(r) => r,
        Err(e) => return refuse(e),
    };
    if let Some(e) = nothing_ran(target.as_deref(), &reports) {
        return refuse(e);
    }
    let failed = reports.iter().any(testrun::FileReport::failed);
    if json {
        println!("{}", brain_mcp::Json::Arr(reports.iter().map(testrun::FileReport::to_json).collect()).stringify());
    } else {
        if reports.is_empty() {
            eprintln!("no *.test.brain files");
        }
        let (mut pass, mut fail, mut ax, mut lk) = (0, 0, 0, 0);
        for r in &reports {
            println!("{}", r.file);
            if let Some(e) = &r.load_error {
                println!("  ✗ failed to load: {e}");
                fail += 1;
            }
            for t in &r.tests {
                if t.ok {
                    pass += 1;
                    println!("  ✓ {} ({:.1} ms)", t.name, t.ms);
                } else {
                    fail += 1;
                    println!("  ✗ {}\n      {}", t.name, t.error.as_deref().unwrap_or(""));
                }
            }
            for a in &r.a11y {
                ax += 1;
                println!("  ♿ {} {} `{}` (role {}, test «{}»)\n      fix: {}", a.code, a.msg, a.node, a.role, a.test, a.fix);
            }
            for l in &r.leaks {
                lk += 1;
                let s = |k: &str| l.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                println!("  ⚠ {} {} {}\n      fix: {}", s("code"), s("file"), s("msg"), s("fix"));
            }
        }
        let leaks = if args.iter().any(|a| a == "--heap") { format!(", {lk} leak(s)") } else { String::new() };
        eprintln!("{pass} ok, {fail} failed, {ax} accessibility issues{leaks} in {:.2} s", t0.elapsed().as_secs_f64());
    }
    if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}

/// `brain explain <code>` → `{code, title, why, example}` from the compiler's catalog.
pub(crate) fn explain_json(code: &str) -> Result<brain_mcp::Json, String> {
    use brain_mcp::Json;
    let code = code.trim().to_ascii_uppercase();
    let (c, title, why, ex) = brain_check::catalog::explain(&code)
        .or_else(|| brain_seo::CATALOG.iter().find(|e| e.0 == code).map(|e| (e.0, e.1, e.2, e.3)))
        .ok_or_else(|| format!("unknown diagnostic code `{code}`; fix: use a code printed by `brain check`, e.g. B0302"))?;
    Ok(Json::obj([("code", Json::str(c)), ("title", Json::str(title)), ("why", Json::str(why)), ("example", Json::str(ex))]))
}

fn cmd_explain(args: &[String]) -> Result<(), String> {
    let code = positional(args, &[]).into_iter().next().ok_or("usage: brain explain <code>; fix: e.g. `brain explain B0302`")?;
    let j = explain_json(&code)?;
    if want_json(args) {
        println!("{}", j.stringify());
    } else {
        let s = |k: &str| j.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
        println!("{} — {}\n\nwhy: {}\n\nexample:\n  {}", s("code"), s("title"), s("why"), s("example"));
    }
    Ok(())
}

/// Owned private output for doctor; it never replaces an app's active artifact.
struct DoctorOutput(PathBuf);
impl DoctorOutput {
    fn create() -> Result<Self, String> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        for _ in 0..64 {
            let path = std::env::temp_dir().join(format!("brain-doctor-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)] {
                use std::os::unix::fs::DirBuilderExt;
                builder.mode(0o700);
            }
            match builder.create(&path) {
                Ok(()) => return Ok(Self(path)),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err("cannot create private doctor output; inspect the temporary directory permissions".into()),
            }
        }
        Err("cannot reserve private doctor output; retry after inspecting owned temporary directories".into())
    }
}
impl Drop for DoctorOutput {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

/// `brain doctor`: check (errors + B10xx overengineering warnings) → tests in Chrome with accessibility → leaks.
/// A single summary; `ok` is false on any check error or failed test.
/// Seconds `brain doctor` gives its test phase (`--timeout N`, as `brain test`); 60 by default.
pub(crate) static DOCTOR_TEST_TIMEOUT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(60);
/// `brain doctor --no-browser`: every gate except the browser tests and leak watch, so several agents can validate one
/// app in parallel; the report says `partial` and is not a ship gate.
pub(crate) static DOCTOR_NO_BROWSER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const NO_BROWSER_SKIP: &str = "--no-browser: tests and leak checks did not run (no browser); run `brain doctor` without it before shipping";

pub(crate) fn run_doctor(root: Option<PathBuf>) -> Result<(bool, brain_mcp::Json), String> {
    // doctor = check + tests + leaks (§18): the tests run with the leak watch on. B0602 is a fact and fails; B0601 is
    // a suspicion (retained after GC) reported as a warning unless brain.json opts in with doctor.failOnSuspectedLeaks.
    #[cfg(unix)]
    testrun::set_heap(true);
    use brain_mcp::Json;
    let (files, diags) = run_check(root.clone())?;
    let errors: Vec<&compiler::Diag> = diags.iter().filter(|d| !d.is_warning()).collect();
    let warnings = diags.len() - errors.len();
    let check = Json::obj([
        ("files", Json::Num(files as f64)),
        ("errors", Json::Num(errors.len() as f64)),
        ("warnings", Json::Num(warnings as f64)),
        ("diags", brain_mcp::Json::parse(&diags_json(&diags)).unwrap_or(Json::Arr(vec![]))),
    ]);
    #[cfg(unix)]
    let test_timeout = DOCTOR_TEST_TIMEOUT.load(std::sync::atomic::Ordering::Relaxed);
    // The test browser not answering (a loaded machine) is the environment, not the project: try once more before
    // reporting it, and mark it so the exit code tells it apart from a failing test.
    #[cfg(unix)]
    let stalled = |e: &str| e.contains("timed out") || e.contains("machine load");
    let partial = DOCTOR_NO_BROWSER.load(std::sync::atomic::Ordering::Relaxed);
    #[cfg(unix)]
    let first_run = if partial { Ok(Vec::new()) } else { run_tests(root.clone(), test_timeout) };
    #[cfg(unix)]
    let test_run = if first_run.as_ref().is_err_and(|e| stalled(e)) { run_tests(root.clone(), test_timeout) } else { first_run };
    #[cfg(unix)]
    let (test_ok, leaks_ok, test) = match test_run {
        Ok(reports) => {
            let passed = reports.iter().flat_map(|r| &r.tests).filter(|t| t.ok).count();
            let failed = reports.iter().map(|r| r.tests.iter().filter(|t| !t.ok).count() + usize::from(r.load_error.is_some())).sum::<usize>();
            let a11y = reports.iter().map(|r| r.a11y.len()).sum::<usize>();
            let ok = !reports.iter().any(testrun::FileReport::failed_tests);
            let strict = scaffold::find_root(&root.as_deref().map(|p| std::path::absolute(p).unwrap_or(p.to_path_buf())).unwrap_or_else(cwd))
                .and_then(|a| std::fs::read_to_string(a.join("brain.json")).ok())
                .and_then(|s| Json::parse(&s).ok())
                .is_some_and(|j| j.get("doctor").and_then(|d| d.get("failOnSuspectedLeaks")) == Some(&Json::Bool(true)));
            let leaks_ok = !reports.iter().flat_map(|r| &r.leaks).any(|l| strict || l.get("code").and_then(Json::as_str) != Some("B0601"));
            (ok, leaks_ok, Json::obj([
                ("passed", Json::Num(passed as f64)),
                ("failed", Json::Num(failed as f64)),
                ("a11y", Json::Num(a11y as f64)),
                // which ones: an intermittent failure is gone by the next run, so this line is the only record of it
                ("failures", Json::Arr(reports.iter().flat_map(|r| {
                    let failure = |name: &str, error: &str| Json::obj([("file", Json::str(&r.file)), ("name", Json::str(name)), ("error", Json::str(error.lines().next().unwrap_or("").chars().take(200).collect::<String>()))]);
                    r.load_error.iter().map(|e| failure("failed to load", e)).chain(r.tests.iter().filter(|t| !t.ok).map(|t| failure(&t.name, t.error.as_deref().unwrap_or("")))).collect::<Vec<_>>()
                }).collect())),
                // captured runtime errors of every test file, deduplicated (brain_errors' view, offline)
                ("errors", Json::Arr(reports.iter().flat_map(|r| r.errors.iter().map(move |e| match e {
                    Json::Obj(kv) => Json::Obj([("test".to_string(), Json::str(&r.file))].into_iter().chain(kv.clone()).collect()),
                    o => o.clone(),
                })).collect())),
                ("files", Json::Arr(reports.iter().map(testrun::FileReport::to_json).collect())),
            ]))
        }
        // A suite that ran out of time says so, with the knob: under heavy machine load a 60 s suite can time out in
        // doctor while a later `brain test` passes.
        Err(e) if stalled(&e) => (false, true, Json::obj([("error", Json::str(format!("{e} (test phase limit {test_timeout} s, tried twice; raise it with `brain doctor --timeout {}`)", test_timeout * 2))), ("environment", Json::Bool(true))])),
        Err(e) => (false, true, Json::obj([("error", Json::str(e))])),
    };
    #[cfg(unix)]
    let (test_ok, leaks_ok, test) = if partial { (true, true, Json::obj([("skipped", Json::str(NO_BROWSER_SKIP))])) } else { (test_ok, leaks_ok, test) };
    #[cfg(not(unix))]
    let (test_ok, leaks_ok, test) = (true, true, Json::obj([("skipped", Json::str(if partial { NO_BROWSER_SKIP } else { "brain test needs macOS or Linux" }))]));
    // The app folder (a file target checks its app); output gates share one private fresh build, advice reads sources.
    let app = root.as_deref().map(|p| std::path::absolute(p).unwrap_or(p.to_path_buf())).and_then(|p| scaffold::find_root(&p)).or_else(|| app_root().ok());
    // the production build (§25: done = doctor exit 0 = the app ships): what fails `brain build` fails doctor too —
    // empty production keys (B0720), broken links and anchors (B1819/B1820)… — and SEO then audits that dist/
    // Budget evidence uses exactly production build inputs. A placeholder-only SEO simulation is separate below;
    // it must never replace the HTML bytes, signature or payload budget of the actual production artifact.
    let doctor_site = app.as_deref().and_then(|a| declared_site(a, "production")).filter(|s| env::placeholder_origin(s));
    let mut doctor_output = None;
    let mut doctor_seo_model = None;
    let mut doctor_seo_model_error = None;
    let (build_ok, fresh_output, mut build) = match &app {
        Some(a) if check.get("errors") == Some(&Json::Num(0.0)) => {
            let output = DoctorOutput::create()?;
            let result = run_build_mode_to(a, None, "production", None, false, &output.0);
            doctor_output = Some(output);
            match result {
                Ok(assessment) => (assessment.budget_error.is_none(), true, assessment.doctor_json()),
                Err(e) => (false, false, Json::obj([("ok", Json::Bool(false)), ("freshOutput", Json::Bool(false)), ("error", Json::str(&e.message))])),
            }
        },
        Some(_) => (true, false, Json::obj([("freshOutput", Json::Bool(false)), ("skipped", Json::str("check has errors; fix them first"))])),
        None => (true, false, Json::obj([("freshOutput", Json::Bool(false)), ("skipped", Json::str("no app"))])),
    };
    if let Json::Obj(fields) = &mut build {
        fields.push(("outputScope".into(), Json::str("isolated-doctor-output")));
        fields.push(("outputRetained".into(), Json::Bool(false)));
        fields.push(("matchesProductionBuildInputs".into(), Json::Bool(true)));
    }
    if fresh_output && let (Some(app), Some(site)) = (&app, &doctor_site) {
        // Preserve the established placeholder SEO model without changing measured production output. This second
        // isolated build is explicit diagnostic modeling only; its larger absolute URLs are not budget evidence.
        let output = DoctorOutput::create()?;
        match run_build_mode_to(app, Some(site.clone()), "production", None, false, &output.0) {
            Ok(_) => doctor_seo_model = Some(output),
            Err(error) => doctor_seo_model_error = Some(error.message),
        }
    }
    let (seo_ok, mut seo) = match &app {
        Some(_) if doctor_seo_model_error.is_some() => (false, Json::obj([("ok", Json::Bool(false)), ("error", Json::str(doctor_seo_model_error.as_deref().unwrap()))])),
        Some(a) if fresh_output && doctor_output.is_some() => {
            let (code, out) = brain_seo::audit_output(a, &doctor_seo_model.as_ref().or(doctor_output.as_ref()).unwrap().0);
            // no .brain_env value in doctor's output (§36): the audit's absolute URLs carry PUBLIC_SITE_URL, so they
            // become paths (`https://example.com/about` → `/about`)
            let out = match env::value(a, "production", "PUBLIC_SITE_URL") {
                Some(site) => out.replace(site.trim_end_matches('/'), ""),
                None => out,
            };
            (code == 0, Json::parse(&out).unwrap_or_else(|_| Json::obj([("error", Json::str(out))])))
        }
        _ if !fresh_output => (true, Json::obj([("skipped", Json::str("no fresh build output from this doctor run; fix check/build errors before SEO can audit the current pages"))])),
        _ => (true, Json::obj([("skipped", Json::str("no dist/ yet; run `brain build` to audit SEO"))])),
    };
    if let Json::Obj(fields) = &mut seo {
        fields.push(("outputScope".into(), Json::str(if doctor_seo_model.is_some() { "placeholder-origin-model" } else { "actual-production-build" })));
        fields.push(("usedForPayloadBudget".into(), Json::Bool(false)));
        fields.push(("matchesProductionBuildOutput".into(), Json::Bool(doctor_seo_model.is_none())));
    }
    let (static_ok, static_artifact) = match app.as_deref() {
        Some(a) if fresh_output && static_export::enabled(a, false)? => match doctor_output.as_ref().map_or_else(|| static_audit::audit(a), |output| static_audit::audit_output(a, &output.0)) {
            Ok(report) => (report.get("ok") == Some(&Json::Bool(true)), report),
            Err(error) => (false, Json::obj([("ok", Json::Bool(false)), ("error", Json::str(error))])),
        },
        Some(a) if !fresh_output && static_export::enabled(a, false).unwrap_or(false) => (true, Json::obj([("skipped", Json::str("no fresh static output; fix check/build errors first"))])),
        _ => (true, Json::obj([("skipped", Json::str("ordinary dynamic output; static artifact audit does not apply"))])),
    };
    let mut advice: Vec<Json> = app.as_deref().map(brain_check::doctor::doctor).unwrap_or_default().iter().filter_map(|d| Json::parse(&d.to_json()).ok()).collect();
    if let Some(a) = &app {
        advice.extend(mcp_setup::advice(a));
    }
    // .brain_env: tracked by git (error), a stray .env, the example kept in sync, unused keys (B0722)
    let mut env_ok = true;
    for (code, level, msg, fix) in app.as_deref().map(env::doctor).unwrap_or_default() {
        env_ok &= level != "error";
        advice.push(Json::obj([("code", Json::str(code)), ("level", Json::str(level)), ("file", Json::str(env::FILE)), ("msg", Json::str(msg)), ("fix", Json::str(fix))]));
    }
    for (msg, fix) in app.as_deref().map(backend::config_diagnostics).unwrap_or_default() {
        advice.push(Json::obj([("code", Json::str("B0751")), ("level", Json::str("warning")), ("file", Json::str(env::FILE)), ("msg", Json::str(msg)), ("fix", Json::str(fix))]));
    }
    if let Some(a) = &app {
        let covered: Vec<String> = brain_check::webmcp::coverage(a).into_iter().map(|(view, exposed, actions)| format!("{view} {exposed} of {actions}")).collect();
        let rules = lint_rules(a).unwrap_or_default();
        let level = practices::nudge_level("B1708",rules.iter().find(|(code,_)|code=="B1708").map(|(_,level)|level.as_str()),"info");
        if !covered.is_empty() && level != "off" {
            advice.push(Json::obj([("code", Json::str("B1708")), ("level", Json::str(level)), ("file", Json::str("views/")), ("msg", Json::str(&format!("actions exposed to agents per route: {}", covered.join(", ")))), ("fix", Json::str("expose what an agent acting for the user would otherwise have to guess; not every form should be a tool (`brain guide webmcp`)"))]));
        }
        for (msg, fix, _) in platform_config::proxy_findings(a, env::value(a, "production", "PUBLIC_SITE_URL").as_deref()) {
            advice.push(Json::obj([("code", Json::str("B0784")), ("level", Json::str("warning")), ("file", Json::str("server/platform.jsbrain")), ("msg", Json::str(msg)), ("fix", Json::str(fix))]));
        }
    }
    if let Some(a) = &app
        && let Some(p) = env::value(a, "production", "PUBLIC_SITE_URL").or_else(|| std::fs::read_to_string(a.join("brain.json")).ok().and_then(|s| Json::parse(&s).ok()).and_then(|j| j.get("site").and_then(Json::as_str).map(str::to_string))).filter(|s| env::placeholder_origin(s))
    {
        advice.push(Json::obj([("code", Json::str("B0736")), ("level", Json::str("warning")), ("file", Json::str(env::FILE)), ("msg", Json::str(&format!("the production site URL {} is {}: production builds publish no sitemap, robots Sitemap line or absolute URL", p.split("://").nth(1).map(|h| h.split('/').next().unwrap_or(h)).unwrap_or(&p), env::no_site_kind(&p)))), ("fix", Json::str("set PUBLIC_SITE_URL in the [production] section of .brain_env to the deployed origin"))]));
    }
    if let Some(a) = &app {
        let legacy = std::fs::read_to_string(a.join("brain.json")).ok().and_then(|s| Json::parse(&s).ok()).and_then(|j| j.get("site").and_then(Json::as_str).map(str::to_string));
        if legacy.is_some() {
            advice.push(Json::obj([("code", Json::str("B0728")), ("level", Json::str("info")), ("file", Json::str("brain.json")), ("msg", Json::str("brain.json \"site\" is a legacy fallback: the site URL comes from PUBLIC_SITE_URL of each environment")), ("fix", Json::str("set PUBLIC_SITE_URL in each section of .brain_env and delete \"site\" from brain.json"))]));
        }
    }
    // queues and schedules that nothing runs (B0765-B0768): warnings; a queue is often worked on another machine
    if let Some(a) = &app {
        for (code, file, msg, fix) in backend::queue_findings(a, "development").into_iter().chain(backend::role_findings(a, "development")) {
            advice.push(Json::obj([("code", Json::str(code)), ("level", Json::str("warning")), ("file", Json::str(file)), ("msg", Json::str(msg)), ("fix", Json::str(fix))]));
        }
    }
    // behavior analytics (docs/backend/analytics.md): on by default, but it needs the native backend and Postgres
    if let Some(a) = &app {
        let set = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).or_else(|| env::value(a, "development", k)).or_else(|| env::value(a, "production", k)).is_some();
        let off = matches!(backend::analytics_settings(a), Ok(None));
        if !off && !(set("DATABASE_URL") && set("BRAIN_BACKEND_URL")) {
            advice.push(Json::obj([("code", Json::str("B0729")), ("level", Json::str("info")), ("file", Json::str(env::FILE)), ("msg", Json::str("behavior analytics records nothing: it needs the native backend (DATABASE_URL and BRAIN_BACKEND_URL)")), ("fix", Json::str("set DATABASE_URL and BRAIN_BACKEND_URL in .brain_env, run `brain backend migrate` and `brain backend serve`; or set \"analytics\": false in brain.json"))]));
        }
    }
    // account emails left in framework English in an app that declares another language
    // only an app with sign-in sends them: server/auth.jsbrain, or a session channel / login view from `brain add auth`
    let has_auth = |a: &std::path::Path| a.join("server/auth.jsbrain").is_file() || a.join("channels/session.jsbrain").is_file() || a.join("views/login.brain").is_file();
    if let Some(a) = app.as_ref().filter(|a| a.join("server").is_dir() && has_auth(a)) {
        if let Some(i18n) = brain_check::i18n::load(a) {
            let other = i18n.locales.iter().any(|l| l.split('-').next() != Some("en"));
            if other && brain_check::i18n::auth_email_text(&i18n).is_none() {
                advice.push(Json::obj([
                    ("code", Json::str("B0941")),
                    ("level", Json::str("warning")),
                    ("file", Json::str(format!("i18n/{}.json", i18n.default))),
                    ("msg", Json::str("this app declares a non-English locale, but its verification and password emails go out in the framework's English".to_string())),
                    ("fix", Json::str(format!("add `auth.email.verify`, `auth.email.reset` and `auth.email.notice` to i18n/{}.json; the emails go out in the default locale", i18n.default))),
                ]));
            }
        }
    }
    if let Some(root) = &app {
        for (environment, setup) in backend::google_origin_advice(root) {
            advice.push(Json::obj([
                ("code", Json::str("google-origins")), ("level", Json::str("info")), ("file", Json::str(env::FILE)),
                ("msg", Json::str(format!("Google Sign-In {environment}: configured browser origins {}", setup["authorizedJavaScriptOrigins"]))),
                ("fix", Json::str(setup["fix"].as_str().unwrap_or_default())),
            ]));
        }
    }
    // a quality bar lowered below its default does not count as passing: an agent must fix the pages, not the bar
    // (QA #153: a model reached doctor 0 by setting seo.minScore to 60)
    let mut bar_ok = true;
    if let Some(a) = &app {
        let j = std::fs::read_to_string(a.join("brain.json")).ok().and_then(|s| Json::parse(&s).ok());
        if let Some(Json::Num(n)) = j.as_ref().and_then(|j| j.get("seo")).and_then(|s| s.get("minScore")) {
            if *n < 80.0 {
                bar_ok = false;
                advice.push(Json::obj([
                    ("code", Json::str("B0733")),
                    ("level", Json::str("error")),
                    ("file", Json::str("brain.json")),
                    ("msg", Json::str(format!("seo.minScore is {n}, below the default 80: lowering the bar does not make the pages pass"))),
                    ("fix", Json::str("set \"minScore\": 80 (or remove it) and fix the findings `brain seo audit` lists")),
                ]));
            }
        }
    }
    // an app behind the installed compiler: a warning with the report to read, never a failure
    if let Some((version, source)) = app.as_deref().and_then(migrate::behind) {
        advice.push(Json::obj([("code", Json::str("upgrade")), ("level", Json::str("warning")), ("file", Json::str(source.split(' ').next().unwrap_or("brain.json"))), ("msg", Json::str(format!("this app targets {version} ({source}) and the installed compiler is newer"))), ("fix", Json::str("run `brain upgrade --dry-run`, follow its report, then `brain upgrade --apply`"))]));
    }
    // generated app docs (docs/app) that no longer match the source: a warning, never a failure
    if let Some(root) = app.as_deref().filter(|r| r.join(docs::DEFAULT_OUT).join("index.md").is_file()) {
        let stale = docs::stale(root, docs::DEFAULT_OUT);
        if !stale.is_empty() {
            advice.push(Json::obj([("code", Json::str("docs")), ("level", Json::str("warning")), ("file", Json::str(docs::DEFAULT_OUT)), ("msg", Json::str(format!("generated docs are stale: {}", stale.join(", ")))), ("fix", Json::str("run `brain docs` (or `brain build` when docs:true); keep authored prose in docs/app/notes and follow the project Git policy"))]));
        }
    }
    // the gates that failed, so the summary says what happened
    let failed: Vec<&str> = [("check", errors.is_empty()), ("tests", test_ok), ("leaks", leaks_ok), ("build", build_ok), ("seo", seo_ok), ("env", env_ok), ("seoBar", bar_ok), ("staticArtifact", static_ok)]
        .into_iter()
        .filter(|(_, passed)| !passed)
        .map(|(gate, _)| gate)
        .collect();
    let ok = failed.is_empty();
    // leaks found while the tests ran: B0601 / B0602 with their fix
    let heap = match test.get("files") {
        Some(Json::Arr(fs)) if !fs.is_empty() => Json::obj([(
            "leaks",
            Json::Arr(fs.iter().flat_map(|f| match f.get("leaks") {
                Some(Json::Arr(ls)) => ls.iter().map(|l| match l {
                    Json::Obj(kv) => Json::Obj([("test".to_string(), f.get("file").cloned().unwrap_or(Json::Null))].into_iter().chain(kv.clone()).collect()),
                    o => o.clone(),
                }).collect::<Vec<_>>(),
                _ => vec![],
            }).collect()),
        )]),
        _ => Json::obj([("skipped", Json::str(match test.get("error").and_then(Json::as_str) {
            Some(e) => format!("not measured: the tests did not run ({})", e.lines().next().unwrap_or("")),
            None => "the tests did not run".to_string(),
        }))]),
    };
    Ok((ok, Json::obj([("ok", Json::Bool(ok)), ("partial", Json::Bool(partial)), ("failed", Json::Arr(failed.iter().map(|g| Json::str(*g)).collect())), ("check", check), ("test", test), ("build", build), ("seo", seo), ("staticArtifact", static_artifact), ("advice", Json::Arr(advice)), ("heap", heap), ("compatibility", compatibility(app.as_deref()))])))
}

fn cmd_doctor(args: &[String]) -> ExitCode {
    DOCTOR_NO_BROWSER.store(args.iter().any(|a| a == "--no-browser"), std::sync::atomic::Ordering::Relaxed);
    match flag(args, "--timeout").map(|t| t.parse::<u64>()) {
        Some(Ok(t)) if t > 0 => DOCTOR_TEST_TIMEOUT.store(t, std::sync::atomic::Ordering::Relaxed),
        Some(_) => {
            let e = "--timeout must be a positive number of seconds; fix: e.g. `brain doctor --timeout 120`";
            if want_json(args) { println!("{}", error_json(e)) } else { eprintln!("error: {e}") }
            return ExitCode::from(2);
        }
        None => {}
    }
    let target = positional(args, &["--timeout"]).first().map(PathBuf::from);
    #[cfg(unix)]
    testrun::set_viewer(testrun::viewer_requested(args, std::env::var("BRAIN_VIEWER").ok().as_deref()));
    let checked = if args.iter().any(|a| a == "--fix") {
        run_fix_scoped(target.clone(), args.iter().any(|a| a == "--force"), true, &mut |_, _| {}).and_then(|fix| run_doctor(target).map(|(ok, mut report)| {
            if let brain_mcp::Json::Obj(ref mut fields) = report { fields.push(("fix".into(), fix)); }
            (ok, report)
        }))
    } else { run_doctor(target) };
    match checked {
        Err(e) => {
            if want_json(args) { println!("{}", error_json(&e)) } else { eprintln!("error: {e}") }
            ExitCode::from(2)
        }
        Ok((ok, j)) => {
            if want_json(args) {
                println!("{}", j.stringify());
            } else {
                let n = |a: &str, b: &str| match j.get(a).and_then(|x| x.get(b)) {
                    Some(brain_mcp::Json::Num(v)) => *v as u64,
                    _ => 0,
                };
                if let Some(brain_mcp::Json::Arr(ds)) = j.get("check").and_then(|c| c.get("diags")) {
                    for d in ds {
                        let s = |k: &str| d.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                        let num = |k: &str| match d.get(k) { Some(brain_mcp::Json::Num(v)) => *v as u64, _ => 0 };
                        println!("{}:{}:{} {} {}\n  fix: {}", s("file"), num("line"), num("col"), s("code"), s("msg"), s("fix"));
                    }
                }
                if let Some(report) = j.get("staticArtifact") {
                    if let Some(error) = report.get("error").and_then(brain_mcp::Json::as_str) { println!("static artifact: {error}"); }
                    if let Some(brain_mcp::Json::Arr(issues)) = report.get("issues") {
                        for issue in issues {
                            let s = |key| issue.get(key).and_then(brain_mcp::Json::as_str).unwrap_or("");
                            println!("static artifact {} {}: {}\n  fix: {}", s("file"), s("reference"), s("message"), s("fix"));
                        }
                    }
                }
                let test_err = j.get("test").and_then(|t| t.get("error")).and_then(brain_mcp::Json::as_str);
                if let Some(brain_mcp::Json::Arr(ds)) = j.get("advice") {
                    for d in ds {
                        let s = |k: &str| d.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                        println!("advice  {} {} {}\n  fix: {}", s("file"), s("code"), s("msg"), s("fix"));
                    }
                }
                let seo_line = match j.get("seo") {
                    Some(s) if s.get("skipped").is_some() => s.get("skipped").and_then(brain_mcp::Json::as_str).unwrap_or("").to_string(),
                    Some(s) if s.get("error").is_some() => format!("did not run: {}", s.get("error").and_then(brain_mcp::Json::as_str).unwrap_or("")),
                    Some(s) => {
                        let scores: Vec<u64> = match s.get("pages") {
                            Some(brain_mcp::Json::Arr(ps)) => ps.iter().filter_map(|p| match p.get("score") { Some(brain_mcp::Json::Num(v)) => Some(*v as u64), _ => None }).collect(),
                            _ => vec![],
                        };
                        let min = match s.get("minScore") { Some(brain_mcp::Json::Num(v)) => *v as u64, _ => 80 };
                        let ok = matches!(s.get("ok"), Some(brain_mcp::Json::Bool(true)));
                        format!("{} page(s) scored {}–{} (minimum {min}){}", scores.len(), scores.iter().min().unwrap_or(&0), scores.iter().max().unwrap_or(&0), if ok { "" } else { " · failing: run `brain seo audit`" })
                    }
                    None => String::new(),
                };
                // runtime errors captured while the tests ran (SPEC: listed by brain doctor; they do not fail it alone)
                let captured: Vec<String> = match j.get("test").and_then(|t| t.get("errors")) {
                    Some(brain_mcp::Json::Arr(es)) => es
                        .iter()
                        .map(|e| {
                            let s = |k: &str| e.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                            let n = match e.get("n") { Some(brain_mcp::Json::Num(v)) => *v as u64, _ => 1 };
                            format!("  {} {}{}{}", s("type"), s("msg"), if s("line").is_empty() { String::new() } else { format!(" ({})", s("line")) }, if n > 1 { format!(" ×{n}") } else { String::new() })
                        })
                        .collect(),
                    _ => vec![],
                };
                let leaks_line = match j.get("heap").and_then(|h| h.get("leaks")) {
                    Some(brain_mcp::Json::Arr(ls)) if !ls.is_empty() => format!(
                        "{} {}:\n{}",
                        ls.len(),
                        if j.get("failed").is_some_and(|f| matches!(f, brain_mcp::Json::Arr(g) if g.iter().any(|x| x.as_str() == Some("leaks")))) { "suspected or found" } else { "suspected (a warning; \"doctor\": { \"failOnSuspectedLeaks\": true } in brain.json makes it fail)" },
                        ls.iter().map(|l| { let s = |k: &str| l.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string(); format!("  {} {} {} ({})\n  fix: {}", s("code"), s("name"), s("msg"), s("test"), s("fix")) }).collect::<Vec<_>>().join("\n")
                    ),
                    Some(_) => "none after the tests unmounted (GC forced)".into(),
                    None => j.get("heap").and_then(|h| h.get("skipped")).and_then(brain_mcp::Json::as_str).unwrap_or("did not run").to_string(),
                };
                let build_line = match j.get("build") {
                    Some(b) if b.get("error").is_some() => format!("fails (as `brain build` would):\n{}", b.get("error").and_then(brain_mcp::Json::as_str).unwrap_or("").lines().map(|l| format!("  {l}")).collect::<Vec<_>>().join("\n")),
                    Some(b) if b.get("skipped").is_some() => format!("skipped: {}", b.get("skipped").and_then(brain_mcp::Json::as_str).unwrap_or("")),
                    Some(b) => format!("ok · build {}", b.get("signature").and_then(brain_mcp::Json::as_str).unwrap_or("")),
                    None => String::new(),
                };
                let skipped = j.get("test").and_then(|t| t.get("skipped")).and_then(brain_mcp::Json::as_str);
                let errors_line = if test_err.is_some() || skipped.is_some() { "not measured: the tests did not run".to_string() } else if captured.is_empty() { "none captured while the tests ran".to_string() } else { format!("{} captured while the tests ran:\n{}", captured.len(), captured.join("\n")) };
                println!(
                    "\ncheck   {} file(s) · {} error(s) · {} warning(s)\ntests   {}\nerrors  {errors_line}\nbuild   {build_line}\nseo     {seo_line}\nleaks   {leaks_line}\n{}",
                    n("check", "files"),
                    n("check", "errors"),
                    n("check", "warnings"),
                    match (test_err, skipped) {
                        (Some(e), _) => format!("did not run: {e}"),
                        (None, Some(why)) => format!("skipped: {why}"),
                        (None, None) => {
                            let failures = match j.get("test").and_then(|t| t.get("failures")) {
                                Some(brain_mcp::Json::Arr(list)) => list.iter().map(|f| {
                                    let s = |k: &str| f.get(k).and_then(brain_mcp::Json::as_str).unwrap_or("").to_string();
                                    format!("\n  ✗ {} › {}: {}", s("file"), s("name"), s("error"))
                                }).collect::<String>(),
                                _ => String::new(),
                            };
                            format!("{} ok · {} failed · {} accessibility issues{failures}", n("test", "passed"), n("test", "failed"), n("test", "a11y"))
                        }
                    },
                    match (ok, j.get("failed")) {
                        (true, _) if matches!(j.get("partial"), Some(brain_mcp::Json::Bool(true))) => "✓ no errors in the gates that ran · partial (--no-browser): run `brain doctor` before shipping".to_string(),
                        (true, _) => "✓ no errors".to_string(),
                        (false, Some(brain_mcp::Json::Arr(g))) => format!("✗ failed: {}. Fix them and run `brain doctor` again", g.iter().filter_map(brain_mcp::Json::as_str).collect::<Vec<_>>().join(", ")),
                        (false, _) => "✗ failed. Fix it and run `brain doctor` again".to_string(),
                    }
                );
            }
            // Exit 3 (not the project's fault): the only failed gate is the tests and their browser never answered.
            let environment = matches!(j.get("failed"), Some(brain_mcp::Json::Arr(g)) if g.len() == 1 && g[0].as_str() == Some("tests"))
                && matches!(j.get("test").and_then(|t| t.get("environment")), Some(brain_mcp::Json::Bool(true)));
            if ok { ExitCode::SUCCESS } else if environment { ExitCode::from(3) } else { ExitCode::FAILURE }
        }
    }
}

/// `--base`: a path that starts and ends with `/` (`/`, `/app/`, `/docs/v2/`).
pub(crate) fn check_base(b: &str) -> Result<String, String> {
    if b.starts_with('/') && b.ends_with('/') && !b.contains("//") && !b.contains(['?', '#', ' ']) {
        Ok(b.to_string())
    } else {
        Err(format!("invalid base `{b}`; fix: a path that starts and ends with `/`, like `/app/`"))
    }
}

/// Live dev server info (INTERNALS §9.1): `<app>/.brain/dev.json` = `{port, pid}`.
pub(crate) fn dev_json_path(root: &Path) -> PathBuf {
    root.join(".brain/dev.json")
}

fn cmd_dev(args: &[String]) -> Result<(), String> {
    let root = app_root()?;
    let declared = port_claim::declared(args, &root, &env::name(args, "development"))?;
    let port = declared.unwrap_or(5180);
    let host = flag(args, "--host").unwrap_or_else(|| "127.0.0.1".into());
    if let Some(port) = declared {
        port_claim::claim(&root, &host, port)?;
    }
    let inspect_flag = flag(args, "--inspect-port");
    if let Some(inspect) = inspect_flag.as_deref().filter(|_| declared.is_some()).and_then(|p| p.parse().ok()) {
        if let Err(error) = port_claim::claim(&root, &host, inspect) {
            eprintln!("brain run: the debugger port is unavailable ({error})");
        }
    }
    // --mock[=seed] (#266): fake api() data; the seed defaults to the app's name, so a reload shows the same data
    let mock = args.iter().find_map(|a| {
        if a == "--mock" {
            Some(root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "brain".into()))
        } else {
            a.strip_prefix("--mock=").map(str::to_string)
        }
    });
    // base (#148): `--base /app/` or brain.json "base"; dev serves under it exactly like production
    let base = match flag(args, "--base") {
        Some(b) => check_base(&b)?,
        None => brain_pack::read_base(&root),
    };
    let opts = brain_serve::Options { root: root.clone(), host: host.clone(), port, head_prepend: head_prepend(), runtime: runtime_files(), env: Some(env::loader(&root, &env::name(args, "development"))), base, diagnose: Some(dev_diagnose(&root)), problems: Some(dev_problems(&root)), upstream: None, mock };
    let mode = term::detect(args, term::stderr_tty(), &term::env_var);
    let identity = brand::Session::start(args, "Wiring your frontend for the next idea.");
    let boot = std::time::Instant::now();
    let view = (mode == term::Mode::Rich).then(|| Arc::new(term::DevView::new(term::utf8(&term::env_var))));
    // --profile (#86.4): one JSON line per edit on stdout, `{"profile":"edit","path","ms","js","css"}` (ms = file
    // event → compiled), plus `{"profile":"boot","ms"}`; an unchanged save emits nothing (no work was done)
    let profile = args.iter().any(|a| a == "--profile");
    // impact report per save (§43.1): an `impact {…}` line in plain mode (the rich view keeps its own panel)
    let tracker = impact::Tracker::new(&root, view.is_none() && !args.iter().any(|a| a == "--quiet"));
    let v = view.clone();
    let on_event: Option<brain_serve::EventFn> = Some(Arc::new(move |ev: &str| {
            tracker.event(ev);
            if profile && ev.starts_with("{\"type\":\"update\"") {
                println!("{{\"profile\":\"edit\",{}", &ev["{\"type\":\"update\",".len()..]);
            }
            if let Some(v) = &v {
                v.event(ev)
            }
        }) as brain_serve::EventFn);
    brain_serve::set_quiet(view.is_some());
    if !args.iter().any(|arg| arg == "--no-trace") {
        brain_serve::trace::enable(&root);
    }
    let environment = env::name(args, "development");
    let site = env::value(&root, &environment, "PUBLIC_SITE_URL");
    let native_enabled = backend::socket_settings(&root, site.as_deref(), None)?.enabled();
    let dev = start_project_dev(opts, compile_fn(root.clone(), true), true, on_event, &environment)?;
    if declared.is_some_and(|port| port != 0 && dev.addr.port() != port) {
        return Err(format!("port {port} was taken while `brain run` was starting; fix: run it again"));
    }
    if profile {
        println!("{{\"profile\":\"boot\",\"ms\":{:.1}}}", boot.elapsed().as_secs_f64() * 1000.0);
    }
    let addr = dev.addr;
    // Lives as long as this command; dropped (and stopped) when `brain run` returns.
    let _backend = if args.iter().any(|a| a == "--backend") { Some(backend::start_for_dev(&root, &environment, addr.port())?) } else { None };
    let url = if let Some(origin) = _backend.as_ref().and_then(|b| b.page_origin.as_deref()) {
        format!("{origin}{}", dev.url().trim_start_matches(&format!("http://{addr}")))
    } else if native_enabled { browser_url(&root, &environment, &dev) } else {
        format!("http://{host}:{}{}", addr.port(), dev.url().trim_start_matches(&format!("http://{addr}")))
    };
    // the debugger (§9.1, #269) on :P+1, same origin for its data: it proxies /@brain/metrics and /@brain/problems here
    let inspector = if args.iter().any(|a| a == "--no-inspect") {
        None
    } else {
        let port = match flag(args, "--inspect-port") {
            Some(p) => p.parse().map_err(|_| format!("invalid --inspect-port `{p}`; fix: a number 1-65535"))?,
            None => addr.port().saturating_add(1),
        };
        match start_devtools(&root, &host, port, &format!("http://127.0.0.1:{}{}", addr.port(), dev.url().trim_start_matches(&format!("http://{addr}")))) {
            Ok(d) => Some(d),
            Err(e) => {
                eprintln!("brain run: the debugger did not start ({e}); the app is unaffected");
                None
            }
        }
    };
    let inspect_port = inspector.as_ref().map(|d| d.addr.port());
    let info = format!(
        "{{\"port\":{},\"pid\":{},\"url\":{}{}}}",
        addr.port(),
        std::process::id(),
        brain_serve::json_str(&url),
        inspect_port.map(|p| format!(",\"inspectPort\":{p},\"inspectUrl\":{}", brain_serve::json_str(&format!("http://{host}:{p}")))).unwrap_or_default()
    );
    let _ = std::fs::create_dir_all(root.join(".brain"));
    let _ = std::fs::write(dev_json_path(&root), &info);
    identity.finish("Dev server ready. Save a change and keep building.");
    if want_json(args) {
        println!("{info}");
    } else if let Some(v) = &view {
        let mut views = Vec::new();
        brain_files(&root.join("views"), &mut views);
        let name = root.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        v.boot(&name, &url, lan_url(&host, addr.port()).as_deref(), views.len(), boot.elapsed());
    } else {
        eprintln!("brain run → {url}  (root {})", root.display());
        // Plain output only: a raw line would corrupt the interactive board; `brain doctor` covers that case.
        backend::warn_queues_in_background(&root, &env::name(args, "development"));
    }
    if let (Some(p), None) = (inspect_port, &view) {
        eprintln!("debugger → http://{host}:{p}");
    }
    let _keep = inspector;
    dev.join()
}

/// Every diagnostic of one file, as `brain check --json` objects: what the dev overlay shows (#267).
pub(crate) fn dev_diagnose(root: &Path) -> brain_serve::DiagnoseFn {
    let root = root.to_path_buf();
    Arc::new(move |p: &Path| {
        let Ok(src) = std::fs::read_to_string(p) else { return Vec::new() };
        let rel = p.strip_prefix(&root).unwrap_or(p);
        compiler::check(&src, rel, p).0.iter().map(|d| d.to_json()).collect()
    })
}

/// `GET /@brain/problems` (#269): `brain check --json` of the whole app, each diagnostic with its `family` (`B05xx`)
/// and the `component` of its file, for the debugger's Problems view.
pub(crate) fn dev_problems(root: &Path) -> brain_serve::ProblemsFn {
    let root = root.to_path_buf();
    Arc::new(move || {
        let diags = run_check_base(Some(root.clone())).map(|(_, d, _)| d).unwrap_or_default();
        let items: Vec<String> = diags
            .iter()
            .map(|d| {
                let j = d.to_json();
                let family = format!("{}xx", d.code.get(..3).unwrap_or(d.code));
                let comp = if d.file.ends_with(".brain") { brain_parse::component_name(Path::new(&d.file)) } else { String::new() };
                match j.rfind('}') {
                    Some(i) => format!("{},\"family\":{},\"component\":{}}}", &j[..i], brain_serve::json_str(&family), brain_serve::json_str(&comp)),
                    None => j,
                }
            })
            .collect();
        format!("[{}]", items.join(","))
    })
}

/// The debugger app (devtools/, embedded) written to `<app>/.brain/devtools/` and served on `port` by its own dev server,
/// which proxies the inspector data of `upstream` (the app's dev server).
fn start_devtools(root: &Path, host: &str, port: u16, upstream: &str) -> Result<brain_serve::Dev, String> {
    let dir = root.join(".brain/devtools");
    for (name, src) in DEVTOOLS {
        let f = dir.join(name);
        if std::fs::read_to_string(&f).ok().as_deref() != Some(*src) {
            std::fs::create_dir_all(f.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&f, src).map_err(|e| e.to_string())?;
        }
    }
    let opts = brain_serve::Options {
        root: dir.clone(),
        host: host.to_string(),
        port,
        head_prepend: head_prepend(),
        runtime: runtime_files(),
        env: None,
        base: "/".into(),
        diagnose: None,
        problems: None,
        upstream: Some(upstream.to_string()),
        mock: None,
    };
    brain_serve::start_dev(opts, compile_fn(dir, true), true, None).map_err(|e| e.to_string())
}

/// The LAN URL when the server listens on every interface (the address a phone on the same network uses).
fn lan_url(host: &str, port: u16) -> Option<String> {
    if host != "0.0.0.0" && host != "::" {
        return None;
    }
    // connect() on UDP sends nothing: it only picks the outgoing interface
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(format!("http://{}:{port}", s.local_addr().ok()?.ip()))
}

fn history_command(args:&[String])->Result<(),String> {
    let op=args.get(1).map(String::as_str).unwrap_or("status");
    let raw=flag(&args[1..],"--request").unwrap_or_else(||"{}".into());
    if raw.len()>65536 {return Err("history request exceeds 64 KiB".into());}
    let request=serde_json::from_str(&raw).map_err(|_|"history --request must be a JSON object")?;
    let root=app_root()?;
    let value=if matches!(op,"task-create"|"task-update"|"evidence"|"lesson"|"incident") {history::edit(&root,op,&request)?} else {history::query(&root,op,&request)?};
    println!("{value}");Ok(())
}
fn integration_command(args:&[String])->Result<(),String> {
    let op=args.get(1).map(String::as_str).unwrap_or("list");
    let value=if op=="list" {integrations::catalog()} else if op=="add" || op=="update" {
        let id=args.get(2).ok_or("usage: brain integration add|update <provider> [--version exact-version] [--json]; preview only")?;
        let mut request=serde_json::json!({});
        if let Some(version)=flag(args,"--version") {request["version"]=serde_json::json!(version);}
        integrations::preview(&app_root()?,id,&request)?
    } else {return Err("usage: brain integration list|add|update <provider>; preview only".into());};
    println!("{value}");Ok(())
}

fn project_metadata(args: &[String]) -> Result<(), String> {
    let positional_values=positional(&args[1..], &["--request"]);
    let values:Vec<&str> = positional_values.iter().map(String::as_str).collect();
    let request=serde_json::from_str(&flag(args,"--request").unwrap_or_else(||"{}".into())).map_err(|_|"design request must be JSON")?;
    if values.iter().any(|s|s.starts_with('-')) {return Err("usage: brain design [init|check|gallery|component] [--json] | brain manifest [refresh|file] [--json]".into());}
    if args[0] == "manifest" && values.as_slice() == ["practices"] { println!("{}",practices::query(&request)?); return Ok(()); }
    let root=app_root()?;
    let result=match (args[0].as_str(),values.as_slice()) {
        ("design",[]) | ("design",["query"])=>design::query(&root,None)?,
        ("design",["query",target])=>design::query(&root,Some(target))?,
        ("design",["init"])=>design::preview_init(&root,&request)?,
        ("design",["check"])=>design::check(&root)?,
        ("design",["gallery"])=>design::gallery(&root)?,
        ("design",["blueprint"])=>design::blueprint(&root)?,
        ("design",["seed"])=>design::preview_seed(&root,&request)?,
        ("design",["configure"])=>design::preview_configure(&root,&request)?,
        ("design",[target])=>design::query(&root,Some(target))?,
        ("manifest",[]) | ("manifest",["query"])=>manifests::query(&root,None)?,
        ("manifest",["query",target])=>manifests::query(&root,Some(target))?,
        ("manifest",["refresh"])=>manifests::refresh(&root)?,
        ("manifest",[target])=>manifests::query(&root,Some(target))?,
        _=>return Err("usage: brain design [init|check|gallery|component] | brain manifest [refresh|file]".into()),
    };
    println!("{result}");
    if result["validation"]["valid"]==false {return Err("design validation failed; inspect the structured issues and preserve the original baseline".into());}
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn build_lock_is_exclusive_released_on_drop_and_taken_from_a_dead_owner() {
        let root = std::env::temp_dir().join(format!("brain-build-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let first = super::BuildLock::acquire(&root).unwrap();
        let other = root.clone();
        let waiter = std::thread::spawn(move || {
            let t = std::time::Instant::now();
            let _second = super::BuildLock::acquire(&other).unwrap();
            t.elapsed()
        });
        std::thread::sleep(std::time::Duration::from_millis(700));
        drop(first);
        assert!(waiter.join().unwrap() >= std::time::Duration::from_millis(600), "the second build waited for the first");
        assert!(!root.join(".brain/build.lock").exists(), "the lock is removed when the build ends");
        #[cfg(unix)]
        {
            let mut gone = std::process::Command::new("true").spawn().unwrap();
            let dead = gone.id();
            gone.wait().unwrap();
            std::fs::write(root.join(".brain/build.lock"), format!("{dead}\n")).unwrap();
            let t = std::time::Instant::now();
            let _taken = super::BuildLock::acquire(&root).unwrap();
            assert!(t.elapsed() < std::time::Duration::from_secs(2), "a lock left by a crashed build is taken over at once");
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    use super::*;

    #[test]
    fn doctor_output_is_private_unique_and_removed_on_drop() {
        let first = DoctorOutput::create().unwrap();
        let path = first.0.clone();
        let second = DoctorOutput::create().unwrap();
        assert_ne!(path, second.0);
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o700);
        }
        std::fs::write(path.join("index.html"), "private output").unwrap();
        drop(first);
        assert!(!path.exists());
        assert!(second.0.is_dir());
    }

    #[test]
    fn unchanged_blocks_revalidate_dependencies_before_hmr_reuse() {
        let root = std::env::temp_dir().join(format!("brain-cfn-deps-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("comp")).unwrap();
        std::fs::write(root.join("tokens.cssbrain"), ":root{--space-2:8px}").unwrap();
        let cf = compile_fn(root.clone(), true);
        let src = "<p>Hello</p><style>p{gap:var(--space-2)}</style>";
        let path = root.join("comp/x.brain");
        assert!(cf(src, &path).is_ok());
        std::fs::write(root.join("tokens.cssbrain"), ":root{--space-3:12px}").unwrap();
        assert!(cf(src, &path).is_err(), "unchanged component blocks must not hide a changed token contract");
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Regression: the style-only branch re-locked the `last` map while the `if let` guard was alive (deadlock that
    /// silently froze HMR after the first style edit). Runs on a thread with a timeout so a deadlock fails fast.
    #[test]
    fn style_only_edits_do_not_deadlock() {
        let root = std::env::temp_dir().join(format!("brain-cfn-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("comp")).unwrap();
        std::fs::write(root.join("tokens.cssbrain"), ":root{--accent:#0062c4;--space-2:8px;--space-3:12px}").unwrap();
        let f = root.join("comp/x.brain");
        let (tx, rx) = std::sync::mpsc::channel();
        let r2 = root.clone();
        std::thread::spawn(move || {
            let cf = compile_fn(r2, true);
            let a = "<p>x</p>\n<style>p{gap:var(--space-2)}</style>";
            let b = "<p>x</p>\n<style>p{gap:var(--space-3)}</style>";
            let first = cf(a, &f).ok().unwrap();
            let second = cf(b, &f).ok().unwrap();
            let third = cf(b, &f).ok().unwrap();
            tx.send((first.js == second.js, first.css != second.css, second.css == third.css)).unwrap();
        });
        let (same_js, css_changed, noop_same) = rx.recv_timeout(std::time::Duration::from_secs(10)).expect("compile_fn deadlocked");
        assert!(same_js && css_changed && noop_same);
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod scope_collision_tests {
    use super::*;
    #[test]
    fn scope_width_rechecks_every_extension_and_fails_closed_at_limit() {
        let keys=vec!["one".into(),"two".into()];
        assert_eq!(scope_width(&keys,|name,width|if width<7 {"collision".into()} else {name.into()}).unwrap(),7);
        assert!(scope_width(&keys,|_,_|"collision".into()).is_err());
    }
    #[test]
    fn embedded_kit_and_same_named_app_components_have_separate_identities() {
        let source=RUNTIME.iter().find(|(name,_)|*name=="ui/button.brain").unwrap().1;
        let kit=brain_codegen::component_scope_key("ui/button.brain",source);
        let app=brain_codegen::component_scope_key("ui/button.brain","<meta props=\"text:str\"><span>{text}</span>");
        assert_ne!(kit,app);
        assert_eq!(app,"ui/button.brain");
    }
}

#[cfg(test)]
mod native_startup_tests;
