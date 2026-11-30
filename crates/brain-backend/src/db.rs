//! Postgres only. Identifiers are contract-validated; request values are always bound.
use crate::Resource;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Connection, PgConnection, PgPool, Row, postgres::PgPoolOptions};
use std::time::Duration;
use uuid::Uuid;

pub(crate) const MIGRATION_LOCK: i64 = 728196410;
const MIGRATIONS: &[(&str, &str)] = &[
    ("backend", include_str!("../migrations/0001_backend.sql")),
    ("jobs", include_str!("../migrations/0002_jobs.sql")),
    (
        "foundation",
        include_str!("../migrations/0003_foundation.sql"),
    ),
    ("links", include_str!("../migrations/0004_links.sql")),
    (
        "auth_flows",
        include_str!("../migrations/0005_auth_flows.sql"),
    ),
    ("webhooks", include_str!("../migrations/0006_webhooks.sql")),
    (
        "search_empty_fields",
        include_str!("../migrations/0007_search_empty_fields.sql"),
    ),
    ("analytics", include_str!("../migrations/0008_analytics.sql")),
    ("domain_queues", include_str!("../migrations/0009_domain_queues.sql")),
    ("api_keys", include_str!("../migrations/0010_api_keys.sql")),
    ("data_queries", include_str!("../migrations/0011_data_queries.sql")),
    ("data_queries_slugs", include_str!("../migrations/0012_data_queries_slugs.sql")),
    ("endpoints_platform", include_str!("../migrations/0013_endpoints_platform.sql")),
    ("cluster_rate_windows", include_str!("../migrations/0014_cluster_rate_windows.sql")),
    ("search_language", include_str!("../migrations/0015_search_language.sql")),
    ("search_text_bound", include_str!("../migrations/0016_search_text_bound.sql")),
    ("auth_hardening", include_str!("../migrations/0017_auth_hardening.sql")),
    ("queue_workers", include_str!("../migrations/0018_queue_workers.sql")),
    ("system_keys", include_str!("../migrations/0019_system_keys.sql")),
    ("file_deletions", include_str!("../migrations/0020_file_deletions.sql")),
    ("organizations", include_str!("../migrations/0021_organizations.sql")),
    ("audit_log", include_str!("../migrations/0022_audit_log.sql")),
    ("credits", include_str!("../migrations/0023_credits.sql")),
    ("session_controls", include_str!("../migrations/0024_session_controls.sql")),
    ("per_owner", include_str!("../migrations/0025_per_owner.sql")),
    ("identity_providers", include_str!("../migrations/0026_identity_providers.sql")),
    ("provider_profile", include_str!("../migrations/0027_provider_profile.sql")),
    ("apple_native_audience", include_str!("../migrations/0028_apple_native_audience.sql")),
    ("computed_backfills", include_str!("../migrations/0029_computed_backfills.sql")),
    ("native_vitals", include_str!("../migrations/0030_native_vitals.sql")),
];
fn checksum(sql: &str) -> String {
    Sha256::digest(sql.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
/// Close an owned pool within the shutdown deadline. Checked-out connections must not hold process exit forever.
pub async fn close_until(pool: &PgPool, deadline: tokio::time::Instant) -> bool {
    tokio::time::timeout_at(deadline, pool.close()).await.is_ok()
}
/// `brain:<app>:<role>` (role `http`, `worker:<queue>`, `migrate`, `cli`) so `pg_stat_activity` and audits attribute load.
/// Kept to Postgres' 63-byte NAMEDATALEN with only `[A-Za-z0-9_.:-]`; anything else becomes `-`.
pub fn application_name(app: &str, role: &str) -> String {
    let clean = |s: &str| -> String {
        s.chars()
            .map(|c| if c.is_ascii_alphanumeric() || "_.:-".contains(c) { c } else { '-' })
            .collect()
    };
    let app = if app.trim().is_empty() { "app".to_string() } else { clean(app.trim()) };
    let mut name = format!("brain:{app}:{}", clean(role));
    name.truncate(63);
    name
}
/// What a pool serves. Each workload gets its own pool (bulkhead) and its own timeouts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Workload {
    /// CLI commands, migrations and tests: today's defaults.
    Default,
    /// HTTP requests: short lock waits and, on Postgres 17+, a whole-transaction cap below the 10 s request deadline.
    Http,
    /// Job and webhook workers: no whole-transaction cap, so long handlers are not cut.
    Worker,
}
/// Connects with the default workload and 8 connections.
pub async fn connect(url: &str) -> Result<PgPool, String> {
    connect_named(url, Workload::Default, 8, &application_name("app", "http")).await
}
/// `connect` with an explicit `application_name` (see `application_name`).
pub async fn connect_as(url: &str, application: &str) -> Result<PgPool, String> {
    connect_named(url, Workload::Default, 8, application).await
}
/// Connects a pool for one workload. Timeouts travel as startup options instead of a session `SET` after connect,
/// so they survive a transaction-mode pooler (a server-side `SET` would leak to or be lost by other clients).
pub async fn connect_for(url: &str, workload: Workload, size: u32) -> Result<PgPool, String> {
    let role = match workload {
        Workload::Default => "cli",
        Workload::Http => "http",
        Workload::Worker => "worker",
    };
    connect_named(url, workload, size, &application_name("app", role)).await
}
/// `connect_for` with an explicit `application_name`.
pub async fn connect_named(url: &str, workload: Workload, size: u32, application: &str) -> Result<PgPool, String> {
    let base = crate::boot::connect_options(url).map_err(|_| "B0762: DATABASE_URL is not a valid Postgres URL (its value is not logged); fix: use postgres://user:password@host:5432/database".to_string())?.application_name(application);
    let failed = |error: sqlx::Error| crate::boot::connect_failure(&base, &error);
    // transaction_timeout exists from Postgres 17; an unknown startup option would refuse the connection.
    let version = if workload == Workload::Default {
        0
    } else {
        let mut probe = PgConnection::connect_with(&base).await.map_err(failed)?;
        let version: i32 = sqlx::query_scalar("SELECT current_setting('server_version_num')::int")
            .fetch_one(&mut probe)
            .await
            .map_err(failed)?;
        let _ = probe.close().await;
        version
    };
    let lock = if workload == Workload::Http { "1s" } else { "2s" };
    let mut options = vec![
        // Keep pg_catalog implicit: it resolves first, while unqualified CREATE targets public.
        ("search_path", "public"),
        ("statement_timeout", "5s"),
        ("lock_timeout", lock),
        ("idle_in_transaction_session_timeout", "10s"),
    ];
    if version >= 170000 {
        options.push(("transaction_timeout", if workload == Workload::Http { "9s" } else { "0" }));
    }
    PgPoolOptions::new()
        .max_connections(size.clamp(1, 64))
        .acquire_timeout(Duration::from_secs(5))
        .connect_with(base.clone().options(options))
        .await
        .map_err(failed)
}
/// Refuses to start when `total` connections (all pools of all processes) exceed
/// `max_connections - superuser_reserved_connections - reserved_connections - 5`.
pub async fn check_connection_budget(pool: &PgPool, total: u32) -> Result<(), String> {
    let (max, reserved): (i32, i32) = sqlx::query_as(
        "SELECT current_setting('max_connections')::int, current_setting('superuser_reserved_connections')::int + coalesce(current_setting('reserved_connections', true)::int, 0)",
    )
    .fetch_one(pool)
    .await
    .map_err(safe)?;
    let budget = (max - reserved - 5).max(0);
    if i64::from(total) > i64::from(budget) {
        return Err(format!(
            "BDB_POOL_BUDGET (B0763): pools need {total} connections but max_connections={max} leaves {budget} after reserved slots and 5 of headroom; fix: lower BRAIN_DB_HTTP_POOL/BRAIN_DB_WORKER_POOL or the process count, or raise max_connections"
        ));
    }
    Ok(())
}
fn drift(object: &str) -> String {
    format!(
        "BDB_SCHEMA_DRIFT: {object}; review schema and run the explicit backend migration; no rows were removed"
    )
}
async fn exists(conn: &mut sqlx::PgConnection, name: &str) -> Result<bool, String> {
    sqlx::query_scalar::<_, Option<String>>("SELECT to_regclass($1)::text")
        .bind(format!("public.{name}"))
        .fetch_one(conn)
        .await
        .map(|x| x.is_some())
        .map_err(safe)
}
// Baseline adoption verifies column types/nullability, keys and referential actions before recording history.
async fn columns(
    conn: &mut sqlx::PgConnection,
    table: &str,
    expected: &[(&str, &str, bool)],
    exact: bool,
) -> Result<(), String> {
    let rows = sqlx::query("SELECT a.attname,format_type(a.atttypid,a.atttypmod) AS kind,a.attnotnull FROM pg_attribute a WHERE a.attrelid=to_regclass($1) AND a.attnum>0 AND NOT a.attisdropped").bind(format!("public.{table}")).fetch_all(&mut *conn).await.map_err(safe)?;
    if exact && rows.len() != expected.len() {
        return Err(drift(table));
    }
    for (name, kind, nonnull) in expected {
        if !rows.iter().any(|r| {
            r.get::<String, _>("attname") == *name
                && r.get::<String, _>("kind") == *kind
                && r.get::<bool, _>("attnotnull") == *nonnull
        }) {
            return Err(drift(table));
        }
    }
    Ok(())
}
async fn constraint(
    conn: &mut sqlx::PgConnection,
    table: &str,
    kind: &str,
    columns: &str,
    reference: Option<&str>,
    delete_action: Option<&str>,
) -> Result<(), String> {
    let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_constraint c WHERE c.conrelid=to_regclass($1) AND c.contype::text=$2 AND (SELECT string_agg(a.attname,',' ORDER BY k.n) FROM unnest(c.conkey) WITH ORDINALITY k(num,n) JOIN pg_attribute a ON a.attrelid=c.conrelid AND a.attnum=k.num)=$3 AND ($4::text IS NULL OR c.confrelid=to_regclass($4)) AND ($5::text IS NULL OR c.confdeltype::text=$5) AND c.convalidated)").bind(format!("public.{table}")).bind(kind).bind(columns).bind(reference.map(|s|format!("public.{s}"))).bind(delete_action).fetch_one(conn).await.map_err(safe)?;
    if valid { Ok(()) } else { Err(drift(table)) }
}
async fn baseline(
    conn: &mut sqlx::PgConnection,
    version: usize,
    exact: bool,
) -> Result<(), String> {
    let specs: Vec<(&str, Vec<(&str, &str, bool)>)> = if version == 1 {
        vec![
            (
                "_brain_users",
                vec![
                    ("id", "uuid", true),
                    ("email", "text", true),
                    ("password_hash", "text", true),
                    ("role", "text", true),
                    ("verified", "boolean", true),
                    ("created_at", "timestamp with time zone", true),
                ],
            ),
            (
                "_brain_sessions",
                vec![
                    ("token_hash", "text", true),
                    ("user_id", "uuid", true),
                    ("expires_at", "timestamp with time zone", true),
                ],
            ),
            (
                "_brain_auth_tokens",
                vec![
                    ("token_hash", "text", true),
                    ("user_id", "uuid", true),
                    ("purpose", "text", true),
                    ("expires_at", "timestamp with time zone", true),
                ],
            ),
            (
                "_brain_auth_events",
                vec![
                    ("id", "bigint", true),
                    ("user_id", "uuid", false),
                    ("event", "text", true),
                    ("created_at", "timestamp with time zone", true),
                ],
            ),
            (
                "_brain_uploads",
                vec![
                    ("id", "uuid", true),
                    ("user_id", "uuid", true),
                    ("media_type", "text", true),
                    ("bytes", "bigint", true),
                    ("created_at", "timestamp with time zone", true),
                ],
            ),
            (
                "_brain_resource_schemas",
                vec![("name", "text", true), ("fields", "jsonb", true)],
            ),
            (
                "_brain_login_limits",
                vec![
                    ("key", "text", true),
                    ("attempts", "integer", true),
                    ("expires_at", "timestamp with time zone", true),
                ],
            ),
        ]
    } else {
        vec![(
            "_brain_jobs",
            vec![
                ("id", "uuid", true),
                ("queue", "text", true),
                ("payload", "jsonb", true),
                ("state", "text", true),
                ("attempts", "integer", true),
                ("max_attempts", "integer", true),
                ("available_at", "timestamp with time zone", true),
                ("lease_until", "timestamp with time zone", false),
                ("lease_token", "uuid", false),
                ("idempotency_key", "text", false),
                ("last_error", "text", false),
                ("created_at", "timestamp with time zone", true),
                ("finished_at", "timestamp with time zone", false),
            ],
        )]
    };
    for (table, cols) in specs {
        if !exists(conn, table).await? {
            if exact {
                continue;
            } else {
                return Err(drift(table));
            }
        }
        columns(conn, table, &cols, exact).await?;
        let pk = match table {
            "_brain_sessions" | "_brain_auth_tokens" => "token_hash",
            "_brain_resource_schemas" => "name",
            "_brain_login_limits" => "key",
            _ => "id",
        };
        constraint(conn, table, "p", pk, None, None).await?;
        if table == "_brain_users" {
            constraint(conn, table, "u", "email", None, None).await?;
            let verified_default:Option<String>=sqlx::query_scalar("SELECT pg_get_expr(d.adbin,d.adrelid) FROM pg_attrdef d JOIN pg_attribute a ON a.attrelid=d.adrelid AND a.attnum=d.adnum WHERE d.adrelid='public._brain_users'::regclass AND a.attname='verified'").fetch_optional(&mut *conn).await.map_err(safe)?;
            if verified_default.as_deref() != Some("false") {
                return Err(drift("_brain_users.verified default"));
            }
            let role_check:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid='public._brain_users'::regclass AND contype='c' AND convalidated AND replace(pg_get_constraintdef(oid),' ','')='CHECK((role=ANY(ARRAY[''admin''::text,''company''::text,''candidate''::text])))')").fetch_one(&mut *conn).await.map_err(safe)?;
            let upgraded: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM public._brain_migrations WHERE version=5)",
            )
            .fetch_one(&mut *conn)
            .await
            .map_err(safe)?;
            if upgraded {
                // A replacement role constraint is accepted only after the entire immutable ledger is verified.
                if !ledger(&mut *conn).await?.contains(&5) || role_check {
                    return Err(drift("registered role migration"));
                }
                columns(
                    &mut *conn,
                    "_brain_auth_roles",
                    &[("role", "text", true)],
                    true,
                )
                .await?;
                constraint(&mut *conn, "_brain_auth_roles", "p", "role", None, None).await?;
                constraint(
                    &mut *conn,
                    "_brain_users",
                    "f",
                    "role",
                    Some("_brain_auth_roles"),
                    Some("r"),
                )
                .await?;
                // Rows seeded by the immutable migration 0005 in every database, whatever roles the app declares; this is
                // drift detection only and grants nothing. An app's roles come from RolesConfig.
                let builtins:i64=sqlx::query_scalar("SELECT count(*) FROM public._brain_auth_roles WHERE role IN('admin','company','candidate','user')").fetch_one(&mut *conn).await.map_err(safe)?;
                if builtins != 4 {
                    return Err(drift("registered built-in roles"));
                }
                columns(
                    &mut *conn,
                    "_brain_auth_tokens",
                    &[
                        ("email_bound", "text", false),
                        ("auth_version", "bigint", false),
                        ("consumed_at", "timestamp with time zone", false),
                        ("activated_at", "timestamp with time zone", false),
                        ("created_at", "timestamp with time zone", true),
                    ],
                    false,
                )
                .await?;
            } else if !role_check {
                return Err(drift("_brain_users.role constraint"));
            }
        }
        if matches!(
            table,
            "_brain_sessions" | "_brain_auth_tokens" | "_brain_uploads" | "_brain_auth_events"
        ) {
            constraint(
                conn,
                table,
                "f",
                "user_id",
                Some("_brain_users"),
                Some(if table == "_brain_auth_events" {
                    "n"
                } else {
                    "c"
                }),
            )
            .await?;
        }
        if table == "_brain_jobs" {
            constraint(conn, table, "u", "queue,idempotency_key", None, None).await?;
        }
    }
    Ok(())
}
async fn resource_shape(conn: &mut sqlx::PgConnection, r: &Resource) -> Result<(), String> {
    let table = table(r);
    columns(
        conn,
        &table,
        &[
            ("id", "uuid", true),
            ("owner", "uuid", true),
            ("data", "jsonb", true),
            ("created_at", "timestamp with time zone", true),
            ("updated_at", "timestamp with time zone", true),
            ("search_text", "text", true),
            ("search_vector", "tsvector", true),
        ],
        false,
    )
    .await?;
    constraint(conn, &table, "p", "id", None, None).await?;
    constraint(conn, &table, "f", "owner", Some("_brain_users"), Some("a")).await?;
    let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass($1) AND tgname='_brain_search' AND tgenabled='O' AND tgfoid='public._brain_search_update()'::regprocedure AND tgargs=$2)").bind(format!("public.{table}")).bind(crate::search_config::trigger_args_bytes(r)).fetch_one(&mut *conn).await.map_err(safe)?;
    if !valid {
        return Err(drift(&format!("{table} search trigger")));
    }
    for (name, _) in r.sql_checks() {
        if !check_exists(conn, &table, &name).await? {
            return Err(drift(&format!("{table} check constraint {name}")));
        }
    }
    for (name, _) in r.unique_sets() {
        if !unique_index_exists(conn, &table, &name).await? {
            return Err(drift(&format!("{table} unique index {name}")));
        }
    }
    if let Some(args) = per_owner_args(r) {
        let present: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_trigger WHERE tgrelid=to_regclass($1) AND tgname='_brain_per_owner' AND tgenabled='O' AND tgargs=$2)")
            .bind(format!("public.{table}"))
            .bind(trigger_arg_bytes(&args))
            .fetch_one(conn)
            .await
            .map_err(safe)?;
        if !present {
            return Err(drift(&format!("{table} one-record-per-owner trigger")));
        }
    }
    Ok(())
}
async fn check_exists(conn: &mut sqlx::PgConnection, table: &str, name: &str) -> Result<bool, String> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_constraint WHERE conrelid=to_regclass($1) AND conname=$2 AND contype='c' AND convalidated)")
        .bind(format!("public.{table}"))
        .bind(name)
        .fetch_one(conn)
        .await
        .map_err(safe)
}
async fn unique_index_exists(conn: &mut sqlx::PgConnection, table: &str, name: &str) -> Result<bool, String> {
    sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_index i JOIN pg_class c ON c.oid=i.indexrelid WHERE i.indrelid=to_regclass($1) AND c.relname=$2 AND i.indisunique AND i.indisvalid AND i.indpred IS NULL)")
        .bind(format!("public.{table}"))
        .bind(name)
        .fetch_one(conn)
        .await
        .map_err(safe)
}
/// Exact-type CHECK constraints and unique indexes. Legacy-only contracts produce none, so tables migrated
/// by earlier releases are untouched. Existing rows that violate a new constraint abort the whole migration.
async fn install_constraints(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    r: &Resource,
) -> Result<(), String> {
    let table = table(r);
    for (name, expr) in r.sql_checks() {
        if check_exists(tx, &table, &name).await? {
            continue;
        }
        // Audited SQL: identifiers are validated; literals come from restricted canonical alphabets.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "ALTER TABLE {table} ADD CONSTRAINT {name} CHECK ({expr})"
        )))
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            safe(error);
            format!("{}: existing rows violate a declared type or check constraint; review the data before migrating; nothing was changed", r.name)
        })?;
    }
    for (name, fields) in r.unique_sets() {
        if unique_index_exists(tx, &table, &name).await? {
            continue;
        }
        let columns = fields
            .iter()
            .map(|f| if f == crate::contract::OWNER_KEY { "owner".to_string() } else { format!("(data->>'{f}')") })
            .collect::<Vec<_>>()
            .join(",");
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
            "CREATE UNIQUE INDEX {name} ON {table} ({columns})"
        )))
        .execute(&mut **tx)
        .await
        .map_err(|error| {
            safe(error);
            format!("{}: existing rows contain duplicates for a declared unique constraint; review the data before migrating; nothing was changed", r.name)
        })?;
    }
    install_per_owner(tx, r).await
}
fn per_owner_args(r: &Resource) -> Option<Vec<String>> {
    let per_owner = r.constraints.per_owner.as_ref()?;
    let tenant = crate::organizations::tenant(r).unwrap_or("").to_string();
    Some([r.per_owner_name(), tenant].into_iter().chain(per_owner.except.iter().cloned()).collect())
}
fn trigger_arg_bytes(args: &[String]) -> Vec<u8> {
    args.iter().flat_map(|a| a.bytes().chain(std::iter::once(0))).collect()
}
/// Arguments are a hash, a validated field and validated role names. Rows already over the limit refuse the migration.
async fn install_per_owner(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, r: &Resource) -> Result<(), String> {
    let table = table(r);
    let Some(args) = per_owner_args(r) else {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP TRIGGER IF EXISTS _brain_per_owner ON {table}"))).execute(&mut **tx).await.map_err(safe)?;
        return Ok(());
    };
    let group = if args[1].is_empty() { "t.owner".to_string() } else { format!("t.owner,t.data->>'{}'", args[1]) };
    let over: bool = sqlx::query_scalar(sqlx::AssertSqlSafe(format!(
        "SELECT EXISTS(SELECT 1 FROM {table} t JOIN _brain_users u ON u.id=t.owner WHERE NOT u.role::text=ANY($1) GROUP BY {group} HAVING count(*)>1)"
    )))
    .bind(&args[2..])
    .fetch_one(&mut **tx)
    .await
    .map_err(safe)?;
    if over {
        return Err(format!("{}: an owner already has more than one record; review the data before migrating; nothing was changed", r.name));
    }
    let quoted = args.iter().map(|a| format!("'{a}'")).collect::<Vec<_>>().join(",");
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP TRIGGER IF EXISTS _brain_per_owner ON {table}; CREATE TRIGGER _brain_per_owner BEFORE INSERT OR UPDATE ON {table} FOR EACH ROW EXECUTE FUNCTION public._brain_per_owner({quoted});"))).execute(&mut **tx).await.map_err(safe)?;
    Ok(())
}
/// Removes generated checks and unique indexes the approved contract no longer declares: a type that now allows more
/// would otherwise still be refused by the old check. Only `_brain_ck_*` and `_brain_ux_*` objects of this table.
async fn drop_retired_constraints(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, r: &Resource) -> Result<(), String> {
    let table = table(r);
    let checks: Vec<String> = r.sql_checks().into_iter().map(|(name, _)| name).collect();
    let uniques: Vec<String> = r.unique_sets().into_iter().map(|(name, _)| name).collect();
    let stored: Vec<String> = sqlx::query_scalar("SELECT conname::text FROM pg_constraint WHERE conrelid=to_regclass($1) AND contype='c' AND conname LIKE '\\_brain\\_ck\\_%'")
        .bind(format!("public.{table}")).fetch_all(&mut **tx).await.map_err(safe)?;
    for name in stored.iter().filter(|name| !checks.contains(name)) {
        // Audited SQL: both identifiers were read from the catalog or validated.
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("ALTER TABLE {table} DROP CONSTRAINT {name}"))).execute(&mut **tx).await.map_err(safe)?;
    }
    let stored: Vec<String> = sqlx::query_scalar("SELECT indexname::text FROM pg_indexes WHERE schemaname='public' AND tablename=$1 AND indexname LIKE '\\_brain\\_ux\\_%'")
        .bind(&table).fetch_all(&mut **tx).await.map_err(safe)?;
    for name in stored.iter().filter(|name| !uniques.contains(name)) {
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP INDEX public.{name}"))).execute(&mut **tx).await.map_err(safe)?;
    }
    crate::relations::retire(tx, r).await
}
/// Field names covered by the declared constraint or unique index named in a database error.
pub fn constraint_fields(r: &Resource, error: &sqlx::Error) -> Option<(&'static str, Vec<String>)> {
    let db = error.as_database_error()?;
    let name = db.constraint()?;
    match db.code()?.as_ref() {
        "23505" if name == r.per_owner_name() => Some(("unique", vec!["owner".to_string()])),
        "23505" => r
            .unique_sets()
            .into_iter()
            .find(|(n, _)| n == name)
            .map(|(_, fields)| {
                let reported = fields.into_iter().filter(|f| Some(f.as_str()) != crate::organizations::tenant(r));
                ("unique", reported.map(|f| if f == crate::contract::OWNER_KEY { "owner".to_string() } else { f }).collect())
            }),
        "23514" => r
            .sql_checks()
            .into_iter()
            .any(|(n, _)| n == name)
            .then(|| ("check", Vec::new())),
        _ => None,
    }
}
async fn foundation(conn: &mut sqlx::PgConnection) -> Result<(), String> {
    for (table, cols) in [
        (
            "_brain_users",
            vec![
                ("auth_version", "bigint", true),
                ("disabled_at", "timestamp with time zone", false),
                ("updated_at", "timestamp with time zone", true),
            ],
        ),
        (
            "_brain_sessions",
            vec![
                ("session_id", "uuid", true),
                ("created_at", "timestamp with time zone", true),
                ("last_used_at", "timestamp with time zone", true),
                ("revoked_at", "timestamp with time zone", false),
            ],
        ),
        (
            "_brain_identities",
            vec![
                ("provider", "text", true),
                ("subject", "text", true),
                ("user_id", "uuid", true),
                ("issuer", "text", true),
                ("verified_email", "text", false),
                ("disabled_at", "timestamp with time zone", false),
            ],
        ),
        (
            "_brain_refresh_families",
            vec![
                ("id", "uuid", true),
                ("session_id", "uuid", false),
                ("user_id", "uuid", true),
                ("auth_version", "bigint", true),
                ("expires_at", "timestamp with time zone", true),
                ("revoked_at", "timestamp with time zone", false),
            ],
        ),
        (
            "_brain_refresh_tokens",
            vec![
                ("token_hash", "text", true),
                ("family_id", "uuid", true),
                ("parent_hash", "text", false),
                ("replacement_hash", "text", false),
                ("expires_at", "timestamp with time zone", true),
                ("used_at", "timestamp with time zone", false),
                ("grace_uses", "integer", true),
            ],
        ),
        (
            "_brain_auth_challenges",
            vec![
                ("token_hash", "text", true),
                ("purpose", "text", true),
                ("session_id", "uuid", false),
                ("expires_at", "timestamp with time zone", true),
                ("consumed_at", "timestamp with time zone", false),
            ],
        ),
        (
            "_brain_media_renditions",
            vec![
                ("upload_id", "uuid", true),
                ("version", "integer", true),
                ("preset", "text", true),
                ("provider", "text", true),
                ("object_key", "text", true),
                ("generation", "text", true),
                ("bytes", "bigint", true),
                ("sha256", "text", true),
            ],
        ),
        (
            "_brain_media_deletions",
            vec![
                ("id", "bigint", true),
                ("upload_id", "uuid", true),
                ("provider", "text", true),
                ("object_key", "text", true),
                ("generation", "text", true),
                ("attempts", "integer", true),
                ("completed_at", "timestamp with time zone", false),
            ],
        ),
        (
            "_brain_resource_schemas",
            vec![("search_fields", "jsonb", true)],
        ),
    ] {
        columns(conn, table, &cols, false).await?;
    }
    constraint(
        conn,
        "_brain_identities",
        "p",
        "provider,subject",
        None,
        None,
    )
    .await?;
    constraint(conn, "_brain_refresh_tokens", "p", "token_hash", None, None).await?;
    constraint(
        conn,
        "_brain_refresh_tokens",
        "u",
        "parent_hash",
        None,
        None,
    )
    .await?;
    constraint(
        conn,
        "_brain_refresh_tokens",
        "f",
        "family_id",
        Some("_brain_refresh_families"),
        Some("c"),
    )
    .await?;
    constraint(
        conn,
        "_brain_refresh_families",
        "f",
        "session_id",
        Some("_brain_sessions"),
        Some("n"),
    )
    .await?;
    let extensions:i64=sqlx::query_scalar("SELECT count(*) FROM pg_extension e JOIN pg_namespace n ON n.oid=e.extnamespace WHERE e.extname IN ('pg_trgm','unaccent') AND n.nspname='public'").fetch_one(&mut *conn).await.map_err(safe)?;
    if extensions != 2 {
        return Err(drift("required pg_trgm/unaccent extensions in public"));
    }
    let triggers:i64=sqlx::query_scalar("SELECT count(*) FROM pg_trigger WHERE NOT tgisinternal AND tgenabled='O' AND ((tgrelid='public._brain_uploads'::regclass AND tgname='_brain_upload_delete' AND tgfoid='public._brain_upload_tombstone()'::regprocedure) OR (tgrelid='public._brain_media_renditions'::regclass AND tgname='_brain_rendition_delete' AND tgfoid='public._brain_rendition_tombstone()'::regprocedure))").fetch_one(conn).await.map_err(safe)?;
    if triggers != 2 {
        return Err(drift("media deletion outbox triggers"));
    }
    Ok(())
}
async fn ledger(conn: &mut sqlx::PgConnection) -> Result<Vec<i32>, String> {
    if !exists(conn, "_brain_migrations").await? {
        return Err(drift("_brain_migrations"));
    }
    columns(
        conn,
        "_brain_migrations",
        &[
            ("version", "integer", true),
            ("name", "text", true),
            ("checksum", "text", true),
            ("applied_at", "timestamp with time zone", true),
        ],
        true,
    )
    .await?;
    constraint(conn, "_brain_migrations", "p", "version", None, None).await?;
    let rows =
        sqlx::query("SELECT version,name,checksum FROM public._brain_migrations ORDER BY version")
            .fetch_all(conn)
            .await
            .map_err(safe)?;
    let mut installed = Vec::new();
    for (i, row) in rows.iter().enumerate() {
        let version: i32 = row.get("version");
        if version as usize > MIGRATIONS.len() {
            let newest: i32 = rows.iter().map(|r| r.get::<i32, _>("version")).max().unwrap_or(version);
            return Err(format!(
                "BDB_SCHEMA_DRIFT: the database is at migration {newest} and this brain knows up to {}; migrations do not run backwards, no rows were removed; fix: deploy the version that applied them, or restore the backup taken before `brain backend migrate`",
                MIGRATIONS.len()
            ));
        }
        if version != (i + 1) as i32 {
            return Err(drift("migration version"));
        }
        let (name, sql) = MIGRATIONS[i];
        if row.get::<String, _>("name") != name || row.get::<String, _>("checksum") != checksum(sql)
        {
            return Err(drift("migration checksum"));
        }
        installed.push(version);
    }
    Ok(installed)
}
/// Read-only framework migration boundary. An additive SQL change is not proof that an older binary can start.
pub async fn migration_plan(pool: &PgPool) -> Result<Value, String> {
    let mut connection = pool.acquire().await.map_err(safe)?;
    let installed = if exists(&mut connection, "_brain_migrations").await? {
        ledger(&mut connection).await?.len()
    } else { 0 };
    Ok(json!({
        "schemaVersion":1,"phase":"before-apply","installed":installed,"target":MIGRATIONS.len(),
        "pending":MIGRATIONS.iter().enumerate().skip(installed).map(|(index,(name,_))|json!({"version":index+1,"name":name})).collect::<Vec<_>>(),
        "rollbackAfterApply":{"minimumKnownMigration":MIGRATIONS.len(),"schemaDowngradeSupported":false,
            "advice":"Keep a tested binary that knows this migration level and a verified backup. Additive fields do not make an older binary rollback-compatible; never retry an incompatible binary in a restart loop."}
    }))
}
/// Explicit transactional migrations; history, schema drift and resource contracts fail closed.
pub async fn migrate(pool: &PgPool, resources: &[Resource]) -> Result<(), String> {
    migrate_approving(pool, resources, &[]).await
}
/// Stored fields the schema no longer declares, as `(resource, field, rows)`. Nothing is changed here: each one leaves its
/// row the next time that row is written, so `brain backend migrate` reports them while the data still exists.
pub async fn undeclared_fields(pool: &PgPool, resources: &[Resource]) -> Result<Vec<(String, String, i64)>, String> {
    let mut found = Vec::new();
    for r in resources {
        let declared: Vec<String> = r.fields.keys().cloned().collect();
        let sql = format!("SELECT k, count(*) FROM {} t, jsonb_object_keys(t.data) k WHERE k <> ALL($1) GROUP BY k ORDER BY k", table(r));
        let rows: Vec<(String, i64)> = sqlx::query_as(sqlx::AssertSqlSafe(sql)).bind(&declared).fetch_all(pool).await.map_err(|e| format!("{}: {e}", r.name))?;
        found.extend(rows.into_iter().map(|(field, count)| (r.name.clone(), field, count)));
    }
    Ok(found)
}
/// `migrate`, recording the new contract of the named resources (see `contract_review`). Everything stays one
/// transaction: a stored row that violates the new contract rolls all of it back.
pub async fn migrate_approving(pool: &PgPool, resources: &[Resource], approved: &[String]) -> Result<(), String> {
    migrate_reviewed(pool, resources, approved, false).await.map(|_| ())
}
/// `migrate_approving` for `approve-contract --only`: a changed resource outside `approved` is left exactly as it is
/// (recorded contract, constraints, indexes and triggers) instead of refusing the whole run. Returns those names.
pub async fn migrate_approving_only(pool: &PgPool, resources: &[Resource], approved: &[String]) -> Result<Vec<String>, String> {
    migrate_reviewed(pool, resources, approved, true).await
}
async fn migrate_reviewed(pool: &PgPool, resources: &[Resource], approved: &[String], leave_pending: bool) -> Result<Vec<String>, String> {
    if resources.len() > 128 {
        return Err("backend migration supports at most 128 resources per invocation".into());
    }
    for r in resources {
        r.validate()?;
    }
    crate::relations::validate_graph(resources)?;
    let mut tx = pool.begin().await.map_err(safe)?;
    sqlx::raw_sql("SET LOCAL statement_timeout='60s'; SET LOCAL lock_timeout='5s'; SET LOCAL idle_in_transaction_session_timeout='60s';").execute(&mut *tx).await.map_err(safe)?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(MIGRATION_LOCK)
        .execute(&mut *tx)
        .await
        .map_err(safe)?;
    // Postgres checks CREATE on the schema before IF NOT EXISTS: an app role that owns its tables but lacks CREATE on
    // public (the default since Postgres 15) failed every deploy with 42501. Create only what is missing.
    if !exists(&mut tx, "public._brain_migrations").await? {
        sqlx::raw_sql("CREATE TABLE IF NOT EXISTS public._brain_migrations(version integer PRIMARY KEY,name text NOT NULL,checksum text NOT NULL,applied_at timestamptz NOT NULL DEFAULT now())").execute(&mut *tx).await.map_err(safe)?;
    }
    let installed = ledger(&mut tx).await?;
    if !installed.is_empty() && installed.len() < MIGRATIONS.len() {
        crate::log_line!("{}", json!({"schemaVersion":1,"event":"migration-rollback-boundary","code":"MIGRATION_ROLLBACK_BOUNDARY",
            "installedMigration":installed.len(),"targetMigration":MIGRATIONS.len(),"valuesCaptured":false,
            "warning":"A binary that does not know the target migration will refuse to start after this transaction commits, including additive migrations",
            "fix":"Keep a tested binary that knows the target migration and a verified backup before applying; inspect frameworkMigration in brain backend approve-contract output"}));
    }
    for (index, (name, sql)) in MIGRATIONS.iter().enumerate() {
        if index < installed.len() {
            continue;
        }
        if index < 2 {
            baseline(&mut tx, index + 1, true).await?;
        }
        sqlx::raw_sql(*sql)
            .execute(&mut *tx)
            .await
            .map_err(|_| drift(name))?;
        if index < 2 {
            baseline(&mut tx, index + 1, false).await?;
        }
        sqlx::query("INSERT INTO public._brain_migrations(version,name,checksum) VALUES($1,$2,$3)")
            .bind((index + 1) as i32)
            .bind(name)
            .bind(checksum(sql))
            .execute(&mut *tx)
            .await
            .map_err(safe)?;
    }
    let mut pending = Vec::new();
    for r in resources {
        let fields = r.recorded_fields();
        let old =
            sqlx::query("SELECT fields,search_fields FROM _brain_resource_schemas WHERE name=$1")
                .bind(&r.name)
                .fetch_optional(&mut *tx)
                .await
                .map_err(safe)?;
        if old.as_ref().is_some_and(|row| {
            row.get::<Value, _>("fields") != fields
                || row.get::<Value, _>("search_fields") != json!(r.search)
        }) {
            if !approved.contains(&r.name) {
                if leave_pending {
                    pending.push(r.name.clone());
                    continue;
                }
                return Err(format!(
                    "BDB_SCHEMA_DRIFT (B0787): resource {} contract changed; even optional additions require explicit approval; no rows were removed; fix: review it with `brain backend approve-contract`, then use `--apply` for the reviewed change",
                    r.name
                ));
            }
            let recorded: Value = old.as_ref().map(|row| row.get("fields")).unwrap_or(Value::Null);
            sqlx::query("UPDATE _brain_resource_schemas SET fields=$2,search_fields=$3 WHERE name=$1").bind(&r.name).bind(&fields).bind(json!(r.search)).execute(&mut *tx).await.map_err(safe)?;
            drop_retired_constraints(&mut tx, r).await?;
            backfill_added_defaults(&mut tx, r, &recorded).await?;
        } else if old.is_some() {
            // A previous release may already have recorded the removal without retiring its generated mirrors.
            // Only unchanged, approved contracts reach here; pending contract changes above are left untouched.
            crate::relations::retire(&mut tx, r).await?;
        }
        let table = table(r);
        // The legacy generated `search` column is preserved for existing data but removed from indexing/use.
        // Audited SQL: table/field identifiers pass Resource::validate; all request values remain bound.
        // CREATE TABLE only when missing: the schema privilege check runs before IF NOT EXISTS (see `_brain_migrations`)
        let create = if exists(&mut tx, &format!("public.{table}")).await? { String::new() } else {
            format!("CREATE TABLE IF NOT EXISTS {table}(id uuid PRIMARY KEY,owner uuid NOT NULL REFERENCES _brain_users(id),data jsonb NOT NULL,created_at timestamptz NOT NULL DEFAULT now(),updated_at timestamptz NOT NULL DEFAULT now());")
        };
        let ddl = format!(
            "{create} ALTER TABLE {table} ADD COLUMN IF NOT EXISTS search_text text NOT NULL DEFAULT ''; ALTER TABLE {table} ADD COLUMN IF NOT EXISTS search_vector tsvector NOT NULL DEFAULT ''::tsvector; DROP INDEX IF EXISTS {table}_search; CREATE INDEX IF NOT EXISTS {table}_fts ON {table} USING gin(search_vector); CREATE INDEX IF NOT EXISTS {table}_trgm ON {table} USING gin(search_text public.gin_trgm_ops); CREATE INDEX IF NOT EXISTS {table}_chronological ON {table}(created_at DESC,id DESC); CREATE INDEX IF NOT EXISTS {table}_owner_chronological ON {table}(owner,created_at DESC,id DESC);"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(ddl))
            .execute(&mut *tx)
            .await
            .map_err(safe)?;
        // Arguments are validated identifiers, allowlisted languages and A-D weights (search_config).
        let args = crate::search_config::trigger_args(r)
            .iter()
            .map(|a| format!("'{a}'"))
            .collect::<Vec<_>>()
            .join(",");
        let previous: Option<Vec<u8>> = sqlx::query_scalar("SELECT tgargs FROM pg_trigger WHERE tgrelid=to_regclass($1) AND tgname='_brain_search'").bind(format!("public.{table}")).fetch_optional(&mut *tx).await.map_err(safe)?;
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP TRIGGER IF EXISTS _brain_search ON {table}; CREATE TRIGGER _brain_search BEFORE INSERT OR UPDATE OF data ON {table} FOR EACH ROW EXECUTE FUNCTION public._brain_search_update({args});"))).execute(&mut *tx).await.map_err(safe)?;
        // A changed language or weight rebuilds every stored search document; rows written before typo text was
        // bounded (0016) rebuild once. updated_at is not touched, and the rebuild may outlast the migration deadline.
        let rebuild = if previous.is_some_and(|p| p != crate::search_config::trigger_args_bytes(r)) {
            String::new()
        } else {
            format!(" WHERE length(search_text)>{}", 257 * r.search.len())
        };
        sqlx::raw_sql(sqlx::AssertSqlSafe(format!("SET LOCAL statement_timeout=0; UPDATE {table} SET data=data{rebuild}; SET LOCAL statement_timeout='60s';"))).execute(&mut *tx).await.map_err(safe)?;
        sqlx::query("INSERT INTO _brain_resource_schemas(name,fields,search_fields) VALUES($1,$2,$3) ON CONFLICT DO NOTHING").bind(&r.name).bind(fields).bind(json!(r.search)).execute(&mut *tx).await.map_err(safe)?;
        install_constraints(&mut tx, r).await?;
        resource_shape(&mut tx, r).await?;
    }
    // Second pass: every table exists, so references (including self references and cycles) can be keyed.
    for r in resources.iter().filter(|r| !pending.contains(&r.name)) {
        crate::relations::install(&mut tx, r).await?;
        crate::organizations::install(&mut tx, r, resources).await?;
        crate::audit::install(&mut tx, r).await?;
        crate::query::install_indexes(&mut tx, r).await?;
        crate::slugs::install(&mut tx, r).await?;
        crate::relations::verify(&mut tx, r).await?;
        crate::organizations::verify(&mut tx, r, resources).await?;
        crate::audit::verify(&mut tx, r).await?;
    }
    foundation(&mut tx).await?;
    tx.commit().await.map_err(safe)?;
    Ok(pending)
}
/// A field the approved contract adds with a default takes that default in every stored row that lacks it, in the
/// migration transaction and before the new checks are installed, so a required field never leaves a row without it.
async fn backfill_added_defaults(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, r: &Resource, recorded: &Value) -> Result<(), String> {
    let table = table(r);
    for (name, field) in &r.fields {
        if recorded.get(name).is_some() {
            continue;
        }
        let Some(value) = field.ty().zip(field.default.as_ref()).and_then(|(ty, default)| ty.normalize(default, field.required)) else {
            continue;
        };
        sqlx::raw_sql("SET LOCAL statement_timeout=0").execute(&mut **tx).await.map_err(safe)?;
        // Audited SQL: the table name comes from a validated identifier; the field name and its default are bound.
        let update = format!("UPDATE {table} SET data=data||jsonb_build_object($1::text,$2::jsonb) WHERE data->($1::text) IS NULL OR data->($1::text)='null'::jsonb");
        sqlx::query(sqlx::AssertSqlSafe(update)).bind(name).bind(&value).execute(&mut **tx).await.map_err(safe)?;
        sqlx::raw_sql("SET LOCAL statement_timeout='60s'").execute(&mut **tx).await.map_err(safe)?;
    }
    Ok(())
}
/// Whether a relation exists, without the schema CREATE privilege that `CREATE … IF NOT EXISTS` demands first.
async fn exists(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, name: &str) -> Result<bool, String> {
    sqlx::query_scalar::<_, bool>("SELECT to_regclass($1) IS NOT NULL").bind(name).fetch_one(&mut **tx).await.map_err(safe)
}

