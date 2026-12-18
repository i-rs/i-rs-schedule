#!/usr/bin/env bash
# 构建 i-rs-schedule 镜像（Rust 后端 + React 前端静态产物）。
# 用法: ./scripts/build.sh [tag] [arch...]
# 例:   ./scripts/build.sh                  -> i-rs-schedule:latest (arm64+amd64)
#       ./scripts/build.sh v0.12.0           -> i-rs-schedule:v0.12.0
#       ./scripts/build.sh latest arm64      -> 仅 arm64（本机最快）
set -euo pipefail

cd "$(dirname "$0")/.."

TAG="${1:-latest}"
REGISTRY="${IRS_REGISTRY:-registry.cn-shenzhen.aliyuncs.com/pura}"

shift || true
ARCHS=("$@")
if [[ ${#ARCHS[@]} -eq 0 ]]; then
  ARCHS=(arm64 amd64)
fi

IMAGE="i-rs-schedule:${TAG}"
echo ">>> 构建 ${IMAGE} (arch: ${ARCHS[*]}, registry: ${REGISTRY}) ..."

if command -v container >/dev/null 2>&1; then
  ARGS=(-f Dockerfile --build-arg "REGISTRY=${REGISTRY}" -t "${IMAGE}" .)
  for a in "${ARCHS[@]}"; do
    ARGS+=(--arch "$a")
  done
  container build \
    --cpus "${IRS_BUILDER_CPUS:-4}" \
    --memory "${IRS_BUILDER_MEMORY:-6G}" \
    "${ARGS[@]}"
elif command -v docker >/dev/null 2>&1; then
  # docker buildx --load 只能加载单架构镜像；多架构时按宿主架构构建
  if [[ ${#ARCHS[@]} -eq 1 ]]; then
    docker buildx build --load \
      --platform "linux/${ARCHS[0]}" \
      -f Dockerfile \
      --build-arg "REGISTRY=${REGISTRY}" \
      -t "${IMAGE}" .
  else
    echo ">>> docker buildx --load 仅支持单架构，按宿主架构构建" >&2
    docker buildx build --load \
      -f Dockerfile \
      --build-arg "REGISTRY=${REGISTRY}" \
      -t "${IMAGE}" .
  fi
else
  echo "未找到 container 或 docker CLI" >&2
  exit 1
fi

echo ">>> 完成: ${IMAGE}"
