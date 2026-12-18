#!/usr/bin/env bash
# 打 tag 并推送 i-rs-schedule 镜像到仓库。
# 用法: ./scripts/push.sh [tag]
# 例:   ./scripts/push.sh              -> 推送 latest + 当前 commit 短 hash
#       ./scripts/push.sh v0.12.0
set -euo pipefail

cd "$(dirname "$0")/.."

TAG="${1:-latest}"
REGISTRY="${IRS_REGISTRY:-registry.cn-shenzhen.aliyuncs.com/pura}"
SHORT_HASH="$(git rev-parse --short HEAD)"

if command -v container >/dev/null 2>&1; then
  CLI=(container image)
elif command -v docker >/dev/null 2>&1; then
  CLI=(docker image)
else
  echo "未找到 container 或 docker CLI" >&2
  exit 1
fi

TAGS=("${TAG}")
if [[ ! " ${TAGS[*]} " =~ " ${SHORT_HASH} " ]]; then
  TAGS+=("${SHORT_HASH}")
fi

LOCAL="i-rs-schedule:${TAG}"
for t in "${TAGS[@]}"; do
  REMOTE="${REGISTRY}/i-rs-schedule:${t}"
  echo ">>> tag ${LOCAL} -> ${REMOTE}"
  "${CLI[@]}" tag "${LOCAL}" "${REMOTE}"
  echo ">>> push ${REMOTE}"
  "${CLI[@]}" push "${REMOTE}"
done

echo ">>> 完成: ${REGISTRY}/i-rs-schedule:${TAGS[*]}"
