mod api;
mod backup;
mod config;
mod db;
mod executor;
mod live;
mod metrics;
mod notify;
mod output;
mod schedule;
mod scheduler;
mod watchdog;

use db::Db;
use executor::Executor;
use scheduler::{ControlCmd, Scheduler};
use std::str::FromStr;
use std::sync::Arc;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// 初始化日志。客户端主动断开长轮询会让 desirable 记录
/// `Connection error: IncompleteMessage` 的 WARN,默认将该模块降到 ERROR;
/// `RUST_LOG` 中显式指定的 desirable::server 级别仍可覆盖。
fn init_tracing() {
    let mut directives = String::from("desirable::server=error");
    match std::env::var("RUST_LOG") {
        Ok(user) if !user.is_empty() => {
            directives.push(',');
            directives.push_str(&user);
        }
        _ => directives.push_str(",info"),
    }
    let targets = Targets::from_str(&directives).unwrap_or_else(|e| {
        eprintln!("Ignoring RUST_LOG: {e}");
        Targets::new()
            .with_default(LevelFilter::INFO)
            .with_target("desirable::server", LevelFilter::ERROR)
    });
    tracing_subscriber::registry()
        .with(targets)
        .with(tracing_subscriber::fmt::layer())
        .init();
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    init_tracing();

    let config = config::Config::load();
    let addr = format!("{}:{}", config.host, config.port);

    let db = Db::new(&config.db_path)?;

    // 执行记录保留策略:RETENTION_DAYS 天(默认 30),0 = 永久保留。
    let retention_days = config.retention_days;
    if retention_days > 0 {
        run_retention(&db, retention_days).await;
        let retention_db = db.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(24 * 3600));
            loop {
                interval.tick().await;
                run_retention(&retention_db, retention_days).await;
            }
        });
    }

    let tasks = db.list_enabled_tasks().await?;
    tracing::info!("loaded {} enabled tasks from db", tasks.len());

    // 自动备份:BACKUP_DIR 配置后启用,启动时 + 每日各一次
    let backup_state = backup::BackupState::default();
    if let Some(backup_dir) = config.backup_dir.clone() {
        let backup_db = db.clone();
        let backup_state_task = backup_state.clone();
        let keep = config.backup_keep;
        tokio::spawn(async move {
            loop {
                match backup::run_backup(&backup_db, &backup_dir, keep).await {
                    Ok(ts) => backup_state_task.set(ts),
                    Err(e) => tracing::warn!(error = %e, "backup failed"),
                }
                tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
            }
        });
    }

    // 维护模式:重启后从 settings 恢复
    let maintenance_enabled = matches!(
        db.get_setting("maintenance").await.unwrap().as_deref(),
        Some("1")
    );
    if maintenance_enabled {
        tracing::info!("maintenance mode restored: enabled");
    }
    let maintenance = scheduler::Maintenance::new(maintenance_enabled);

    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();

    let mut scheduler = Scheduler::new(maintenance_enabled);
    scheduler.load_tasks(tasks);

    // 管理员账号(可选):配置了即启用登录
    if let (Some(user), Some(pass)) = (config.admin_user.clone(), config.admin_password.clone()) {
        db.seed_admin(&user, &pass).await?;
        tracing::info!("admin user seeded: {user}");
    }
    let has_admin = config.admin_user.is_some() && config.admin_password.is_some();

    // 全局通知渠道(任务未配置时的回落)
    let global_notify = match (config.notify_type.clone(), config.notify_url.clone()) {
        (Some(t), Some(u)) if !u.is_empty() => Some((t, u)),
        _ => None,
    };
    let executor = Arc::new(Executor::with_global_concurrency(
        global_notify,
        config.max_output_kb,
        live::Events::new(),
        config.global_max_concurrent,
        config.notify_webhook_secret.clone(),
    ));
    let scheduler_db = db.clone();
    let api_executor = executor.clone();

    // 漏跑检测:每分钟扫描开启 missed_alert 的任务
    let wd_db = db.clone();
    let wd_exec = executor.as_ref().clone();
    tokio::spawn(async move {
        watchdog::run(wd_db, wd_exec).await;
    });

    // 重启补跑:catchup 任务错过的触发点(宽限 5 分钟、最长回溯 24h)补跑一次。
    // 维护模式恢复为开启时不补跑——维护语义优先。
    if !maintenance_enabled {
        let cu_db = db.clone();
        let cu_exec = executor.as_ref().clone();
        let max_lag_h = config.catchup_max_lag_hours;
        tokio::spawn(async move {
            let tasks = match cu_db.list_enabled_tasks().await {
                Ok(t) => t,
                Err(e) => {
                    tracing::warn!(error = %e, "catchup list tasks failed");
                    return;
                }
            };
            for task in tasks {
                if !task.catchup {
                    continue;
                }
                let Some(expected_iso) = watchdog::missed_expected(&cu_db, &task).await else {
                    continue;
                };
                // 过旧的缺口不补
                if let Ok(expected) = chrono::DateTime::parse_from_rfc3339(&expected_iso) {
                    let lag = chrono::Utc::now() - expected.with_timezone(&chrono::Utc);
                    if lag > chrono::Duration::hours(max_lag_h) {
                        tracing::info!(task_id = %task.id, lag_hours = lag.num_hours(), "catchup skipped: gap too old");
                        continue;
                    }
                }
                tracing::info!(task_id = %task.id, expected = %expected_iso, "catchup run");
                let _ = cu_db
                    .audit(
                        "task.catchup",
                        &format!("catchup run for missed schedule {expected_iso}"),
                    )
                    .await;
                let db2 = cu_db.clone();
                let exec2 = cu_exec.clone();
                let task2 = task.clone();
                tokio::spawn(async move {
                    let _ = exec2.execute_and_record(&db2, &task2).await;
                });
            }
        });
    }

    // scheduler 在后台跑,处理到期任务与控制命令。
    let scheduler_handle = tokio::spawn(async move {
        scheduler.run(cmd_rx, executor, scheduler_db).await;
    });

    let static_path = std::path::Path::new(&config.static_dir);
    let static_dir = static_path
        .join("index.html")
        .is_file()
        .then(|| static_path.to_path_buf());
    if let Some(dir) = &static_dir {
        tracing::info!(dir = %dir.display(), "serving frontend static files");
    }

    let router = api::build_router(
        db,
        cmd_tx.clone(),
        api_executor,
        api::AuthSettings {
            static_token: config.token.clone(),
            has_admin,
        },
        maintenance,
        backup_state,
        static_dir,
    );

    tracing::info!("starting server on http://{addr}");

    // server.run 内部已处理 SIGINT:收到信号后停止 accept 并返回 Ok(())。
    let server = desirable::new(&addr);
    let _ = server.run(router).await;
    tracing::info!("server stopped; signaling scheduler to shut down");
    let _ = cmd_tx.send(ControlCmd::Shutdown);

    // 等 scheduler 完成 drain(在途 execution 收尾)。
    let _ = scheduler_handle.await;

    Ok(())
}

/// 删除超过保留期的执行记录并记日志。
async fn run_retention(db: &Db, retention_days: i64) {
    let cutoff = (chrono::Utc::now() - chrono::Duration::days(retention_days))
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string();
    match db.purge_executions_older_than(cutoff).await {
        Ok(0) => {}
        Ok(n) => tracing::info!(
            deleted = n,
            "purged executions older than {retention_days} days"
        ),
        Err(e) => tracing::warn!(error = %e, "retention purge failed"),
    }
}
