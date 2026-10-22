//! Uniform sample generation: Monte Carlo, Latin hypercube, scrambled Sobol.
//!
//! Every method fills `out` with uniforms in (0, 1) for trials `start..start + out.len()` of a
//! run with `total` trials. Results depend only on (method, seed, stream, dimension, trial index),
//! never on how the run is split into blocks.

use eightball_model::Sampling;

use crate::rng::{Stream, mix64};

/// Latin hypercube stratification is applied within consecutive blocks of this many trials
/// (Crystal Ball calls this the LHS "sample size"). Bounding it keeps memory O(block) per
/// assumption while every complete block is exactly stratified.
pub const LHS_BLOCK: u64 = 1000;

const SUB_MC: u32 = 0;
const SUB_LHS_PERM: u32 = 1;
const SUB_LHS_JITTER: u32 = 2;
const SUB_SOBOL_JITTER: u32 = 3;

#[derive(Debug, Clone, Copy)]
pub struct UniformSource {
    pub method: Sampling,
    pub seed: u64,
    /// Stream id (e.g. `stream_id(assumption_name)`).
    pub stream: u64,
    /// Sobol dimension (e.g. the assumption's declaration index).
    pub dimension: u32,
    pub total: u64,
}

impl UniformSource {
    pub fn fill(&self, start: u64, out: &mut [f64]) {
        let s = Stream::new(self.seed, self.stream);
        match self.method {
            Sampling::MonteCarlo => {
                for (k, o) in out.iter_mut().enumerate() {
                    *o = s.uniform(start + k as u64, SUB_MC);
                }
            }
            Sampling::LatinHypercube => self.fill_lhs(&s, start, out),
            Sampling::Sobol => self.fill_sobol(&s, start, out),
        }
    }

    fn fill_lhs(&self, s: &Stream, start: u64, out: &mut [f64]) {
        let end = start + out.len() as u64;
        let mut i = start;
        while i < end {
            let block = i / LHS_BLOCK;
            let b0 = block * LHS_BLOCK;
            let len = LHS_BLOCK.min(self.total.saturating_sub(b0)).max(1);
            // rank[j] = stratum assigned to trial b0 + j: a random permutation of 0..len.
            let mut order: Vec<(u64, u32)> = (0..len)
                .map(|j| (s.u64(b0 + j, SUB_LHS_PERM), j as u32))
                .collect();
            order.sort_unstable();
            let mut stratum = vec![0u32; len as usize];
            for (r, &(_, j)) in order.iter().enumerate() {
                stratum[j as usize] = r as u32;
            }
            let stop = end.min(b0 + len);
            while i < stop {
                let j = (i - b0) as usize;
                let jitter = s.uniform(i, SUB_LHS_JITTER);
                out[(i - start) as usize] = (f64::from(stratum[j]) + jitter) / len as f64;
                i += 1;
            }
        }
    }

    fn fill_sobol(&self, s: &Stream, start: u64, out: &mut [f64]) {
        // sobol_burley offers NUM_DIMENSIONS dims; beyond that, reuse a dimension with a
        // different scramble seed ("padding"), which keeps per-dimension stratification.
        let dims = sobol_burley::NUM_DIMENSIONS;
        let dim = self.dimension % dims;
        let pad = u64::from(self.dimension / dims);
        let scramble = mix64(self.seed ^ mix64(pad.wrapping_add(0x5EED))) as u32;
        for (k, o) in out.iter_mut().enumerate() {
            let i = start + k as u64;
            // Sobol index is u32; wrap (with a new scramble) beyond 2^32 trials.
            let base = f64::from(sobol_burley::sample(
                i as u32,
                dim,
                scramble ^ ((i >> 32) as u32),
            ));
            // The f32 sample has 24 bits; add uniform jitter within its 2^-24 cell.
            let u = base + s.uniform(i, SUB_SOBOL_JITTER) * (1.0 / 16_777_216.0);
            *o = u.clamp(f64::MIN_POSITIVE, 1.0 - f64::EPSILON / 2.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::stream_id;

    fn src(method: Sampling, total: u64) -> UniformSource {
        UniformSource {
            method,
            seed: 999,
            stream: stream_id("x"),
            dimension: 0,
            total,
        }
    }

    #[test]
    fn block_splitting_does_not_change_values() {
        for m in [
            Sampling::MonteCarlo,
            Sampling::LatinHypercube,
            Sampling::Sobol,
        ] {
            let s = src(m, 2500);
            let mut whole = vec![0.0; 2500];
            s.fill(0, &mut whole);
            let mut pieces = vec![0.0; 2500];
            for (i, chunk) in pieces.chunks_mut(333).enumerate() {
                s.fill(i as u64 * 333, chunk);
            }
            assert_eq!(whole, pieces, "{m:?}");
            assert!(whole.iter().all(|&u| u > 0.0 && u < 1.0));
        }
    }

    #[test]
    fn lhs_blocks_are_exactly_stratified() {
        let total = 2500; // two full blocks + a block of 500
        let s = src(Sampling::LatinHypercube, total);
        let mut u = vec![0.0; total as usize];
        s.fill(0, &mut u);
        for (b0, len) in [(0usize, 1000usize), (1000, 1000), (2000, 500)] {
            let mut seen = vec![false; len];
            for &x in &u[b0..b0 + len] {
                let k = (x * len as f64) as usize;
                assert!(!seen[k], "stratum {k} used twice");
                seen[k] = true;
            }
        }
    }

    #[test]
    fn sobol_is_more_uniform_than_mc() {
        let n = 4096;
        let discrepancy = |m| {
            let mut u = vec![0.0; n];
            src(m, n as u64).fill(0, &mut u);
            u.sort_by(f64::total_cmp);
            u.iter()
                .enumerate()
                .map(|(i, &x)| (x - (i as f64 + 0.5) / n as f64).abs())
                .fold(0.0, f64::max)
        };
        assert!(discrepancy(Sampling::Sobol) < discrepancy(Sampling::MonteCarlo));
        assert!(discrepancy(Sampling::Sobol) < 2.0 / n as f64);
    }
}
