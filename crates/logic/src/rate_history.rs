use std::collections::{HashMap, VecDeque};

pub const HISTORY_SECONDS: u32 = 300;
pub const HISTORY_MS: i64 = HISTORY_SECONDS as i64 * 1000;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RateSample {
    pub time: i64,
    pub down: u64,
    pub up: u64,
}

#[derive(Default)]
pub struct RateHistory(HashMap<String, VecDeque<RateSample>>);

impl RateHistory {
    pub fn record(&mut self, key: &str, sample: RateSample) {
        let idle = |sample: &RateSample| sample.down == 0 && sample.up == 0;
        let Some(series) = self.0.get_mut(key) else {
            if !idle(&sample) {
                self.0.insert(key.to_owned(), VecDeque::from([sample]));
            }
            return;
        };
        series.push_back(sample);
        while series.front().is_some_and(|first| first.time < sample.time - HISTORY_MS) {
            series.pop_front();
        }
        if series.iter().all(idle) {
            self.0.remove(key);
        }
    }

    pub fn read(&self, key: &str) -> Vec<RateSample> {
        self.0.get(key).map(|series| series.iter().copied().collect()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_minutes_of_real_traffic_are_kept() {
        let mut history = RateHistory::default();
        let sample = |time, down| RateSample { time, down, up: 0 };
        history.record("a", sample(0, 0));
        assert_eq!(history.read("a"), []);
        history.record("a", sample(1000, 5));
        history.record("a", sample(2000, 0));
        assert_eq!(history.read("a").len(), 2);
        history.record("a", sample(1001 + HISTORY_MS, 0));
        assert_eq!(history.read("a"), []);
    }
}