fn table(r: &Resource) -> String {
    // Resource is validated at service startup; keep this assertion next to every dynamic SQL identifier.
    assert!(crate::contract::identifier(&r.name));
    format!("_brain_res_{}", r.name)
}
/// The SQLSTATE of a database error: a finite five-character identifier, safe to log and compare.
pub(crate) fn sqlstate(error: &sqlx::Error) -> Option<String> {
    error
        .as_database_error()
        .and_then(|e| e.code())
        .filter(|code| {
            code.len() == 5
                && code
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
        })
        .map(|code| code.into_owned())
}
/// Finite driver classifications shared by direct and contextual diagnostics. Never inspect error text.
fn driver_failure(error: &sqlx::Error) -> (&'static str, &'static str) {
    match error {
        sqlx::Error::Database(_) => ("database", "Inspect the SQLSTATE and the database server diagnostics"),
        sqlx::Error::PoolTimedOut => ("pool timeout", "Inspect pool occupancy, long transactions and connection establishment failures"),
        sqlx::Error::PoolClosed => ("pool closed", "Inspect shutdown ordering and use of a closed database pool"),
        sqlx::Error::Io(_) => ("connection", "Inspect database availability, connection limits and the network path"),
        sqlx::Error::Tls(_) => ("tls", "Verify the database TLS mode, certificate trust and certificate validity"),
        sqlx::Error::Protocol(_) => ("protocol", "Inspect database protocol compatibility and connection health"),
        sqlx::Error::Configuration(_) | sqlx::Error::ConfigFile(_) => ("configuration", "Validate database connection configuration without logging credentials"),
        sqlx::Error::InvalidArgument(_) => ("invalid argument", "Check the database operation arguments against the driver contract"),
        sqlx::Error::RowNotFound => ("row not found", "Check whether the operation should accept a missing row"),
        sqlx::Error::TypeNotFound { .. } => ("type not found", "Check declared database types and migration state"),
        sqlx::Error::ColumnIndexOutOfBounds { .. } => ("column index", "Check projected columns against positional row decoding"),
        sqlx::Error::ColumnNotFound(_) => ("column not found", "Check projected columns against named row decoding"),
        sqlx::Error::ColumnDecode { .. } | sqlx::Error::Decode(_) => ("decode", "Check projected database types against the expected result types"),
        sqlx::Error::Encode(_) => ("encode", "Check bound argument types against the database operation"),
        sqlx::Error::AnyDriverError(_) => ("driver mapping", "Check native driver type mappings"),
        sqlx::Error::WorkerCrashed => ("driver worker", "Inspect the database driver worker lifecycle and process diagnostics"),
        sqlx::Error::Migrate(_) => ("migration", "Inspect migration status and the failed migration before changing database state"),
        sqlx::Error::InvalidSavePointStatement => ("savepoint", "Check transaction nesting before opening a transaction with custom options"),
        sqlx::Error::BeginFailed => ("transaction begin", "Inspect the connection transaction state before starting more work"),
        _ => ("driver", "Inspect database driver diagnostics and operation context"),
    }
}
fn io_failure_kind(error: &std::io::Error) -> &'static str {
    use std::io::ErrorKind;
    match error.kind() {
        ErrorKind::ConnectionRefused => "connection refused",
        ErrorKind::ConnectionReset => "connection reset",
        ErrorKind::ConnectionAborted => "connection aborted",
        ErrorKind::NotConnected => "not connected",
        ErrorKind::BrokenPipe => "broken pipe",
        ErrorKind::TimedOut => "timed out",
        ErrorKind::UnexpectedEof => "unexpected eof",
        ErrorKind::NetworkUnreachable => "network unreachable",
        ErrorKind::HostUnreachable => "host unreachable",
        ErrorKind::PermissionDenied => "permission denied",
        ErrorKind::Interrupted => "interrupted",
        ErrorKind::WouldBlock => "would block",
        ErrorKind::InvalidData => "invalid data",
        _ => "other",
    }
}
fn failure_metadata(error: &sqlx::Error) -> Value {
    failure_metadata_at(error, None)
}
fn failure_metadata_at(error: &sqlx::Error, context: Option<(&'static str, &'static str)>) -> Value {
    // Never format an error, SQL text, URL or bound value.
    let code = sqlstate(error);
    let category = match code.as_deref() {
        Some("57014") => "statement deadline",
        Some("25P04") => "transaction deadline",
        Some("25P03") => "idle transaction deadline",
        Some("55P03") => "lock deadline",
        Some("23505") => "unique constraint",
        Some("23503" | "23001") => "reference constraint",
        Some("23514") => "check constraint",
        Some("42501") => "database privilege",
        Some("28000" | "28P01") => "database refused the connection",
        _ => "database operation",
    };
    let (kind, fix) = driver_failure(error);
    let mut metadata = json!({"schemaVersion":1,"event":"database-operation-failed","rid":crate::http::request_reference(),"sqlstate":code,"category":category,"kind":kind,"fix":fix,"private":true,"valuesCaptured":false});
    if let sqlx::Error::Io(error) = error {
        metadata["ioKind"] = json!(io_failure_kind(error));
    }
    if let Some((operation, phase)) = context {
        metadata["operation"] = json!(operation);
        metadata["phase"] = json!(phase);
    }
    metadata
}
pub fn safe(error: sqlx::Error) -> String {
    safe_at(error, None)
}
/// Adds fixed framework operation and phase labels, never app identifiers or error text.
pub(crate) fn safe_operation(error: sqlx::Error, operation: &'static str, phase: &'static str) -> String {
    safe_at(error, Some((operation, phase)))
}
fn safe_at(error: sqlx::Error, context: Option<(&'static str, &'static str)>) -> String {
    crate::platform::note_database_error(&error);
    let metadata = failure_metadata_at(&error, context);
    diagnostic(&metadata);
    format!(
        "Postgres {} failed; inspect sanitized server diagnostics",
        metadata["category"]
            .as_str()
            .unwrap_or("database operation")
    )
}

