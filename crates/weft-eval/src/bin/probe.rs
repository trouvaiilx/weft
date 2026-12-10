//! Isolated Track C footprint & peak RSS probe (`Performance-Evaluation.md` §3.3).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use automerge::sync::State as SyncState;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use weft_core::{DocumentId, WeftDocument, WeftError};
use weft_eval::{generate_workload, WorkloadSpec, DEFAULT_WORKLOAD_SEED};

#[derive(Debug, Clone, PartialEq, Eq)]
enum ProbeMode {
    Run {
        nodes: usize,
        changes: usize,
        seed: u64,
    },
    MeasureChild {
        doc_file: PathBuf,
    },
}

#[derive(Debug, Serialize, Deserialize)]
struct ChildRssOutput {
    peak_rss_bytes: u64,
    live_nodes: usize,
    diff_entries: usize,
}

#[derive(Debug, Serialize, Deserialize)]
struct ProbeReport {
    workload_id: String,
    seed: u64,
    live_nodes: usize,
    tombstones: usize,
    total_changes: usize,
    checkpoints: usize,
    peak_rss_bytes: u64,
    peak_rss_mib: f64,
    doc_automerge_bytes: usize,
    weft_archive_bytes: usize,
    sync_state_bytes: usize,
    sync_payload_bytes: usize,
    sync_rounds: usize,
    sync_full_payload_bytes: usize,
    order_key_median_bytes: usize,
    order_key_max_bytes: usize,
}

struct TempFileGuard {
    path: PathBuf,
}

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        return;
    }

    let mode = match parse_args(&args) {
        Ok(m) => m,
        Err(err) => {
            eprintln!("error: {err}");
            print_usage_to_stderr();
            std::process::exit(2);
        }
    };

    if let Err(err) = execute(mode) {
        eprintln!("probe execution failed: {err}");
        std::process::exit(1);
    }
}

fn execute(mode: ProbeMode) -> Result<(), String> {
    match mode {
        ProbeMode::MeasureChild { doc_file } => run_isolated_measure_child(&doc_file),
        ProbeMode::Run {
            nodes,
            changes,
            seed,
        } => run_parent_probe(nodes, changes, seed),
    }
}

fn run_isolated_measure_child(doc_file: &Path) -> Result<(), String> {
    let bytes =
        fs::read(doc_file).map_err(|e| format!("failed reading {}: {e}", doc_file.display()))?;
    let local_actor = automerge::ActorId::from([0x11; 16]);
    let mut doc = WeftDocument::open_document(DocumentId::new(), &bytes, local_actor.clone())
        .map_err(|e| e.to_string())?;
    let tree = doc.project_tree(None).map_err(|e| e.to_string())?;
    let target_heads = doc.heads();
    let digest = doc
        .compute_digest(&[], &target_heads, &[local_actor])
        .map_err(|e| e.to_string())?;
    let peak_rss_bytes = peak_rss_bytes()?;

    let payload = ChildRssOutput {
        peak_rss_bytes,
        live_nodes: tree.nodes.len(),
        diff_entries: digest.entries.len(),
    };
    let json = serde_json::to_string(&payload).map_err(|e| e.to_string())?;
    println!("{json}");
    Ok(())
}

