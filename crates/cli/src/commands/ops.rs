use crate::args::*;
use crate::client::{ApiClient, print_json};
use anyhow::{Result, bail};
use serde_json::json;

pub(super) async fn exec(cmd: ExecCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        ExecCmd::List(args) => {
            let mut path = format!("/api/executions?limit={}", args.limit);
            if let Some(task_id) = args.task_id {
                path.push_str(&format!("&task_id={task_id}"));
            }
            if let Some(status) = args.status {
                path.push_str(&format!("&status={status}"));
            }
            if let Some(cursor) = args.cursor {
                path.push_str(&format!("&cursor={cursor}"));
            }
            let val = client.get(&path).await?;
            print_json(&val)
        }
        ExecCmd::Show(args) => {
            let val = client.get(&format!("/api/executions/{}", args.id)).await?;
            print_json(&val)
        }
        ExecCmd::Delete(args) => {
            let val = client
                .delete(&format!("/api/executions/{}", args.id))
                .await?;
            print_json(&val)
        }
        ExecCmd::BatchDelete(args) => {
            let ids: Vec<String> = args
                .ids
                .into_iter()
                .map(|id| id.trim().to_string())
                .filter(|id| !id.is_empty())
                .collect();
            if ids.is_empty() {
                bail!("at least one execution id is required");
            }
            let val = client
                .post_json("/api/executions/batch", &json!({ "ids": ids }))
                .await?;
            print_json(&val)
        }
    }
}

pub(super) async fn cron(cmd: CronCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        CronCmd::Preview(args) => {
            let val = client
                .post_json(
                    "/api/cron/preview",
                    &json!({ "expr": args.expr, "timezone": args.timezone }),
                )
                .await?;
            print_json(&val)
        }
    }
}

pub(super) async fn auth(cmd: AuthCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        AuthCmd::Login(args) => {
            let val = client
                .post_json(
                    "/api/auth/login",
                    &json!({ "username": args.username, "password": args.password }),
                )
                .await?;
            print_json(&val)?;
            eprintln!("hint: save it via SCHEDULE_TOKEN env or --token; it is valid for 30 days");
            Ok(())
        }
        AuthCmd::Audit(args) => {
            let val = client
                .get(&format!("/api/audit?limit={}", args.limit))
                .await?;
            print_json(&val)
        }
    }
}

pub(super) async fn token(cmd: TokenCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        TokenCmd::List => {
            let val = client.get("/api/auth/tokens").await?;
            print_json(&val)
        }
        TokenCmd::Create(args) => {
            let val = client
                .post_json("/api/auth/tokens", &json!({ "name": args.name }))
                .await?;
            print_json(&val)
        }
        TokenCmd::Revoke(args) => {
            let val = client
                .delete(&format!("/api/auth/tokens/{}", args.id))
                .await?;
            print_json(&val)
        }
    }
}

pub(super) async fn var(cmd: VarCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        VarCmd::List => {
            let val = client.get("/api/vars").await?;
            print_json(&val)
        }
        VarCmd::Set { key, value, secret } => {
            let val = client
                .post_json(
                    "/api/vars",
                    &json!({ "key": key, "value": value, "is_secret": secret }),
                )
                .await?;
            print_json(&val)
        }
        VarCmd::Delete { key } => {
            let val = client.delete(&format!("/api/vars/{key}")).await?;
            print_json(&val)
        }
    }
}

pub(super) async fn session(cmd: SessionCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        SessionCmd::List => {
            let val = client.get("/api/auth/sessions").await?;
            print_json(&val)
        }
        SessionCmd::Revoke { hash } => {
            let val = client.delete(&format!("/api/auth/sessions/{hash}")).await?;
            print_json(&val)
        }
    }
}

pub(super) async fn stats(cmd: StatsCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        StatsCmd::Daily => {
            let val = client.get("/api/stats/daily").await?;
            print_json(&val)
        }
    }
}

pub(super) async fn hook(args: HookArgs, client: &ApiClient) -> Result<()> {
    let path = format!("/api/tasks/{}/hook", args.id);
    let val = match args.action.as_str() {
        "status" => client.get(&path).await?,
        "enable" => client.post_empty(&path).await?,
        "disable" => client.delete(&path).await?,
        other => anyhow::bail!("unknown hook action: {other} (use status | enable | disable)"),
    };
    print_json(&val)
}

pub(super) async fn maintenance(args: MaintenanceArgs, client: &ApiClient) -> Result<()> {
    let val = match args.action.as_str() {
        "status" => client.get("/api/maintenance").await?,
        "on" | "off" => {
            client
                .post_json(
                    "/api/maintenance",
                    &json!({ "enabled": args.action == "on" }),
                )
                .await?
        }
        other => anyhow::bail!("unknown maintenance action: {other} (use status | on | off)"),
    };
    print_json(&val)
}
