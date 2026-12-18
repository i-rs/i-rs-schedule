# syntax=docker/dockerfile:1
# i-rs-schedule 镜像：Rust 后端 + React 前端（由后端托管 SPA）。
# 用法：docker build -t i-rs-schedule:latest .
# 可覆盖基础镜像源：docker build --build-arg REGISTRY=... .

ARG REGISTRY=registry.cn-shenzhen.aliyuncs.com/pura

# ---------- builder (Rust) ----------
FROM ${REGISTRY}/rust:1.100-trixie AS builder
WORKDIR /build

# rsproxy 镜像源加速 crates 拉取
COPY docker/config.toml /usr/local/cargo/config.toml

COPY Cargo.toml Cargo.lock ./
COPY crates ./crates

ARG TARGETARCH
RUN --mount=type=cache,id=i-rs-schedule-target-${TARGETARCH},target=/build/target,sharing=locked \
    --mount=type=cache,id=i-rs-cargo-registry,target=/usr/local/cargo/registry,sharing=locked \
    cargo build --release --workspace --locked \
    && mkdir -p /out \
    && cp target/release/i-rs-schedule /out/app \
    && cp target/release/i-rs-schedule-cli /out/cli

# ---------- frontend (Node/pnpm) ----------
FROM ${REGISTRY}/node:24.24-alpine3.24 AS frontend-builder
WORKDIR /build/frontend
ENV CI=true

RUN npm install -g pnpm@11.17.0

COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
# store 在 cache mount 中,node_modules 用 copy 导入,避免硬链接在 mount 卸载后失效
RUN --mount=type=cache,id=i-rs-pnpm-store,target=/root/.local/share/pnpm/store,sharing=locked \
    pnpm install --frozen-lockfile --package-import-method=copy

COPY frontend/ ./
RUN pnpm build

# ---------- runner ----------
FROM ${REGISTRY}/debian:trixie
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata wget \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --gid 10001 irs \
    && useradd --uid 10001 --gid irs --no-create-home --shell /usr/sbin/nologin irs \
    && mkdir -p /app /data \
    && chown -R irs:irs /app /data

WORKDIR /app
COPY --from=builder /out/app /app/app
COPY --from=builder /out/cli /usr/local/bin/i-rs-schedule-cli
COPY --from=frontend-builder --chown=irs:irs /build/frontend/dist /app/dist
COPY docker/entrypoint.sh /usr/local/bin/entrypoint.sh
RUN chmod 755 /usr/local/bin/entrypoint.sh

ENV SCHEDULE_HOST=0.0.0.0 \
    SCHEDULE_PORT=3000 \
    SCHEDULE_DB=/data/schedule.db \
    STATIC_DIR=/app/dist \
    RUST_LOG=info

VOLUME ["/data"]
EXPOSE 3000
USER irs

# 独立运行时也具备探活能力(compose 中会覆盖为等效配置)。
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD wget -qO- "http://127.0.0.1:${SCHEDULE_PORT}/healthz" >/dev/null || exit 1

ENTRYPOINT ["/usr/local/bin/entrypoint.sh"]
