//! Track A `criterion 0.8.2` local CPU benchmarks (`Performance-Evaluation.md` §3.1).

use std::collections::BTreeSet;
use std::hint::black_box;
use std::sync::OnceLock;
use std::time::Duration;

use automerge::ActorId;
use criterion::{criterion_group, criterion_main, BatchSize, BenchmarkId, Criterion};
use weft_core::WeftDocument;
use weft_eval::{
    generate_workload, sync_pair_with_states, GeneratedWorkload, TailWindow, WorkloadSpec,
};

static WORKLOAD_SLOTS: [OnceLock<GeneratedWorkload>; 9] = [
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
    OnceLock::new(),
];

fn selected_specs() -> Vec<WorkloadSpec> {
    let all = WorkloadSpec::matrix_3x3();
    if let Ok(raw) = std::env::var("WEFT_BENCH_CELLS") {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("all") {
            return all;
        }
        let filter: BTreeSet<String> = trimmed
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        if !filter.is_empty() {
            return all.into_iter().filter(|s| filter.contains(&s.id)).collect();
        }
    }

    // In `criterion -- --test` smoke mode, run a representative multi-axis subset
    // (`W_50_100`, `W_50_1000`, `W_500_100`) so verification completes briskly;
    // full `cargo bench` (or `WEFT_BENCH_CELLS=all`) sweeps the entire 3x3 matrix.
    if std::env::args().any(|a| a == "--test") {
        let smoke_ids: BTreeSet<&str> =
            ["W_50_100", "W_50_1000", "W_500_100"].into_iter().collect();
        return all
            .into_iter()
            .filter(|s| smoke_ids.contains(s.id.as_str()))
            .collect();
    }

    all
}

fn cached_workload(spec: &WorkloadSpec) -> &'static GeneratedWorkload {
    let all = WorkloadSpec::matrix_3x3();
    let idx = all
        .iter()
        .position(|s| s.id == spec.id)
        .expect("benchmark spec exists in 3x3 matrix");
    WORKLOAD_SLOTS[idx]
        .get_or_init(|| generate_workload(spec).expect("deterministic workload fixture builds"))
}

fn configure_group_for_cell<M: criterion::measurement::Measurement>(
    group: &mut criterion::BenchmarkGroup<'_, M>,
    spec: &WorkloadSpec,
) {
    if spec.live_nodes >= 2000 && spec.total_changes >= 10000 {
        group.sample_size(20);
        group.warm_up_time(Duration::from_millis(500));
        group.measurement_time(Duration::from_secs(3));
    } else if spec.live_nodes >= 2000 || spec.total_changes >= 10000 {
        group.sample_size(30);
        group.warm_up_time(Duration::from_millis(500));
        group.measurement_time(Duration::from_secs(2));
    } else {
        group.sample_size(100);
        group.warm_up_time(Duration::from_millis(300));
        group.measurement_time(Duration::from_secs(1));
    }
}

fn bench_project_tree_latest(c: &mut Criterion) {
    let mut group = c.benchmark_group("project_tree_latest");
    for spec in selected_specs() {
        configure_group_for_cell(&mut group, &spec);
        group.bench_with_input(BenchmarkId::from_parameter(&spec.id), &spec, |b, spec| {
            let w = cached_workload(spec);
            b.iter(|| {
                let tree = black_box(&w.doc)
                    .project_tree(None)
                    .expect("project_tree succeeds");
                black_box(tree.nodes.len())
            });
        });
    }
    group.finish();
}

fn bench_compute_digest_tail(c: &mut Criterion) {
    let mut group = c.benchmark_group("compute_digest_tail");
    for spec in selected_specs() {
        configure_group_for_cell(&mut group, &spec);
        for window in TailWindow::ALL {
            let id = BenchmarkId::new(&spec.id, window.label());
            let input = (spec.clone(), window);
            group.bench_with_input(id, &input, |b, (spec, window)| {
                let w = cached_workload(spec);
                let start = w.window_start_heads(*window).to_vec();
                let target = w.target_heads.clone();
                let actors = vec![w.local_actor.clone()];
                b.iter_batched(
                    || w.doc.clone(),
                    |mut doc| {
                        let digest = doc
                            .compute_digest(
                                black_box(&start),
                                black_box(&target),
                                black_box(&actors),
                            )
                            .expect("compute_digest succeeds");
                        black_box(digest.entries.len())
                    },
                    BatchSize::PerIteration,
                );
            });
        }
    }
    group.finish();
}

fn bench_sync_state_in_memory(c: &mut Criterion) {
    let mut group = c.benchmark_group("sync_state_in_memory");
    for spec in selected_specs() {
        configure_group_for_cell(&mut group, &spec);
        group.bench_with_input(BenchmarkId::from_parameter(&spec.id), &spec, |b, spec| {
            let w = cached_workload(spec);
            b.iter_batched(
                || {
                    (
                        w.peer_a_base.clone(),
                        w.peer_b_diverged.clone(),
                        w.peer_a_sync_state.clone(),
                        w.peer_b_sync_state.clone(),
                    )
                },
                |(mut pa, mut pb, mut sa, mut sb)| {
                    let frames = sync_pair_with_states(&mut pa, &mut pb, &mut sa, &mut sb)
                        .expect("sync_pair_with_states succeeds");
                    black_box((frames, pa.last_committed_heads().len()))
                },
                BatchSize::PerIteration,
            );
        });
    }
    group.finish();
}

fn bench_persistence_and_archive_cpu(c: &mut Criterion) {
    let mut group = c.benchmark_group("persistence_and_archive_cpu");
    for spec in selected_specs() {
        configure_group_for_cell(&mut group, &spec);

        group.bench_with_input(BenchmarkId::new("save", &spec.id), &spec, |b, spec| {
            let w = cached_workload(spec);
            b.iter_batched(
                || w.doc.clone(),
                |mut doc| {
                    let bytes = doc.save();
                    black_box(bytes.len())
                },
                BatchSize::PerIteration,
            );
        });

        group.bench_with_input(
            BenchmarkId::new("open_document", &spec.id),
            &spec,
            |b, spec| {
                let w = cached_workload(spec);
                let doc_id = w.doc.doc_id();
                let actor = w.local_actor.clone();
                b.iter(|| {
                    let doc = WeftDocument::open_document(
                        doc_id,
                        black_box(&w.saved_doc_bytes),
                        actor.clone(),
                    )
                    .expect("open_document succeeds");
                    black_box(doc.last_committed_heads().len())
                });
            },
        );

        group.bench_with_input(
            BenchmarkId::new("export_weft", &spec.id),
            &spec,
            |b, spec| {
                let w = cached_workload(spec);
                b.iter_batched(
                    || w.doc.clone(),
                    |mut doc| {
                        let archive = doc
                            .export_weft(Some(&w.tail_50_heads))
                            .expect("export_weft succeeds");
                        black_box(archive.len())
                    },
                    BatchSize::PerIteration,
                );
            },
        );

        group.bench_with_input(
            BenchmarkId::new("import_weft", &spec.id),
            &spec,
            |b, spec| {
                let w = cached_workload(spec);
                let actor = ActorId::from([0x55; 16]);
                b.iter(|| {
                    let (doc, heads) =
                        WeftDocument::import_weft(black_box(&w.weft_archive_bytes), actor.clone())
                            .expect("import_weft succeeds");
                    black_box((doc.last_committed_heads().len(), heads.map(|h| h.len())))
                });
            },
        );
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_project_tree_latest,
    bench_compute_digest_tail,
    bench_sync_state_in_memory,
    bench_persistence_and_archive_cpu,
);
criterion_main!(benches);
