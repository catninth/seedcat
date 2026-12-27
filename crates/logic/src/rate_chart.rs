use crate::rate_history::{HISTORY_MS, RateSample};

const STEPS: [u64; 9] = [1, 2, 5, 10, 20, 50, 100, 200, 500];
const NEAREST_MS: i64 = 2500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    Down,
    Up,
}

pub fn chart_maximum(samples: &[RateSample]) -> u64 {
    let highest = samples.iter().map(|sample| sample.down.max(sample.up)).max().unwrap_or(0);
    let mut unit = 1024;
    loop {
        if let Some(step) = STEPS.iter().find(|step| *step * unit >= highest) {
            return step * unit;
        }
        unit *= 1024;
    }
}

pub fn chart_points(samples: &[RateSample], rate: Rate, now: i64, maximum: u64) -> Vec<(f32, f32)> {
    let start = now - HISTORY_MS;
    let x = |time: i64| ((time - start) as f64 / HISTORY_MS as f64) as f32;
    let shown: Vec<_> = samples.iter().filter(|sample| sample.time >= start).collect();
    let Some(first) = shown.first() else { return vec![(0.0, 0.0), (1.0, 0.0)] };
    let line = shown.iter().map(|sample| (x(sample.time), (if rate == Rate::Down { sample.down } else { sample.up }) as f32 / maximum as f32));
    [(0.0, 0.0), (x(first.time), 0.0)].into_iter().chain(line).collect()
}

pub fn rate_at(samples: &[RateSample], time: i64) -> (u64, u64) {
    let nearest = samples.iter().min_by_key(|sample| (sample.time - time).abs());
    nearest.filter(|sample| (sample.time - time).abs() <= NEAREST_MS).map_or((0, 0), |sample| (sample.down, sample.up))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_000_000;

    fn samples() -> [RateSample; 2] {
        [RateSample { time: NOW - 10_000, down: 300, up: 0 }, RateSample { time: NOW, down: 1500 * 1024, up: 200 }]
    }

    #[test]
    fn the_top_of_the_chart_is_a_round_value_above_every_sample() {
        assert_eq!(chart_maximum(&[]), 1024);
        assert_eq!(chart_maximum(&samples()), 2 << 20);
        assert_eq!(chart_maximum(&[RateSample { time: NOW, down: 600 * 1024, up: 0 }]), 1 << 20);
    }

    #[test]
    fn the_line_starts_at_zero_and_ends_at_the_latest_sample() {
        let points = chart_points(&samples(), Rate::Down, NOW, chart_maximum(&samples()));
        assert_eq!(points[0], (0.0, 0.0));
        assert_eq!(points[1].1, 0.0);
        assert_eq!(points.last().unwrap().0, 1.0);
        assert_eq!(chart_points(&[], Rate::Up, NOW, 1024), [(0.0, 0.0), (1.0, 0.0)]);
    }

    #[test]
    fn a_moment_without_a_sample_has_no_traffic() {
        assert_eq!(rate_at(&samples(), NOW - 1000), (1500 * 1024, 200));
        assert_eq!(rate_at(&samples(), NOW - 100_000), (0, 0));
    }
}