fn run_parent_probe(nodes: usize, changes: usize, seed: u64) -> Result<(), String> {
    let spec = WorkloadSpec::for_dims(nodes, changes, seed).map_err(|e| e.to_string())?;
    let workload = generate_workload(&spec).map_err(|e| e.to_string())?;

    let doc_automerge_bytes = workload.saved_doc_bytes.len();
    let weft_archive_bytes = workload.weft_archive_bytes.len();

    // Measure incremental sync payload bytes (`PeerA` at 50% midpoint -> `PeerB` latest) + `sync::State`.
    let mut pa = workload.peer_a_base.clone();
    let mut pb = workload.peer_b_diverged.clone();
    let mut sa = workload.peer_a_sync_state.clone();
    let mut sb = workload.peer_b_sync_state.clone();
    let (sync_rounds, sync_payload_bytes) =
        measure_sync_bytes(&mut pa, &mut pb, &mut sa, &mut sb).map_err(|e| e.to_string())?;
    let sync_state_bytes = sa.encode().len().max(sb.encode().len());

    // Also measure fresh full-document sync payload from `empty_for_sync`.
    let mut fresh_recv =
        WeftDocument::empty_for_sync(workload.doc.doc_id(), automerge::ActorId::from([0x44; 16]));
    let mut fresh_send = workload.doc.clone();
    let mut sa_fresh = SyncState::new();
    let mut sb_fresh = SyncState::new();
    let (_, sync_full_payload_bytes) = measure_sync_bytes(
        &mut fresh_recv,
        &mut fresh_send,
        &mut sa_fresh,
        &mut sb_fresh,
    )
    .map_err(|e| e.to_string())?;

    let temp_path = std::env::temp_dir().join(format!(
        "weft-probe-{}-{}.automerge",
        spec.id,
        Uuid::new_v4()
    ));
    fs::write(&temp_path, &workload.saved_doc_bytes)
        .map_err(|e| format!("failed staging temp fixture {}: {e}", temp_path.display()))?;
    let _guard = TempFileGuard {
        path: temp_path.clone(),
    };

    let exe = std::env::current_exe().map_err(|e| format!("current_exe failed: {e}"))?;
    let child_out = Command::new(exe)
        .arg("--measure-file")
        .arg(&temp_path)
        .output()
        .map_err(|e| format!("failed spawning isolated probe child: {e}"))?;

    if !child_out.status.success() {
        return Err(format!(
            "isolated probe child failed ({}): {}",
            child_out.status,
            String::from_utf8_lossy(&child_out.stderr)
        ));
    }

    let child_json: ChildRssOutput = serde_json::from_slice(&child_out.stdout).map_err(|e| {
        format!(
            "invalid child RSS JSON: {e}; stdout={}",
            String::from_utf8_lossy(&child_out.stdout)
        )
    })?;

    let peak_rss_mib = (child_json.peak_rss_bytes as f64) / (1024.0 * 1024.0);
    let report = ProbeReport {
        workload_id: spec.id.clone(),
        seed: spec.seed,
        live_nodes: workload.verified_live_nodes,
        tombstones: workload.verified_tombstones,
        total_changes: workload.verified_total_changes,
        checkpoints: workload.verified_checkpoints,
        peak_rss_bytes: child_json.peak_rss_bytes,
        peak_rss_mib: (peak_rss_mib * 1000.0).round() / 1000.0,
        doc_automerge_bytes,
        weft_archive_bytes,
        sync_state_bytes,
        sync_payload_bytes,
        sync_rounds,
        sync_full_payload_bytes,
        order_key_median_bytes: workload.order_key_median_bytes,
        order_key_max_bytes: workload.order_key_max_bytes,
    };

    let pretty = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    println!("{pretty}");
    println!(
        "\nSummary: {} | nodes={} tombstones={} changes={} checkpoints={} | peak_rss={:.2} MiB ({} B) | doc.automerge={} B | .weft={} B | sync_state={} B | sync_payload={} B ({} rounds; full={} B) | order_key_med={} B order_key_max={} B",
        report.workload_id,
        report.live_nodes,
        report.tombstones,
        report.total_changes,
        report.checkpoints,
        report.peak_rss_mib,
        report.peak_rss_bytes,
        report.doc_automerge_bytes,
        report.weft_archive_bytes,
        report.sync_state_bytes,
        report.sync_payload_bytes,
        report.sync_rounds,
        report.sync_full_payload_bytes,
        report.order_key_median_bytes,
        report.order_key_max_bytes,
    );
    Ok(())
}

