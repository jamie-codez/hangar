//! The guest's own CPU, disk and network counters for the Activity Monitor
//! (`kiri_proto::Stats`): /proc/stat, /proc/diskstats and /proc/net/dev as
//! the kernel counts them since boot. The parsers take a file's text, so the
//! tests run anywhere; `read` looks at the real files and gives 0 for any it
//! cannot read.

use std::collections::HashSet;
use std::path::Path;

/// What `read` found.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub cpu_busy_ticks: u64,
    pub cpu_total_ticks: u64,
    pub cpus: u64,
    pub disk_read_bytes: u64,
    pub disk_write_bytes: u64,
    pub net_rx_bytes: u64,
    pub net_tx_bytes: u64,
}

/// Sectors in diskstats are 512 bytes whatever the device's block size.
const SECTOR: u64 = 512;

/// /proc/stat: the `cpu` line's fields after its name are user, nice, system,
/// idle, iowait, irq, softirq, steal (guest time is already in user, so it is
/// left out). The busy share is the total less idle and iowait. The `cpuN`
/// lines count the CPUs. Returns (busy ticks, total ticks, cpus).
pub fn parse_stat(text: &str) -> (u64, u64, u64) {
    let (mut busy, mut total, mut cpus) = (0, 0, 0);
    for line in text.lines() {
        let mut fields = line.split_whitespace();
        let Some(name) = fields.next() else { continue };
        if name == "cpu" {
            let v: Vec<u64> = fields.take(8).filter_map(|x| x.parse().ok()).collect();
            if v.len() < 4 {
                continue;
            }
            total = v.iter().sum();
            let idle = v[3] + v.get(4).copied().unwrap_or(0);
            busy = total.saturating_sub(idle);
        } else if name.strip_prefix("cpu").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) {
            cpus += 1;
        }
    }
    (busy, total, cpus)
}

/// Names of the whole disks under /sys/block that count toward disk I/O: not
/// loop, RAM, compressed-RAM, device-mapper, RAID or optical devices, which
/// would count their data a second time.
pub fn whole_disk(name: &str) -> bool {
    !["loop", "ram", "zram", "dm-", "md", "sr"].iter().any(|p| name.starts_with(p))
}

/// /proc/diskstats: bytes read and written by the devices in `whole`. Each
/// line is major, minor, name, then reads, merges, sectors read (fields 5),
/// ms, writes, merges, sectors written (field 9).
pub fn parse_diskstats(text: &str, whole: &HashSet<String>) -> (u64, u64) {
    let (mut read, mut written) = (0u64, 0u64);
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 10 || !whole.contains(f[2]) {
            continue;
        }
        read += f[5].parse::<u64>().unwrap_or(0);
        written += f[9].parse::<u64>().unwrap_or(0);
    }
    (read * SECTOR, written * SECTOR)
}

/// /proc/net/dev: bytes received and sent by the interfaces `hardware` accepts.
/// After the two header lines, each is `name: rx_bytes … (8 more) tx_bytes …`.
pub fn parse_netdev(text: &str, hardware: impl Fn(&str) -> bool) -> (u64, u64) {
    let (mut rx, mut tx) = (0u64, 0u64);
    for line in text.lines() {
        let Some((name, rest)) = line.split_once(':') else { continue };
        if !hardware(name.trim()) {
            continue;
        }
        let f: Vec<u64> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
        if f.len() >= 9 {
            rx += f[0];
            tx += f[8];
        }
    }
    (rx, tx)
}

/// The VM's counters now. A file that can't be read counts as nothing.
pub fn read() -> Totals {
    let (cpu_busy_ticks, cpu_total_ticks, cpus) = parse_stat(&std::fs::read_to_string("/proc/stat").unwrap_or_default());
    let whole: HashSet<String> = std::fs::read_dir("/sys/block")
        .map(|d| d.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| whole_disk(n)).collect())
        .unwrap_or_default();
    let (disk_read_bytes, disk_write_bytes) = parse_diskstats(&std::fs::read_to_string("/proc/diskstats").unwrap_or_default(), &whole);
    // A NIC has a device behind it (virtio, or real hardware); bridges, veths and loopback don't.
    let (net_rx_bytes, net_tx_bytes) = parse_netdev(&std::fs::read_to_string("/proc/net/dev").unwrap_or_default(), |n| {
        Path::new("/sys/class/net").join(n).join("device").exists()
    });
    Totals { cpu_busy_ticks, cpu_total_ticks, cpus, disk_read_bytes, disk_write_bytes, net_rx_bytes, net_tx_bytes }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cpu_busy_share_leaves_out_idle_and_iowait() {
        let stat = "cpu  100 0 50 800 50 0 0 0 0 0\ncpu0 50 0 25 400 25 0 0 0 0 0\ncpu1 50 0 25 400 25 0 0 0 0 0\nintr 12345\n";
        assert_eq!(parse_stat(stat), (150, 1000, 2));
    }

    #[test]
    fn cpu_guest_time_is_not_counted_twice() {
        // guest and guest_nice (fields 9 and 10) are already inside user and nice.
        assert_eq!(parse_stat("cpu  10 0 0 90 0 0 0 0 7 7\n"), (10, 100, 0));
    }

    #[test]
    fn a_short_or_missing_cpu_line_counts_nothing() {
        assert_eq!(parse_stat(""), (0, 0, 0));
        assert_eq!(parse_stat("cpu  1 2\n"), (0, 0, 0));
    }

    #[test]
    fn disk_sectors_are_bytes_of_whole_disks_only() {
        // Fields after the name: reads, merged, sectors read, ms, writes, merged, sectors written, ms, ...
        let text = "   8       0 sda 10 0 2048 5 3 0 4096 2 0 0 0 0 0\n   8       1 sda1 9 0 1000 1 1 0 9000 1 0 0 0 0 0\n   7       0 loop0 1 0 9999 1 1 0 9999 1 0 0 0 0 0\n";
        let whole: HashSet<String> = ["sda".to_string()].into();
        assert_eq!(parse_diskstats(text, &whole), (2048 * 512, 4096 * 512));
    }

    #[test]
    fn only_hardware_nics_count_toward_network() {
        let text = "Inter-|   Receive                                                |  Transmit\n face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed\n\
  eth0: 1000 10 0 0 0 0 0 0 2000 20 0 0 0 0 0 0\n  veth9: 5 1 0 0 0 0 0 0 6 1 0 0 0 0 0 0\n    lo: 77 1 0 0 0 0 0 0 77 1 0 0 0 0 0 0\n";
        assert_eq!(parse_netdev(text, |n| n == "eth0"), (1000, 2000));
    }

    #[test]
    fn partitions_and_virtual_devices_are_not_whole_disks() {
        assert!(whole_disk("vda") && whole_disk("nvme0n1"));
        assert!(!whole_disk("loop3") && !whole_disk("dm-0") && !whole_disk("zram0"));
    }
}
