//! Isolated Track B loopback LAN transport benchmark binary (`Performance-Evaluation.md` §3.2).

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};
use weft_core::{DocumentId, FsLocalStore, LocalStore, NodeId, PeerAddress, WeftService};
use weft_sync::{format_endpoint, LanSyncClient, LanSyncServer};

const DEFAULT_NODES: usize = 50;
const DEFAULT_CHANGES: usize = 100;
const DEFAULT_SEED: u64 = 0x5745_4654_5F45_5641;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProbeConfig {
    nodes: usize,
    changes: usize,
    seed: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct LanProbeReport {
    workload_id: String,
    seed: u64,
    live_nodes: usize,
    total_changes: usize,
    initial_wall_ms: f64,
    initial_rounds: usize,
    initial_bytes_sent: usize,
    initial_bytes_received: usize,
    tail_wall_ms: f64,
    tail_rounds: usize,
    tail_bytes_sent: usize,
    tail_bytes_received: usize,
    wall_time_ms: f64,
    bytes_sent: usize,
    bytes_received: usize,
    converged: bool,
    doc_automerge_bytes: usize,
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new() -> Result<Self, String> {
        let path = std::env::temp_dir().join(format!("weft-lan-probe-{}", DocumentId::new()));
        fs::create_dir_all(&path)
            .map_err(|e| format!("failed creating temp workspace {}: {e}", path.display()))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct SeededRng {
    state: u64,
}

impl SeededRng {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 {
                0x9e37_79b9_7f4a_7c15
            } else {
                seed
            },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let mut z = self.state;
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    fn next_usize(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }
}

#[tokio::main(flavor = "multi_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_usage();
        return;
    }

    let cfg = match parse_args(&args) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("error: {err}");
            print_usage_to_stderr();
            std::process::exit(2);
        }
    };

    if let Err(err) = run_probe(&cfg).await {
        eprintln!("lan_probe failed: {err}");
        std::process::exit(1);
    }
}