/// Writes `line` and its newline to stderr in a single call. The operating system keeps a pipe write atomic up to `PIPE_BUF`
/// (512 bytes on macOS, 4096 on Linux); a longer line is still one call, but only a file or a terminal keeps it whole.
pub fn write_line(line: &str) {
    use std::io::Write;
    let mut text = String::with_capacity(line.len() + 1);
    text.push_str(line);
    text.push('\n');
    let _ = std::io::stderr().lock().write_all(text.as_bytes());
}

/// SQLSTATEs that say "not now" rather than "this request is wrong": deadlines, lock and serialization conflicts,
/// exhausted connections and a server going away. The transaction rolled back, so a retry is safe.
pub(crate) fn retryable(state: &str) -> bool {
    deadline(state) || matches!(state, "55P03" | "40001" | "40P01" | "57P01" | "57P02" | "57P03" | "57P05") || state.starts_with("08") || state.starts_with("53")
}
/// The server refused a new connection for this role (`pg_hba.conf`, a role change, a rotated password): nothing the request
/// did. It lasts until an operator acts, so it answers "come back" while the log keeps the SQLSTATE; at boot it stops the
/// server instead (`boot.rs`).
pub(crate) fn refused(state: &str) -> bool {
    matches!(state, "28000" | "28P01")
}
/// A time budget ended the work: statement, transaction or idle-in-transaction. The same request will need the time again.
pub(crate) fn deadline(state: &str) -> bool {
    matches!(state, "57014" | "25P03" | "25P04")
}
/// The request itself exceeds a database limit (class 54, such as a value too long for an index): a retry cannot help.
pub(crate) fn too_large(state: &str) -> bool {
    state.starts_with("54") || state == "22001"
}
static DIAGNOSTICS: std::sync::Mutex<Option<std::path::PathBuf>> = std::sync::Mutex::new(None);
const DIAGNOSTICS_MAX_BYTES: u64 = 5 * 1024 * 1024;
/// Also keeps failure events in `file`, one JSON object per line, so a request id can be looked up later
/// (`brain backend logs <rid>`). The older half moves to `<file>.1` at 5 MB.
pub fn keep_diagnostics(file: std::path::PathBuf) {
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    *DIAGNOSTICS.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
}
/// Writes one failure event to stderr and to the kept file. A logging failure never affects the request.
pub(crate) fn diagnostic(event: &Value) {
    // Every failure inside a request names what was being done; an event that already knows keeps its own words.
    let mut named = event.clone();
    if let (Some(object), Some((operation, resource))) = (named.as_object_mut(), crate::http::request_operation()) {
        object.entry("operation").or_insert(json!(operation));
        if let Some(resource) = resource {
            object.entry("resource").or_insert(json!(resource));
        }
    }
    let event = &named;
    crate::log_line!("{event}");
    let kept = DIAGNOSTICS.lock().unwrap_or_else(|e| e.into_inner());
    let Some(file) = kept.as_ref() else { return };
    if std::fs::metadata(file).is_ok_and(|m| m.len() > DIAGNOSTICS_MAX_BYTES) {
        let _ = std::fs::rename(file, file.with_extension("jsonl.1"));
    }
    if let Ok(mut out) = std::fs::OpenOptions::new().create(true).append(true).open(file) {
        use std::io::Write;
        let _ = out.write_all(format!("{event}\n").as_bytes());
    }
}
static DEVELOPMENT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Development logs add the database message, which can quote values; production never does.
pub(crate) fn log_values(production: bool) {
    DEVELOPMENT.store(!production, std::sync::atomic::Ordering::Relaxed);
}
/// One line a developer can follow from the request id to the cause: SQLSTATE, category, the code that ran the query
/// and finite identifiers from `context`.
pub(crate) fn log_failure(error: &sqlx::Error, at: &std::panic::Location<'_>, context: Value) {
    let mut event = failure_metadata(error);
    event["location"] = json!({"file": at.file(), "line": at.line(), "column": at.column()});
    if let Value::Object(context) = context {
        event.as_object_mut().unwrap().extend(context);
    }
    if let Some(database) = error.as_database_error() {
        if let Some(constraint) = database.constraint() {
            event["constraint"] = json!(constraint);
        }
        if DEVELOPMENT.load(std::sync::atomic::Ordering::Relaxed) {
            event["message"] = json!(database.message());
            event["valuesCaptured"] = json!(true);
        }
    }
    diagnostic(&event);
}

