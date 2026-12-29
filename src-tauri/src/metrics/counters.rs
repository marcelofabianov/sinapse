//! Cumulative kernel counters (disk and network) turned into rates.

use std::path::Path;
use std::time::Instant;

use super::sysfs;

const SECTOR_BYTES: u64 = 512;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pair {
    pub incoming: u64,
    pub outgoing: u64,
}

pub struct RateMeter {
    previous: Pair,
    read_at: Instant,
}

impl RateMeter {
    pub fn new(initial: Pair) -> Self {
        Self {
            previous: initial,
            read_at: Instant::now(),
        }
    }

    pub fn update(&mut self, current: Pair) -> (f64, f64) {
        let now = Instant::now();
        let seconds = now.duration_since(self.read_at).as_secs_f64();
        let previous = std::mem::replace(&mut self.previous, current);
        self.read_at = now;
        (
            rate(previous.incoming, current.incoming, seconds),
            rate(previous.outgoing, current.outgoing, seconds),
        )
    }
}

/// A counter that went backwards (device removed) counts as zero, not a spike.
fn rate(previous: u64, current: u64, seconds: f64) -> f64 {
    if seconds <= 0.0 {
        return 0.0;
    }
    current.saturating_sub(previous) as f64 / seconds
}

/// Physical disks only: `zram` and device-mapper would count bytes twice.
pub fn disk_bytes() -> Pair {
    sum(sysfs::children("/sys/block").iter().filter_map(|disk| {
        disk.join("device")
            .exists()
            .then(|| parse_disk_stat(&sysfs::read_text(disk.join("stat"))?))
            .flatten()
    }))
}

/// Physical interfaces only: Docker bridges would count bytes twice.
pub fn network_bytes() -> Pair {
    sum(sysfs::children("/sys/class/net").iter().filter_map(|net| {
        net.join("device")
            .exists()
            .then(|| read_interface(net))
            .flatten()
    }))
}

fn read_interface(dir: &Path) -> Option<Pair> {
    Some(Pair {
        incoming: sysfs::read_u64(dir.join("statistics/rx_bytes"))?,
        outgoing: sysfs::read_u64(dir.join("statistics/tx_bytes"))?,
    })
}

fn parse_disk_stat(text: &str) -> Option<Pair> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    let sectors = |index: usize| fields.get(index)?.parse::<u64>().ok();
    Some(Pair {
        incoming: sectors(2)? * SECTOR_BYTES,
        outgoing: sectors(6)? * SECTOR_BYTES,
    })
}

fn sum(pairs: impl Iterator<Item = Pair>) -> Pair {
    pairs.fold(Pair::default(), |total, pair| Pair {
        incoming: total.incoming + pair.incoming,
        outgoing: total.outgoing + pair.outgoing,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rate_divides_by_elapsed_time() {
        assert_eq!(rate(1_000, 1_500, 0.25), 2_000.0);
    }

    #[test]
    fn rate_ignores_counter_reset_and_zero_time() {
        assert_eq!(rate(5_000, 10, 1.0), 0.0);
        assert_eq!(rate(0, 10, 0.0), 0.0);
    }

    #[test]
    fn disk_stat_uses_read_and_written_sectors() {
        let stat = "100 0 8 5 200 0 16 7 0 9 12";
        let expected = Pair {
            incoming: 4_096,
            outgoing: 8_192,
        };
        assert_eq!(parse_disk_stat(stat), Some(expected));
        assert_eq!(parse_disk_stat("1 2"), None);
    }
}
