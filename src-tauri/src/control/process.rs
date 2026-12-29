use std::collections::HashSet;

use crate::metrics::sysfs::{children, read_text};

/// Field 22 of `/proc/<pid>/stat`, in clock ticks since boot.
const START_TIME_AFTER_NAME: usize = 19;
const PARENT_AFTER_NAME: usize = 1;

pub fn start_time(pid: u32) -> Option<u64> {
    stat_field(
        &read_text(format!("/proc/{pid}/stat"))?,
        START_TIME_AFTER_NAME,
    )
}

/// The process name may contain spaces and parentheses, so fields are counted
/// from the last one.
fn stat_field(stat: &str, index: usize) -> Option<u64> {
    let (_, fields) = stat.rsplit_once(')')?;
    fields.split_whitespace().nth(index)?.parse().ok()
}

/// The process and everything below it, except Sinapse's own branch: opened
/// from a session's terminal, it must not limit itself.
pub fn family(root: u32) -> Vec<u32> {
    let parents: Vec<(u32, u32)> = children("/proc")
        .iter()
        .filter_map(|dir| {
            let pid = dir.file_name()?.to_str()?.parse().ok()?;
            let parent = stat_field(&read_text(dir.join("stat"))?, PARENT_AFTER_NAME)?;
            Some((pid, u32::try_from(parent).ok()?))
        })
        .collect();
    descendants(root, &parents, std::process::id())
}

fn descendants(root: u32, parents: &[(u32, u32)], own: u32) -> Vec<u32> {
    let mut seen = HashSet::from([root, own]);
    let mut found = vec![root];
    let mut next = 0;
    while let Some(&parent) = found.get(next) {
        next += 1;
        for (pid, _) in parents.iter().filter(|(_, above)| *above == parent) {
            if seen.insert(*pid) {
                found.push(*pid);
            }
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_fields_after_a_name_with_parentheses() {
        let stat = "42 (a) b) S 7 1 1 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 9001 0";
        assert_eq!(stat_field(stat, PARENT_AFTER_NAME), Some(7));
        assert_eq!(stat_field(stat, START_TIME_AFTER_NAME), Some(9001));
    }

    #[test]
    fn family_leaves_sinapse_out() {
        let parents = [(2, 1), (3, 2), (4, 3), (9, 2), (10, 9), (5, 1)];
        assert_eq!(descendants(2, &parents, 9), [2, 3, 4]);
    }
}
