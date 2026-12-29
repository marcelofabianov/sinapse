use std::path::PathBuf;

use serde::Serialize;

use super::sysfs;

const MICROWATTS_PER_WATT: f32 = 1_000_000.0;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuMetrics {
    pub usage: f32,
    pub vram_used: u64,
    pub vram_total: u64,
    pub temperature: Option<f32>,
    pub watts: Option<f32>,
    pub watts_limit: Option<f32>,
    pub fan_rpm: Option<u64>,
}

/// AMD GPU exposed by the `amdgpu` driver.
pub struct Gpu {
    device: PathBuf,
    hwmon: Option<PathBuf>,
}

impl Gpu {
    pub fn detect() -> Option<Self> {
        let device = sysfs::children("/sys/class/drm")
            .into_iter()
            .map(|card| card.join("device"))
            .find(|device| device.join("gpu_busy_percent").exists())?;
        let hwmon = sysfs::children(device.join("hwmon")).into_iter().next();
        Some(Self { device, hwmon })
    }

    pub fn read(&self) -> Option<GpuMetrics> {
        let sensor = |file: &str| self.hwmon.as_ref().map(|dir| dir.join(file));
        let watts = |file: &str| {
            sensor(file)
                .and_then(sysfs::read_u64)
                .map(|value| value as f32 / MICROWATTS_PER_WATT)
        };
        Some(GpuMetrics {
            usage: sysfs::read_u64(self.device.join("gpu_busy_percent"))? as f32,
            vram_used: sysfs::read_u64(self.device.join("mem_info_vram_used"))?,
            vram_total: sysfs::read_u64(self.device.join("mem_info_vram_total"))?,
            temperature: sensor("temp1_input").and_then(sysfs::read_celsius),
            watts: watts("power1_average"),
            watts_limit: watts("power1_cap"),
            fan_rpm: sensor("fan1_input").and_then(sysfs::read_u64),
        })
    }
}
