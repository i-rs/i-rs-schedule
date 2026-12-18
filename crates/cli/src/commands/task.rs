use crate::args::*;
use crate::client::{ApiClient, print_json};
use anyhow::{Context, Result, bail};
use serde_json::{Value, json};

/// Parse `--headers` JSON object.
fn parse_headers(raw: Option<&str>) -> Result<Option<Value>> {
    match raw.map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(text) => {
            let value: Value =
                serde_json::from_str(text).context("--headers must be valid JSON")?;
            if !value.is_object() {
                bail!("--headers must be a JSON object");
            }
            Ok(Some(value))
        }
    }
}

fn normalize_ids(ids: Vec<String>) -> Vec<String> {
    ids.into_iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect()
}

fn non_empty_str<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

/// Client-side validation of the merged task payload; the server repeats it.
fn validate_payload(payload: &Value) -> Result<()> {
    let task_type = non_empty_str(payload, "task_type").unwrap_or("");
    let schedule_type = non_empty_str(payload, "schedule_type").unwrap_or("");
    if non_empty_str(payload, "name").is_none() {
        bail!("--name is required");
    }
    match task_type {
        "http" => {
            if non_empty_str(payload, "http_url").is_none() {
                bail!("--url is required for --type http");
            }
        }
        "shell" => {
            if non_empty_str(payload, "shell_cmd").is_none() {
                bail!("--cmd is required for --type shell");
            }
        }
        other => bail!("invalid task type: {other:?}"),
    }
    match schedule_type {
        "cron" => {
            if non_empty_str(payload, "cron_expr").is_none() {
                bail!("--cron is required for a cron task");
            }
        }
        "once" => {
            if payload.get("delay_secs").and_then(Value::as_u64).is_none() {
                bail!("--delay-secs is required for a one-shot task");
            }
        }
        other => bail!("invalid schedule type: {other:?}"),
    }
    let notify_type = non_empty_str(payload, "notify_type").unwrap_or("none");
    if notify_type != "none" && non_empty_str(payload, "notify_url").is_none() {
        bail!("--notify-url is required when --notify-type is not none");
    }
    Ok(())
}

fn build_add_payload(args: AddArgs) -> Result<Value> {
    let headers = parse_headers(args.headers.as_deref())?;
    let schedule_type = if args.delay_secs.is_some() {
        "once"
    } else {
        "cron"
    };
    let payload = json!({
        "name": args.name,
        "task_type": args.r#type,
        "schedule_type": schedule_type,
        "cron_expr": args.cron,
        "delay_secs": args.delay_secs,
        "http_method": args.method,
        "http_url": args.url,
        "http_headers": headers,
        "http_body": args.body,
        "shell_cmd": args.cmd,
        "timezone": args.timezone,
        "timeout_secs": args.timeout_secs,
        "max_retries": args.max_retries,
        "max_concurrent": args.max_concurrent,
        "trigger_task_ids": normalize_ids(args.trigger_task_ids),
        "tags": args.tags,
        "missed_alert": args.missed_alert,
        "catchup": args.catchup,
        "trigger_on": args.trigger_on,
        "notify_type": args.notify_type,
        "notify_url": args.notify_url,
        "enabled": args.enabled,
    });
    validate_payload(&payload)?;
    Ok(payload)
}

