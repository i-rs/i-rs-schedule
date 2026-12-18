const fs = require("node:fs");
const path = require("node:path");

// 以仓库根目录为 cwd，保证 config.toml、./data 与 ./logs 都解析到项目目录
const root = __dirname;
const logDir = path.join(root, "logs");
fs.mkdirSync(logDir, { recursive: true });

module.exports = {
  apps: [
    {
      name: "i-rs-schedule",
      script: path.join(root, "target/release/i-rs-schedule"),
      cwd: root,
      exec_interpreter: "none",
      exec_mode: "fork",
      instances: 1,
      autorestart: true,
      watch: false,
      max_memory_restart: "500M",
      kill_timeout: 10000,
      merge_logs: true,
      time: true,
      log_date_format: "YYYY-MM-DD HH:mm:ss Z",
      out_file: path.join(logDir, "i-rs-schedule-out.log"),
      error_file: path.join(logDir, "i-rs-schedule-error.log"),
      env: {
        RUST_LOG: process.env.RUST_LOG || "info",
      },
    },
  ],
};
