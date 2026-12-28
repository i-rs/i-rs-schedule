use clap::{ArgGroup, Args, Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "i-rs-cli",
    version,
    about = "CLI for i-rs-schedule task management"
)]
pub struct Cli {
    /// Server base URL (env: SCHEDULE_SERVER)
    #[arg(
        long,
        global = true,
        env = "SCHEDULE_SERVER",
        default_value = "http://localhost:3000"
    )]
    pub server: String,

    /// API token (env: SCHEDULE_TOKEN; flag takes precedence)
    #[arg(long, global = true, env = "SCHEDULE_TOKEN", hide_env_values = true)]
    pub token: Option<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand, Debug)]
pub enum Command {
    /// Manage scheduled tasks
    #[command(subcommand)]
    Task(TaskCmd),

    /// Inspect execution records
    #[command(subcommand)]
    Exec(ExecCmd),

    /// Preview cron schedules
    #[command(subcommand)]
    Cron(CronCmd),

    /// Login and audit trail
    #[command(subcommand)]
    Auth(AuthCmd),

    /// Manage API tokens
    #[command(subcommand)]
    Token(TokenCmd),

    /// Manage global variables
    #[command(subcommand)]
    Var(VarCmd),

    /// Manage login sessions
    #[command(subcommand)]
    Session(SessionCmd),

    /// Execution statistics
    #[command(subcommand)]
    Stats(StatsCmd),

    /// Task webhook trigger: status | enable | disable
    Hook(HookArgs),

    /// Maintenance mode: status | on | off
    Maintenance(MaintenanceArgs),

    /// Server health check
    Health,

    /// Print Prometheus metrics
    Metrics,
}

#[derive(Subcommand, Debug)]
pub enum StatsCmd {
    /// Daily execution counts for the last 14 days
    Daily,
}

#[derive(Args, Debug)]
pub struct HookArgs {
    pub id: String,
    #[arg(value_parser = ["status", "enable", "disable"])]
    pub action: String,
}

#[derive(Args, Debug)]
pub struct MaintenanceArgs {
    #[arg(default_value = "status", value_parser = ["status", "on", "off"])]
    pub action: String,
}

#[derive(Subcommand, Debug)]
pub enum SessionCmd {
    /// List login sessions
    List,
    /// Revoke a session (token_hash from list)
    Revoke { hash: String },
}

#[derive(Subcommand, Debug)]
pub enum VarCmd {
    /// List variables (secret values are hidden)
    List,
    /// Set/update a variable
    Set {
        key: String,
        value: String,
        /// Mark as secret (API never echoes the value)
        #[arg(long, default_value_t = false)]
        secret: bool,
    },
    /// Delete a variable
    Delete { key: String },
}

#[allow(clippy::large_enum_variant)]
#[derive(Subcommand, Debug)]
pub enum TaskCmd {
    /// Create a task (exactly one of --cron / --delay-secs is required)
    Add(AddArgs),
    /// Update a task; unspecified fields keep their current values
    Update(UpdateArgs),
    /// List tasks
    List(ListArgs),
    /// Show a task
    Show(ShowArgs),
    /// Delete a task and its execution history
    Rm(RmArgs),
    /// Enable a task
    Enable(IdArgs),
    /// Disable a task
    Disable(IdArgs),
    /// Run a task immediately (waits for completion)
    Run(IdArgs),
    /// Task execution statistics
    Stats(IdArgs),
    /// Send a test notification
    NotifyTest(IdArgs),
    /// Bulk enable/disable/delete tasks
    Batch(BatchArgs),
    /// Export all tasks as JSON
    Export(ExportArgs),
    /// Import tasks from JSON
    Import(ImportArgs),
}

#[derive(Subcommand, Debug)]
pub enum ExecCmd {
    /// List executions (newest first)
    List(ExecListArgs),
    /// Show an execution record
    Show(IdArgs),
    /// Delete an execution record (running executions cannot be deleted)
    #[command(alias = "rm")]
    Delete(IdArgs),
    /// Delete multiple execution records (running executions are skipped)
    #[command(alias = "batch-rm", alias = "batch")]
    BatchDelete(ExecBatchArgs),
}

#[derive(Args, Debug)]
#[command(group(
    ArgGroup::new("schedule")
        .required(true)
        .multiple(false)
        .args(["cron", "delay_secs"])
))]
pub struct AddArgs {
    #[arg(long)]
    pub name: String,

    #[arg(long = "type", value_parser = ["http", "shell"])]
    pub r#type: String,

    /// 6-field cron expression (sec min hour dom month dow)
    #[arg(long)]
    pub cron: Option<String>,

    /// One-shot delay in seconds (alternative to --cron)
    #[arg(long)]
    pub delay_secs: Option<u64>,

    #[arg(long)]
    pub url: Option<String>,

    #[arg(long, default_value = "GET")]
    pub method: String,

    #[arg(long)]
    pub headers: Option<String>,

    #[arg(long)]
    pub body: Option<String>,

    #[arg(long)]
    pub cmd: Option<String>,

    #[arg(long, default_value_t = 30)]
    pub timeout_secs: u64,

    #[arg(long, default_value_t = 0)]
    pub max_retries: i64,

    /// Concurrency limit (0 = unlimited; overlapping runs skipped when reached)
    #[arg(long, default_value_t = 1)]
    pub max_concurrent: i64,

    /// Tags (comma separated)
    #[arg(long, value_delimiter = ',')]
    pub tags: Vec<String>,

    /// Missed-run alert: alert if a scheduled run never starts within 5 min
    #[arg(long, default_value_t = false)]
    pub missed_alert: bool,

    /// Catch-up: run a missed schedule once on startup (within 24h)
    #[arg(long, default_value_t = false)]
    pub catchup: bool,