fn merge_update_payload(current: &Value, args: UpdateArgs) -> Result<Value> {
    let headers = parse_headers(args.headers.as_deref())?;
    let task_type = current
        .pointer("/task_type/type")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("invalid task data: missing task_type.type"))?;
    let schedule_type = current
        .pointer("/schedule/type")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("invalid task data: missing schedule.type"))?;
    let mut payload = json!({
        "name": current["name"],
        "task_type": task_type,
        "schedule_type": schedule_type,
        "timezone": current["timezone"],
        "timeout_secs": current["timeout_secs"],
        "max_retries": current["max_retries"],
        "max_concurrent": current["max_concurrent"],
        "trigger_task_ids": current["trigger_task_ids"],
        "tags": current["tags"],
        "missed_alert": current["missed_alert"],
        "catchup": current["catchup"],
        "enabled": current["enabled"],
        "notify_type": current["notify_type"],
        "notify_url": current["notify_url"],
        "trigger_on": current["trigger_on"],
    });
    if schedule_type == "cron" {
        payload["cron_expr"] = current
            .pointer("/schedule/expr")
            .cloned()
            .unwrap_or(Value::Null);
    } else {
        payload["delay_secs"] = current
            .pointer("/schedule/delay_secs")
            .cloned()
            .unwrap_or(Value::Null);
    }
    if task_type == "http" {
        payload["http_method"] = current
            .pointer("/task_type/method")
            .cloned()
            .unwrap_or(Value::Null);
        payload["http_url"] = current
            .pointer("/task_type/url")
            .cloned()
            .unwrap_or(Value::Null);
        if let Some(body) = current.pointer("/task_type/body").filter(|v| v.is_string()) {
            payload["http_body"] = body.clone();
        }
        if let Some(hdrs) = current
            .pointer("/task_type/headers")
            .filter(|v| v.as_object().is_some_and(|m| !m.is_empty()))
        {
            payload["http_headers"] = hdrs.clone();
        }
    } else {
        payload["shell_cmd"] = current
            .pointer("/task_type/cmd")
            .cloned()
            .unwrap_or(Value::Null);
    }

    if let Some(v) = args.name {
        payload["name"] = Value::String(v);
    }
    if let Some(v) = args.task_type {
        payload["task_type"] = Value::String(v);
    }
    if let Some(v) = args.cron {
        payload["schedule_type"] = Value::String("cron".into());
        payload["cron_expr"] = Value::String(v);
        if let Some(obj) = payload.as_object_mut() {
            obj.remove("delay_secs");
        }
    }
    if let Some(v) = args.delay_secs {
        payload["schedule_type"] = Value::String("once".into());
        payload["delay_secs"] = Value::from(v);
        if let Some(obj) = payload.as_object_mut() {
            obj.remove("cron_expr");
        }
    }
    if let Some(v) = args.url {
        payload["http_url"] = Value::String(v);
    }
    if let Some(v) = args.method {
        payload["http_method"] = Value::String(v);
    }
    if let Some(v) = headers {
        payload["http_headers"] = v;
    } else if args.headers.is_some() {
        // Empty --headers clears existing headers.
        if let Some(obj) = payload.as_object_mut() {
            obj.remove("http_headers");
        }
    }
    if let Some(v) = args.body {
        payload["http_body"] = Value::String(v);
    }
    if let Some(v) = args.cmd {
        payload["shell_cmd"] = Value::String(v);
    }
    if let Some(v) = args.timezone {
        payload["timezone"] = Value::String(v);
    }
    if let Some(v) = args.timeout_secs {
        payload["timeout_secs"] = Value::from(v);
    }
    if let Some(v) = args.max_retries {
        payload["max_retries"] = Value::from(v);
    }
    if let Some(v) = args.max_concurrent {
        payload["max_concurrent"] = Value::from(v);
    }
    if let Some(v) = args.tags {
        payload["tags"] = json!(v);
    }
    if let Some(v) = args.missed_alert {
        payload["missed_alert"] = Value::Bool(v);
    }
    if let Some(v) = args.catchup {
        payload["catchup"] = Value::Bool(v);
    }
    if let Some(v) = args.trigger_task_ids {
        payload["trigger_task_ids"] = json!(normalize_ids(v));
    }
    if let Some(v) = args.trigger_on {
        payload["trigger_on"] = Value::String(v);
    }
    if let Some(v) = args.notify_type {
        payload["notify_type"] = Value::String(v.clone());
        if v == "none" {
            payload["notify_url"] = Value::String(String::new());
        }
    }
    if let Some(v) = args.notify_url {
        payload["notify_url"] = Value::String(v);
    }
    if let Some(v) = args.enabled {
        payload["enabled"] = Value::Bool(v);
    }

    validate_payload(&payload)?;
    Ok(payload)
}

