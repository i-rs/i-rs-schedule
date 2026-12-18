mod api;
mod app;
mod backup;
mod config;
mod db;
mod executor;
mod live;
mod metrics;
mod notify;
mod output;
mod schedule;
mod scheduler;
mod watchdog;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // desirable 3.9 已将客户端断开/排空阶段的连接错误降为 debug,无需额外过滤。
    tracing_subscriber::fmt::init();
    app::run().await
}
