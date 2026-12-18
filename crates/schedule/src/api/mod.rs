mod auth;
mod executions;
mod system;
mod tasks;

pub use auth::AuthSettings;

use crate::backup::BackupState;
use crate::db::Db;
use crate::executor::Executor;
use crate::scheduler::{ControlCmd, Maintenance};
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
    Ok(Response::json(body))
}

fn err_msg(status: u16, msg: impl Into<String>) -> Response {
    let body = ApiResponse {
        code: status,
        message: msg.into(),
        data: serde_json::Value::Null,
    };
    Response::with_status(status, serde_json::to_string(&body).unwrap()).unwrap()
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
            .spa_fallback("index.html");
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

    // desirable 3.9 的 Router::with 作用于全部路由(含 fallback),与注册顺序无关。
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
