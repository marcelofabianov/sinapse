//! CPU and memory limits through the user's own systemd, without root. Each
//! limited session gets a cgroup of its own, because terminals often share one.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use serde::{Deserialize, Serialize};

use super::process::family;
use super::{ControlError, Target};
use crate::metrics::sysfs::{read_text, read_u64};

const NORMAL_WEIGHT: u64 = 100;
const ECONOMY_WEIGHT: u64 = 10;
const CPU_PERCENTS: std::ops::RangeInclusive<u32> = 5..=95;
const MIN_MEMORY: u64 = 1024 * 1024 * 1024;
const REFUSED: ControlError = ControlError::Refused("limitar a sessão");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Limits {
    /// Yields the CPU whenever another program needs it.
    pub economy: bool,
    /// Share of the whole machine, like every other percentage in the panel.
    pub cpu_percent: Option<u32>,
    /// Above it the kernel slows the session down; it does not kill processes.
    pub memory_bytes: Option<u64>,
}

impl Limits {
    fn validate(&self) -> Result<(), ControlError> {
        let cpu = self
            .cpu_percent
            .is_none_or(|cpu| CPU_PERCENTS.contains(&cpu));
        let memory = self.memory_bytes.is_none_or(|bytes| bytes >= MIN_MEMORY);
        if cpu && memory {
            Ok(())
        } else {
            Err(ControlError::InvalidLimit)
        }
    }

    fn properties(&self, cores: u32) -> [String; 3] {
        let weight = if self.economy {
            ECONOMY_WEIGHT
        } else {
            NORMAL_WEIGHT
        };
        let quota = self
            .cpu_percent
            .map_or_else(String::new, |cpu| format!("{}%", cpu * cores));
        let memory = self
            .memory_bytes
            .map_or_else(|| "infinity".to_owned(), |bytes| bytes.to_string());
        [
            format!("CPUWeight={weight}"),
            format!("CPUQuota={quota}"),
            format!("MemoryHigh={memory}"),
        ]
    }
}

/// Read from the kernel, so it stays right after Sinapse restarts.
pub fn current(pid: u32) -> Limits {
    let Some(group) = own_group(pid) else {
        return Limits::default();
    };
    Limits {
        economy: read_u64(group.join("cpu.weight")).is_some_and(|weight| weight < NORMAL_WEIGHT),
        cpu_percent: read_text(group.join("cpu.max")).and_then(|text| cpu_percent(&text, cores())),
        memory_bytes: read_u64(group.join("memory.high")),
    }
}

pub fn apply(target: Target, limits: Limits) -> Result<(), ControlError> {
    limits.validate()?;
    target.check()?;
    let scope = scope_name(target);
    if own_group(target.pid).is_none() {
        if limits == Limits::default() {
            return Ok(());
        }
        create_scope(&scope, &family(target.pid))?;
    }
    // Children started while the group was being created stayed outside.
    let outside: Vec<u32> = family(target.pid)
        .into_iter()
        .filter(|pid| own_group(*pid).is_none())
        .collect();
    if !outside.is_empty() {
        // One of them may have just ended; the session itself is already inside.
        let _ = manager("AttachProcessesToUnit", "ssau", &[&scope, ""], &outside);
    }
    run(Command::new("systemctl")
        .args(["--user", "set-property", "--runtime", &scope])
        .args(limits.properties(cores())))
}

fn create_scope(scope: &str, pids: &[u32]) -> Result<(), ControlError> {
    let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
    let count = pids.len().to_string();
    let mut arguments = vec![
        scope,
        "fail",
        "2",
        "Slice",
        "s",
        "app.slice",
        "PIDs",
        "au",
        &count,
    ];
    arguments.extend(pids.iter().map(String::as_str));
    arguments.push("0");
    manager("StartTransientUnit", "ssa(sv)a(sa(sv))", &arguments, &[])
}

fn manager(
    method: &str,
    signature: &str,
    before: &[&str],
    pids: &[u32],
) -> Result<(), ControlError> {
    let mut command = Command::new("busctl");
    command
        .args(["--user", "--timeout=5", "call"])
        .args(["org.freedesktop.systemd1", "/org/freedesktop/systemd1"])
        .args(["org.freedesktop.systemd1.Manager", method, signature])
        .args(before);
    if !pids.is_empty() {
        command
            .arg(pids.len().to_string())
            .args(pids.iter().map(u32::to_string));
    }
    run(&mut command)
}

fn run(command: &mut Command) -> Result<(), ControlError> {
    let status = command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|_| REFUSED)?;
    if status.success() {
        Ok(())
    } else {
        Err(REFUSED)
    }
}

fn scope_name(target: Target) -> String {
    format!("sinapse-{}-{}.scope", target.pid, target.started)
}

fn own_group(pid: u32) -> Option<PathBuf> {
    let group = read_text(format!("/proc/{pid}/cgroup"))?;
    let path = group.strip_prefix("0::/")?;
    let name = path.rsplit('/').next()?;
    (name.starts_with("sinapse-") && name.ends_with(".scope"))
        .then(|| Path::new("/sys/fs/cgroup").join(path))
}

/// `cpu.max` is "<quota> <period>", or "max <period>" without a limit.
fn cpu_percent(text: &str, cores: u32) -> Option<u32> {
    let (quota, period) = text.split_once(' ')?;
    let quota: f64 = quota.parse().ok()?;
    let period: f64 = period.parse().ok()?;
    Some((quota / period / f64::from(cores) * 100.0).round() as u32)
}

fn cores() -> u32 {
    thread::available_parallelism().map_or(1, |cores| cores.get() as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percentages_are_of_the_whole_machine() {
        let limits = Limits {
            economy: true,
            cpu_percent: Some(50),
            memory_bytes: Some(MIN_MEMORY),
        };
        assert_eq!(
            limits.properties(12),
            ["CPUWeight=10", "CPUQuota=600%", "MemoryHigh=1073741824"]
        );
        assert_eq!(cpu_percent("600000 100000", 12), Some(50));
    }

    #[test]
    fn no_limit_resets_everything() {
        assert_eq!(
            Limits::default().properties(12),
            ["CPUWeight=100", "CPUQuota=", "MemoryHigh=infinity"]
        );
        assert_eq!(cpu_percent("max 100000", 12), None);
    }

    #[test]
    fn refuses_limits_that_would_freeze_the_session() {
        let cpu = Limits {
            cpu_percent: Some(0),
            ..Limits::default()
        };
        let memory = Limits {
            memory_bytes: Some(1),
            ..Limits::default()
        };
        assert_eq!(cpu.validate(), Err(ControlError::InvalidLimit));
        assert_eq!(memory.validate(), Err(ControlError::InvalidLimit));
    }
}
