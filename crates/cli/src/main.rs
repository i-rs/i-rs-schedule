mod args;
mod client;
mod commands;

use crate::args::Cli;
use crate::client::ApiClient;
use clap::Parser;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err:#}");
            ExitCode::FAILURE
        }
    }
}

async fn run() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let client = ApiClient::new(&cli.server, cli.token.as_deref())?;
    commands::dispatch(cli.command, &client).await
}