/// Public record columns. Timestamps are rendered by Postgres in UTC as `YYYY-MM-DDTHH:MM:SS.sssZ`
/// (the JavaScript `toISOString` form), so no date library or local time zone enters the response.
#[macro_export]
#[doc(hidden)]
macro_rules! record_columns {
    () => {
        concat!("id,owner,data,", $crate::record_times!())
    };
}
#[macro_export]
#[doc(hidden)]
macro_rules! record_times {
    () => {
        "to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') AS created_at_utc,to_char(updated_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.MS\"Z\"') AS updated_at_utc"
    };
}
pub(crate) fn record(row: sqlx::postgres::PgRow) -> Value {
    json!({"id":row.get::<Uuid,_>("id"),"owner":row.get::<Uuid,_>("owner"),"data":row.get::<Value,_>("data"),"created_at":row.get::<String,_>("created_at_utc"),"updated_at":row.get::<String,_>("updated_at_utc")})
}
fn query(
    prefix: &'static str,
    r: &Resource,
    suffix: &'static str,
) -> sqlx::QueryBuilder<sqlx::Postgres> {
    let mut q = sqlx::QueryBuilder::new(prefix);
    // Only this validated identifier enters SQL text. Request data below always uses bind parameters.
    q.push(table(r)).push(suffix);
    q
}
pub async fn list(
    pool: &PgPool,
    r: &Resource,
    owner: Option<Uuid>,
    search: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<Value>, sqlx::Error> {
    crate::search::list(pool, r, owner, search, limit, offset, None).await
}
pub async fn get(pool: &PgPool, r: &Resource, id: Uuid) -> Result<Option<Value>, sqlx::Error> {
    query(concat!("SELECT ", record_columns!(), " FROM "), r, " WHERE id=$1")
        .build()
        .bind(id)
        .fetch_optional(pool)
        .await
        .map(|r| r.map(record))
}
pub(crate) async fn hook(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    r: &Resource,
    operation: &str,
    record: &Value,
) -> Result<(), sqlx::Error> {
    if let Some(queue) = r.hooks.queue(operation) {
        // Mutation rollback also removes the event; queue overload rolls back the mutation rather than losing work.
        let payload = json!({"resource":r.name,"operation":operation,"record":record});
        crate::jobs::enqueue_tx(tx, queue, payload, None, 3)
            .await
            .map_err(|_| sqlx::Error::Protocol("Resource hook could not be enqueued".into()))?;
    }
    Ok(())
}
pub async fn create(
    pool: &PgPool,
    r: &Resource,
    owner: Uuid,
    data: Value,
) -> Result<Value, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if r.policy.audit {
        crate::audit::mark(&mut tx).await?;
    }
    let row = query(
        "INSERT INTO ",
        r,
        concat!("(id,owner,data) VALUES ($1,$2,$3) RETURNING ", record_columns!()),
    )
    .build()
    .bind(Uuid::new_v4())
    .bind(owner)
    .bind(data)
    .fetch_one(&mut *tx)
    .await
    .map(record)?;
    hook(&mut tx, r, "create", &row).await?;
    tx.commit().await?;
    Ok(row)
}
pub async fn update(
    pool: &PgPool,
    r: &Resource,
    id: Uuid,
    owner: Option<Uuid>,
    data: Value,
) -> Result<Option<Value>, sqlx::Error> {
    update_checked(pool, r, id, owner, data, None).await
}
pub async fn update_checked(
    pool: &PgPool,
    r: &Resource,
    id: Uuid,
    owner: Option<Uuid>,
    data: Value,
    expected: Option<&str>,
) -> Result<Option<Value>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if r.policy.audit {
        crate::audit::mark(&mut tx).await?;
    }
    let row=query("UPDATE ",r,concat!(" SET data=$2,updated_at=now() WHERE id=$1 AND ($3::uuid IS NULL OR owner=$3) AND ($4::text IS NULL OR xmin::text=$4) RETURNING ",record_columns!())).build()
        .bind(id).bind(data).bind(owner).bind(expected).fetch_optional(&mut *tx).await?.map(record);
    if let Some(row) = &row {
        hook(&mut tx, r, "update", row).await?;
    }
    tx.commit().await?;
    Ok(row)
}
pub async fn delete(
    pool: &PgPool,
    r: &Resource,
    id: Uuid,
    owner: Option<Uuid>,
) -> Result<bool, sqlx::Error> {
    delete_checked(pool, r, id, owner, None).await
}
pub async fn delete_checked(
    pool: &PgPool,
    r: &Resource,
    id: Uuid,
    owner: Option<Uuid>,
    expected: Option<&str>,
) -> Result<bool, sqlx::Error> {
    let mut tx = pool.begin().await?;
    if r.policy.audit {
        crate::audit::mark(&mut tx).await?;
    }
    let row = query(
        "DELETE FROM ",
        r,
        concat!(" WHERE id=$1 AND ($2::uuid IS NULL OR owner=$2) AND ($3::text IS NULL OR xmin::text=$3) RETURNING ", record_columns!()),
    )
    .build()
    .bind(id)
    .bind(owner)
    .bind(expected)
    .fetch_optional(&mut *tx)
    .await?
    .map(record);
    if let Some(row) = &row {
        hook(&mut tx, r, "delete", row).await?;
    }
    tx.commit().await?;
    Ok(row.is_some())
}