fn measure_sync_bytes(
    a: &mut WeftDocument,
    b: &mut WeftDocument,
    state_ab: &mut SyncState,
    state_ba: &mut SyncState,
) -> Result<(usize, usize), WeftError> {
    let mut rounds = 0usize;
    let mut total_bytes = 0usize;
    let mut b_quiescent = false;

    for _ in 0..256 {
        let a_quiescent = if let Some(msg_a) = a.generate_sync_message(state_ab) {
            b_quiescent = false;
            total_bytes += msg_a.len();
            b.receive_sync_message(state_ba, &msg_a)?;
            rounds += 1;
            false
        } else {
            true
        };

        if a_quiescent && b_quiescent {
            return Ok((rounds, total_bytes));
        }

        if let Some(msg_b) = b.generate_sync_message(state_ba) {
            b_quiescent = false;
            total_bytes += msg_b.len();
            a.receive_sync_message(state_ab, &msg_b)?;
            rounds += 1;
        } else {
            b_quiescent = true;
        }

        if a_quiescent && b_quiescent {
            return Ok((rounds, total_bytes));
        }
    }

    Err(WeftError::TransportInterrupted {
        endpoint: "probe-sync".into(),
        partial_state_saved: rounds > 0,
        detail: "measure_sync_bytes exceeded 256 rounds".into(),
    })
}

fn parse_args(args: &[String]) -> Result<ProbeMode, String> {
    let mut nodes: usize = 50;
    let mut changes: usize = 100;
    let mut seed: u64 = DEFAULT_WORKLOAD_SEED;
    let mut measure_file: Option<PathBuf> = None;

    let mut i = 0usize;
    while i < args.len() {
        let arg = args[i].as_str();
        if let Some(val) = arg.strip_prefix("--nodes=") {
            nodes = parse_usize("--nodes", val)?;
        } else if arg == "--nodes" {
            i += 1;
            let val = args
                .get(i)
                .ok_or_else(|| "missing value for --nodes".to_string())?;
            nodes = parse_usize("--nodes", val)?;
        } else if let Some(val) = arg.strip_prefix("--changes=") {
            changes = parse_usize("--changes", val)?;
        } else if arg == "--changes" {
            i += 1;
            let val = args
                .get(i)
                .ok_or_else(|| "missing value for --changes".to_string())?;
            changes = parse_usize("--changes", val)?;
        } else if let Some(val) = arg.strip_prefix("--seed=") {
            seed = parse_u64("--seed", val)?;
        } else if arg == "--seed" {
            i += 1;
            let val = args
                .get(i)
                .ok_or_else(|| "missing value for --seed".to_string())?;
            seed = parse_u64("--seed", val)?;
        } else if let Some(val) = arg.strip_prefix("--measure-file=") {
            measure_file = Some(PathBuf::from(val));
        } else if arg == "--measure-file" {
            i += 1;
            let val = args
                .get(i)
                .ok_or_else(|| "missing value for --measure-file".to_string())?;
            measure_file = Some(PathBuf::from(val));
        } else {
            return Err(format!("unknown argument '{arg}'"));
        }
        i += 1;
    }

    if let Some(doc_file) = measure_file {
        return Ok(ProbeMode::MeasureChild { doc_file });
    }

    WorkloadSpec::for_dims(nodes, changes, seed).map_err(|e| e.to_string())?;
    Ok(ProbeMode::Run {
        nodes,
        changes,
        seed,
    })
}

fn parse_usize(flag: &str, raw: &str) -> Result<usize, String> {
    raw.parse::<usize>()
        .map_err(|_| format!("invalid integer for {flag}: '{raw}'"))
}

fn parse_u64(flag: &str, raw: &str) -> Result<u64, String> {
    raw.parse::<u64>()
        .map_err(|_| format!("invalid u64 seed for {flag}: '{raw}'"))
}

fn print_usage() {
    println!("Usage: probe [--nodes N] [--changes C] [--seed S]");
}

