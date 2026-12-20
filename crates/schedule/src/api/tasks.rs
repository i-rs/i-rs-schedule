use super::{err_msg, ok};
use crate::db::{Db, ScheduleConfig, Task, TaskType};
use crate::executor::Executor;
use crate::scheduler::ControlCmd;
use desirable::{Request, Response, Router};
use http_body_util::BodyExt;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::mpsc;

/// API 响应的 Task 包装:附带 next_run_at 计算字段。
#[derive(Serialize)]
struct TaskWithNext {
    #[serde(flatten)]
    task: Task,
    next_run_at: Option<String>,
}

fn with_next(task: Task) -> TaskWithNext {
    let next_run_at = crate::schedule::next_run_at(&task);
    TaskWithNext { task, next_run_at }
}
#[derive(Deserialize)]
struct CreateTaskRequest {
    name: String,
    task_type: Option<String>,
    schedule_type: Option<String>,
    cron_expr: Option<String>,
    delay_secs: Option<u64>,
    http_method: Option<String>,
    http_url: Option<String>,
    http_headers: Option<serde_json::Value>,
    http_body: Option<String>,
    shell_cmd: Option<String>,
    enabled: Option<bool>,
    timezone: Option<String>,
    timeout_secs: Option<u64>,
    max_retries: Option<i64>,
    max_concurrent: Option<i64>,
    trigger_task_ids: Option<Vec<String>>,
    tags: Option<Vec<String>>,
    missed_alert: Option<bool>,
    catchup: Option<bool>,
    trigger_on: Option<String>,
    notify_type: Option<String>,
    notify_url: Option<String>,
}

fn build_task(body: CreateTaskRequest) -> Result<Task, String> {
    build_task_with_hint(body, String::new())
}

fn build_task_with_hint(body: CreateTaskRequest, id_hint: String) -> Result<Task, String> {
    let task_type = match body.task_type.as_deref() {
        Some("shell") => TaskType::Shell {
            cmd: body.shell_cmd.unwrap_or_default(),
        },
        _ => TaskType::Http {
            method: body.http_method.unwrap_or_else(|| "GET".into()),
            url: body.http_url.unwrap_or_default(),
            headers: body.http_headers,
            body: body.http_body,
        },
    };

    let schedule = match body.schedule_type.as_deref() {
        Some("once") => ScheduleConfig::Once {
            delay_secs: body.delay_secs.unwrap_or(0),
        },
        _ => ScheduleConfig::Cron {
            expr: body.cron_expr.unwrap_or_default(),
        },
    };

    schedule.validate()?;

    let timezone = body.timezone.unwrap_or_else(|| "UTC".into());
    crate::schedule::validate_timezone(&timezone)?;
    let timeout_secs = body.timeout_secs.unwrap_or(30);
    if timeout_secs == 0 || timeout_secs > 3600 {
        return Err("timeout_secs must be between 1 and 3600".into());
    }
    let max_retries = body.max_retries.unwrap_or(0);
    if !(0..=10).contains(&max_retries) {
        return Err("max_retries must be between 0 and 10".into());
    }
    let max_concurrent = body.max_concurrent.unwrap_or(1);
    if !(0..=64).contains(&max_concurrent) {
        return Err("max_concurrent must be between 0 and 64 (0 = unlimited)".into());
    }
    let mut trigger_task_ids = body.trigger_task_ids.unwrap_or_default();
    trigger_task_ids.retain(|id| !id.trim().is_empty());
    let mut tags: Vec<String> = body
        .tags
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    tags.dedup();
    if tags.len() > 20 {
        return Err("too many tags (max 20)".into());
    }
    for tag in &tags {
        if tag.len() > 32 {
            return Err("tag too long (max 32 bytes)".into());
        }
    }
    if trigger_task_ids.contains(&id_hint) {
        return Err("a task cannot trigger itself".into());
    }
    let trigger_on = body.trigger_on.unwrap_or_else(|| "success".into());
    if !matches!(trigger_on.as_str(), "success" | "failure" | "always") {
        return Err(format!("invalid trigger_on: {trigger_on}"));
    }

    let notify_type = body.notify_type.unwrap_or_else(|| "none".into());
    let notify_url = body.notify_url.unwrap_or_default();
    match notify_type.as_str() {
        "none" => {}
        "webhook" | "feishu" | "dingtalk" => {
            if notify_url.trim().is_empty() {
                return Err(format!(
                    "notify_url is required when notify_type is {notify_type}"
                ));
            }
        }
        other => return Err(format!("invalid notify_type: {other}")),
    }

    let mut task = Task::new(body.name, task_type, schedule);
    if let Some(enabled) = body.enabled {
        task.enabled = enabled;
    }
    task.notify_type = notify_type;
    task.notify_url = notify_url;
    task.timezone = timezone;
    task.timeout_secs = timeout_secs;
    task.max_retries = max_retries;
    task.max_concurrent = max_concurrent;
    task.trigger_task_ids = trigger_task_ids;
    task.tags = tags;
    task.missed_alert = body.missed_alert.unwrap_or(false);
    task.catchup = body.catchup.unwrap_or(false);
    task.trigger_on = trigger_on;
    Ok(task)
}
/// 校验触发链:目标存在且沿链不会回到 source(最多 20 步)。
#[allow(clippy::result_large_err)]
async fn check_trigger_chain(db: &Db, source_id: &str, target_id: &str) -> Result<(), Response> {
    let mut current = target_id.to_string();
    for _ in 0..20 {
        if current == source_id {
            return Err(err_msg(400, "circular trigger chain"));
        }
        match db.get_task(&current).await {
            Ok(Some(t)) => {
                if t.trigger_task_ids.is_empty() {
                    return Ok(());
                }
                for next in &t.trigger_task_ids {
                    if next == source_id {
                        return Err(err_msg(400, "circular trigger chain"));
                    }
                }
                // 多下游时逐支检查太深,这里沿第一个下游继续(足够防环)
                current = t.trigger_task_ids[0].clone();
            }
            Ok(None) => return Err(err_msg(400, format!("trigger target {current} not found"))),
            Err(e) => return Err(err_msg(500, format!("db error: {e}"))),
        }
    }
    Err(err_msg(400, "trigger chain too long (max 20)"))
}

