# 构建与运行脚本

本机优先使用 Apple `container` CLI，未安装时回退 `docker`。所有脚本需在仓库根目录执行。

## 脚本清单

| 脚本         | 用途                               |
| ------------ | ---------------------------------- |
| `build.sh`   | 构建 i-rs-schedule 镜像（多架构）  |
| `run.sh`     | 运行容器（Web UI + API，:3000）    |
| `push.sh`    | 打 tag 并推送镜像到仓库            |

## 构建镜像

```bash
# 默认 arm64 + amd64 双架构
./scripts/build.sh

# 指定 tag / 单架构（本机开发最快）
./scripts/build.sh v0.12.0
./scripts/build.sh latest arm64
```

产物：`i-rs-schedule:<tag>`。
基础镜像源（Rust / Node / Debian）默认 `registry.cn-shenzhen.aliyuncs.com/pura`，可用 `IRS_REGISTRY` 覆盖；
builder 资源可用 `IRS_BUILDER_CPUS` / `IRS_BUILDER_MEMORY` 调整。

> `docker` 回退分支的 `buildx --load` 只能加载单架构镜像，多架构时按宿主架构构建。

## 运行容器

```bash
# 运行（映射宿主 3000，数据持久化到 i-rs-schedule-data 卷）
./scripts/run.sh

# 使用生产环境变量文件（首次可从 .env.example 复制）/ 指定镜像 tag / 改端口
cp .env.example .env.prod
./scripts/run.sh --env-file .env.prod
./scripts/run.sh --tag v0.12.0 --port 3001

# 指定架构（Apple container）
./scripts/run.sh --arch arm64
```

容器内固定监听 `0.0.0.0:3000`，数据库位于 `/data/schedule.db`，前端静态产物位于 `/app/dist`
（`STATIC_DIR=/app/dist`）。可选环境变量见根目录 [README](../README.md#environment-variables)。

镜像内自带 CLI：`container exec i-rs-schedule i-rs-schedule-cli task list`（docker 同理）。

常用运行参数（可用变量覆盖）：

| 变量                  | 默认值               | 说明             |
| --------------------- | -------------------- | ---------------- |
| `IRS_PORT`            | `3000`               | 宿主映射端口     |
| `IRS_DATA_VOLUME`     | `i-rs-schedule-data` | 数据卷名         |
| `IRS_CONTAINER_NAME`  | `i-rs-schedule`      | 容器名           |

> 首次运行前请确保已构建对应 tag 的镜像（如 `./scripts/build.sh latest arm64` 或 `./scripts/build.sh`）。

## 推送镜像

```bash
# 同时推送 tag 与当前 commit 短 hash
./scripts/push.sh
./scripts/push.sh v0.12.0
```

目标仓库：`${IRS_REGISTRY}/i-rs-schedule:<tag>`。先 build 再 push，否则短 hash 与镜像内容不符。