fn print_usage_to_stderr() {
    eprintln!("Usage: probe [--nodes N] [--changes C] [--seed S]");
}

#[cfg(windows)]
fn peak_rss_bytes() -> Result<u64, String> {
    use core::ffi::c_void;

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    let mut counters = std::mem::MaybeUninit::<ProcessMemoryCounters>::zeroed();
    let cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
    // SAFETY: `GetCurrentProcess()` returns a valid pseudo-handle for the current process,
    // and `counters` is properly aligned, zeroed storage of size `cb`.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), counters.as_mut_ptr(), cb) };
    if ok == 0 {
        return Err(format!(
            "K32GetProcessMemoryInfo failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: `K32GetProcessMemoryInfo` succeeded and populated `counters`.
    let initialized = unsafe { counters.assume_init() };
    Ok(initialized.peak_working_set_size as u64)
}

#[cfg(target_os = "linux")]
fn peak_rss_bytes() -> Result<u64, String> {
    let status = fs::read_to_string("/proc/self/status")
        .map_err(|e| format!("failed reading /proc/self/status: {e}"))?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb_str = rest
                .split_whitespace()
                .next()
                .ok_or_else(|| "missing VmHWM value in /proc/self/status".to_string())?;
            let kb = kb_str
                .parse::<u64>()
                .map_err(|e| format!("invalid VmHWM value '{kb_str}': {e}"))?;
            return Ok(kb * 1024);
        }
    }
    Err("VmHWM not found in /proc/self/status".to_string())
}

#[cfg(all(unix, not(target_os = "linux")))]
fn peak_rss_bytes() -> Result<u64, String> {
    #[repr(C)]
    struct TimeVal {
        tv_sec: i64,
        tv_usec: i64,
    }

    #[repr(C)]
    struct Rusage {
        ru_utime: TimeVal,
        ru_stime: TimeVal,
        ru_maxrss: i64,
        _padding: [i64; 13],
    }

    extern "C" {
        fn getrusage(who: i32, usage: *mut Rusage) -> i32;
    }

    const RUSAGE_SELF: i32 = 0;
    let mut usage = std::mem::MaybeUninit::<Rusage>::zeroed();
    // SAFETY: `usage` points to valid `Rusage` storage for `RUSAGE_SELF`.
    let rc = unsafe { getrusage(RUSAGE_SELF, usage.as_mut_ptr()) };
    if rc != 0 {
        return Err(format!(
            "getrusage failed: {}",
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: `getrusage` returned 0 and initialized `usage`.
    let ru = unsafe { usage.assume_init() };
    let maxrss = u64::try_from(ru.ru_maxrss).unwrap_or(0);
    if cfg!(target_os = "macos") {
        Ok(maxrss)
    } else {
        Ok(maxrss * 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parser_supports_defaults_equals_syntax_and_rejects_invalid_args() {
        assert_eq!(
            parse_args(&[]).expect("default args"),
            ProbeMode::Run {
                nodes: 50,
                changes: 100,
                seed: DEFAULT_WORKLOAD_SEED,
            }
        );

        assert_eq!(
            parse_args(&[
                "--nodes".into(),
                "500".into(),
                "--changes=1000".into(),
                "--seed".into(),
                "42".into(),
            ])
            .expect("explicit args"),
            ProbeMode::Run {
                nodes: 500,
                changes: 1000,
                seed: 42,
            }
        );

        assert!(parse_args(&["--nodes".into(), "0".into()])
            .unwrap_err()
            .contains("--nodes"));
        assert!(parse_args(&["--changes".into(), "1".into()])
            .unwrap_err()
            .contains("--changes"));
        assert!(parse_args(&["--bogus".into()])
            .unwrap_err()
            .contains("unknown argument"));
        assert!(parse_args(&["--nodes".into()])
            .unwrap_err()
            .contains("missing value"));
    }
}
