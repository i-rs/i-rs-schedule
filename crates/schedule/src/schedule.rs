use crate::db::Task;
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Duration;

/// 解析标准 cron 表达式(秒 分 时 日 月 周 [年])。
///
/// `cron` crate 的星期编号是 1=周日..7=周六,且不接受 0;标准 cron 是
/// 0/7=周日、1=周一..6=周六。这里先把周字段按标准语义展开成星期缩写
/// (cron crate 对名称的映射是正确的),再交给 crate 解析。
pub fn parse_cron(expr: &str) -> Result<cron::Schedule, String> {
    let trimmed = expr.trim();
    let parse_raw = || {
        trimmed
            .parse::<cron::Schedule>()
            .map_err(|e| format!("invalid cron expr {expr:?}: {e}"))
    };
    if trimmed.is_empty() || trimmed.starts_with('@') {
        return parse_raw();
    }
    let fields: Vec<&str> = trimmed.split_whitespace().collect();
    if fields.len() != 6 && fields.len() != 7 {
        return parse_raw();
    }
    // 无数字且无 `?` 的星期字段(*、名称、名称范围)与 cron crate 语义一致,
    // 直接解析避免分配与二次解析。
    let raw_dow = fields[5];
    if !raw_dow.bytes().any(|b| b.is_ascii_digit() || b == b'?') {
        return parse_raw();
    }
    let dow = normalize_dow(raw_dow).map_err(|e| format!("invalid cron expr {expr:?}: {e}"))?;
    let mut normalized: Vec<String> = fields.iter().map(|s| s.to_string()).collect();
    normalized[5] = dow;
    normalized
        .join(" ")
        .parse::<cron::Schedule>()
        .map_err(|e| format!("invalid cron expr {expr:?}: {e}"))
}