async fn run_probe(cfg: &ProbeConfig) -> Result<(), String> {
    let workspace = TempDirGuard::new()?;
    let server_dir = workspace.path().join("server");
    let client_dir = workspace.path().join("client");

    let server_store = FsLocalStore::new(&server_dir).map_err(|e| e.to_string())?;
    let client_store = FsLocalStore::new(&client_dir).map_err(|e| e.to_string())?;

    let mut srv_init = WeftService::new(server_store).map_err(|e| e.to_string())?;
    srv_init
        .set_local_profile("ProbeServer".to_string())
        .map_err(|e| e.to_string())?;
    let server_svc = Arc::new(Mutex::new(srv_init));

    let mut cli_init = WeftService::new(client_store).map_err(|e| e.to_string())?;
    cli_init
        .set_local_profile("ProbeClient".to_string())
        .map_err(|e| e.to_string())?;
    let client_svc = Arc::new(Mutex::new(cli_init));

    let workload_id = format!("W_{}_{}", cfg.nodes, cfg.changes);
    let plan = build_workload_plan(cfg.nodes, cfg.changes);
    let mut rng = SeededRng::new(cfg.seed);
    let mut step_counter = 0usize;

    let mut total_changes = 1usize; // `create_document` genesis commit

    // 1. Create document (1 genesis commit) and apply baseline commits on server.
    let (doc_id, mut server_nodes) = {
        let mut srv = server_svc.lock().map_err(|_| "server lock poisoned")?;
        let doc_id = srv
            .create_document(&format!("Weft Track B {workload_id}"))
            .map_err(|e| e.to_string())?;
        let mut created_nodes = Vec::with_capacity(cfg.nodes);

        total_changes += apply_commit_batch(
            &mut srv,
            doc_id,
            plan.initial_work_commits,
            plan.initial_nodes,
            "Server",
            &mut created_nodes,
            &mut rng,
            &mut step_counter,
        )?;

        srv.set_doc_shared(doc_id, true)
            .map_err(|e| e.to_string())?;
        (doc_id, created_nodes)
    };

    let server = LanSyncServer::bind(
        PeerAddress {
            host: "127.0.0.1".to_string(),
            port: 0,
        },
        Arc::clone(&server_svc),
    )
    .await
    .map_err(|e| e.to_string())?;
    let mut server_handle = server.spawn();
    let addr = server_handle.local_addr().clone();
    let peer_key = format_endpoint(&addr);
    let client = LanSyncClient::new(5_000).with_io_timeout_ms(15_000);

    // 2. Timed Phase 1: initial full pull over loopback WebSocket + FsLocalStore sync_all.
    let t_initial = Instant::now();
    let initial = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .map_err(|e| e.to_string())?;
    let initial_raw_ms = t_initial.elapsed().as_secs_f64() * 1_000.0;
    let initial_wall_ms = round3(initial_raw_ms);
    if !initial.converged {
        server_handle.shutdown_and_wait().await;
        return Err("initial pull did not converge".to_string());
    }

    // 3. Build diverged tail commits on server and client while disconnected from syncing.
    if plan.server_tail_commits > 0 {
        let mut srv = server_svc.lock().map_err(|_| "server lock poisoned")?;
        total_changes += apply_commit_batch(
            &mut srv,
            doc_id,
            plan.server_tail_commits,
            plan.server_tail_adds,
            "Server",
            &mut server_nodes,
            &mut rng,
            &mut step_counter,
        )?;
    }

    if plan.client_tail_commits > 0 {
        let mut cli = client_svc.lock().map_err(|_| "client lock poisoned")?;
        let mut client_nodes = cli
            .project_tree(doc_id, None)
            .map_err(|e| e.to_string())?
            .nodes
            .keys()
            .copied()
            .collect::<Vec<_>>();
        total_changes += apply_commit_batch(
            &mut cli,
            doc_id,
            plan.client_tail_commits,
            plan.client_tail_adds,
            "Client",
            &mut client_nodes,
            &mut rng,
            &mut step_counter,
        )?;
    }

    // 4. Timed Phase 2: incremental diverged tail sync over loopback WebSocket.
    let t_tail = Instant::now();
    let tail = WeftService::sync_with_peer(&client_svc, &client, &addr, &peer_key, doc_id)
        .await
        .map_err(|e| e.to_string())?;
    let tail_raw_ms = t_tail.elapsed().as_secs_f64() * 1_000.0;
    let tail_wall_ms = round3(tail_raw_ms);

    server_handle.shutdown_and_wait().await;

    let srv_tree = server_svc
        .lock()
        .map_err(|_| "server lock poisoned")?
        .project_tree(doc_id, None)
        .map_err(|e| e.to_string())?;
    let cli_tree = client_svc
        .lock()
        .map_err(|_| "client lock poisoned")?
        .project_tree(doc_id, None)
        .map_err(|e| e.to_string())?;

    let trees_equal = srv_tree.heads == cli_tree.heads
        && srv_tree.roots == cli_tree.roots
        && srv_tree.nodes == cli_tree.nodes
        && srv_tree.tombstones == cli_tree.tombstones
        && srv_tree.anomalies == cli_tree.anomalies;
    let converged = initial.converged && tail.converged && trees_equal;

    let verify_store = FsLocalStore::new(&client_dir).map_err(|e| e.to_string())?;
    let doc_bytes = verify_store
        .load_doc_bytes(&doc_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "missing persisted client doc.automerge".to_string())?;
    let doc_automerge_bytes = doc_bytes.len();

    let live_nodes = cli_tree.nodes.len();
    if live_nodes != cfg.nodes {
        return Err(format!(
            "live_nodes mismatch: expected {}, got {live_nodes}",
            cfg.nodes
        ));
    }
    if total_changes != cfg.changes {
        return Err(format!(
            "total_changes mismatch: expected {}, got {total_changes}",
            cfg.changes
        ));
    }
    if !converged {
        return Err("server and client failed to converge identically".to_string());
    }

    let bytes_sent = initial.bytes_sent + tail.bytes_sent;
    let bytes_received = initial.bytes_received + tail.bytes_received;
    let wall_time_ms = round3(initial_raw_ms + tail_raw_ms);

    let report = LanProbeReport {
        workload_id,
        seed: cfg.seed,
        live_nodes,
        total_changes,
        initial_wall_ms,
        initial_rounds: initial.rounds_completed,
        initial_bytes_sent: initial.bytes_sent,
        initial_bytes_received: initial.bytes_received,
        tail_wall_ms,
        tail_rounds: tail.rounds_completed,
        tail_bytes_sent: tail.bytes_sent,
        tail_bytes_received: tail.bytes_received,
        wall_time_ms,
        bytes_sent,
        bytes_received,
        converged,
        doc_automerge_bytes,
    };

    let pretty = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    println!("{pretty}");
    println!(
        "\nSummary: {} | seed={} nodes={} changes={} | initial={:.3} ms ({} rounds, sent={} B, recv={} B) | tail={:.3} ms ({} rounds, sent={} B, recv={} B) | total={:.3} ms sent={} B recv={} B | doc.automerge={} B | converged={}",
        report.workload_id,
        report.seed,
        report.live_nodes,
        report.total_changes,
        report.initial_wall_ms,
        report.initial_rounds,
        report.initial_bytes_sent,
        report.initial_bytes_received,
        report.tail_wall_ms,
        report.tail_rounds,
        report.tail_bytes_sent,
        report.tail_bytes_received,
        report.wall_time_ms,
        report.bytes_sent,
        report.bytes_received,
        report.doc_automerge_bytes,
        report.converged,
    );

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WorkloadPlan {
    initial_work_commits: usize,
    initial_nodes: usize,
    server_tail_commits: usize,
    server_tail_adds: usize,
    client_tail_commits: usize,
    client_tail_adds: usize,
}

fn build_workload_plan(nodes: usize, changes: usize) -> WorkloadPlan {
    // `create_document` produces 1 commit, leaving `changes - 1` commits across initial + tail.
    let rem_commits = changes - 1;
    let initial_work_commits = if rem_commits == 1 { 0 } else { rem_commits / 2 };
    let tail_commits = rem_commits - initial_work_commits;

    let (server_tail_commits, client_tail_commits) = if tail_commits >= 2 {
        let cli = (tail_commits / 5).max(1);
        (tail_commits - cli, cli)
    } else {
        (tail_commits, 0)
    };

    let (initial_nodes, server_tail_adds, client_tail_adds) = if initial_work_commits == 0 {
        (0, nodes, 0)
    } else {
        let tail_budget = (nodes / 5).min(nodes.saturating_sub(1));
        let initial_nodes = nodes - tail_budget;
        let client_adds = (tail_budget / 2).min(client_tail_commits);
        let server_adds = tail_budget - client_adds;
        (initial_nodes, server_adds, client_adds)
    };

    WorkloadPlan {
        initial_work_commits,
        initial_nodes,
        server_tail_commits,
        server_tail_adds,
        client_tail_commits,
        client_tail_adds,
    }
}

#[allow(clippy::too_many_arguments)]
fn apply_commit_batch(
    svc: &mut WeftService<FsLocalStore>,
    doc_id: DocumentId,
    commits: usize,
    adds_total: usize,
    actor_label: &str,
    known_nodes: &mut Vec<NodeId>,
    rng: &mut SeededRng,
    step_counter: &mut usize,
) -> Result<usize, String> {
    if commits == 0 {
        return Ok(0);
    }

    let base_adds = adds_total / commits;
    let extra_adds = adds_total % commits;
    let mut produced_commits = 0usize;

    for commit_idx in 0..commits {
        let before_heads = svc
            .project_tree(doc_id, None)
            .map_err(|e| e.to_string())?
            .heads;
        let adds_here = base_adds + usize::from(commit_idx < extra_adds);
        for _ in 0..adds_here {
            *step_counter += 1;
            let step = *step_counter;
            let parent = if known_nodes.len() >= 4 && !rng.next_u64().is_multiple_of(3) {
                Some(known_nodes[rng.next_usize(known_nodes.len())])
            } else {
                None
            };
            let title = format!("{actor_label} Node {step}");
            let body = format!("{actor_label} initial content for node {step}.");
            let id = svc
                .add_node(doc_id, parent, title, body, None)
                .map_err(|e| e.to_string())?;
            known_nodes.push(id);
        }

        if adds_here == 0 {
            *step_counter += 1;
            let step = *step_counter;
            let target = *known_nodes
                .get(rng.next_usize(known_nodes.len()))
                .ok_or_else(|| "cannot mutate empty node set".to_string())?;
            if step.is_multiple_of(3) {
                svc.rename_node(doc_id, target, format!("{actor_label} Title r{step}"))
                    .map_err(|e| e.to_string())?;
            } else {
                svc.edit_node_body(
                    doc_id,
                    target,
                    &format!("{actor_label} updated body at commit step {step}."),
                )
                .map_err(|e| e.to_string())?;
            }
        }

        svc.flush_document(doc_id).map_err(|e| e.to_string())?;
        let after_heads = svc
            .project_tree(doc_id, None)
            .map_err(|e| e.to_string())?
            .heads;
        if after_heads == before_heads {
            return Err(format!(
                "commit {commit_idx} for {actor_label} did not advance document heads"
            ));
        }
        produced_commits += 1;
    }

    Ok(produced_commits)
}

fn round3(ms: f64) -> f64 {
    (ms * 1000.0).round() / 1000.0
}

fn parse_args(args: &[String]) -> Result<ProbeConfig, String> {
    let mut nodes: usize = DEFAULT_NODES;
    let mut changes: usize = DEFAULT_CHANGES;
    let mut seed: u64 = DEFAULT_SEED;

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
        } else {
            return Err(format!("unknown argument '{arg}'"));
        }
        i += 1;
    }

    if nodes == 0 {
        return Err("--nodes must be >= 1".to_string());
    }
    if changes < 2 {
        return Err("--changes must be >= 2".to_string());
    }

    Ok(ProbeConfig {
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
    println!("Usage: lan_probe [--nodes N] [--changes C] [--seed S]");
}

fn print_usage_to_stderr() {
    eprintln!("Usage: lan_probe [--nodes N] [--changes C] [--seed S]");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parser_supports_defaults_equals_syntax_and_rejects_invalid_args() {
        assert_eq!(
            parse_args(&[]).expect("default args"),
            ProbeConfig {
                nodes: DEFAULT_NODES,
                changes: DEFAULT_CHANGES,
                seed: DEFAULT_SEED,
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
            ProbeConfig {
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
        assert!(parse_args(&["--seed".into(), "not-a-number".into()])
            .unwrap_err()
            .contains("--seed"));
    }

    #[test]
    fn workload_plan_preserves_exact_total_nodes_and_commits() {
        for &(nodes, changes) in &[(1, 2), (5, 2), (1, 5), (50, 100), (500, 100), (500, 1000)] {
            let plan = build_workload_plan(nodes, changes);
            assert_eq!(
                1 + plan.initial_work_commits + plan.server_tail_commits + plan.client_tail_commits,
                changes,
                "commit count mismatch for nodes={nodes}, changes={changes}"
            );
            assert_eq!(
                plan.initial_nodes + plan.server_tail_adds + plan.client_tail_adds,
                nodes,
                "node count mismatch for nodes={nodes}, changes={changes}"
            );
        }
    }
}
