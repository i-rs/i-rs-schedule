use super::{err_msg, ok};
use crate::db::{Db, ExecCursor};
use crate::executor::Executor;
use desirable::{Request, Router};
use serde::Deserialize;
use std::sync::Arc;

const EXECUTION_STATUSES: &[&str] = &["success", "failure", "running", "interrupted", "skipped"];

#[derive(Deserialize)]
struct ExecQuery {
    task_id: Option<String>,
    status: Option<String>,
    limit: Option<u32>,
    cursor: Option<String>,
}

/// 注册执行记录查询、实时输出长轮询与全局事件长轮询。
pub(super) fn register(router: &mut Router, db: Arc<Db>, executor: Arc<Executor>) {
    let ex_live = executor.clone();
    let ex_events = executor.clone();
    let db_exec_list = db.clone();
    router.get("/api/executions", move |req: Request| {
        let db = db_exec_list.clone();
        async move {
            let query_parts: Option<ExecQuery> = req
                .query()
                .map_err(|e| err_msg(400, format!("invalid query: {e}")))?;
            let task_id = query_parts.as_ref().and_then(|q| q.task_id.as_deref());
            let status = query_parts.as_ref().and_then(|q| q.status.as_deref());
            if let Some(st) = status
                && !EXECUTION_STATUSES.contains(&st)
            {
                return Err(err_msg(400, format!("invalid status: {st}")));
            }
            let cursor = match query_parts.as_ref().and_then(|q| q.cursor.as_deref()) {
                Some(raw) => {
                    Some(ExecCursor::decode(raw).ok_or_else(|| err_msg(400, "invalid cursor"))?)
                }
                None => None,
            };
            let limit = query_parts.as_ref().and_then(|q| q.limit).unwrap_or(50);
            let (items, has_more) = db
                .list_executions(task_id, status, limit, cursor)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            let next_cursor = if has_more {
                items
                    .last()
                    .map(|e| ExecCursor::encode(&e.started_at, &e.id))
            } else {
                None
            };
            ok(serde_json::json!({
                "items": items,
                "next_cursor": next_cursor,
                "has_more": has_more,
            }))
        }
    });

    let db_exec_one = db.clone();
    router.get("/api/executions/:id", move |req: Request| {
        let db = db_exec_one.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            match db
                .get_execution(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
            {
                Some(exec) => ok(exec),
                None => Err(err_msg(404, "not found")),
            }
        }
    });

    // 删除单条执行记录:running 状态不允许删除。
    let db_del = db.clone();
    let ev_del = executor.events().clone();
    router.delete("/api/executions/:id", move |req: Request| {
        let db = db_del.clone();
        let ev = ev_del.clone();
        async move {
            let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
            let Some(exec) = db
                .get_execution(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?
            else {
                return Err(err_msg(404, "not found"));
            };
            if exec.status == "running" {
                return Err(err_msg(409, "cannot delete running execution"));
            }
            let deleted = db
                .delete_execution(&id)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            if !deleted {
                return Err(err_msg(404, "not found"));
            }
            let _ = db
                .audit("execution.delete", &format!("deleted execution {id}"))
                .await;
            ev.bump();
            ok(serde_json::json!({ "deleted": true }))
        }
    });

    // 批量删除执行记录:自动跳过 running 状态的记录。
    let db_batch = db.clone();
    let ev_batch = executor.events().clone();
    router.post("/api/executions/batch", move |mut req: Request| {
        let db = db_batch.clone();
        let ev = ev_batch.clone();
        async move {
            #[derive(Deserialize)]
            struct BatchBody {
                ids: Vec<String>,
            }
            let body: BatchBody = req
                .body()
                .await
                .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
            let changed = db
                .delete_executions(&body.ids)
                .await
                .map_err(|e| err_msg(500, format!("db error: {e}")))?;
            if changed > 0 {
                let _ = db
                    .audit(
                        "execution.delete",
                        &format!("batch deleted {changed} executions"),
                    )
                    .await;
                ev.bump();
            }
            ok(serde_json::json!({ "changed": changed }))
        }
    });

    // 实时输出:长轮询。live 条目存在 → 按 cursor 等新快照;
    // 不存在(已完成 / 重启后)→ 回落 DB,done 即终止前端轮询。
    {
        let db_live = db.clone();
        router.get("/api/executions/:id/live", move |req: Request| {
            let db = db_live.clone();
            let ex = ex_live.clone();
            async move {
                let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
                #[derive(Deserialize)]
                struct LiveQuery {
                    cursor: Option<u64>,
                }
                let cursor = req
                    .query::<LiveQuery>()
                    .ok()
                    .flatten()
                    .and_then(|q| q.cursor)
                    .unwrap_or(0);
                if let Some(live) = ex.live().get(&id) {
                    let wait = live.wait_snapshot(cursor, std::time::Duration::from_secs(25));
                    let snap = match req.shutdown() {
                        Some(shutdown) => tokio::select! {
                            snap = wait => snap,
                            _ = shutdown.cancelled() => live.snapshot(),
                        },
                        None => wait.await,
                    };
                    return ok(serde_json::json!({
                        "version": snap.version,
                        "output": snap.output,
                        "total": snap.total,
                        "done": snap.done,
                    }));
                }
                match db
                    .get_execution(&id)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?
                {
                    Some(exec) => ok(serde_json::json!({
                        "version": 0,
                        "output": exec.output,
                        "total": serde_json::Value::Null,
                        "done": exec.status != "running",
                        "status": exec.status,
                    })),
                    None => Err(err_msg(404, "not found")),
                }
            }
        });
    }

    // 事件长轮询:任何执行/任务变化推进游标,前端据此触发刷新。
    router.get("/api/events", move |req: Request| {
        let ex = ex_events.clone();
        async move {
            #[derive(Deserialize)]
            struct EventsQuery {
                cursor: Option<u64>,
            }
            let cursor = req
                .query::<EventsQuery>()
                .ok()
                .flatten()
                .and_then(|q| q.cursor)
                .unwrap_or(0);
            let wait = ex
                .events()
                .wait_for(cursor, std::time::Duration::from_secs(25));
            let next = match req.shutdown() {
                Some(shutdown) => tokio::select! {
                    next = wait => next,
                    _ = shutdown.cancelled() => ex.events().current(),
                },
                None => wait.await,
            };
            ok(serde_json::json!({ "cursor": next }))
        }
    });
}
