use super::{err_msg, ok};
use crate::backup::BackupState;
use crate::db::Db;
use crate::executor::Executor;
use crate::scheduler::{ControlCmd, Maintenance};
use desirable::{Request, Response, Router};
use serde::Deserialize;
use std::sync::Arc;
use tokio::sync::mpsc;

/// 注册维护模式、全局变量、健康检查、指标、Cron 预览与每日统计路由。
pub(super) fn register(
    router: &mut Router,
    db: Arc<Db>,
    cmd_tx: Arc<mpsc::UnboundedSender<ControlCmd>>,
    executor: Arc<Executor>,
    maintenance: Maintenance,
    backup: BackupState,
) {
    let metrics_render = executor.metrics().clone();
    let ev_maint = executor.events().clone();
    let ev_vars = executor.events().clone();
    let maintenance_get = maintenance.clone();
    let maintenance_post = maintenance.clone();
    let maintenance_metrics = maintenance.clone();
    // 维护模式:查询与切换(持久化 + 广播 scheduler + 事件刷新)。
    {
        let db_maint = db.clone();
        let tx_maint = cmd_tx.clone();
        router.get("/api/maintenance", move |_req: Request| {
            let maintenance = maintenance_get.clone();
            async move { ok(serde_json::json!({ "enabled": maintenance.enabled() })) }
        });
        router.post("/api/maintenance", move |mut req: Request| {
            let db = db_maint.clone();
            let tx = tx_maint.clone();
            let ev = ev_maint.clone();
            let maintenance = maintenance_post.clone();
            async move {
                #[derive(Deserialize)]
                struct MaintenanceBody {
                    enabled: bool,
                }
                let body: MaintenanceBody = req
                    .body()
                    .await
                    .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
                maintenance.set(body.enabled);
                db.set_setting("maintenance", if body.enabled { "1" } else { "0" })
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                let _ = tx.send(ControlCmd::SetMaintenance(body.enabled));
                let _ = db
                    .audit(
                        "maintenance",
                        if body.enabled {
                            "maintenance mode enabled"
                        } else {
                            "maintenance mode disabled"
                        },
                    )
                    .await;
                ev.bump();
                ok(serde_json::json!({ "enabled": body.enabled }))
            }
        });
    }

    // 全局变量:secret 的 value 永不回传前端。
    let db_vars_list = db.clone();
    let db_vars_set = db.clone();
    let db_vars_del = db.clone();
    let ev_vars_list = ev_vars.clone();
    let ev_vars_set = ev_vars.clone();
    let ev_vars_del = ev_vars.clone();
    router.get("/api/vars", move |_req: Request| {
        let db = db_vars_list.clone();
        let ev = ev_vars_list.clone();
        async move {
            let _ = ev;
            let vars = db
                .list_variables()
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            let items: Vec<serde_json::Value> = vars
                .iter()
                .map(|v| {
                    serde_json::json!({
                        "key": v.key,
                        "value": if v.is_secret { serde_json::Value::Null } else { serde_json::Value::String(v.value.clone()) },
                        "is_secret": v.is_secret,
                    })
                })
                .collect();
            ok(items)
        }
    });
    router.post("/api/vars", move |mut req: Request| {
        let db = db_vars_set.clone();
        let ev = ev_vars_set.clone();
        async move {
            #[derive(Deserialize)]
            struct VarBody {
                key: String,
                value: String,
                #[serde(default)]
                is_secret: bool,
            }
            let body: VarBody = req
                .body()
                .await
                .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
            let key = body.key.trim().to_string();
            if key.is_empty()
                || key.len() > 64
                || !key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.')
            {
                return Err(err_msg(400, "key must be 1..=64 chars of [A-Za-z0-9_.-]"));
            }
            if body.value.len() > 8192 {
                return Err(err_msg(400, "value too long (max 8192 bytes)"));
            }
            db.upsert_variable(&crate::db::Variable {
                key,
                value: body.value,
                is_secret: body.is_secret,
            })
            .await
            .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            ev.bump();
            ok(serde_json::json!({ "ok": true }))
        }
    });
    router.delete("/api/vars/:key", move |req: Request| {
        let db = db_vars_del.clone();
        let ev = ev_vars_del.clone();
        async move {
            let key: String = req.param("key").map_err(|_| err_msg(400, "missing key"))?;
            let removed = db
                .delete_variable(&key)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            if removed {
                ev.bump();
            }
            ok(serde_json::json!({ "removed": removed }))
        }
    });
    // 健康检查:不认证、不查库,探活专用。
    {
        let maintenance_h = maintenance.clone();
        router.get("/healthz", move |_req: Request| {
            let maintenance = maintenance_h.clone();
            let backup = backup.clone();
            async move {
                ok(serde_json::json!({
                    "status": "ok",
                    "maintenance": maintenance.enabled(),
                    "last_backup": backup.get(),
                }))
            }
        });
    }

    // 就绪检查:排空/关闭期间返回 503,供负载均衡摘流。
    router.get("/readyz", desirable::Health::ready());

    // Prometheus 指标(文本 exposition 格式)。
    {
        let db_metrics = db.clone();
        router.get("/metrics", move |_req: Request| {
            let db = db_metrics.clone();
            let metrics = metrics_render.clone();
            let maintenance = maintenance_metrics.clone();
            async move {
                let (total, success, failure, enabled) = db.stats().await.unwrap_or((0, 0, 0, 0));
                let body = format!(
                    "# HELP irs_executions_total Total number of task executions recorded.\n\
                     # TYPE irs_executions_total counter\n\
                     irs_executions_total {total}\n\
                     # HELP irs_executions_success_total Successful task executions.\n\
                     # TYPE irs_executions_success_total counter\n\
                     irs_executions_success_total {success}\n\
                     # HELP irs_executions_failure_total Failed task executions.\n\
                     # TYPE irs_executions_failure_total counter\n\
                     irs_executions_failure_total {failure}\n\
                     # HELP irs_tasks_enabled Currently enabled tasks.\n\
                     # TYPE irs_tasks_enabled gauge\n\
                     irs_tasks_enabled {enabled}\n\
                     {}\
                     # HELP irs_executions_skipped_total Skipped executions (overlap, maintenance, db errors).\n\
                     # TYPE irs_executions_skipped_total counter\n\
                     irs_executions_skipped_total {}\n\
                     # HELP irs_maintenance_active Whether maintenance mode is on.\n\
                     # TYPE irs_maintenance_active gauge\n\
                     irs_maintenance_active {}\n",
                    metrics.render_histogram(),
                    metrics.skipped(),
                    if maintenance.enabled() { 1 } else { 0 },
                );
                // body 为纯文本 String,with_status 实际不会失败(与 err_msg 的 unwrap 同理)。
                let resp: Response = Response::with_status(200, body).unwrap();
                Ok::<Response, Response>(resp)
            }
        });
    }
    // Cron 预览:返回未来 5 次触发时间(UTC ISO),供表单实时预览。
    {
        router.post("/api/cron/preview", move |mut req: Request| async move {
            #[derive(Deserialize)]
            struct CronPreview {
                expr: String,
                timezone: String,
            }
            let body: CronPreview = req
                .body()
                .await
                .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
            let tz = body
                .timezone
                .parse::<chrono_tz::Tz>()
                .map_err(|e| err_msg(400, format!("invalid timezone: {e}")))?;
            let schedule: cron::Schedule = body
                .expr
                .parse()
                .map_err(|e| err_msg(400, format!("invalid cron expr: {e}")))?;
            let times: Vec<String> = schedule
                .upcoming(tz)
                .take(5)
                .map(|t| {
                    t.with_timezone(&chrono::Utc)
                        .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                })
                .collect();
            ok(serde_json::json!({ "times": times }))
        });
    }

    // 近 14 天每日执行统计(success/failure),供 Dashboard 图表。
    {
        let db_daily = db.clone();
        router.get("/api/stats/daily", move |_req: Request| {
            let db = db_daily.clone();
            async move {
                let cutoff = (chrono::Utc::now() - chrono::Duration::days(13))
                    .format("%Y-%m-%d")
                    .to_string();
                let rows = db
                    .daily_stats(cutoff)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                let mut by_day: std::collections::HashMap<String, (i64, i64, Option<f64>)> = rows
                    .into_iter()
                    .map(|(day, success, failure, avg)| (day, (success, failure, avg)))
                    .collect();
                let days: Vec<serde_json::Value> = (0..14)
                    .map(|i| {
                        let d = (chrono::Utc::now() - chrono::Duration::days(13 - i))
                            .format("%Y-%m-%d")
                            .to_string();
                        let (success, failure, avg) = by_day.remove(&d).unwrap_or((0, 0, None));
                        serde_json::json!({
                            "date": d,
                            "success": success,
                            "failure": failure,
                            "avg_duration_ms": avg.map(|v| (v * 10.0).round() / 10.0),
                        })
                    })
                    .collect();
                ok(days)
            }
        });
    }
}