/// 将标准星期字段展开为 cron crate 可识别的星期名称列表。
fn normalize_dow(field: &str) -> Result<String, String> {
    const NAMES: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

    fn parse_day(tok: &str) -> Result<u32, String> {
        let lower = tok.trim().to_ascii_lowercase();
        let named = match lower.as_str() {
            "sun" | "sunday" => Some(0),
            "mon" | "monday" => Some(1),
            "tue" | "tues" | "tuesday" => Some(2),
            "wed" | "wednesday" => Some(3),
            "thu" | "thurs" | "thursday" => Some(4),
            "fri" | "friday" => Some(5),
            "sat" | "saturday" => Some(6),
            _ => None,
        };
        if let Some(d) = named {
            return Ok(d);
        }
        let n: u32 = lower
            .parse()
            .map_err(|_| format!("invalid day of week {tok:?}"))?;
        if n > 7 {
            return Err(format!("day of week out of range: {n}"));
        }
        Ok(n)
    }

    let field = field.trim();
    if field == "?" {
        return Ok("*".into());
    }
    let mut days = BTreeSet::new();
    for part in field.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err("empty day of week item".into());
        }
        let (base, step) = match part.split_once('/') {
            Some((base, step)) => {
                let step: u32 = step
                    .trim()
                    .parse()
                    .map_err(|_| format!("invalid day of week step {step:?}"))?;
                if step == 0 {
                    return Err("day of week step must be > 0".into());
                }
                (base.trim(), step)
            }
            None => (part, 1),
        };
        if base == "*" {
            for day in (0..7).step_by(step as usize) {
                days.insert(day);
            }
        } else if let Some((start, end)) = base.split_once('-') {
            let start = parse_day(start)?;
            let end = parse_day(end)?;
            if start > end {
                return Err(format!("invalid day of week range {base:?}"));
            }
            let mut day = start;
            while day <= end {
                days.insert(day % 7);
                day += step;
            }
        } else if step != 1 {
            return Err(format!("step is not allowed on single day {base:?}"));
        } else {
            days.insert(parse_day(base)? % 7);
        }
    }
    if days.len() == 7 {
        Ok("*".into())
    } else {
        Ok(days
            .iter()
            .map(|&d| NAMES[d as usize])
            .collect::<Vec<_>>()
            .join(","))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ScheduleConfig {
    Cron { expr: String },
    Once { delay_secs: u64 },
}

/// 解析 IANA 时区;无效值回退 UTC 并告警(防御绕过校验的写入)。
pub fn parse_timezone(s: &str) -> Tz {
    s.parse::<Tz>().unwrap_or_else(|_| {
        tracing::warn!(timezone = %s, "invalid timezone; falling back to UTC");
        chrono_tz::UTC
    })
}

/// 创建/更新时校验时区字符串。
pub fn validate_timezone(s: &str) -> Result<(), String> {
    s.parse::<Tz>()
        .map(|_| ())
        .map_err(|e| format!("invalid timezone {s:?}: {e}"))
}

impl ScheduleConfig {
    /// 计算到下一次触发的时间间隔(按任务时区)。
    ///
    /// cron 解析失败时回退到 1 小时并打 warn(防御 db 被直接写入绕过创建校验)。
    pub fn next_delay(&self, tz: Tz) -> Duration {
        match self {
            ScheduleConfig::Cron { expr } => match parse_cron(expr) {
                Ok(schedule) => {
                    let now = chrono::Utc::now();
                    match schedule.upcoming(tz).next() {
                        Some(next) => {
                            let delta = (next.with_timezone(&chrono::Utc) - now)
                                .num_milliseconds()
                                .max(0);
                            Duration::from_millis(delta as u64)
                        }
                        None => {
                            tracing::warn!(
                                expr = %expr,
                                "cron yielded no upcoming fire; retrying in 1h"
                            );
                            Duration::from_secs(3600)
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!(error = %e, expr = %expr, "cron parse failed; retrying in 1h");
                    Duration::from_secs(3600)
                }
            },
            ScheduleConfig::Once { delay_secs } => Duration::from_secs(*delay_secs),
        }
    }

    /// 启动加载时,根据任务创建时间计算剩余延迟;已过期则返回 None。
    pub fn remaining_delay(&self, created_at: &str, tz: Tz) -> Option<Duration> {
        match self {
            ScheduleConfig::Once { delay_secs } => match crate::db::parse_iso(created_at) {
                Some(created) => {
                    let now = chrono::Utc::now();
                    let elapsed = (now - created).num_seconds().max(0) as u64;
                    if elapsed >= *delay_secs {
                        None
                    } else {
                        Some(Duration::from_secs(*delay_secs - elapsed))
                    }
                }
                None => Some(Duration::from_secs(*delay_secs)),
            },
            ScheduleConfig::Cron { .. } => Some(self.next_delay(tz)),
        }
    }

    /// 校验调度配置是否合法。cron 表达式无效时返回错误信息。
    pub fn validate(&self) -> Result<(), String> {
        match self {
            ScheduleConfig::Cron { expr } => match parse_cron(expr) {
                Ok(_) => Ok(()),
                Err(e) => Err(e),
            },
            ScheduleConfig::Once { .. } => Ok(()),
        }
    }
}

/// 计算任务的下一次执行时间(UTC ISO 字符串);disabled / 已过期 once 返回 None。
pub fn next_run_at(task: &Task) -> Option<String> {
    if !task.enabled {
        return None;
    }
    let tz = parse_timezone(&task.timezone);
    match &task.schedule {
        ScheduleConfig::Cron { expr } => {
            let schedule = parse_cron(expr).ok()?;
            schedule.upcoming(tz).next().map(|t| {
                t.with_timezone(&chrono::Utc)
                    .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
            })
        }
        ScheduleConfig::Once { delay_secs } => {
            let created = crate::db::parse_iso(&task.created_at)?;
            let fire_at = created + chrono::Duration::seconds(*delay_secs as i64);
            if fire_at > chrono::Utc::now() {
                Some(fire_at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::{ScheduleConfig, TaskType};

    fn task(schedule: ScheduleConfig, timezone: &str, enabled: bool) -> Task {
        Task {
            id: "t1".into(),
            name: "test".into(),
            task_type: TaskType::Shell { cmd: "echo".into() },
            enabled,
            schedule,
            timezone: timezone.into(),
            timeout_secs: 30,
            max_retries: 0,
            max_concurrent: 1,
            trigger_task_ids: Vec::new(),
            tags: Vec::new(),
            hook_secret_hash: None,
            missed_alert: false,
            catchup: false,
            trigger_on: "success".into(),
            notify_type: "none".into(),
            notify_url: String::new(),
            created_at: crate::db::now_iso(),
            updated_at: crate::db::now_iso(),
        }
    }

    #[test]
    fn shanghai_9am_is_1am_utc() {
        // 上海时区的"每天 9 点"对应的下次触发应为 UTC 01:00
        let t = task(
            ScheduleConfig::Cron {
                expr: "0 0 9 * * *".into(),
            },
            "Asia/Shanghai",
            true,
        );
        let next = next_run_at(&t).unwrap();
        assert_eq!(next.get(11..13).unwrap(), "01");
    }

    #[test]
    fn utc_9am_is_9am_utc() {
        let t = task(
            ScheduleConfig::Cron {
                expr: "0 0 9 * * *".into(),
            },
            "UTC",
            true,
        );
        let next = next_run_at(&t).unwrap();
        assert_eq!(next.get(11..13).unwrap(), "09");
    }

    #[test]
    fn standard_dow_1_to_5_is_weekdays() {
        use chrono::TimeZone;
        let schedule = parse_cron("0 0 9 * * 1-5").unwrap();
        let start = chrono_tz::Asia::Shanghai
            .with_ymd_and_hms(2026, 12, 18, 0, 0, 0)
            .unwrap();
        let days: Vec<String> = schedule
            .after(&start)
            .take(5)
            .map(|t| t.format("%a").to_string())
            .collect();
        assert_eq!(days, ["Fri", "Mon", "Tue", "Wed", "Thu"]);
    }

    #[test]
    fn standard_dow_sunday_zero_and_seven() {
        use chrono::TimeZone;
        for expr in ["0 30 2 * * 0", "0 30 2 * * 7", "0 30 2 * * SUN"] {
            let schedule = parse_cron(expr).unwrap();
            let start = chrono_tz::Asia::Shanghai
                .with_ymd_and_hms(2026, 12, 18, 0, 0, 0)
                .unwrap();
            let next = schedule.after(&start).next().unwrap();
            assert_eq!(next.format("%a %H:%M").to_string(), "Sun 02:30");
        }
    }

    #[test]
    fn dow_normalization_supports_names_and_steps() {
        assert_eq!(normalize_dow("*").unwrap(), "*");
        assert_eq!(normalize_dow("?").unwrap(), "*");
        assert_eq!(normalize_dow("1-7").unwrap(), "*");
        assert_eq!(normalize_dow("*/2").unwrap(), "sun,tue,thu,sat");
        assert_eq!(normalize_dow("mon-fri").unwrap(), "mon,tue,wed,thu,fri");
        assert_eq!(normalize_dow("1,3,5").unwrap(), "mon,wed,fri");
        assert!(normalize_dow("8").is_err());
        assert!(normalize_dow("").is_err());
    }

    #[test]
    fn invalid_timezone_falls_back_to_utc() {
        assert_eq!(parse_timezone("Mars/Olympus"), chrono_tz::UTC);
    }

    #[test]
    fn validate_timezone_rejects_garbage() {
        assert!(validate_timezone("Asia/Shanghai").is_ok());
        assert!(validate_timezone("not-a-zone").is_err());
    }

    #[test]
    fn cron_validate_rejects_bad_expr() {
        assert!(
            ScheduleConfig::Cron {
                expr: "0 0 9 * * *".into()
            }
            .validate()
            .is_ok()
        );
        assert!(
            ScheduleConfig::Cron {
                expr: "garbage".into()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn next_run_at_respects_disabled_and_expired_once() {
        let mut t = task(ScheduleConfig::Once { delay_secs: 60 }, "UTC", true);
        // created_at 刚生成,delay 60s → 未来
        assert!(next_run_at(&t).is_some());
        // disabled → None
        t.enabled = false;
        assert!(next_run_at(&t).is_none());
        // once 已过期 → None
        t.enabled = true;
        t.created_at = "2020-01-01T00:00:00.000Z".into();
        assert!(next_run_at(&t).is_none());
    }
}
