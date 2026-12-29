mod agents;
mod collector;
mod counters;
mod gpu;
pub(crate) mod sysfs;

use std::time::Duration;

use serde::Serialize;

pub use agents::{AgentKind, AgentUsage, ProcessSample, Usage, usage_by_root};
pub use collector::Collector;
pub use gpu::GpuMetrics;

/// Hardware cadence. sysinfo needs at least 200 ms between CPU readings.
pub const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub cpu: CpuMetrics,
    pub memory: MemoryMetrics,
    pub gpu: Option<GpuMetrics>,
    pub disk: DiskMetrics,
    pub network: NetworkMetrics,
    pub processes: ProcessMetrics,
    /// True only in the samples where `processes` was read again.
    pub processes_updated: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuMetrics {
    pub name: String,
    pub usage: f32,
    pub cores: Vec<f32>,
    pub frequency_mhz: u64,
    pub temperature: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryMetrics {
    pub used: u64,
    pub total: u64,
    pub swap_used: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskMetrics {
    pub read_per_second: f64,
    pub written_per_second: f64,
    pub used: u64,
    pub total: u64,
    pub temperature: Option<f32>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkMetrics {
    pub received_per_second: f64,
    pub sent_per_second: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessMetrics {
    pub agents: Vec<AgentUsage>,
    /// What Sinapse itself costs, so the monitor never hides its own weight.
    pub own: Usage,
}
