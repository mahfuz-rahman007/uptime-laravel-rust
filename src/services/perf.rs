use std::sync::LazyLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

use serde::Serialize;

const BUCKETS: usize = 32;

// Bucket i holds latencies whose bit length is i, i.e. [2^(i-1), 2^i) µs.
static HISTOGRAM: [AtomicU64; BUCKETS] = [const { AtomicU64::new(0) }; BUCKETS];
static REQUESTS: AtomicU64 = AtomicU64::new(0);
static TOTAL_US: AtomicU64 = AtomicU64::new(0);
static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

/// Starts the process uptime clock.
pub fn init() {
    LazyLock::force(&STARTED);
}

pub fn uptime_secs() -> u64 {
    STARTED.elapsed().as_secs()
}

pub fn record(micros: u64) {
    let bucket = ((u64::BITS - micros.leading_zeros()) as usize).min(BUCKETS - 1);
    HISTOGRAM[bucket].fetch_add(1, Relaxed);
    REQUESTS.fetch_add(1, Relaxed);
    TOTAL_US.fetch_add(micros, Relaxed);
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Latency {
    pub requests: u64,
    pub mean_us: u64,
    pub p50_us: u64,
    pub p99_us: u64,
}

pub fn snapshot() -> Latency {
    let counts: [u64; BUCKETS] = std::array::from_fn(|i| HISTOGRAM[i].load(Relaxed));
    let requests = REQUESTS.load(Relaxed);
    let total = TOTAL_US.load(Relaxed);

    Latency {
        requests,
        mean_us: total.checked_div(requests).unwrap_or(0),
        p50_us: percentile(&counts, 50),
        p99_us: percentile(&counts, 99),
    }
}

/// Upper bound (µs) of the bucket holding the nearest-rank `pct`th percentile; 0 when empty.
fn percentile(counts: &[u64; BUCKETS], pct: u64) -> u64 {
    let total: u64 = counts.iter().sum();
    let rank = (total * pct).div_ceil(100).max(1);
    let mut seen = 0;
    for (bucket, count) in counts.iter().enumerate() {
        seen += count;
        if total > 0 && seen >= rank {
            return 1 << bucket;
        }
    }
    0
}

#[derive(Debug, PartialEq, Serialize)]
pub struct ProcessStats {
    pub rss_mb: f64,
    pub threads: u64,
}

/// Reads /proc/self/status; None where it does not exist (not Linux).
pub fn process_stats() -> Option<ProcessStats> {
    parse_status(&std::fs::read_to_string("/proc/self/status").ok()?)
}

fn parse_status(status: &str) -> Option<ProcessStats> {
    let field = |name: &str| -> Option<u64> {
        let line = status
            .lines()
            .find_map(|line| line.strip_prefix(name)?.strip_prefix(':'))?;
        line.split_whitespace().next()?.parse().ok()
    };

    Some(ProcessStats {
        rss_mb: field("VmRSS")? as f64 / 1024.0,
        threads: field("Threads")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(filled: &[(usize, u64)]) -> [u64; BUCKETS] {
        let mut counts = [0; BUCKETS];
        for &(bucket, n) in filled {
            counts[bucket] = n;
        }
        counts
    }

    #[test]
    fn record_picks_the_log2_bucket() {
        let before: Vec<u64> = HISTOGRAM.iter().map(|b| b.load(Relaxed)).collect();
        record(0);
        record(1);
        record(1000); // 2^9 <= 1000 < 2^10 -> bucket 10
        record(u64::MAX); // clamps to the last bucket
        let grew = |i: usize| HISTOGRAM[i].load(Relaxed) - before[i];

        assert!(grew(0) >= 1 && grew(1) >= 1 && grew(10) >= 1 && grew(BUCKETS - 1) >= 1);
    }

    #[test]
    fn percentiles_use_nearest_rank_bucket_bounds() {
        let counts = counts(&[(3, 90), (10, 9), (20, 1)]);

        assert_eq!(percentile(&counts, 50), 8);
        assert_eq!(percentile(&counts, 90), 8);
        assert_eq!(percentile(&counts, 99), 1 << 10);
        assert_eq!(percentile(&counts, 100), 1 << 20);
    }

    #[test]
    fn an_empty_histogram_has_zero_percentiles() {
        assert_eq!(percentile(&[0; BUCKETS], 99), 0);
    }

    #[test]
    fn parses_rss_and_threads() {
        let sample = "Name:\tapp\nVmPeak:\t 999 kB\nVmRSS:\t   20480 kB\nThreads:\t12\n";

        assert_eq!(
            parse_status(sample),
            Some(ProcessStats {
                rss_mb: 20.0,
                threads: 12
            })
        );
    }

    #[test]
    fn missing_or_garbled_fields_give_none() {
        assert_eq!(parse_status("Name:\tapp\nThreads:\t3\n"), None);
        assert_eq!(parse_status("VmRSS:\tlots kB\nThreads:\t3\n"), None);
        assert_eq!(parse_status(""), None);
    }
}
