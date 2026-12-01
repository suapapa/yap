use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyActivity {
    pub date: String,
    pub words: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeatmapCell {
    pub date: String,
    pub words: u64,
    pub level: u8,
    pub in_future: bool,
}

pub fn activity_level(words: u64) -> u8 {
    match words {
        0 => 0,
        1..=99 => 1,
        100..=499 => 2,
        500..=1499 => 3,
        _ => 4,
    }
}

pub fn build_heatmap(
    daily: &[DailyActivity],
    today: NaiveDate,
    weeks: usize,
) -> Vec<Vec<HeatmapCell>> {
    let words: HashMap<&str, u64> = daily.iter().map(|d| (d.date.as_str(), d.words)).collect();
    let days_since_sunday = i64::from(today.weekday().num_days_from_sunday());
    let start = today - Duration::days(days_since_sunday + (weeks.saturating_sub(1) as i64) * 7);

    let mut columns = Vec::with_capacity(weeks);
    let mut cursor = start;
    for _ in 0..weeks {
        let mut column = Vec::with_capacity(7);
        for _ in 0..7 {
            let key = cursor.format("%Y-%m-%d").to_string();
            let count = words.get(key.as_str()).copied().unwrap_or(0);
            column.push(HeatmapCell {
                date: key,
                words: count,
                level: activity_level(count),
                in_future: cursor > today,
            });
            cursor += Duration::days(1);
        }
        columns.push(column);
    }
    columns
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_20_week_sunday_aligned_grid() {
        let today = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        let grid = build_heatmap(
            &[DailyActivity {
                date: "2026-12-01".into(),
                words: 600,
            }],
            today,
            20,
        );
        assert_eq!(grid.len(), 20);
        assert_eq!(grid[19].len(), 7);
        let today_cell = grid[19].iter().find(|c| c.date == "2026-12-01").unwrap();
        assert_eq!(today_cell.level, 3);
        assert!(!today_cell.in_future);
    }
}
