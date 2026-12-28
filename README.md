# i-rs-schedule

Self-hosted task scheduler and job runner. Create cron or one-shot tasks that execute HTTP requests or shell commands. REST API, CLI, and web UI included.

## Architecture

```
┌────────────────────────────────────────────────────┐
│                   i-rs-schedule                     │
│  ┌─────────────┐  ┌──────────┐  ┌──────────────┐  │
│  │  Scheduler   │  │ Executor │  │   REST API   │  │
│  │ (DelayQueue) │──│ (HTTP/   │  │  (desirable) │  │
│  │              │  │  Shell)  │  │              │  │
│  └──────┬───────┘  └────┬─────┘  └──────┬───────┘  │
│         │               │               │          │
│         └───────┬───────┘               │          │
│                 ▼                       ▼          │
│           ┌──────────┐          ┌────────────┐     │
│           │  SQLite   │          │  CLI / Web │     │
│           └──────────┘          └────────────┘     │
└────────────────────────────────────────────────────┘
```

Rust workspace: `crates/schedule` (server) + `crates/cli` (CLI). React frontend in `frontend/`.

## Quick Start

```bash
# Terminal 1 — Backend
cargo run -p i-rs-schedule

# Terminal 2 — Frontend (optional)
cd frontend && pnpm install && pnpm dev
# Opens http://localhost:5173, proxies /api → backend

# CLI (without frontend)
cargo run -p i-rs-schedule-cli -- task add \
  --name healthcheck --type http --cron "0 */5 * * * *" \
  --url "https://example.com/health"
```

## Task Types

| Type | Config | Example |
|---|---|---|
| **HTTP** | Method, URL, Headers, Body | `GET https://api.example.com/status` |
| **Shell** | Command | `rm -rf /tmp/cache/*` |

## Scheduling

| Type | Config | Example |
|---|---|---|
| **Cron** | 6-field expression `sec min hour dom month dow` | `0 */5 * * * *` — every 5 minutes |
| **Once** | Delay in seconds | `3600` — fire after 1 hour |

### Cron Examples (6 fields: `sec min hour dom month dow`)

| Expression | Meaning |
|---|---|
| `0 */5 * * * *` | Every 5 minutes |
| `0 0 * * * *` | Every hour at :00 |
| `0 0 0 * * *` | Daily at midnight |
| `0 0 9 * * 1-5` | 9:00 AM Mon–Fri |
| `0 30 2 * * 0` | 2:30 AM every Sunday |

## API

All responses use envelope `{ code: 0, message: "ok", data: ... }`.

| Method | Path | Description |
|---|---|---|
| `POST` | `/api/tasks` | Create task |
| `GET` | `/api/tasks` | List all tasks |
| `GET` | `/api/tasks/:id` | Get task |
| `PUT` | `/api/tasks/:id` | Update task |
| `DELETE` | `/api/tasks/:id` | Delete task |
| `POST` | `/api/tasks/:id/enable` | Enable task |
| `POST` | `/api/tasks/:id/disable` | Disable task |
| `POST` | `/api/tasks/:id/run` | Run task immediately |
| `GET` | `/api/executions?task_id=&status=&limit=&cursor=` | Cursor-paginated executions (`data`: `{items, next_cursor, has_more}`; limit 1–200) |
| `GET` | `/api/executions/:id` | Get execution |
| `GET` | `/readyz` | Readiness probe (`200 ok`; `503` once shutdown begins) |

## CLI

```bash
i-rs-cli --server http://localhost:3000 task add \
  --name cleanup --type shell --cron "0 0 2 * * *" --cmd "rm -rf /tmp/*"

i-rs-cli task list [--enabled true] [--tag prod]
i-rs-cli task update --id <uuid> --cron "0 */10 * * * *"
i-rs-cli task run --id <uuid>
i-rs-cli task batch --action disable --ids <id1,id2>
i-rs-cli task rm --id <uuid>
i-rs-cli exec list --limit 20 [--status success] [--cursor <next_cursor>]
i-rs-cli exec delete --id <exec_id>
i-rs-cli exec batch-delete --ids <exec_id1,exec_id2>
i-rs-cli stats daily
i-rs-cli health
```

## Configuration

Copy [config.example.toml](config.example.toml) to `config.toml` in the working directory.
Environment variables (below) take precedence over the config file:

```bash
cp config.example.toml config.toml
```

```toml
db_path = "./data/schedule.db"
host = "127.0.0.1"
port = 3000
static_dir = "./frontend/dist"  # local source build; Docker uses /app/dist
retention_days = 30             # execution history retention, 0 = keep forever
# token = "change-me"           # enables Bearer auth when set
# admin_user = "admin"          # enables the login dialog when set (with admin_password)
# admin_password = "change-me"
# backup_dir = "./data/backups" # daily VACUUM INTO backups; unset disables backups
# notify_type = "feishu"        # global notification fallback (feishu/dingtalk/webhook)
# notify_url = "https://open.feishu.cn/open-apis/bot/v2/hook/xxx"
# notify_webhook_secret = "..." # HMAC-SHA256 secret for generic webhooks
```

See [config.example.toml](config.example.toml) for the full list with defaults.

## PM2 (local production)

```bash
# Build backend + frontend first
cargo build --release
(cd frontend && pnpm install --frozen-lockfile && pnpm build)

# Prepare config (edit token/admin credentials as needed)
cp config.example.toml config.toml

pm2 start ecosystem.config.js
pm2 save
pm2 logs i-rs-schedule
# Optional: start on boot
pm2 startup
```

`ecosystem.config.js` uses the repository root as `cwd`, so `config.toml`, `./data` and `./logs`
resolve there. `RUST_LOG` and other environment variables still override `config.toml`.

## Docker

```bash
docker compose up -d --build
# Web UI + API on http://localhost:3000, data persisted in the scheduler-data volume

# 或手动构建镜像(可覆盖基础镜像源)
docker build --build-arg REGISTRY=registry.cn-shenzhen.aliyuncs.com/pura -t i-rs-schedule:latest .

# 或使用构建/运行/推送脚本（container 优先，docker 回退，见 scripts/README.md）
./scripts/build.sh
./scripts/run.sh

# 容器内自带 CLI（默认已指向容器内 server）
docker exec -it i-rs-schedule i-rs-schedule-cli task list
```

## Environment Variables

| Variable | Default | Description |
|---|---|---|
| `SCHEDULE_DB` | `./data/schedule.db` | SQLite database path |
| `SCHEDULE_HOST` | `127.0.0.1` | Listen address (`0.0.0.0` in Docker) |
| `SCHEDULE_PORT` | `3000` | API server port |
| `SCHEDULE_SERVER` | `http://localhost:3000` | CLI server address |
| `SCHEDULE_TOKEN` | *(unset)* | API token; when set, all requests require `Authorization: Bearer <token>` |
| `RETENTION_DAYS` | `30` | Execution history retention; `0` keeps records forever |
| `MAX_OUTPUT_KB` | `64` | Persisted output cap per execution (head+tail kept with a truncation marker); `0` unlimited |
| `GLOBAL_MAX_CONCURRENCY` | `32` | Global concurrent execution limit (waits when full) |
| `BACKUP_DIR` | *(unset)* | Daily SQLite backup directory (`VACUUM INTO`); unset disables backups |
| `BACKUP_KEEP` | `7` | Backup files to keep (oldest pruned) |
| `CATCHUP_MAX_LAG_HOURS` | `24` | Max lookback for catch-up runs on startup (per-task `catchup` opt-in) |
| `NOTIFY_WEBHOOK_SECRET` | *(unset)* | HMAC-SHA256 secret for generic webhook notifications (`X-i-rs-Signature` header) |
| `STATIC_DIR` | `./dist` | Frontend build output directory; served as SPA when `index.html` exists |
| `RUST_LOG` | `info` | Log level (e.g. `i_rs_schedule=debug`) |

## Commands

```bash
# Rust
cargo build                   # Build all crates
cargo run -p i-rs-schedule    # Run scheduler server
cargo clippy --workspace      # Lint
cargo fmt                     # Format

# Frontend
cd frontend
pnpm dev                      # Dev server (proxies /api → :3000)
pnpm build                    # Production build
pnpm lint                     # Lint
```

## Tech Stack

**Backend:** Rust, tokio, desirable, rusqlite, cron, reqwest

**Frontend:** React 19, Vite 8, Tailwind CSS 4, Base UI, React Router, pnpm