    /// Downstream task ids (comma separated; alias: --trigger-on-success)
    #[arg(
        long = "trigger-task-ids",
        alias = "trigger-on-success",
        value_delimiter = ','
    )]
    pub trigger_task_ids: Vec<String>,

    #[arg(long, default_value = "success", value_parser = ["success", "failure", "always"])]
    pub trigger_on: String,

    #[arg(long, default_value = "UTC")]
    pub timezone: String,

    #[arg(long, default_value = "none", value_parser = ["none", "webhook", "feishu", "dingtalk"])]
    pub notify_type: String,

    #[arg(long, default_value = "")]
    pub notify_url: String,

    #[arg(long)]
    pub enabled: Option<bool>,
}

#[derive(Args, Debug)]
pub struct UpdateArgs {
    #[arg(long)]
    pub id: String,

    #[arg(long)]
    pub name: Option<String>,

    #[arg(long = "type", alias = "task-type", value_parser = ["http", "shell"])]
    pub task_type: Option<String>,

    #[arg(long, conflicts_with = "delay_secs")]
    pub cron: Option<String>,

    #[arg(long, conflicts_with = "cron")]
    pub delay_secs: Option<u64>,

    #[arg(long)]
    pub url: Option<String>,

    #[arg(long)]
    pub method: Option<String>,

    #[arg(long)]
    pub headers: Option<String>,

    #[arg(long)]
    pub body: Option<String>,

    #[arg(long)]
    pub cmd: Option<String>,

    #[arg(long)]
    pub timezone: Option<String>,

    #[arg(long)]
    pub timeout_secs: Option<u64>,

    #[arg(long)]
    pub max_retries: Option<i64>,

    #[arg(long)]
    pub max_concurrent: Option<i64>,

    #[arg(long, value_delimiter = ',')]
    pub tags: Option<Vec<String>>,

    #[arg(long)]
    pub missed_alert: Option<bool>,

    #[arg(long)]
    pub catchup: Option<bool>,

    /// Downstream task ids; pass empty string to clear (alias: --trigger-on-success)
    #[arg(
        long = "trigger-task-ids",
        alias = "trigger-on-success",
        value_delimiter = ','
    )]
    pub trigger_task_ids: Option<Vec<String>>,

    #[arg(long, value_parser = ["success", "failure", "always"])]
    pub trigger_on: Option<String>,

    #[arg(long, value_parser = ["none", "webhook", "feishu", "dingtalk"])]
    pub notify_type: Option<String>,

    #[arg(long)]
    pub notify_url: Option<String>,

    #[arg(long)]
    pub enabled: Option<bool>,
}

#[derive(Args, Debug)]
pub struct ListArgs {
    #[arg(long)]
    pub enabled: Option<bool>,

    /// Filter by tag (applied locally)
    #[arg(long)]
    pub tag: Option<String>,
}

#[derive(Args, Debug)]
pub struct BatchArgs {
    #[arg(long, value_parser = ["enable", "disable", "delete"])]
    pub action: String,

    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<String>,
}

#[derive(Args, Debug)]
pub struct ExportArgs {
    /// Write export JSON to a file instead of stdout
    #[arg(long)]
    pub file: Option<String>,
}

#[derive(Args, Debug)]
pub struct ImportArgs {
    #[arg(long)]
    pub file: String,
}

#[derive(Args, Debug)]
pub struct CronPreviewArgs {
    #[arg(long)]
    pub expr: String,

    #[arg(long, default_value = "UTC")]
    pub timezone: String,
}

#[derive(Args, Debug)]
pub struct LoginArgs {
    #[arg(long)]
    pub username: String,

    #[arg(long)]
    pub password: String,
}

#[derive(Args, Debug)]
pub struct AuditArgs {
    #[arg(long, default_value_t = 50)]
    pub limit: i64,
}

#[derive(Args, Debug)]
pub struct CreateTokenArgs {
    #[arg(long)]
    pub name: String,
}

#[derive(Args, Debug)]
pub struct ShowArgs {
    #[arg(long)]
    pub id: String,
}

#[derive(Args, Debug)]
pub struct RmArgs {
    #[arg(long)]
    pub id: String,
}

#[derive(Args, Debug)]
pub struct IdArgs {
    #[arg(long)]
    pub id: String,
}

#[derive(Args, Debug)]
pub struct ExecListArgs {
    #[arg(long)]
    pub task_id: Option<String>,

    /// Filter by status (success | failure | running | interrupted | skipped)
    #[arg(long, value_parser = ["success", "failure", "running", "interrupted", "skipped"])]
    pub status: Option<String>,

    /// Page size (1..=200)
    #[arg(long, default_value = "50")]
    pub limit: u32,

    /// Opaque cursor from a previous page's next_cursor
    #[arg(long)]
    pub cursor: Option<String>,
}

#[derive(Args, Debug)]
pub struct ExecBatchArgs {
    #[arg(long, required = true, value_delimiter = ',')]
    pub ids: Vec<String>,
}

#[derive(Subcommand, Debug)]
pub enum CronCmd {
    /// Show the next 5 fire times (UTC ISO)
    Preview(CronPreviewArgs),
}

#[derive(Subcommand, Debug)]
pub enum AuthCmd {
    /// Sign in with admin credentials to mint a 30-day session token
    Login(LoginArgs),
    /// Show recent audit entries
    Audit(AuditArgs),
}

#[derive(Subcommand, Debug)]
pub enum TokenCmd {
    /// List API tokens
    List,
    /// Create an API token (plaintext shown once)
    Create(CreateTokenArgs),
    /// Revoke an API token
    Revoke(IdArgs),
}