/// 后台执行 webhook 触发的任务(由 listener 追踪,优雅关闭时等待完成)。
async fn run_webhook_execution(
    executor: Arc<Executor>,
    db: Arc<Db>,
    task: Task,
    body: String,
    query: HashMap<String, String>,
) {
    let _ = executor
        .execute_and_record_event(&db, &task, crate::executor::EventContext { body, query })
        .await;
}

/// 注册任务 CRUD、批量操作、手动运行、Webhook、导出导入与统计路由。
pub(super) fn register(
    router: &mut Router,
    db: Arc<Db>,
    cmd_tx: Arc<mpsc::UnboundedSender<ControlCmd>>,
    executor: Arc<Executor>,
) {
    let ev_import = executor.events().clone();
    let ev_hook_set = executor.events().clone();
    let ev_hook_del = executor.events().clone();
    let ex_hook = executor.clone();
    let ex_run = executor.clone();
    let db_run = db.clone();
    let executor_ntest = executor.clone();
    let db_post = db.clone();
    let tx_post = cmd_tx.clone();
    let ev_post = executor.events().clone();
    router.post("/api/tasks", move |mut req: Request| {
        let db = db_post.clone();
        let tx = tx_post.clone();
        let ev = ev_post.clone();
        async move {
            let body: CreateTaskRequest = req
                .body()
                .await
                .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
            let task = build_task(body).map_err(|e| err_msg(400, e))?;
            for target in &task.trigger_task_ids {
                check_trigger_chain(&db, &task.id, target).await?;
            }
            db.create_task(&task)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            let _ = db
                .audit("task.create", &format!("created task {}", task.name))
                .await;
            let _ = tx.send(ControlCmd::Add(task.clone()));
            ev.bump();
            ok(with_next(task))
        }
    });

    let db_get_all = db.clone();
    router.get("/api/tasks", move |_req: Request| {
        let db = db_get_all.clone();
        async move {
            let tasks = db
                .list_all_tasks()
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
                .into_iter()
                .map(with_next)
                .collect::<Vec<_>>();
            ok(tasks)
        }
    });

    let db_get_one = db.clone();
    router.get("/api/tasks/:id", move |req: Request| {
        let db = db_get_one.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            match db
                .get_task(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
            {
                Some(task) => ok(with_next(task)),
                None => Err(err_msg(404, "not found")),
            }
        }
    });

    let db_update = db.clone();
    let tx_update = cmd_tx.clone();
    let ev_update = executor.events().clone();
    router.put("/api/tasks/:id", move |mut req: Request| {
        let db = db_update.clone();
        let tx = tx_update.clone();
        let ev = ev_update.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            let body: CreateTaskRequest = req
                .body()
                .await
                .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
            let mut task = build_task_with_hint(body, id.clone()).map_err(|e| err_msg(400, e))?;
            task.id = id.clone();
            for target in &task.trigger_task_ids {
                check_trigger_chain(&db, &id, target).await?;
            }
            task.updated_at = crate::db::now_iso();
            db.update_task(&task)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            let _ = db
                .audit("task.update", &format!("updated task {}", task.name))
                .await;
            let _ = tx.send(ControlCmd::Update(task.clone()));
            ev.bump();
            ok(with_next(task))
        }
    });

    let db_delete = db.clone();
    let tx_delete = cmd_tx.clone();
    let ev_delete = executor.events().clone();
    router.delete("/api/tasks/:id", move |req: Request| {
        let db = db_delete.clone();
        let tx = tx_delete.clone();
        let ev = ev_delete.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            match db
                .delete_task(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
            {
                true => {
                    let _ = db.audit("task.delete", &format!("deleted task {id}")).await;
                    let _ = tx.send(ControlCmd::Remove(id));
                    ev.bump();
                    ok(serde_json::json!({ "deleted": true }))
                }
                false => Err(err_msg(404, "not found")),
            }
        }
    });

    // 批量操作:逐个复用单任务逻辑(含 scheduler 控制命令与审计)。
    let db_batch = db.clone();
    let tx_batch = cmd_tx.clone();
    let ev_batch = executor.events().clone();
    router.post("/api/tasks/batch", move |mut req: Request| {
        let db = db_batch.clone();
        let tx = tx_batch.clone();
        let ev = ev_batch.clone();
        async move {
            #[derive(Deserialize)]
            struct BatchBody {
                ids: Vec<String>,
                action: String,
            }
            let body: BatchBody = req
                .body()
                .await
                .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
            if !matches!(body.action.as_str(), "enable" | "disable" | "delete") {
                return Err(err_msg(400, "action must be enable | disable | delete"));
            }
            let mut changed = 0u64;
            for id in &body.ids {
                let result = match body.action.as_str() {
                    "enable" => {
                        let ok = db
                            .set_enabled(id, true)
                            .await
                            .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                        if ok {
                            if let Ok(Some(task)) = db.get_task(id).await {
                                let _ = tx.send(ControlCmd::Add(task));
                            }
                            let _ = db
                                .audit("task.enable", &format!("batch enabled task {id}"))
                                .await;
                        }
                        ok
                    }
                    "disable" => {
                        let ok = db
                            .set_enabled(id, false)
                            .await
                            .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                        if ok {
                            let _ = tx.send(ControlCmd::Remove(id.clone()));
                            let _ = db
                                .audit("task.disable", &format!("batch disabled task {id}"))
                                .await;
                        }
                        ok
                    }
                    _ => {
                        let ok = db
                            .delete_task(id)
                            .await
                            .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                        if ok {
                            let _ = tx.send(ControlCmd::Remove(id.clone()));
                            let _ = db
                                .audit("task.delete", &format!("batch deleted task {id}"))
                                .await;
                        }
                        ok
                    }
                };
                if result {
                    changed += 1;
                }
            }
            if changed > 0 {
                ev.bump();
            }
            ok(serde_json::json!({ "changed": changed }))
        }
    });

    let db_enable = db.clone();
    let tx_enable = cmd_tx.clone();
    let ev_enable = executor.events().clone();
    router.post("/api/tasks/:id/enable", move |req: Request| {
        let db = db_enable.clone();
        let tx = tx_enable.clone();
        let ev = ev_enable.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            match db
                .set_enabled(&id, true)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
            {
                true => {
                    if let Ok(Some(task)) = db.get_task(&id).await {
                        let _ = tx.send(ControlCmd::Add(task));
                    }
                    ev.bump();
                    ok(serde_json::json!({ "enabled": true }))
                }
                false => Err(err_msg(404, "not found")),
            }
        }
    });

    let db_disable = db.clone();
    let tx_disable = cmd_tx.clone();
    let ev_disable = executor.events().clone();
    router.post("/api/tasks/:id/disable", move |req: Request| {
        let db = db_disable.clone();
        let tx = tx_disable.clone();
        let ev = ev_disable.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            match db
                .set_enabled(&id, false)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
            {
                true => {
                    let _ = tx.send(ControlCmd::Remove(id));
                    ev.bump();
                    ok(serde_json::json!({ "enabled": false }))
                }
                false => Err(err_msg(404, "not found")),
            }
        }
    });
    router.post("/api/tasks/:id/run", move |req: Request| {
        let db = db_run.clone();
        let exec = ex_run.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            let task = db
                .get_task(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
                .ok_or_else(|| err_msg(404, "not found"))?;

            let exec_record = exec.execute_and_record(&db, &task).await;
            let _ = db
                .audit("task.run", &format!("manually ran task {}", task.name))
                .await;
            ok(exec_record)
        }
    });
    // Webhook 管理:开启/轮换(明文仅返回一次)与关闭。
    let db_hook_set = db.clone();
    let db_hook_get = db.clone();
    let db_hook_del = db.clone();
    router.post("/api/tasks/:id/hook", move |req: Request| {
        let db = db_hook_set.clone();
        let ev = ev_hook_set.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            if db.get_task(&id).await.ok().flatten().is_none() {
                return Err(err_msg(404, "not found"));
            }
            let mut bytes = [0u8; 16];
            rand::fill(&mut bytes);
            let secret = bytes.iter().map(|b| format!("{b:02x}")).collect::<String>();
            let hash = crate::db::Db::sha256_hex(&secret);
            db.set_hook_secret(&id, Some(hash))
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            let _ = db
                .audit("task.hook", &format!("webhook enabled for task {id}"))
                .await;
            ev.bump();
            ok(serde_json::json!({
                "secret": secret,
                "path": format!("/api/hooks/{id}/{secret}"),
            }))
        }
    });
    router.get("/api/tasks/:id/hook", move |req: Request| {
        let db = db_hook_get.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            let task = db
                .get_task(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
                .ok_or_else(|| err_msg(404, "not found"))?;
            ok(serde_json::json!({ "enabled": task.hook_secret_hash.is_some() }))
        }
    });
    router.delete("/api/tasks/:id/hook", move |req: Request| {
        let db = db_hook_del.clone();
        let ev = ev_hook_del.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            let exists = db
                .set_hook_secret(&id, None)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            if !exists {
                return Err(err_msg(404, "not found"));
            }
            let _ = db
                .audit("task.hook", &format!("webhook disabled for task {id}"))
                .await;
            ev.bump();
            ok(serde_json::json!({ "disabled": true }))
        }
    });

    // Webhook 触发端点:secret 即凭据(Auth 豁免),命中即后台执行。
    {
        let db_hook = db.clone();
        router.post("/api/hooks/:task_id/:secret", move |mut req: Request| {
            let db = db_hook.clone();
            let exec = ex_hook.clone();
            async move {
                let task_id: String = req
                    .param("task_id")
                    .map_err(|_| err_msg(400, "missing id"))?;
                let secret: String = req
                    .param("secret")
                    .map_err(|_| err_msg(400, "missing secret"))?;
                let task = db
                    .get_task(&task_id)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?
                    .ok_or_else(|| err_msg(404, "not found"))?;
                let Some(stored) = task.hook_secret_hash.clone() else {
                    return Err(err_msg(404, "not found"));
                };
                // 常数时间比较,避免逐字节短路泄漏前缀
                let provided = crate::db::Db::sha256_hex(&secret);
                let a = provided.as_bytes();
                let b = stored.as_bytes();
                if a.len() != b.len() || a.iter().zip(b).any(|(x, y)| x != y) {
                    return Err(err_msg(403, "invalid secret"));
                }
                // 先取 query,再消费 body
                let query: HashMap<String, String> = req
                    .inner
                    .uri()
                    .query()
                    .map(|q| {
                        q.split('&')
                            .filter_map(|pair| {
                                let (k, v) = pair.split_once('=')?;
                                Some((k.to_string(), v.to_string()))
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let bytes = req
                    .inner()
                    .collect()
                    .await
                    .map_err(|e| err_msg(400, format!("read body failed: {e}")))?
                    .to_bytes();
                let body = String::from_utf8_lossy(&bytes).to_string();
                let _ = db
                    .audit("task.hook", &format!("webhook triggered task {task_id}"))
                    .await;
                let db2 = db.clone();
                let job = run_webhook_execution(exec, db2, task, body, query);
                if req.shutdown().is_some() {
                    req.spawn_tracked(job)
                        .map_err(|_| err_msg(503, "server is shutting down"))?;
                } else {
                    // 手工/内存测试没有 listener 生命周期,退化为普通后台任务。
                    tokio::spawn(job);
                }
                ok(serde_json::json!({ "triggered": true }))
            }
        });
    }
    // 单任务执行统计(详情抽屉用)。
    {
        let db_tstats = db.clone();
        router.get("/api/tasks/:id/stats", move |req: Request| {
            let db = db_tstats.clone();
            async move {
                let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
                let (total, success, failure, avg_ms) = db
                    .task_stats(&id)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                ok(serde_json::json!({
                    "total": total,
                    "success": success,
                    "failure": failure,
                    "avg_duration_ms": avg_ms.map(|v| (v * 10.0).round() / 10.0),
                }))
            }
        });
    }

    // 通知测试:用真实渠道配置同步发送一条测试消息,返回投递结果。
    {
        let db_ntest = db.clone();
        router.post("/api/tasks/:id/notify-test", move |req: Request| {
            let db = db_ntest.clone();
            let executor = executor_ntest.clone();
            async move {
                let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
                let task = db
                    .get_task(&id)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?
                    .ok_or_else(|| err_msg(404, "not found"))?;
                if task.notify_type == "none" {
                    return Err(err_msg(400, "notifications not configured for this task"));
                }
                let test_exec = crate::db::TaskExecution {
                    id: "test".into(),
                    task_id: task.id.clone(),
                    attempt: 0,
                    status: "test".into(),
                    output: Some("This is a test notification from i-rs-schedule".into()),
                    http_status: None,
                    started_at: crate::db::now_iso(),
                    finished_at: Some(crate::db::now_iso()),
                };
                match executor
                    .notifier()
                    .send_sync_channel(
                        &task.notify_type,
                        &task.notify_url,
                        &task,
                        "test",
                        "测试通知",
                        &test_exec,
                        0,
                    )
                    .await
                {
                    Ok(()) => ok(serde_json::json!({ "delivered": true, "detail": "notification delivered" })),
                    Err(detail) => ok(serde_json::json!({ "delivered": false, "detail": detail })),
                }
            }
        });
    }
    // 导出:全部任务(不含执行历史)。
    {
        let db_export = db.clone();
        router.get("/api/export/tasks", move |_req: Request| {
            let db = db_export.clone();
            async move {
                let tasks = db
                    .list_all_tasks()
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                ok(serde_json::json!({ "version": "0.2", "tasks": tasks }))
            }
        });
    }

    // 导入:跳过已存在的 id,返回 {imported, skipped}。
    {
        let db_import = db.clone();
        router.post("/api/import/tasks", move |mut req: Request| {
            let db = db_import.clone();
            let ev = ev_import.clone();
            async move {
                #[derive(Deserialize)]
                struct ImportBody {
                    tasks: Vec<Task>,
                }
                let body: ImportBody = req
                    .body()
                    .await
                    .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
                let mut imported = 0u64;
                let mut skipped = 0u64;
                for task in body.tasks {
                    match db.get_task(&task.id).await {
                        Ok(Some(_)) => {
                            skipped += 1;
                        }
                        Ok(None) => match db.create_task(&task).await {
                            Ok(()) => imported += 1,
                            Err(e) => return Err(err_msg(500, format!("db error: {e}"))),
                        },
                        Err(e) => return Err(err_msg(500, format!("db error: {e}"))),
                    }
                }
                if imported > 0 {
                    ev.bump();
                }
                ok(serde_json::json!({ "imported": imported, "skipped": skipped }))
            }
        });
    }
}
