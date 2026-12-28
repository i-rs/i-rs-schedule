use crate::db::{Db, ScheduleConfig, Task};
use crate::executor::Executor;
use futures_util::StreamExt;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_util::time::delay_queue::{self, DelayQueue};

pub enum ControlCmd {
    Add(Task),
    Remove(String),
    Update(Task),
    /// 维护模式开关:暂停期间到期任务不执行(cron 跳到下次,once 记 skipped)
    SetMaintenance(bool),
    Shutdown,
}

/// 维护模式进程内状态(API / healthz 共享;持久化在 settings 表,重启恢复)。
#[derive(Clone)]
pub struct Maintenance(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Maintenance {
    pub fn new(enabled: bool) -> Self {
        Self(std::sync::Arc::new(std::sync::atomic::AtomicBool::new(
            enabled,
        )))
    }

    pub fn enabled(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, std::sync::atomic::Ordering::Relaxed);
    }
}

pub struct Scheduler {
    queue: DelayQueue<Task>,
    keys: HashMap<String, delay_queue::Key>,
    join_set: tokio::task::JoinSet<()>,
    paused: bool,
}

impl Scheduler {
    pub fn new(paused: bool) -> Self {
        Self {
            queue: DelayQueue::new(),
            keys: HashMap::new(),
            join_set: tokio::task::JoinSet::new(),
            paused,
        }
    }

    pub fn load_tasks(&mut self, tasks: Vec<Task>) {
        for task in tasks {
            self.insert(task);
        }
    }

    /// 幂等插入:同一任务重复 Add/Update 会先移除旧队列项;
    /// 禁用任务不入队,过期 once 任务跳过(与 next_run_at 语义一致)。
    pub fn insert(&mut self, task: Task) {
        self.remove(&task.id);
        if !task.enabled {
            return;
        }
        let tz = crate::schedule::parse_timezone(&task.timezone);
        let Some(delay) = task.schedule.remaining_delay(&task.created_at, tz) else {
            tracing::info!(
                task_id = %task.id,
                name = %task.name,
                "skipping expired once-task"
            );
            return;
        };
        let key = self.queue.insert(task.clone(), delay);
        self.keys.insert(task.id.clone(), key);
    }

    pub fn remove(&mut self, id: &str) {
        if let Some(key) = self.keys.remove(id) {
            self.queue.remove(&key);
        }
    }

    pub fn update(&mut self, task: Task) {
        self.insert(task);
    }

    pub async fn run(
        mut self,
        mut cmd_rx: mpsc::UnboundedReceiver<ControlCmd>,
        executor: Arc<Executor>,
        db: Db,
    ) {
        loop {
            tokio::select! {
                Some(expired) = self.queue.next() => {
                    let task = expired.into_inner();

                    match &task.schedule {
                        ScheduleConfig::Once { .. } => {
                            self.keys.remove(&task.id);
                        }
                        ScheduleConfig::Cron { .. } => {
                            let tz = crate::schedule::parse_timezone(&task.timezone);
                            let next = task.schedule.next_delay(tz);
                            let key = self.queue.insert(task.clone(), next);
                            self.keys.insert(task.id.clone(), key);
                        }
                    }

                    if self.paused {
                        // 维护模式:到期不执行。cron 已重排到下次;once 错过记 skipped。
                        if matches!(task.schedule, ScheduleConfig::Once { .. }) {
                            let exec = executor.clone();
                            let db2 = db.clone();
                            let t2 = task.clone();
                            self.join_set.spawn(async move {
                                exec.record_skipped(&db2, &t2, "missed during maintenance").await;
                            });
                        }
                        tracing::info!(
                            task_id = %task.id,
                            name = %task.name,
                            "maintenance mode: task due but skipped"
                        );
                        continue;
                    }

                    tracing::debug!(task_id = %task.id, name = %task.name, "task due");

                    let exec = executor.clone();
                    let db = db.clone();
                    let task_clone = task.clone();

                    self.join_set.spawn(async move {
                        let _ = exec.execute_and_record(&db, &task_clone).await;
                    });
                }

                // 及时回收已完成的执行任务,避免 JoinSet 长期运行累积内存。
                Some(result) = self.join_set.join_next(), if !self.join_set.is_empty() => {
                    if let Err(err) = result {
                        tracing::warn!(error = %err, "scheduled execution task failed");
                    }
                }

                Some(cmd) = cmd_rx.recv() => {
                    match cmd {
                        ControlCmd::Add(task) => {
                            tracing::debug!(task_id = %task.id, "scheduler add");
                            self.insert(task);
                        }
                        ControlCmd::Remove(id) => {
                            tracing::debug!(task_id = %id, "scheduler remove");
                            self.remove(&id);
                        }
                        ControlCmd::Update(task) => {
                            tracing::debug!(task_id = %task.id, "scheduler update");
                            self.update(task);
                        }
                        ControlCmd::SetMaintenance(on) => {
                            tracing::info!("maintenance mode: {}", if on { "enabled" } else { "disabled" });
                            self.paused = on;
                        }
                        ControlCmd::Shutdown => {
                            tracing::info!(
                                "scheduler shutdown requested; draining in-flight executions"
                            );
                            break;
                        }
                    }
                }
            }
        }

        // 收到 Shutdown 后,等待在途 execution 完成(HTTP/shell 各自有超时,
        // 这里再加一个总 timeout 兜底,避免某个卡死的 task 拖住退出)。
        let drain = async { while self.join_set.join_next().await.is_some() {} };
        if tokio::time::timeout(Duration::from_secs(35), drain)
            .await
            .is_err()
        {
            tracing::warn!("shutdown drain timed out after 35s; aborting remaining tasks");
            self.join_set.abort_all();
        }
        tracing::info!("scheduler stopped");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::TaskType;

    fn task(id: &str, schedule: ScheduleConfig, enabled: bool) -> Task {
        let mut task = Task::new(id.into(), TaskType::Shell { cmd: "true".into() }, schedule);
        task.id = id.into();
        task.enabled = enabled;
        task
    }

    #[tokio::test]
    async fn insert_skips_disabled_and_clears_stale_entry() {
        let mut scheduler = Scheduler::new(false);
        let active = task(
            "t1",
            ScheduleConfig::Cron {
                expr: "0 0 * * * *".into(),
            },
            true,
        );
        scheduler.insert(active.clone());
        assert_eq!(scheduler.queue.len(), 1);

        let mut disabled = active;
        disabled.enabled = false;
        scheduler.insert(disabled);
        assert!(scheduler.queue.is_empty());
        assert!(scheduler.keys.is_empty());
    }

    #[tokio::test]
    async fn insert_deduplicates_same_task() {
        let mut scheduler = Scheduler::new(false);
        let cron = task(
            "t1",
            ScheduleConfig::Cron {
                expr: "0 0 * * * *".into(),
            },
            true,
        );
        scheduler.insert(cron.clone());
        scheduler.insert(cron);
        assert_eq!(scheduler.queue.len(), 1);
        assert_eq!(scheduler.keys.len(), 1);
    }

    #[tokio::test]
    async fn insert_skips_expired_once_task() {
        let mut scheduler = Scheduler::new(false);
        let mut once = task("o1", ScheduleConfig::Once { delay_secs: 60 }, true);
        once.created_at = "2020-01-01T00:00:00.000Z".into();
        scheduler.insert(once);
        assert!(scheduler.queue.is_empty());
        assert!(scheduler.keys.is_empty());
    }
}