/// Serving never creates or rewrites schema. A stale runtime contract fails before opening HTTP.
pub async fn verify(pool: &PgPool, resources: &[Resource]) -> Result<(), String> {
    let installed: Option<String> =
        sqlx::query_scalar("SELECT to_regclass('_brain_resource_schemas')::text")
            .fetch_one(pool)
            .await
            .map_err(safe)?;
    if installed.is_none() {
        return Err(
            "Backend schema is not installed; run brain backend migrate for this environment"
                .into(),
        );
    }
    let mut conn = pool.acquire().await.map_err(safe)?;
    if ledger(&mut conn).await?.len() != MIGRATIONS.len() {
        return Err(drift("pending foundation migrations"));
    }
    baseline(&mut conn, 1, false).await?;
    baseline(&mut conn, 2, false).await?;
    foundation(&mut conn).await?;
    columns(
        &mut conn,
        "_brain_webhook_events",
        &[
            ("id", "uuid", true),
            ("direction", "text", true),
            ("endpoint", "text", true),
            ("event_id", "uuid", true),
            ("job_id", "uuid", true),
            ("queue", "text", true),
            ("key_id", "text", true),
            ("nonce", "bytea", true),
            ("ciphertext", "bytea", true),
            ("created_at", "timestamp with time zone", true),
        ],
        true,
    )
    .await?;
    columns(
        &mut conn,
        "_brain_webhook_attempts",
        &[
            ("event_id", "uuid", true),
            ("attempt", "integer", true),
            ("status", "integer", false),
            ("code", "text", true),
            ("elapsed_ms", "integer", true),
            ("finished_at", "timestamp with time zone", true),
        ],
        true,
    )
    .await?;
    constraint(&mut conn, "_brain_webhook_events", "p", "id", None, None).await?;
    constraint(
        &mut conn,
        "_brain_webhook_events",
        "u",
        "job_id",
        None,
        None,
    )
    .await?;
    constraint(
        &mut conn,
        "_brain_webhook_events",
        "u",
        "direction,endpoint,event_id",
        None,
        None,
    )
    .await?;
    constraint(
        &mut conn,
        "_brain_webhook_events",
        "u",
        "key_id,nonce",
        None,
        None,
    )
    .await?;
    constraint(
        &mut conn,
        "_brain_webhook_events",
        "f",
        "job_id",
        Some("_brain_jobs"),
        Some("c"),
    )
    .await?;
    constraint(
        &mut conn,
        "_brain_webhook_attempts",
        "p",
        "event_id,attempt",
        None,
        None,
    )
    .await?;
    constraint(
        &mut conn,
        "_brain_webhook_attempts",
        "f",
        "event_id",
        Some("_brain_webhook_events"),
        Some("c"),
    )
    .await?;
    for r in resources {
        r.validate()?;
        resource_shape(&mut conn, r).await?;
        crate::query::verify_keys(&mut conn, r).await?;
        crate::relations::verify(&mut conn, r).await?;
        crate::organizations::verify(&mut conn, r, resources).await?;
        crate::audit::verify(&mut conn, r).await?;
        let stored =
            sqlx::query("SELECT fields,search_fields FROM _brain_resource_schemas WHERE name=$1")
                .bind(&r.name)
                .fetch_optional(pool)
                .await
                .map_err(safe)?;
        if stored.as_ref().is_none_or(|row| {
            row.get::<Value, _>("fields") != r.recorded_fields()
                || row.get::<Value, _>("search_fields") != json!(r.search)
        }) {
            return Err(format!(
                "{} (B0787): database schema differs from schema.jsbrain; fix: review it with `brain backend approve-contract`",
                r.name
            ));
        }
    }
    Ok(())
}

