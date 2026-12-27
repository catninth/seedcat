use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::format::compare_text;

#[derive(Clone, Debug, PartialEq)]
pub enum SortValue {
    Text(String),
    Number(f64),
    Missing,
}

impl From<u64> for SortValue {
    fn from(value: u64) -> Self {
        Self::Number(value as f64)
    }
}

impl From<i64> for SortValue {
    fn from(value: i64) -> Self {
        Self::Number(value as f64)
    }
}

impl From<f64> for SortValue {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<String> for SortValue {
    fn from(value: String) -> Self {
        Self::Text(value)
    }
}

impl<T: Into<SortValue>> From<Option<T>> for SortValue {
    fn from(value: Option<T>) -> Self {
        value.map_or(Self::Missing, Into::into)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sort {
    pub column: String,
    pub descending: bool,
}

impl Sort {
    pub fn toggled(current: Option<&Self>, column: &str) -> Self {
        Self { column: column.to_owned(), descending: current.is_some_and(|sort| sort.column == column && !sort.descending) }
    }
}

fn compare(left: &SortValue, right: &SortValue, descending: bool) -> Ordering {
    let order = match (left, right) {
        (SortValue::Missing, SortValue::Missing) => return Ordering::Equal,
        (SortValue::Missing, _) => return Ordering::Greater,
        (_, SortValue::Missing) => return Ordering::Less,
        (SortValue::Number(left), SortValue::Number(right)) => left.total_cmp(right),
        (SortValue::Text(left), SortValue::Text(right)) => compare_text(left, right),
        (SortValue::Number(_), SortValue::Text(_)) => Ordering::Less,
        (SortValue::Text(_), SortValue::Number(_)) => Ordering::Greater,
    };
    if descending { order.reverse() } else { order }
}

pub fn sort_rows<Row>(rows: &mut Vec<Row>, value: impl Fn(&Row) -> SortValue, descending: bool) {
    let mut valued: Vec<_> = rows.drain(..).map(|row| (value(&row), row)).collect();
    valued.sort_by(|(left, _), (right, _)| compare(left, right, descending));
    rows.extend(valued.into_iter().map(|(_, row)| row));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn order(values: &[Option<f64>], descending: bool) -> Vec<Option<f64>> {
        let mut rows = values.to_vec();
        sort_rows(&mut rows, |value| (*value).into(), descending);
        rows
    }

    #[test]
    fn missing_values_stay_last_in_both_directions() {
        let values = [None, Some(3.0), None, Some(0.0), Some(20.0)];
        assert_eq!(order(&values, false), [Some(0.0), Some(3.0), Some(20.0), None, None]);
        assert_eq!(order(&values, true), [Some(20.0), Some(3.0), Some(0.0), None, None]);
    }

    #[test]
    fn names_follow_hungarian_order_and_treat_digits_as_numbers() {
        let mut rows = vec!["resz 10", "zebra", "Ősz", "resz 2", "alma", "olaj"];
        sort_rows(&mut rows, |name| (*name).to_owned().into(), false);
        assert_eq!(rows, ["alma", "olaj", "Ősz", "resz 2", "resz 10", "zebra"]);
    }

    #[test]
    fn rows_with_equal_values_keep_their_order_when_the_direction_changes() {
        let ids = |descending| {
            let mut rows = vec![("a", 0_u64), ("b", 5), ("c", 0)];
            sort_rows(&mut rows, |(_, rate)| (*rate).into(), descending);
            rows.into_iter().map(|(id, _)| id).collect::<String>()
        };
        assert_eq!((ids(false).as_str(), ids(true).as_str()), ("acb", "bac"));
    }

    #[test]
    fn the_same_column_changes_direction_and_another_starts_ascending() {
        let first = Sort::toggled(None, "a");
        let second = Sort::toggled(Some(&first), "a");
        assert_eq!((first.descending, second.descending, Sort::toggled(Some(&second), "b").descending), (false, true, false));
    }
}
