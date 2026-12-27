mod auth;
mod executions;
mod system;
mod tasks;

pub use auth::AuthSettings;

use crate::backup::BackupState;
use crate::db::Db;
use crate::executor::Executor;
use crate::scheduler::{ControlCmd, Maintenance};
use desirable::http::StatusCode;
use desirable::{Endpoint, Request, Response, Result as DesirableResult, Router, ServeDir};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::mpsc;

#[derive(Serialize)]
struct ApiResponse {
    code: u16,
    message: String,
    data: serde_json::Value,
}

// Response 的 Err 变体较大(由 desirable 框架定义,无法瘦身);
// boxing 会改变返回类型引发连锁,故 allow 掉 result_large_err。
#[allow(clippy::result_large_err)]
fn ok<T: Serialize>(data: T) -> Result<Response, Response> {
    let body = ApiResponse {
        code: 0,
        message: "ok".into(),
        data: serde_json::to_value(&data).unwrap_or(serde_json::Value::Null),
    };
    Ok(Response::json_ok(body))
}

fn err_msg(status: u16, msg: impl Into<String>) -> Response {
    let body = ApiResponse {
        code: status,
        message: msg.into(),
        data: serde_json::Value::Null,
    };
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    Response::json(status, body)
}

/// 前端静态产物兜底:命中文件直接返回,否则回退 index.html(SPA 路由)。
/// 非 GET/HEAD 返回 405;未命中的 `/api/*` 返回 JSON 404。
struct SpaFallback {
    serve: ServeDir,
}

impl SpaFallback {
    fn new(dist: PathBuf) -> Self {
        let serve = ServeDir::new(dist)
            .cache_control("no-cache")
            .cache_control_for("index.html", "no-cache, no-store, must-revalidate")
            .immutable_assets()
            .fallback("index.html");
        Self { serve }
    }
}

#[async_trait::async_trait]
impl Endpoint for SpaFallback {
    async fn call(&self, req: Request) -> DesirableResult {
        if req.path().starts_with("/api/") {
            return Ok(err_msg(404, "not found"));
        }
        if *req.method() != desirable::http::Method::GET
            && *req.method() != desirable::http::Method::HEAD
        {
            return Ok(err_msg(405, "method not allowed"));
        }
        self.serve.call(req).await
    }
}