/// Explicit finite retention. No row contents are returned; used refresh digests survive family expiry.
pub async fn cleanup(pool: &PgPool, limit: i64) -> Result<Value, String> {
    if !(1..=1000).contains(&limit) {
        return Err("cleanup limit must be 1..1000".into());
    }
    let mut tx = pool.begin().await.map_err(safe)?;
    let mut remaining = limit;
    let mut counts = serde_json::Map::new();
    let tasks = [
        (
            "sessions",
            "_brain_sessions",
            "token_hash",
            "expires_at<now() AND NOT EXISTS(SELECT 1 FROM _brain_refresh_families f WHERE f.session_id=_brain_sessions.session_id)",
        ),
        (
            "tokens",
            "_brain_auth_tokens",
            "token_hash",
            "expires_at<now()",
        ),
        (
            "loginLimits",
            "_brain_login_limits",
            "key",
            "expires_at<now()",
        ),
        (
            "challenges",
            "_brain_auth_challenges",
            "token_hash",
            "expires_at<now()",
        ),
        (
            "refreshTokens",
            "_brain_refresh_tokens",
            "token_hash",
            "EXISTS(SELECT 1 FROM _brain_refresh_families f WHERE f.id=_brain_refresh_tokens.family_id AND f.expires_at<now())",
        ),
        (
            "refreshFamilies",
            "_brain_refresh_families",
            "id",
            "expires_at<now() AND NOT EXISTS(SELECT 1 FROM _brain_refresh_tokens t WHERE t.family_id=_brain_refresh_families.id)",
        ),
        (
            "authEvents",
            "_brain_auth_events",
            "id",
            "created_at<now()-interval '90 days'",
        ),
        (
            "mediaDeletions",
            "_brain_media_deletions",
            "id",
            "completed_at<now()-interval '90 days'",
        ),
    ];
    for (label, table, key, predicate) in tasks {
        // Audited SQL: this table/key/predicate tuple is a fixed internal allowlist, never caller text.
        let count = if remaining == 0 {
            0
        } else {
            sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM {table} WHERE {key} IN(SELECT {key} FROM {table} WHERE {predicate} ORDER BY {key} FOR UPDATE SKIP LOCKED LIMIT $1)" ))).bind(remaining).execute(&mut *tx).await.map_err(safe)?.rows_affected()
        };
        remaining -= count as i64;
        counts.insert(label.into(), json!(count));
    }
    tx.commit().await.map_err(safe)?;
    Ok(json!({"counts":counts,"deleted":limit-remaining,"limit":limit,"possiblyMore":remaining==0}))
}

