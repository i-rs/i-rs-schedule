use crate::backup::BackupState;
use crate::config::Config;
use crate::db::Db;
use crate::executor::Executor;
use crate::live::Events;
use crate::scheduler::{ControlCmd, Maintenance, Scheduler};
use crate::watchdog;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

const DAY: Duration = Duration::from_secs(24 * 3600);

/// 启动后台组件、HTTP 服务，并在收到关闭信号后按顺序收尾。
pub async fn run() -> anyhow::Result<()> {
    let config = Config::load();
    let addr = format!("{}:{}", config.host, config.port);
    let db = Db::new(&config.db_path)?;

    // 执行记录保留策略:RETENTION_DAYS 天(默认 30),0 = 永久保留。
    if config.retention_days > 0 {
        run_retention(&db, config.retention_days).await;
        spawn_retention(db.clone(), config.retention_days);
    }

    let tasks = db.list_enabled_tasks().await?;
    tracing::info!("loaded {} enabled tasks from db", tasks.len());

    let backup_state = BackupState::default();
    if let Some(backup_dir) = config.backup_dir.clone() {
        spawn_backup(
            db.clone(),
            backup_dir,
            config.backup_keep,
            backup_state.clone(),
        );
    }

    // 维护模式:重启后从 settings 恢复
    let maintenance_enabled = matches!(
        db.get_setting("maintenance").await.unwrap().as_deref(),
        Some("1")
    );
    if maintenance_enabled {
        tracing::info!("maintenance mode restored: enabled");
    }
    let maintenance = Maintenance::new(maintenance_enabled);

    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let mut scheduler = Scheduler::new(maintenance_enabled);
    scheduler.load_tasks(tasks);

    // 管理员账号(可选):配置了即启用登录
    if let (Some(user), Some(pass)) = (config.admin_user.clone(), config.admin_password.clone()) {
        db.seed_admin(&user, &pass).await?;
        tracing::info!("admin user seeded: {user}");
    }
    let has_admin = config.admin_user.is_some() && config.admin_password.is_some();

    let global_notify = match (config.notify_type.clone(), config.notify_url.clone()) {
        (Some(t), Some(u)) if !u.is_empty() => Some((t, u)),
        _ => None,
    };
    let executor = Arc::new(Executor::with_global_concurrency(
        global_notify,
        config.max_output_kb,
        Events::new(),
        config.global_max_concurrent,
        config.notify_webhook_secret.clone(),
    ));
    let scheduler_db = db.clone();
    let api_executor = executor.clone();

    // 漏跑检测:每分钟扫描开启 missed_alert 的任务
    tokio::spawn(watchdog::run(db.clone(), executor.as_ref().clone()));

    // 重启补跑:维护模式恢复为开启时不补跑——维护语义优先。
    if !maintenance_enabled {
        spawn_catchup(
            db.clone(),
            executor.as_ref().clone(),
            config.catchup_max_lag_hours,
        );
    }

    let scheduler_handle = tokio::spawn(async move {
        scheduler.run(cmd_rx, executor, scheduler_db).await;
    });

    let static_dir = detect_static_dir(&config);
    let router = crate::api::build_router(
        db,
        cmd_tx.clone(),
        api_executor,
        crate::api::AuthSettings {
            static_token: config.token.clone(),
            has_admin,
        },
        maintenance,
        backup_state,
        static_dir,
    );

    let server = desirable::new(&addr);
    let shutdown = server.shutdown_token();
    let scheduler_shutdown = cmd_tx.clone();
    let shutdown_watch = tokio::spawn(async move {
        shutdown.cancelled().await;
        tracing::info!("shutdown signal received; signaling scheduler to stop");
        let _ = scheduler_shutdown.send(ControlCmd::Shutdown);
    });

    tracing::info!("starting server on http://{addr}");
    let serve_result = server.run(router).await;

    // server 未等到信号就退出(例如绑定失败)时也要确保 scheduler 结束。
    let _ = cmd_tx.send(ControlCmd::Shutdown);
    let _ = shutdown_watch.await;
    let _ = scheduler_handle.await;

    if let Err(err) = serve_result {
        tracing::error!(error = %err, "server stopped with error");
        anyhow::bail!("server error: {err}");
    }
    tracing::info!("server stopped");
    Ok(())
}

fn detect_static_dir(config: &Config) -> Option<std::path::PathBuf> {
    let path = Path::new(&config.static_dir);
    let dir = path
        .join("index.html")
        .is_file()
        .then(|| path.to_path_buf());
    if let Some(dir) = &dir {
        tracing::info!(dir = %dir.display(), "serving frontend static files");
    }
    dir
}

fn spawn_retention(db: Db, retention_days: i64) {
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(DAY).await;
            run_retention(&db, retention_days).await;
        }
    });
}

fn spawn_backup(db: Db, backup_dir: String, keep: usize, state: BackupState) {
    tokio::spawn(async move {
        loop {
            match crate::backup::run_backup(&db, &backup_dir, keep).await {
                Ok(ts) => state.set(ts),
                Err(e) => tracing::warn!(error = %e, "backup failed"),
            }
            tokio::time::sleep(DAY).await;
        }
    });
}

/// 重启补跑:catchup 任务错过的触发点(宽限 5 分钟、最长回溯 max_lag_hours)补跑一次。
fn spawn_catchup(db: Db, executor: Executor, max_lag_hours: i64) {
    tokio::spawn(async move {
        let tasks = match db.list_enabled_tasks().await {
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
            let Some(expected_iso) = watchdog::missed_expected(&db, &task).await else {
                continue;
            };
            // 过旧的缺口不补
            if let Ok(expected) = chrono::DateTime::parse_from_rfc3339(&expected_iso) {
                let lag = chrono::Utc::now() - expected.with_timezone(&chrono::Utc);
                if lag > chrono::Duration::hours(max_lag_hours) {
                    tracing::info!(
                        task_id = %task.id,
                        lag_hours = lag.num_hours(),
                        "catchup skipped: gap too old"
                    );
                    continue;
                }
            }
            tracing::info!(task_id = %task.id, expected = %expected_iso, "catchup run");
            let _ = db
                .audit(
                    "task.catchup",
                    &format!("catchup run for missed schedule {expected_iso}"),
                )
                .await;
            let db2 = db.clone();
            let exec2 = executor.clone();
            let task2 = task.clone();
            tokio::spawn(async move {
                let _ = exec2.execute_and_record(&db2, &task2).await;
            });
        }
    });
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
