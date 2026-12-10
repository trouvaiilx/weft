//! Headless evaluation harnesses, structural invariants, and deterministic sync helpers
//! for `weft-core` (`Correctness-Evaluation.md`).

pub mod diff_accuracy;
pub mod invariants;
pub mod workload;

use automerge::sync::State as SyncState;
use weft_core::{JitterSource, WeftDocument, WeftError};

pub use diff_accuracy::{
    run_diff_accuracy_corpus, AmbiguityCategory, AuxOracleCheck, AuxOracleKind, ClassMetrics,
    ConflictFlagMetrics, DiffAccuracyReport, FacetLabel, ScenarioCategory, ScenarioOutcome,
};
pub use invariants::{
    assert_deterministic_projection, assert_forward_mirror_converged, assert_replicas_converged,
    assert_save_reload_roundtrip, assert_valid_projected_tree, sorted_heads,
};
pub use workload::{
    generate_workload, GeneratedWorkload, TailWindow, WorkloadSpec, DEFAULT_WORKLOAD_SEED,
};

/// Deterministic SplitMix64-backed `JitterSource` for reproducible `weft-eval` testing.
#[derive(Debug, Clone)]
pub struct SeededJitter {
    state: u64,
    force_zero: bool,
}

impl SeededJitter {
    /// Creates a deterministic jitter source seeded by `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            state: seed ^ 0x9E37_79B9_7F4A_7C15,
            force_zero: false,
        }
    }

    /// Creates a fixed-zero jitter source to deliberately produce equal-key collisions across peers.
    pub fn fixed_zero() -> Self {
        Self {
            state: 0,
            force_zero: true,
        }
    }

    /// Advances the SplitMix64 generator and returns a deterministic `u64`.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

impl JitterSource for SeededJitter {
    fn next_u16(&mut self) -> u16 {
        if self.force_zero {
            0
        } else {
            (self.next_u64() >> 48) as u16
        }
    }
}

/// Synchronizes two `WeftDocument` replicas using existing persistent `automerge::sync::State`s
/// until both sides reach mutual quiescence. Returns the count of frames exchanged.
pub fn sync_pair_with_states(
    a: &mut WeftDocument,
    b: &mut WeftDocument,
    state_ab: &mut SyncState,
    state_ba: &mut SyncState,
) -> Result<usize, WeftError> {
    let mut frames = 0usize;
    let mut b_quiescent = false;

    for _ in 0..256 {
        let a_quiescent = if let Some(msg_a) = a.generate_sync_message(state_ab) {
            b_quiescent = false;
            b.receive_sync_message(state_ba, &msg_a)?;
            frames += 1;
            false
        } else {
            true
        };

        if a_quiescent && b_quiescent {
            return Ok(frames);
        }

        if let Some(msg_b) = b.generate_sync_message(state_ba) {
            b_quiescent = false;
            a.receive_sync_message(state_ab, &msg_b)?;
            frames += 1;
        } else {
            b_quiescent = true;
        }

        if a_quiescent && b_quiescent {
            return Ok(frames);
        }
    }

    Err(WeftError::TransportInterrupted {
        endpoint: "in-memory-pair".into(),
        partial_state_saved: frames > 0,
        detail: "sync_pair_with_states exceeded 256 rounds without mutual quiescence".into(),
    })
}

/// Synchronizes two `WeftDocument` replicas using fresh `automerge::sync::State`s.
pub fn sync_pair_fresh(a: &mut WeftDocument, b: &mut WeftDocument) -> Result<usize, WeftError> {
    let mut sa = SyncState::new();
    let mut sb = SyncState::new();
    sync_pair_with_states(a, b, &mut sa, &mut sb)
}