/// 组装全部路由与中间件。
pub fn build_router(
    db: Db,
    cmd_tx: mpsc::UnboundedSender<ControlCmd>,
    executor: Arc<Executor>,
    auth: AuthSettings,
    maintenance: Maintenance,
    backup: BackupState,
    static_dir: Option<PathBuf>,
) -> Router {
    let db = Arc::new(db);
    let cmd_tx = Arc::new(cmd_tx);
    let mut router = Router::new();

    // desirable 3.9+ 的 Router::with 作用于全部路由(含 fallback),与注册顺序无关。
    if auth.static_token.is_some() || auth.has_admin {
        router.with(auth::Auth::new(&auth, db.clone()));
    }

    tasks::register(&mut router, db.clone(), cmd_tx.clone(), executor.clone());
    executions::register(&mut router, db.clone(), executor.clone());
    system::register(
        &mut router,
        db.clone(),
        cmd_tx,
        executor,
        maintenance,
        backup,
    );
    auth::register(&mut router, db, auth);

    if let Some(dist) = static_dir {
        router.fallback(SpaFallback::new(dist));
    }
    router
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{ScheduleConfig, Task, TaskExecution, TaskType};
    use crate::live::Events;
    use desirable::test::TestClient;
    use serde_json::Value;

    async fn setup() -> (TestClient, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("irs-api-{}", uuid::Uuid::new_v4()));
        let dist = dir.join("dist");
        std::fs::create_dir_all(dist.join("assets")).unwrap();
        std::fs::write(dist.join("index.html"), "<!doctype html><title>app</title>").unwrap();
        std::fs::write(dist.join("assets/app.js"), "console.log(1)").unwrap();
        std::fs::write(dist.join("manifest.webmanifest"), "{}").unwrap();

        let db = Db::new(dir.join("t.db").to_str().unwrap()).unwrap();
        let task = Task::new(
            "job".into(),
            TaskType::Shell { cmd: "true".into() },
            ScheduleConfig::Cron {
                expr: "0 0 * * * *".into(),
            },
        );
        db.create_task(&task).await.unwrap();
        for (id, status, ts) in [
            ("e1", "success", "2026-01-01T00:00:01.000Z"),
            ("e2", "failure", "2026-01-01T00:00:02.000Z"),
            ("e3", "success", "2026-01-01T00:00:03.000Z"),
            ("e4", "success", "2026-01-01T00:00:04.000Z"),
            ("e5", "success", "2026-01-01T00:00:05.000Z"),
        ] {
            db.create_execution(&TaskExecution {
                id: id.into(),
                task_id: task.id.clone(),
                attempt: 0,
                status: status.into(),
                output: None,
                http_status: None,
                started_at: ts.into(),
                finished_at: None,
            })
            .await
            .unwrap();
        }

        let (tx, _rx) = mpsc::unbounded_channel();
        let executor = Arc::new(Executor::with_global_concurrency(
            None,
            64,
            Events::new(),
            4,
            None,
        ));
        let router = build_router(
            db,
            tx,
            executor,
            AuthSettings {
                static_token: Some("secret".into()),
                has_admin: false,
            },
            Maintenance::new(false),
            BackupState::default(),
            Some(dist),
        );
        let conflicts: Vec<String> = router
            .route_conflicts()
            .iter()
            .map(|c| c.to_string())
            .collect();
        assert!(
            conflicts.is_empty(),
            "route conflicts: {}",
            conflicts.join("; ")
        );
        (TestClient::new(router), dir)
    }

    #[tokio::test]
    async fn auth_static_spa_and_readiness() {
        let (client, dir) = setup().await;
        let auth = [("authorization", "Bearer secret")];

        let res = client.get("/").await;
        assert_eq!(res.status(), 200);
        assert!(res.text().contains("<!doctype html>"));

        let res = client.get("/tasks").await;
        assert_eq!(res.status(), 200);
        assert!(res.text().contains("<!doctype html>"));

        let res = client.get("/assets/app.js").await;
        assert_eq!(res.status(), 200);
        assert_eq!(
            res.header_str("cache-control"),
            Some("public, max-age=31536000, immutable")
        );
        assert_eq!(res.text(), "console.log(1)");

        let res = client.get("/manifest.webmanifest").await;
        assert_eq!(res.status(), 200);
        assert_eq!(
            res.header_str("content-type"),
            Some("application/manifest+json")
        );

        let res = client.get("/readyz").await;
        assert_eq!(res.status(), 200);
        assert_eq!(res.text(), "ok");

        let res = client.get("/api/tasks").await;
        assert_eq!(res.status(), 401);

        let res = client.request_with("GET", "/api/tasks", &auth, None).await;
        assert_eq!(res.status(), 200);
        let v: Value = res.json();
        assert_eq!(v["code"], 0);
        assert_eq!(v["data"].as_array().unwrap().len(), 1);

        // Scheme matching is case-insensitive via Request::bearer_token().
        let res = client
            .request_with(
                "GET",
                "/api/tasks",
                &[("authorization", "bearer secret")],
                None,
            )
            .await;
        assert_eq!(res.status(), 200);

        let res = client.request_with("GET", "/api/nope", &auth, None).await;
        assert_eq!(res.status(), 404);
        let v: Value = res.json();
        assert_eq!(v["code"], 404);

        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn executions_api_cursor_pagination_and_filters() {
        let (client, dir) = setup().await;
        let auth = [("authorization", "Bearer secret")];

        let res = client
            .request_with("GET", "/api/executions?limit=2", &auth, None)
            .await;
        assert_eq!(res.status(), 200);
        let v: Value = res.json();
        let items = v["data"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["id"], "e5");
        assert_eq!(items[1]["id"], "e4");
        assert_eq!(v["data"]["has_more"], true);
        let cursor = v["data"]["next_cursor"].as_str().unwrap().to_string();

        let res = client
            .request_with(
                "GET",
                &format!("/api/executions?limit=2&cursor={cursor}"),
                &auth,
                None,
            )
            .await;
        let v: Value = res.json();
        let ids: Vec<&str> = v["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["id"].as_str().unwrap())
            .collect();
        assert_eq!(ids, ["e3", "e2"]);
        assert_eq!(v["data"]["has_more"], true);
        let cursor2 = v["data"]["next_cursor"].as_str().unwrap().to_string();

        let res = client
            .request_with(
                "GET",
                &format!("/api/executions?limit=2&cursor={cursor2}"),
                &auth,
                None,
            )
            .await;
        let v: Value = res.json();
        assert_eq!(v["data"]["items"].as_array().unwrap().len(), 1);
        assert_eq!(v["data"]["items"][0]["id"], "e1");
        assert_eq!(v["data"]["has_more"], false);
        assert!(v["data"]["next_cursor"].is_null());

        let res = client
            .request_with("GET", "/api/executions?status=failure", &auth, None)
            .await;
        let v: Value = res.json();
        let items = v["data"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], "e2");

        let res = client
            .request_with("GET", "/api/executions?cursor=bad", &auth, None)
            .await;
        assert_eq!(res.status(), 400);
        let res = client
            .request_with("GET", "/api/executions?status=bogus", &auth, None)
            .await;
        assert_eq!(res.status(), 400);

        std::fs::remove_dir_all(&dir).ok();
    }
}
