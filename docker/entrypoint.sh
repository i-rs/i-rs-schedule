#!/bin/sh
# 以 root 启动时修正挂载卷权限(Apple container 命名卷默认为 root 所有),
# 然后降权到 irs(uid/gid 10001)运行服务;非 root 启动则直接运行。
set -eu

if [ "$(id -u)" = "0" ]; then
  mkdir -p /data
  chown -R 10001:10001 /data
  exec setpriv --reuid=10001 --regid=10001 --clear-groups /app/app "$@"
fi

exec /app/app "$@"
