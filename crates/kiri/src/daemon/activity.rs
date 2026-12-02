//! The Activity Monitor's samples (`GET /hangar/activity`): the guest's CPU,
//! memory, disk and network counters, and each running container's counters
//! as the guest keeps them. Everything here is a total since boot or a
//! reading at the moment asked; the window works out the rates from two
//! samples taken apart, so this never sleeps or keeps state of its own.

use std::time::{SystemTime, UNIX_EPOCH};

use kiri_proto::{ContainerStats, Stats};
use serde_json::{Value, json};

use super::engine::{Engine, Error};

/// One sample: when it was taken (host milliseconds since the epoch, which
/// the window subtracts between samples), the guest, and each running
/// container. A container that stops mid-sample is left out, as Docker's
/// stats leave out a container that is gone.
pub(super) fn snapshot(engine: &Engine) -> Result<Value, Error> {
    let vm = engine.vm_stats()?;
    let containers: Vec<Value> = engine
        .running_containers()
        .into_iter()
        .filter_map(|(id, _)| engine.stats(&id).ok())
        .map(|(id, _, s)| container_json(&id, &s))
        .collect();
    let at_ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    Ok(json!({ "at_ms": at_ms, "vm": vm_json(&vm), "containers": containers }))
}

/// The guest's counters. Memory is what the guest holds, not the page cache.
pub(crate) fn vm_json(s: &Stats) -> Value {
    json!({
        "uptime_ns": s.uptime_ns,
        "cpus": s.cpus,
        "cpu_busy_ticks": s.cpu_busy_ticks,
        "cpu_total_ticks": s.cpu_total_ticks,
        "mem_total_kib": s.mem_total_kib,
        "mem_available_kib": s.mem_available_kib,
        "mem_used_kib": s.mem_used_kib,
        "mem_stall": s.mem_stall,
        "oom_kills": s.oom_kills,
        "disk_read_bytes": s.disk_read_bytes,
        "disk_write_bytes": s.disk_write_bytes,
        "net_rx_bytes": s.net_rx_bytes,
        "net_tx_bytes": s.net_tx_bytes,
    })
}

/// A container's counters, with memory as `docker stats` counts it (the
/// page cache left out).
pub(crate) fn container_json(id: &str, s: &ContainerStats) -> Value {
    json!({
        "id": id,
        "cpu_usage_usec": s.cpu_usage_usec,
        "mem_bytes": s.mem_current.saturating_sub(s.mem_inactive_file),
        "mem_max": s.mem_max,
        "pids": s.pids,
        "online_cpus": s.online_cpus,
        "rx_bytes": s.rx_bytes,
        "tx_bytes": s.tx_bytes,
        "io_read_bytes": s.io_read_bytes,
        "io_write_bytes": s.io_write_bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_leaves_out_the_page_cache() {
        let s = ContainerStats { mem_current: 300, mem_inactive_file: 120, ..Default::default() };
        assert_eq!(container_json("c1", &s)["mem_bytes"], 180);
        // Never negative, as the page cache can briefly exceed what is counted.
        let s = ContainerStats { mem_current: 10, mem_inactive_file: 50, ..Default::default() };
        assert_eq!(container_json("c1", &s)["mem_bytes"], 0);
    }

    #[test]
    fn the_guest_figures_carry_the_new_counters() {
        let s = Stats { cpus: 4, cpu_busy_ticks: 9, cpu_total_ticks: 40, disk_read_bytes: 512, net_tx_bytes: 7, ..Default::default() };
        let v = vm_json(&s);
        assert_eq!((v["cpus"].as_u64(), v["cpu_busy_ticks"].as_u64(), v["cpu_total_ticks"].as_u64()), (Some(4), Some(9), Some(40)));
        assert_eq!((v["disk_read_bytes"].as_u64(), v["net_tx_bytes"].as_u64()), (Some(512), Some(7)));
    }
}