pub async fn run(cmd: TaskCmd, client: &ApiClient) -> Result<()> {
    match cmd {
        TaskCmd::Add(args) => {
            let payload = build_add_payload(args)?;
            let val = client.post_json("/api/tasks", &payload).await?;
            print_json(&val)
        }
        TaskCmd::Update(args) => {
            let id = args.id.clone();
            let env = client.get(&format!("/api/tasks/{id}")).await?;
            let current = env
                .get("data")
                .filter(|v| !v.is_null())
                .ok_or_else(|| anyhow::anyhow!("task not found: {id}"))?;
            let payload = merge_update_payload(current, args)?;
            let val = client
                .put_json(&format!("/api/tasks/{id}"), &payload)
                .await?;
            print_json(&val)
        }
        TaskCmd::List(args) => {
            let env = client.get("/api/tasks").await?;
            let tasks = env
                .get("data")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            let filtered: Vec<Value> = tasks
                .into_iter()
                .filter(|task| {
                    args.enabled
                        .is_none_or(|enabled| task["enabled"].as_bool() == Some(enabled))
                })
                .filter(|task| {
                    args.tag.as_ref().is_none_or(|tag| {
                        task["tags"].as_array().is_some_and(|tags| {
                            tags.iter().any(|t| t.as_str() == Some(tag.as_str()))
                        })
                    })
                })
                .collect();
            print_json(&json!(filtered))
        }
        TaskCmd::Show(args) => {
            let val = client.get(&format!("/api/tasks/{}", args.id)).await?;
            print_json(&val)
        }
        TaskCmd::Rm(args) => {
            let val = client.delete(&format!("/api/tasks/{}", args.id)).await?;
            print_json(&val)
        }
        TaskCmd::Enable(args) => {
            let val = client
                .post_empty(&format!("/api/tasks/{}/enable", args.id))
                .await?;
            print_json(&val)
        }
        TaskCmd::Disable(args) => {
            let val = client
                .post_empty(&format!("/api/tasks/{}/disable", args.id))
                .await?;
            print_json(&val)
        }
        TaskCmd::Run(args) => {
            let val = client
                .post_empty(&format!("/api/tasks/{}/run", args.id))
                .await?;
            print_json(&val)
        }
        TaskCmd::Stats(args) => {
            let val = client.get(&format!("/api/tasks/{}/stats", args.id)).await?;
            print_json(&val)
        }
        TaskCmd::NotifyTest(args) => {
            let val = client
                .post_empty(&format!("/api/tasks/{}/notify-test", args.id))
                .await?;
            print_json(&val)
        }
        TaskCmd::Batch(args) => {
            let val = client
                .post_json(
                    "/api/tasks/batch",
                    &json!({ "action": args.action, "ids": normalize_ids(args.ids) }),
                )
                .await?;
            print_json(&val)
        }
        TaskCmd::Export(args) => {
            let env = client.get("/api/export/tasks").await?;
            let data = env.get("data").cloned().unwrap_or(Value::Null);
            match args.file {
                Some(file) => {
                    let text = serde_json::to_string_pretty(&data)?;
                    std::fs::write(&file, text).with_context(|| format!("write {file}"))?;
                    eprintln!("exported to {file}");
                    Ok(())
                }
                None => print_json(&data),
            }
        }
        TaskCmd::Import(args) => {
            let text = std::fs::read_to_string(&args.file).context("read import file")?;
            let payload: Value =
                serde_json::from_str(&text).context("import file must be valid JSON")?;
            let val = client.post_json("/api/import/tasks", &payload).await?;
            print_json(&val)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn add_args() -> AddArgs {
        AddArgs {
            name: "job".into(),
            r#type: "http".into(),
            cron: Some("0 */5 * * * *".into()),
            delay_secs: None,
            url: Some("https://example.com/hook".into()),
            method: "POST".into(),
            headers: Some(r#"{"X-Test":"1"}"#.into()),
            body: Some("{}".into()),
            cmd: None,
            timeout_secs: 30,
            max_retries: 0,
            max_concurrent: 1,
            tags: vec!["prod".into()],
            missed_alert: false,
            catchup: false,
            trigger_task_ids: vec!["a".into(), " ".into(), "b".into()],
            trigger_on: "success".into(),
            timezone: "UTC".into(),
            notify_type: "none".into(),
            notify_url: String::new(),
            enabled: None,
        }
    }

    fn update_args(id: &str) -> UpdateArgs {
        UpdateArgs {
            id: id.into(),
            name: None,
            task_type: None,
            cron: None,
            delay_secs: None,
            url: None,
            method: None,
            headers: None,
            body: None,
            cmd: None,
            timezone: None,
            timeout_secs: None,
            max_retries: None,
            max_concurrent: None,
            tags: None,
            missed_alert: None,
            catchup: None,
            trigger_task_ids: None,
            trigger_on: None,
            notify_type: None,
            notify_url: None,
            enabled: None,
        }
    }

    #[test]
    fn add_payload_validates_and_normalizes() {
        let payload = build_add_payload(add_args()).unwrap();
        assert_eq!(payload["schedule_type"], "cron");
        assert_eq!(payload["http_headers"], json!({"X-Test": "1"}));
        assert_eq!(payload["trigger_task_ids"], json!(["a", "b"]));

        let mut bad_headers = add_args();
        bad_headers.headers = Some("not json".into());
        assert!(build_add_payload(bad_headers).is_err());

        let mut missing_url = add_args();
        missing_url.url = None;
        assert!(build_add_payload(missing_url).is_err());
    }

    #[test]
    fn update_merges_current_task_and_overrides() {
        let current = json!({
            "name": "old",
            "task_type": {"type": "http", "method": "GET", "url": "https://old.example", "body": null, "headers": {}},
            "schedule": {"type": "cron", "expr": "0 0 * * * *"},
            "timezone": "UTC",
            "timeout_secs": 30,
            "max_retries": 0,
            "max_concurrent": 1,
            "trigger_task_ids": ["downstream"],
            "tags": ["prod"],
            "missed_alert": false,
            "catchup": false,
            "enabled": true,
            "trigger_on": "failure",
            "notify_type": "none",
            "notify_url": ""
        });
        let mut args = update_args("t1");
        args.timezone = Some("Asia/Shanghai".into());
        args.cron = Some("0 */10 * * * *".into());
        args.trigger_task_ids = Some(vec![]);
        args.trigger_on = Some("success".into());
        let payload = merge_update_payload(&current, args).unwrap();
        assert_eq!(payload["timezone"], "Asia/Shanghai");
        assert_eq!(payload["cron_expr"], "0 */10 * * * *");
        assert_eq!(payload["http_url"], "https://old.example");
        assert_eq!(payload["trigger_task_ids"], json!([]));
        assert_eq!(payload["trigger_on"], "success");
    }

    #[test]
    fn update_clears_notify_url_when_disabling_notifications() {
        let current = json!({
            "name": "t",
            "task_type": {"type": "shell", "cmd": "echo ok"},
            "schedule": {"type": "once", "delay_secs": 60},
            "timezone": "UTC",
            "timeout_secs": 30,
            "max_retries": 0,
            "max_concurrent": 1,
            "trigger_task_ids": [],
            "tags": [],
            "missed_alert": false,
            "catchup": false,
            "enabled": true,
            "trigger_on": "success",
            "notify_type": "webhook",
            "notify_url": "https://hook.example"
        });
        let mut args = update_args("t1");
        args.notify_type = Some("none".into());
        let payload = merge_update_payload(&current, args).unwrap();
        assert_eq!(payload["notify_url"], "");
        assert_eq!(payload["delay_secs"], 60);
    }
}
