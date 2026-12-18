mod ops;
mod task;

use crate::args::Command;
use crate::client::{ApiClient, print_json};
use anyhow::Result;

pub async fn dispatch(command: Command, client: &ApiClient) -> Result<()> {
    match command {
        Command::Task(cmd) => task::run(cmd, client).await,
        Command::Exec(cmd) => ops::exec(cmd, client).await,
        Command::Cron(cmd) => ops::cron(cmd, client).await,
        Command::Auth(cmd) => ops::auth(cmd, client).await,
        Command::Token(cmd) => ops::token(cmd, client).await,
        Command::Var(cmd) => ops::var(cmd, client).await,
        Command::Session(cmd) => ops::session(cmd, client).await,
        Command::Stats(cmd) => ops::stats(cmd, client).await,
        Command::Hook(args) => ops::hook(args, client).await,
        Command::Maintenance(args) => ops::maintenance(args, client).await,
        Command::Health => {
            let val = client.get("/healthz").await?;
            print_json(&val)
        }
        Command::Metrics => {
            let text = client.get_text("/metrics").await?;
            println!("{}", text.trim_end());
            Ok(())
        }
    }
}
