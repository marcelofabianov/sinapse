use std::path::PathBuf;
use std::sync::Arc;

use sysinfo::{
    CpuRefreshKind, Disks, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, System,
    UpdateKind,
};

use super::agents::{ProcessSample, attribute};
use super::counters::{RateMeter, disk_bytes, network_bytes};
use super::gpu::Gpu;
use super::{
    CpuMetrics, DiskMetrics, MemoryMetrics, NetworkMetrics, ProcessMetrics, Snapshot, sysfs,
};

/// Walking `/proc` is the expensive part, so it runs once per second.
const TICKS_PER_PROCESS_READ: u64 = 4;
const TICKS_PER_SPACE_READ: u64 = 120;

pub struct Collector {
    system: System,
    /// Kept apart from `system`: sysinfo divides process time by the time since
    /// the last CPU refresh, and sharing it would inflate the result fourfold.
    process_system: System,
    disks: Disks,
    gpu: Option<Gpu>,
    cpu_sensor: Option<PathBuf>,
    disk_sensor: Option<PathBuf>,
    disk_rate: RateMeter,
    network_rate: RateMeter,
    processes: ProcessMetrics,
    process_samples: Arc<Vec<ProcessSample>>,
    tick: u64,
}

impl Collector {
    pub fn new() -> Result<Self, sysinfo::Error> {
        let mut system = System::new()?;
        system.refresh_cpu_specifics(CpuRefreshKind::everything());
        Ok(Self {
            system,
            process_system: System::new()?,
            disks: Disks::new_with_refreshed_list()?,
            gpu: Gpu::detect(),
            cpu_sensor: sysfs::find_hwmon(&["k10temp", "coretemp"]),
            disk_sensor: sysfs::find_hwmon(&["nvme"]),
            disk_rate: RateMeter::new(disk_bytes()),
            network_rate: RateMeter::new(network_bytes()),
            processes: ProcessMetrics::default(),
            process_samples: Arc::default(),
            tick: 0,
        })
    }

    pub fn sample(&mut self) -> Snapshot {
        let processes_updated = self.tick.is_multiple_of(TICKS_PER_PROCESS_READ);
        if processes_updated {
            self.processes = self.read_processes();
        }
        if self.tick.is_multiple_of(TICKS_PER_SPACE_READ) {
            self.disks.refresh(true);
        }
        self.tick += 1;

        Snapshot {
            cpu: self.read_cpu(),
            memory: self.read_memory(),
            gpu: self.gpu.as_ref().and_then(Gpu::read),
            disk: self.read_disk(),
            network: self.read_network(),
            processes: self.processes.clone(),
            processes_updated,
        }
    }

    /// The processes behind the last snapshot, so `/proc` is walked only once.
    pub fn process_samples(&self) -> Arc<Vec<ProcessSample>> {
        Arc::clone(&self.process_samples)
    }

    fn read_cpu(&mut self) -> CpuMetrics {
        self.system
            .refresh_cpu_specifics(CpuRefreshKind::everything());
        let cpus = self.system.cpus();
        let count = cpus.len().max(1) as u64;
        CpuMetrics {
            name: cpus
                .first()
                .map(|cpu| cpu.brand().trim().to_owned())
                .unwrap_or_default(),
            usage: self.system.global_cpu_usage(),
            cores: cpus.iter().map(|cpu| cpu.usage()).collect(),
            frequency_mhz: cpus.iter().map(|cpu| cpu.frequency()).sum::<u64>() / count,
            temperature: self
                .cpu_sensor
                .as_ref()
                .and_then(|dir| sysfs::read_celsius(dir.join("temp1_input"))),
        }
    }

    fn read_memory(&mut self) -> MemoryMetrics {
        self.system
            .refresh_memory_specifics(MemoryRefreshKind::everything());
        MemoryMetrics {
            used: self.system.used_memory(),
            total: self.system.total_memory(),
            swap_used: self.system.used_swap(),
        }
    }

    fn read_disk(&mut self) -> DiskMetrics {
        let (read_per_second, written_per_second) = self.disk_rate.update(disk_bytes());
        let (used, total) = self.home_space();
        DiskMetrics {
            read_per_second,
            written_per_second,
            used,
            total,
            temperature: self
                .disk_sensor
                .as_ref()
                .and_then(|dir| sysfs::read_celsius(dir.join("temp1_input"))),
        }
    }

    fn read_network(&mut self) -> NetworkMetrics {
        let (received_per_second, sent_per_second) = self.network_rate.update(network_bytes());
        NetworkMetrics {
            received_per_second,
            sent_per_second,
        }
    }

    /// Space of the filesystem that holds the home folder.
    fn home_space(&self) -> (u64, u64) {
        let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
        self.disks
            .iter()
            .filter(|disk| home.starts_with(disk.mount_point()))
            .max_by_key(|disk| disk.mount_point().as_os_str().len())
            .map_or((0, 0), |disk| {
                let total = disk.total_space();
                (total.saturating_sub(disk.available_space()), total)
            })
    }

    fn read_processes(&mut self) -> ProcessMetrics {
        self.process_system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        let cores = self.system.cpus().len().max(1) as f32;
        let samples: Vec<ProcessSample> = self
            .process_system
            .processes()
            .values()
            .map(|process| ProcessSample {
                pid: process.pid().as_u32(),
                parent: process.parent().map(|pid| pid.as_u32()),
                name: process.name().to_string_lossy().into_owned(),
                command: process
                    .cmd()
                    .iter()
                    .map(|arg| arg.to_string_lossy().into_owned())
                    .collect(),
                cpu: process.cpu_usage() / cores,
                memory: process.memory(),
                run_seconds: process.run_time(),
            })
            .collect();
        let (agents, own) = attribute(&samples, std::process::id());
        self.process_samples = Arc::new(samples);
        ProcessMetrics { agents, own }
    }
}
