use super::{err_msg, ok};
use crate::db::Db;
use desirable::{Middleware, Next, Request, Result as DesirableResult, Router};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

/// 认证设置:静态机器 token 与管理员账号(有其一则启用认证)。
#[derive(Debug, Clone, Default)]
pub struct AuthSettings {
    pub static_token: Option<String>,
    pub has_admin: bool,
}

/// 登录失败滑动窗口:同一用户名 15 分钟内 10 次失败 → 拒绝(内存态,重启清零)。
struct LoginGuard {
    failures: std::sync::Mutex<HashMap<String, Vec<std::time::Instant>>>,
}

impl LoginGuard {
    const WINDOW: std::time::Duration = std::time::Duration::from_secs(15 * 60);
    const MAX_FAILURES: usize = 10;

    fn new() -> Self {
        Self {
            failures: std::sync::Mutex::new(HashMap::new()),
        }
    }

    fn blocked(&self, username: &str) -> bool {
        let mut map = self.failures.lock().unwrap();
        let now = std::time::Instant::now();
        let list = map.entry(username.to_lowercase()).or_default();
        list.retain(|t| now.duration_since(*t) < Self::WINDOW);
        list.len() >= Self::MAX_FAILURES
    }

    fn record_failure(&self, username: &str) {
        let mut map = self.failures.lock().unwrap();
        map.entry(username.to_lowercase())
            .or_default()
            .push(std::time::Instant::now());
    }

    fn clear(&self, username: &str) {
        self.failures
            .lock()
            .unwrap()
            .remove(&username.to_lowercase());
    }
}

/// Bearer 认证中间件:静态 token / 会话 / API token 任一匹配即放行;
/// /healthz 与 /metrics 豁免(探活与抓取不应依赖凭据)。
pub(super) struct Auth {
    static_token: Option<String>,
    has_admin: bool,
    db: std::sync::Arc<Db>,
}

#[async_trait::async_trait]
impl Middleware for Auth {
    async fn handle(&self, req: Request, next: Next<'_>) -> DesirableResult {
        // 非 /api 路径(前端静态资源/探活/指标)以及登录、webhook 端点豁免
        if !req.path().starts_with("/api/")
            || req.path().starts_with("/api/auth/login")
            || req.path().starts_with("/api/hooks/")
        {
            return next.run(req).await;
        }
        if self.static_token.is_none() && !self.has_admin {
            // 开放模式:未配置任何认证
            return next.run(req).await;
        }
        let bearer = req
            .inner
            .headers()
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .map(|v| v.to_string());
        if let Some(token) = bearer {
            if self.static_token.as_deref() == Some(token.as_str()) {
                return next.run(req).await;
            }
            if self.db.session_valid(&token).await.unwrap_or(false) {
                return next.run(req).await;
            }
            if self.db.api_token_valid(&token).await.unwrap_or(false) {
                return next.run(req).await;
            }
        }
        Ok(err_msg(401, "unauthorized"))
    }
}

impl Auth {
    pub(super) fn new(settings: &AuthSettings, db: Arc<Db>) -> Self {
        Self {
            static_token: settings.static_token.clone(),
            has_admin: settings.has_admin,
            db,
        }
    }
}