#[derive(Clone, Debug)]
pub struct MediaDeletion {
    pub id: i64,
    pub upload_id: Uuid,
    pub provider: String,
    pub object_key: String,
    pub generation: String,
    pub lease: Uuid,
}
/// Claims only persisted owned object identities. The storage worker must enforce its configured root/prefix.
pub async fn claim_media_deletions(
    pool: &PgPool,
    limit: i64,
) -> Result<Vec<MediaDeletion>, String> {
    if !(1..=100).contains(&limit) {
        return Err("media deletion batch must be 1..100".into());
    }
    let token = Uuid::new_v4();
    let rows=sqlx::query("WITH next AS(SELECT id FROM _brain_media_deletions WHERE completed_at IS NULL AND attempts<10 AND (lease_until IS NULL OR lease_until<now()) ORDER BY created_at,id FOR UPDATE SKIP LOCKED LIMIT $1) UPDATE _brain_media_deletions d SET attempts=attempts+1,lease_until=now()+interval '30 seconds',lease_token=$2 FROM next WHERE d.id=next.id RETURNING d.id,d.upload_id,d.provider,d.object_key,d.generation").bind(limit).bind(token).fetch_all(pool).await.map_err(safe)?;
    Ok(rows
        .into_iter()
        .map(|r| MediaDeletion {
            id: r.get("id"),
            upload_id: r.get("upload_id"),
            provider: r.get("provider"),
            object_key: r.get("object_key"),
            generation: r.get("generation"),
            lease: token,
        })
        .collect())
}
pub async fn ack_media_deletion(pool: &PgPool, item: &MediaDeletion) -> Result<bool, String> {
    sqlx::query("UPDATE _brain_media_deletions SET completed_at=now(),lease_until=NULL,lease_token=NULL WHERE id=$1 AND lease_token=$2 AND lease_until>now() AND completed_at IS NULL").bind(item.id).bind(item.lease).execute(pool).await.map(|r|r.rows_affected()==1).map_err(safe)
}

/// Explicit finite backfill; callers repeat using nextAfter. No unbounded UPDATE is hidden in migration.
pub async fn rebuild_search(
    pool: &PgPool,
    r: &Resource,
    limit: i64,
    after: Option<Uuid>,
) -> Result<Value, String> {
    r.validate()?;
    if !(1..=1000).contains(&limit) {
        return Err("search rebuild limit must be 1..1000".into());
    }
    let mut tx = pool.begin().await.map_err(safe)?;
    resource_shape(&mut tx, r).await?;
    let stored: Value =
        sqlx::query_scalar("SELECT search_fields FROM _brain_resource_schemas WHERE name=$1")
            .bind(&r.name)
            .fetch_one(&mut *tx)
            .await
            .map_err(safe)?;
    if stored != json!(r.search) {
        return Err(drift("search rebuild contract"));
    }
    let table = table(r);
    // Audited SQL: Resource::validate and table() guard the only interpolated identifier; cursor/limit are bound.
    let rows=sqlx::query(sqlx::AssertSqlSafe(format!("WITH batch AS(SELECT id FROM {table} WHERE ($1::uuid IS NULL OR id>$1) ORDER BY id FOR UPDATE LIMIT $2) UPDATE {table} t SET data=t.data FROM batch WHERE t.id=batch.id RETURNING t.id"))).bind(after).bind(limit).fetch_all(&mut *tx).await.map_err(safe)?;
    let ids: Vec<Uuid> = rows.into_iter().map(|r| r.get("id")).collect();
    tx.commit().await.map_err(safe)?;
    Ok(
        json!({"updated":ids.len(),"limit":limit,"nextAfter":ids.iter().max(),"possiblyMore":ids.len()==limit as usize}),
    )
}

#[cfg(test)]
mod private_failure_tests {
    use super::*;

    const PRIVATE_VALUE: &str = "synthetic-private-driver-message";
    fn private_error() -> Box<dyn std::error::Error + Send + Sync> {
        std::io::Error::other(PRIVATE_VALUE).into()
    }

    #[test]
    fn non_database_failures_retain_actionable_finite_causes_without_driver_values() {
        let cases = [
            (sqlx::Error::PoolTimedOut, "pool timeout"),
            (sqlx::Error::PoolClosed, "pool closed"),
            (sqlx::Error::Tls(private_error()), "tls"),
            (sqlx::Error::Protocol(PRIVATE_VALUE.into()), "protocol"),
            (sqlx::Error::Configuration(private_error()), "configuration"),
            (sqlx::Error::InvalidArgument(PRIVATE_VALUE.into()), "invalid argument"),
            (sqlx::Error::RowNotFound, "row not found"),
            (sqlx::Error::TypeNotFound { type_name: PRIVATE_VALUE.into() }, "type not found"),
            (sqlx::Error::ColumnIndexOutOfBounds { index: 987654321, len: 123456789 }, "column index"),
            (sqlx::Error::ColumnNotFound(PRIVATE_VALUE.into()), "column not found"),
            (sqlx::Error::ColumnDecode { index: PRIVATE_VALUE.into(), source: private_error() }, "decode"),
            (sqlx::Error::Decode(private_error()), "decode"),
            (sqlx::Error::Encode(private_error()), "encode"),
            (sqlx::Error::AnyDriverError(private_error()), "driver mapping"),
            (sqlx::Error::WorkerCrashed, "driver worker"),
            (sqlx::Error::Migrate(Box::new(sqlx::migrate::MigrateError::Source(private_error()))), "migration"),
            (sqlx::Error::InvalidSavePointStatement, "savepoint"),
            (sqlx::Error::BeginFailed, "transaction begin"),
        ];
        for (error, kind) in cases {
            let metadata = failure_metadata(&error);
            assert_eq!(metadata["kind"], kind);
            assert_eq!(metadata["category"], "database operation");
            assert_eq!(metadata["sqlstate"], Value::Null);
            assert_eq!(metadata["valuesCaptured"], false);
            assert!(metadata["fix"].as_str().is_some_and(|fix| !fix.is_empty()));
            assert!(metadata.get("ioKind").is_none());
            let serialized = metadata.to_string();
            assert!(!serialized.contains(PRIVATE_VALUE));
            assert!(!serialized.contains("987654321") && !serialized.contains("123456789"));
            assert_eq!(safe(error), "Postgres database operation failed; inspect sanitized server diagnostics");
        }
    }

