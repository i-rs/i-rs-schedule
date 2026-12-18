#!/usr/bin/env bash
# 运行 i-rs-schedule 容器（Web UI + API，端口 3000）。
# 用法: ./scripts/run.sh [--arch arm64|amd64] [--env-file 路径] [--tag 标签] [--port 端口] [--volume 卷名]
# 例:   ./scripts/run.sh
#       ./scripts/run.sh --env-file .env.prod
#       ./scripts/run.sh --arch arm64 --tag v0.12.0 --port 3001
set -euo pipefail

cd "$(dirname "$0")/.."

ARCH=""
ENV_FILE=""
TAG="latest"
PORT="${IRS_PORT:-3000}"
VOLUME="${IRS_DATA_VOLUME:-i-rs-schedule-data}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch)
      ARCH="${2:-}"
      shift 2
      ;;
    --env-file)
      ENV_FILE="${2:-}"
      if [[ -z "$ENV_FILE" || ! -f "$ENV_FILE" ]]; then
        echo "env-file 不存在: ${ENV_FILE}" >&2
        exit 1
      fi
      shift 2
      ;;
    --tag)
      TAG="${2:-}"
      shift 2
      ;;
    --port)
      PORT="${2:-}"
      shift 2
      ;;
    --volume)
      VOLUME="${2:-}"
      shift 2
      ;;
    *)
      echo "未知参数: $1" >&2
      echo "用法: $0 [--arch arm64|amd64] [--env-file 路径] [--tag 标签] [--port 端口] [--volume 卷名]" >&2
      exit 1
      ;;
  esac
done

IMAGE="i-rs-schedule:${TAG}"
NAME="${IRS_CONTAINER_NAME:-i-rs-schedule}"

if command -v container >/dev/null 2>&1; then
  if ! container volume inspect "$VOLUME" >/dev/null 2>&1; then
    container volume create "$VOLUME" >/dev/null
  fi
  # Apple container 命名卷默认 root 所有,以 root 启动由 entrypoint 修正 /data 权限后降权
  CMD=(container run -d --name "$NAME" --user 0:0 -p "${PORT}:3000" -v "${VOLUME}:/data")
  [[ -n "$ARCH" ]] && CMD+=(--arch "$ARCH")
elif command -v docker >/dev/null 2>&1; then
  CMD=(docker run -d --name "$NAME" -p "${PORT}:3000" -v "${VOLUME}:/data")
else
  echo "未找到 container 或 docker CLI" >&2
  exit 1
fi

if [[ -n "$ENV_FILE" ]]; then
  CMD+=(--env-file "$ENV_FILE")
fi
CMD+=("$IMAGE")

echo ">>> 启动 ${NAME}（镜像 ${IMAGE}，端口 ${PORT}，数据卷 ${VOLUME}）..."
"${CMD[@]}"
echo ">>> 已启动。日志: container logs -f ${NAME}（或 docker logs -f ${NAME}）"