/// 注册登录、API Token、会话与审计路由。
pub(super) fn register(router: &mut Router, db: Arc<Db>, auth: AuthSettings) {
    // 登录:校验管理员账密,签发 30 天会话 token。
    if auth.has_admin {
        let db_login = db.clone();
        let guard = Arc::new(LoginGuard::new());
        router.post("/api/auth/login", move |mut req: Request| {
            let db = db_login.clone();
            let guard = guard.clone();
            async move {
                #[derive(Deserialize)]
                struct LoginBody {
                    username: String,
                    password: String,
                }
                let body: LoginBody = req
                    .body()
                    .await
                    .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
                if guard.blocked(&body.username) {
                    return Err(err_msg(429, "too many login attempts; try again later"));
                }
                if !db
                    .verify_admin(&body.username, &body.password)
                    .await
                    .unwrap_or(false)
                {
                    guard.record_failure(&body.username);
                    return Err(err_msg(401, "invalid credentials"));
                }
                guard.clear(&body.username);
                let (token, expires_at) = db
                    .create_session(30)
                    .await
                    .map_err(|e| err_msg(500, format!("session error: {e}")))?;
                let _ = db
                    .audit("login", &format!("user {} logged in", body.username))
                    .await;
                ok(serde_json::json!({ "token": token, "expires_at": expires_at }))
            }
        });
    }

    // Token 管理:列表 / 生成(明文仅返回一次)/ 吊销。
    {
        let db_list = db.clone();
        router.get("/api/auth/tokens", move |_req: Request| {
            let db = db_list.clone();
            async move {
                let rows = db
                    .list_api_tokens()
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                let tokens: Vec<serde_json::Value> = rows
                    .into_iter()
                    .map(|(id, name, created_at)| {
                        serde_json::json!({ "id": id, "name": name, "created_at": created_at })
                    })
                    .collect();
                ok(tokens)
            }
        });

        let db_create = db.clone();
        router.post("/api/auth/tokens", move |mut req: Request| {
            let db = db_create.clone();
            async move {
                #[derive(Deserialize)]
                struct NewToken {
                    name: String,
                }
                let body: NewToken = req
                    .body()
                    .await
                    .map_err(|e| err_msg(400, format!("invalid body: {e}")))?;
                let (id, name, token) = db
                    .create_api_token(&body.name)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                ok(serde_json::json!({ "id": id, "name": name, "token": token }))
            }
        });

        let db_revoke = db.clone();
        router.delete("/api/auth/tokens/:id", move |req: Request| {
            let db = db_revoke.clone();
            async move {
                let id: String = req.param("id").map_err(|_| err_msg(400, "missing id"))?;
                let revoked = db
                    .revoke_api_token(&id)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                if revoked {
                    ok(serde_json::json!({ "revoked": true }))
                } else {
                    Err(err_msg(404, "not found"))
                }
            }
        });
    }

    // 登录会话管理:列表(哈希标识)与吊销。
    {
        let db_sess_list = db.clone();
        let db_sess_del = db.clone();
        router.get("/api/auth/sessions", move |_req: Request| {
            let db = db_sess_list.clone();
            async move {
                let rows = db
                    .list_sessions()
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                let items: Vec<serde_json::Value> = rows
                    .into_iter()
                    .map(|(token_hash, created_at, expires_at)| {
                        serde_json::json!({
                            "token_hash": token_hash,
                            "created_at": created_at,
                            "expires_at": expires_at,
                        })
                    })
                    .collect();
                ok(items)
            }
        });
        router.delete("/api/auth/sessions/:hash", move |req: Request| {
            let db = db_sess_del.clone();
            async move {
                let hash: String = req
                    .param("hash")
                    .map_err(|_| err_msg(400, "missing hash"))?;
                let removed = db
                    .revoke_session(&hash)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                if removed {
                    let _ = db.audit("session.revoke", "session revoked").await;
                }
                ok(serde_json::json!({ "removed": removed }))
            }
        });
    }

    // 审计日志查询。
    // (limit 通过 query string 传入)
    {
        let db_audit = db.clone();
        router.get("/api/audit", move |req: Request| {
            let db = db_audit.clone();
            async move {
                #[derive(Deserialize)]
                struct AuditQuery {
                    limit: Option<i64>,
                }
                let limit: i64 = req
                    .query::<AuditQuery>()
                    .ok()
                    .flatten()
                    .and_then(|q| q.limit)
                    .unwrap_or(100);
                let rows = db
                    .list_audit(limit)
                    .await
                    .map_err(|e| err_msg(500, format!("db error: {e}")))?;
                let items: Vec<serde_json::Value> = rows
                    .into_iter()
                    .map(|(ts, action, summary)| {
                        serde_json::json!({ "ts": ts, "action": action, "summary": summary })
                    })
                    .collect();
                ok(items)
            }
        });
    }
}

#[cfg(test)]
mod login_guard_tests {
    use super::*;

    #[test]
    fn blocks_after_max_failures_and_clears() {
        let g = LoginGuard::new();
        for _ in 0..LoginGuard::MAX_FAILURES {
            assert!(!g.blocked("alice"));
            g.record_failure("alice");
        }
        assert!(g.blocked("alice"));
        // 用户名大小写归一
        assert!(g.blocked("ALICE"));
        // 其他用户不受影响
        assert!(!g.blocked("bob"));
        // 成功登录清零
        g.clear("alice");
        assert!(!g.blocked("alice"));
    }
}