    #[test]
    fn operation_context_keeps_fixed_labels_without_changing_public_errors() {
        let error = sqlx::Error::Io(std::io::Error::new(std::io::ErrorKind::ConnectionReset, PRIVATE_VALUE));
        let metadata = failure_metadata_at(&error, Some(("queue.claim", "acquire")));
        assert_eq!(metadata["operation"], "queue.claim");
        assert_eq!(metadata["phase"], "acquire");
        assert_eq!(metadata["kind"], "connection");
        assert_eq!(metadata["ioKind"], "connection reset");
        assert_eq!(metadata["valuesCaptured"], false);
        assert!(!metadata.to_string().contains(PRIVATE_VALUE));
        assert!(failure_metadata(&error).get("operation").is_none());
        assert!(failure_metadata(&error).get("phase").is_none());
        assert_eq!(safe_operation(error, "queue.claim", "acquire"),
            "Postgres database operation failed; inspect sanitized server diagnostics");
    }

    #[tokio::test]
    async fn operation_context_preserves_request_pool_saturation_evidence() {
        let (message, saturated) = crate::platform::watch_pool(async {
            safe_operation(sqlx::Error::PoolTimedOut, "queue.claim", "acquire")
        }).await;
        assert!(saturated);
        assert_eq!(message, "Postgres database operation failed; inspect sanitized server diagnostics");
    }

    #[test]
    fn connection_failures_distinguish_io_kinds_without_formatting_the_source() {
        use std::io::ErrorKind;
        for (io_kind, expected) in [
            (ErrorKind::ConnectionRefused, "connection refused"),
            (ErrorKind::ConnectionReset, "connection reset"),
            (ErrorKind::ConnectionAborted, "connection aborted"),
            (ErrorKind::NotConnected, "not connected"),
            (ErrorKind::BrokenPipe, "broken pipe"),
            (ErrorKind::TimedOut, "timed out"),
            (ErrorKind::UnexpectedEof, "unexpected eof"),
            (ErrorKind::NetworkUnreachable, "network unreachable"),
            (ErrorKind::HostUnreachable, "host unreachable"),
            (ErrorKind::PermissionDenied, "permission denied"),
            (ErrorKind::Interrupted, "interrupted"),
            (ErrorKind::WouldBlock, "would block"),
            (ErrorKind::InvalidData, "invalid data"),
            (ErrorKind::Other, "other"),
        ] {
            let error = sqlx::Error::Io(std::io::Error::new(io_kind, PRIVATE_VALUE));
            let metadata = failure_metadata(&error);
            assert_eq!(metadata["kind"], "connection");
            assert_eq!(metadata["ioKind"], expected);
            assert_eq!(metadata["sqlstate"], Value::Null);
            assert!(!metadata.to_string().contains(PRIVATE_VALUE));
        }
    }

    #[derive(Debug)]
    struct PrivateDatabaseError(&'static str);
    impl std::fmt::Display for PrivateDatabaseError {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.write_str(PRIVATE_VALUE)
        }
    }
    impl std::error::Error for PrivateDatabaseError {}
    impl sqlx::error::DatabaseError for PrivateDatabaseError {
        fn message(&self) -> &str { PRIVATE_VALUE }
        fn code(&self) -> Option<std::borrow::Cow<'_, str>> { Some(self.0.into()) }
        fn as_error(&self) -> &(dyn std::error::Error + Send + Sync + 'static) { self }
        fn as_error_mut(&mut self) -> &mut (dyn std::error::Error + Send + Sync + 'static) { self }
        fn into_error(self: Box<Self>) -> Box<dyn std::error::Error + Send + Sync + 'static> { self }
        fn kind(&self) -> sqlx::error::ErrorKind { sqlx::error::ErrorKind::Other }
    }

    #[test]
    fn database_classification_remains_compatible_and_rejects_non_sqlstate_values() {
        for (code, category) in [
            ("57014", "statement deadline"),
            ("25P04", "transaction deadline"),
            ("25P03", "idle transaction deadline"),
            ("55P03", "lock deadline"),
            ("23505", "unique constraint"),
            ("23503", "reference constraint"),
            ("23001", "reference constraint"),
            ("23514", "check constraint"),
            ("42501", "database privilege"),
            ("28000", "database refused the connection"),
            ("28P01", "database refused the connection"),
            ("XX000", "database operation"),
            (PRIVATE_VALUE, "database operation"),
        ] {
            let error = sqlx::Error::Database(Box::new(PrivateDatabaseError(code)));
            let metadata = failure_metadata(&error);
            assert_eq!(metadata["category"], category);
            assert_eq!(metadata["kind"], "database");
            assert_eq!(metadata["sqlstate"], if code == PRIVATE_VALUE { Value::Null } else { json!(code) });
            assert!(!metadata.to_string().contains(PRIVATE_VALUE));
        }
    }
    #[test]
    fn driver_messages_and_values_never_enter_private_metadata_or_public_error() {
        let metadata = failure_metadata(&sqlx::Error::Protocol(
            "synthetic-private-driver-message".into(),
        ));
        assert_eq!(metadata["event"], "database-operation-failed");
        assert_eq!(metadata["valuesCaptured"], false);
        assert_eq!(metadata["sqlstate"], Value::Null);
        assert!(
            !metadata
                .to_string()
                .contains("synthetic-private-driver-message")
        );
        let public = safe(sqlx::Error::Protocol(
            "synthetic-private-driver-message".into(),
        ));
        assert_eq!(
            public,
            "Postgres database operation failed; inspect sanitized server diagnostics"
        );
    }
}

/// Internal optimistic revision: never expose xmin as a durable public resource version.
pub async fn get_version(
    pool: &PgPool,
    r: &Resource,
    id: Uuid,
) -> Result<Option<(Value, String)>, sqlx::Error> {
    query(
        concat!("SELECT ", record_columns!(), ",xmin::text AS revision FROM "),
        r,
        " WHERE id=$1",
    )
    .build()
    .bind(id)
    .fetch_optional(pool)
    .await
    .map(|row| {
        row.map(|row| {
            let revision = row.get::<String, _>("revision");
            (record(row), revision)
        })
    })
}

#[cfg(test)]
mod failure_log_tests {
    use super::*;
    #[tokio::test]
    #[ignore = "Run with the explicitly owned disposable Postgres harness"]
    async fn production_failure_events_never_quote_request_values() {
        let url = std::env::var("BRAIN_BACKEND_TEST_URL").expect("owned disposable harness URL required");
        let pool = sqlx::postgres::PgPoolOptions::new().connect(&url).await.unwrap();
        let error = sqlx::query("SELECT 'private-value'::int").execute(&pool).await.unwrap_err();
        let file = std::env::temp_dir().join(format!("brain-failure-values-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&file);
        keep_diagnostics(file.clone());
        let at = std::panic::Location::caller();
        log_values(false);
        log_failure(&error, at, json!({"resource": "shop"}));
        log_values(true);
        log_failure(&error, at, json!({"resource": "shop"}));
        let kept = std::fs::read_to_string(&file).unwrap();
        // Other tests emit diagnostics concurrently to the process-wide sink. Match this call site rather than
        // treating an unrelated driver event as either of the two events under test.
        let lines: Vec<Value> = kept.lines().map(|line| serde_json::from_str::<Value>(line).unwrap())
            .filter(|event| event["resource"] == "shop" && event["location"]["file"] == at.file()
                && event["location"]["line"] == at.line() && event["location"]["column"] == at.column())
            .collect();
        assert_eq!(lines.len(), 2, "both development and production events must be present");
        assert_eq!((lines[0]["sqlstate"].as_str(), lines[0]["resource"].as_str()), (Some("22P02"), Some("shop")));
        assert!(lines[0]["message"].as_str().unwrap().contains("private-value"), "development keeps the full cause");
        assert_eq!((lines[1]["sqlstate"].as_str(), lines[1].get("message")), (Some("22P02"), None));
        assert!(!lines[1].to_string().contains("private-value"));
        std::fs::remove_file(file).unwrap();
    }
}

/// Database time of one request, read by the request log. Only the sites wrapped with [`timed`] count.
#[derive(Default)]
pub(crate) struct DbTime {
    micros: std::sync::atomic::AtomicU64,
    wait_micros: std::sync::atomic::AtomicU64,
    measured: std::sync::atomic::AtomicBool,
}
tokio::task_local! { static DB_TIME: std::sync::Arc<DbTime>; }
impl DbTime {
    /// Request-log fields in milliseconds with microsecond precision, or nothing when no database work was measured.
    pub(crate) fn fields(&self) -> Option<(f64, f64)> {
        use std::sync::atomic::Ordering::Relaxed;
        self.measured.load(Relaxed).then(|| (self.micros.load(Relaxed) as f64 / 1000.0, self.wait_micros.load(Relaxed) as f64 / 1000.0))
    }
}
pub(crate) async fn with_db_time<F: std::future::Future>(time: std::sync::Arc<DbTime>, future: F) -> F::Output {
    DB_TIME.scope(time, future).await
}
/// Adds the wall time of `future` to the request's database time. Do not nest: the outer wrap already counts the inner.
pub(crate) async fn timed<F: std::future::Future>(future: F) -> F::Output {
    use std::sync::atomic::Ordering::Relaxed;
    let started = std::time::Instant::now();
    let out = future.await;
    let _ = DB_TIME.try_with(|time| {
        time.micros.fetch_add(started.elapsed().as_micros() as u64, Relaxed);
        time.measured.store(true, Relaxed);
    });
    out
}
/// Records the time spent waiting for a connection and opening the transaction; it is part of the time [`timed`] counts.
pub(crate) async fn acquiring<F: std::future::Future>(future: F) -> F::Output {
    use std::sync::atomic::Ordering::Relaxed;
    let started = std::time::Instant::now();
    let out = future.await;
    let _ = DB_TIME.try_with(|time| {
        time.wait_micros.fetch_add(started.elapsed().as_micros() as u64, Relaxed);
    });
    out
}

#[cfg(test)]
mod timing_tests {
    use super::*;
    #[tokio::test]
    async fn database_time_adds_up_and_is_absent_when_nothing_was_measured() {
        let time = std::sync::Arc::new(DbTime::default());
        assert!(time.fields().is_none());
        with_db_time(time.clone(), async {
            timed(async { tokio::time::sleep(std::time::Duration::from_millis(5)).await }).await;
            timed(acquiring(async { tokio::time::sleep(std::time::Duration::from_millis(5)).await })).await;
        })
        .await;
        let (db, wait) = time.fields().unwrap();
        assert!(db >= 10.0, "{db}");
        assert!((5.0..db).contains(&wait), "{wait} of {db}");
    }
    #[tokio::test]
    async fn code_outside_a_request_is_not_measured() {
        assert_eq!(timed(async { 7 }).await, 7);
    }
}