/// Simulates a partial sync session delivering at most `max_frames` messages (`max_frames >= 1`)
/// before interrupting mid-exchange. Returns `(delivered_frames, converged)`.
pub fn sync_pair_interrupted(
    a: &mut WeftDocument,
    b: &mut WeftDocument,
    state_ab: &mut SyncState,
    state_ba: &mut SyncState,
    max_frames: usize,
) -> Result<(usize, bool), WeftError> {
    let limit = max_frames.max(1);
    let mut delivered = 0usize;
    let mut b_quiescent = false;

    for _ in 0..256 {
        let a_quiescent = if let Some(msg_a) = a.generate_sync_message(state_ab) {
            b_quiescent = false;
            b.receive_sync_message(state_ba, &msg_a)?;
            delivered += 1;
            if delivered >= limit {
                return Ok((delivered, false));
            }
            false
        } else {
            true
        };

        if a_quiescent && b_quiescent {
            return Ok((delivered, true));
        }

        if let Some(msg_b) = b.generate_sync_message(state_ba) {
            b_quiescent = false;
            a.receive_sync_message(state_ab, &msg_b)?;
            delivered += 1;
            if delivered >= limit {
                return Ok((delivered, false));
            }
        } else {
            b_quiescent = true;
        }

        if a_quiescent && b_quiescent {
            return Ok((delivered, true));
        }
    }

    Ok((delivered, false))
}

/// Generates all unordered pairs `(i, j)` with `0 <= i < j < k` in a deterministic
/// Fisher-Yates permutation driven by `seed`.
pub fn permuted_pair_edges(k: usize, seed: u64) -> Vec<(usize, usize)> {
    let mut edges = Vec::with_capacity(k * k.saturating_sub(1) / 2);
    for i in 0..k {
        for j in (i + 1)..k {
            edges.push((i, j));
        }
    }
    let mut rng = SeededJitter::new(seed);
    for idx in (1..edges.len()).rev() {
        let swap_idx = (rng.next_u64() as usize) % (idx + 1);
        edges.swap(idx, swap_idx);
    }
    edges
}

/// Helper borrowing mutable references to two distinct indices in a slice.
pub fn split_two_mut<T>(slice: &mut [T], i: usize, j: usize) -> (&mut T, &mut T) {
    assert_ne!(i, j, "split_two_mut requires distinct indices");
    if i < j {
        let (head, tail) = slice.split_at_mut(j);
        (&mut head[i], &mut tail[0])
    } else {
        let (head, tail) = slice.split_at_mut(i);
        (&mut tail[0], &mut head[j])
    }
}

/// Drives pairwise sync rounds across `edges` repeatedly using the provided `states[i][j]` matrix
/// until a complete pass exchanges zero sync frames.
pub fn full_mesh_sync_with_states(
    replicas: &mut [WeftDocument],
    states: &mut [Vec<SyncState>],
    edges: &[(usize, usize)],
) -> Result<(), WeftError> {
    if replicas.len() <= 1 || edges.is_empty() {
        return Ok(());
    }
    for _ in 0..128 {
        let mut total_frames = 0usize;
        for &(i, j) in edges {
            let (doc_i, doc_j) = split_two_mut(replicas, i, j);
            let (row_i, row_j) = split_two_mut(states, i, j);
            total_frames += sync_pair_with_states(doc_i, doc_j, &mut row_i[j], &mut row_j[i])?;
        }
        if total_frames == 0 {
            return Ok(());
        }
    }
    Err(WeftError::TransportInterrupted {
        endpoint: "full-mesh".into(),
        partial_state_saved: true,
        detail: "full_mesh_sync_with_states did not reach quiescence within 128 passes".into(),
    })
}

/// Drives pairwise sync rounds across `edges` using fresh `SyncState`s until mutual quiescence.
pub fn full_mesh_sync_fresh(
    replicas: &mut [WeftDocument],
    edges: &[(usize, usize)],
) -> Result<(), WeftError> {
    let k = replicas.len();
    let mut states: Vec<Vec<SyncState>> = (0..k).map(|_| vec![SyncState::new(); k]).collect();
    full_mesh_sync_with_states(replicas, &mut states, edges)
}
