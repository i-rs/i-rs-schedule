use anyhow::{Context, Result, bail};
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, USER_AGENT};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

/// Thin HTTP client for the scheduler API envelope `{code, message, data}`.
pub struct ApiClient {
    base: String,
    client: reqwest::Client,
}

impl ApiClient {
    pub fn new(base: &str, token: Option<&str>) -> Result<Self> {
        let base = base.trim().trim_end_matches('/');
        if base.is_empty() {
            bail!("server URL is empty");
        }
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        headers.insert(
            USER_AGENT,
            HeaderValue::from_static(concat!("i-rs-schedule-cli/", env!("CARGO_PKG_VERSION"))),
        );
        if let Some(token) = token.map(str::trim).filter(|t| !t.is_empty()) {
            let value = HeaderValue::from_str(&format!("Bearer {token}"))
                .context("invalid token characters")?;
            headers.insert(AUTHORIZATION, value);
        }
        let client = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .default_headers(headers)
            .build()?;
        Ok(Self {
            base: base.to_string(),
            client,
        })
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path)
    }

    pub async fn get(&self, path: &str) -> Result<Value> {
        self.send(self.client.get(self.url(path)), path).await
    }

    pub async fn post_empty(&self, path: &str) -> Result<Value> {
        self.send(self.client.post(self.url(path)), path).await
    }

    pub async fn post_json<T: Serialize + ?Sized>(&self, path: &str, body: &T) -> Result<Value> {
        self.send(self.client.post(self.url(path)).json(body), path)
            .await
    }

    pub async fn put_json<T: Serialize + ?Sized>(&self, path: &str, body: &T) -> Result<Value> {
        self.send(self.client.put(self.url(path)).json(body), path)
            .await
    }

    pub async fn delete(&self, path: &str) -> Result<Value> {
        self.send(self.client.delete(self.url(path)), path).await
    }

    async fn send(&self, request: reqwest::RequestBuilder, path: &str) -> Result<Value> {
        let resp = request
            .send()
            .await
            .with_context(|| format!("request failed: {path}"))?;
        let status = resp.status();
        let text = resp
            .text()
            .await
            .with_context(|| format!("read response from {path}"))?;
        match serde_json::from_str::<Value>(&text) {
            Ok(val) => {
                let code = val.get("code").and_then(Value::as_u64).unwrap_or(0);
                if code != 0 {
                    let msg = val
                        .get("message")
                        .and_then(Value::as_str)
                        .unwrap_or("unknown error");
                    bail!("error ({code}): {msg}");
                }
                if !status.is_success() {
                    bail!(
                        "unexpected response (HTTP {status}) from {path}: {}",
                        text.trim()
                    );
                }
                Ok(val)
            }
            Err(_) => bail!(
                "unexpected response (HTTP {status}) from {path}: {}",
                text.trim()
            ),
        }
    }

    /// Fetch a plain-text endpoint (e.g. `/metrics`).
    pub async fn get_text(&self, path: &str) -> Result<String> {
        let resp = self
            .client
            .get(self.url(path))
            .send()
            .await
            .with_context(|| format!("request failed: {path}"))?;
        let status = resp.status();
        let text = resp.text().await?;
        if !status.is_success() {
            bail!("HTTP {status}: {}", text.trim());
        }
        Ok(text)
    }
}

pub fn print_json(value: &Value) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
