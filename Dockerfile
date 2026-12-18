# syntax=docker/dockerfile:1

# ---------- 构建阶段 ----------
# 与运行阶段同基于 bookworm,避免 glibc 版本不一致。
FROM rust:1-slim-bookworm AS builder
WORKDIR /app

RUN apt-get update && \
    apt-get install -y --no-install-recommends build-essential && \
    rm -rf /var/lib/apt/lists/*

# 先复制依赖清单并编译空壳,把第三方依赖缓存在单独层里。
COPY Cargo.toml Cargo.lock ./
COPY crates/schedule/Cargo.toml crates/schedule/
COPY crates/cli/Cargo.toml crates/cli/
RUN mkdir -p crates/schedule/src crates/cli/src && \
    printf 'fn main() {}\n' > crates/schedule/src/main.rs && \
    printf 'fn main() {}\n' > crates/cli/src/main.rs && \
    cargo build --release --locked -p i-rs-schedule

# 复制真实源码,仅重新编译本项目(刷新 mtime,避免命中空壳产物)。
COPY crates ./crates
RUN find crates -name '*.rs' -exec touch {} + && \
    cargo build --release --locked -p i-rs-schedule

# ---------- 前端构建阶段 ----------
FROM node:22-bookworm-slim AS frontend-builder
WORKDIR /app/frontend

RUN npm install -g pnpm@11.17.0

COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile

COPY frontend/ ./
RUN pnpm build

# ---------- 运行阶段 ----------
FROM debian:bookworm-slim

# ca-certificates:HTTPS 通知/HTTP 任务校验证书;wget:容器健康检查
RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates wget && \
    rm -rf /var/lib/apt/lists/* && \
    groupadd --system --gid 10001 irs && \
    useradd --system --uid 10001 --gid irs --home-dir /app --shell /usr/sbin/nologin irs && \
    mkdir -p /app /data && \
    chown -R irs:irs /app /data

WORKDIR /app
COPY --from=builder /app/target/release/i-rs-schedule /usr/local/bin/irs-schedule
COPY --from=frontend-builder --chown=irs:irs /app/frontend/dist /app/dist

ENV SCHEDULE_PORT=3000 \
    SCHEDULE_DB=/data/schedule.db \
    STATIC_DIR=/app/dist \
    RUST_LOG=info

VOLUME ["/data"]
EXPOSE 3000
USER irs

# 独立运行时也具备探活能力(compose 中会覆盖为等效配置)。
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD wget -qO- "http://127.0.0.1:${SCHEDULE_PORT}/healthz" >/dev/null || exit 1

ENTRYPOINT ["irs-schedule"]
