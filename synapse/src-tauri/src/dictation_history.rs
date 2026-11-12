//! What the user has dictated: a short, deletable history of recent transcripts
//! and running totals.
//!
//! The two are stored apart on purpose. `dictations` holds text, so it is
//! capped, clearable, and skipped entirely when the user turns history off.
//! `dictation_days` holds only counts, so the totals survive all of that
//! without keeping a word of what was said.

use rusqlite::{params, Connection};
use serde::Serialize;

/// Enough to recover a transcript that was pasted into the wrong window
/// yesterday, without growing into an archive of everything ever said.
const MAX_ENTRIES: i64 = 200;
/// Average typing speed, used for the "time saved" figure. It is an estimate
/// and the UI labels it as one.
const TYPING_WPM: f64 = 40.0;
const CHART_DAYS: i64 = 14;

#[derive(Serialize)]
pub struct Entry {
    id: i64,
    created_at: i64,
    text: String,
    words: i64,
    polish: String,
}

#[derive(Serialize)]
pub struct Day {
    day: String,
    words: i64,
}

#[derive(Serialize)]
pub struct Stats {
    words: i64,
    sessions: i64,
    duration_ms: i64,
    words_today: i64,
    streak_days: i64,
    minutes_saved: i64,
    /// Words per minute while speaking, 0 until there is something to measure.
    speaking_wpm: i64,
    recent: Vec<Day>,
}

pub struct Record<'a> {
    pub text: &'a str,
    pub words: usize,
    pub duration_ms: u64,
    pub polish: &'a str,
    pub keep_text: bool,
}

pub fn record(db: &Connection, entry: &Record) -> Result<(), String> {
    let day = chrono::Local::now().date_naive().to_string();
    let words = entry.words.min(i64::MAX as usize) as i64;
    let duration = entry.duration_ms.min(i64::MAX as u64) as i64;
    db.execute(
        "INSERT INTO dictation_days (day, words, sessions, duration_ms) VALUES (?1, ?2, 1, ?3)
         ON CONFLICT(day) DO UPDATE SET words = words + ?2, sessions = sessions + 1,
           duration_ms = duration_ms + ?3",
        params![day, words, duration],
    )
    .map_err(|e| e.to_string())?;
    if entry.keep_text {
        db.execute(
            "INSERT INTO dictations (created_at, text, words, polish) VALUES (?1, ?2, ?3, ?4)",
            params![crate::ids::now_ms(), entry.text, words, entry.polish],
        )
        .map_err(|e| e.to_string())?;
        db.execute(
            "DELETE FROM dictations WHERE id NOT IN
               (SELECT id FROM dictations ORDER BY id DESC LIMIT ?1)",
            [MAX_ENTRIES],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn list(db: &Connection) -> Result<Vec<Entry>, String> {
    let mut query = db
        .prepare("SELECT id, created_at, text, words, polish FROM dictations ORDER BY id DESC")
        .map_err(|e| e.to_string())?;
    let rows = query
        .query_map([], |row| {
            Ok(Entry {
                id: row.get(0)?,
                created_at: row.get(1)?,
                text: row.get(2)?,
                words: row.get(3)?,
                polish: row.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<_, _>>().map_err(|e| e.to_string())
}

pub fn delete(db: &Connection, id: i64) -> Result<(), String> {
    db.execute("DELETE FROM dictations WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// Removes the stored text. Totals stay: they contain no content.
pub fn clear(db: &Connection) -> Result<(), String> {
    db.execute("DELETE FROM dictations", [])
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub fn stats(db: &Connection) -> Result<Stats, String> {
    stats_on(db, chrono::Local::now().date_naive())
}

fn stats_on(db: &Connection, today: chrono::NaiveDate) -> Result<Stats, String> {
    let mut query = db
        .prepare("SELECT day, words, sessions, duration_ms FROM dictation_days ORDER BY day")
        .map_err(|e| e.to_string())?;
    let days: Vec<(String, i64, i64, i64)> = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))
        .map_err(|e| e.to_string())?
        .collect::<Result<_, _>>()
        .map_err(|e| e.to_string())?;

    let words: i64 = days.iter().map(|day| day.1).sum();
    let sessions: i64 = days.iter().map(|day| day.2).sum();
    let duration_ms: i64 = days.iter().map(|day| day.3).sum();
    let words_on = |date: chrono::NaiveDate| {
        let key = date.to_string();
        days.iter().find(|day| day.0 == key).map_or(0, |day| day.1)
    };

    // A streak is still alive until the end of today, so start from yesterday
    // when nothing has been dictated yet this morning.
    let mut cursor = if words_on(today) > 0 {
        today
    } else {
        today - chrono::Duration::days(1)
    };
    let mut streak_days = 0;
    while words_on(cursor) > 0 {
        streak_days += 1;
        cursor -= chrono::Duration::days(1);
    }

    let spoken_minutes = duration_ms as f64 / 60_000.0;
    let minutes_saved = (words as f64 / TYPING_WPM - spoken_minutes).max(0.0).round() as i64;
    let speaking_wpm = if spoken_minutes > 0.0 {
        (words as f64 / spoken_minutes).round() as i64
    } else {
        0
    };
    let recent = (0..CHART_DAYS)
        .rev()
        .map(|back| {
            let date = today - chrono::Duration::days(back);
            Day {
                day: date.to_string(),
                words: words_on(date),
            }
        })
        .collect();

    Ok(Stats {
        words,
        sessions,
        duration_ms,
        words_today: words_on(today),
        streak_days,
        minutes_saved,
        speaking_wpm,
        recent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn database() -> Connection {
        let db = Connection::open_in_memory().unwrap();
        crate::storage::initialize(&db).unwrap();
        db
    }

    fn entry(text: &str, keep_text: bool) -> Record<'_> {
        Record {
            text,
            words: crate::dictation_text::count_words(text),
            duration_ms: 6_000,
            polish: "off",
            keep_text,
        }
    }

    #[test]
    fn totals_survive_clearing_and_disabled_history() {
        let db = database();
        record(&db, &entry("one two three", true)).unwrap();
        record(&db, &entry("four five", false)).unwrap();
        assert_eq!(list(&db).unwrap().len(), 1);

        clear(&db).unwrap();
        assert!(list(&db).unwrap().is_empty());
        let stats = stats(&db).unwrap();
        assert_eq!((stats.words, stats.sessions, stats.words_today), (5, 2, 5));
        assert_eq!(stats.streak_days, 1);
        assert_eq!(stats.speaking_wpm, 25);
        assert_eq!(stats.recent.len(), 14);
        assert_eq!(stats.recent.last().unwrap().words, 5);
    }

    #[test]
    fn history_keeps_only_the_newest_entries_and_deletes_one() {
        let db = database();
        for index in 0..MAX_ENTRIES + 5 {
            record(&db, &entry(&format!("entry {index}"), true)).unwrap();
        }
        let entries = list(&db).unwrap();
        assert_eq!(entries.len() as i64, MAX_ENTRIES);
        assert_eq!(entries[0].text, format!("entry {}", MAX_ENTRIES + 4));

        delete(&db, entries[0].id).unwrap();
        assert_eq!(list(&db).unwrap().len() as i64, MAX_ENTRIES - 1);
    }

    #[test]
    fn streak_counts_back_from_today_or_yesterday_and_breaks_on_a_gap() {
        let db = database();
        let today = chrono::NaiveDate::from_ymd_opt(2026, 3, 10).unwrap();
        for day in ["2026-03-05", "2026-03-07", "2026-03-08", "2026-03-09"] {
            db.execute(
                "INSERT INTO dictation_days (day, words, sessions, duration_ms) VALUES (?1, 400, 1, 120000)",
                [day],
            )
            .unwrap();
        }
        let stats = stats_on(&db, today).unwrap();
        assert_eq!(stats.streak_days, 3);
        assert_eq!(stats.words_today, 0);
        // 1600 words at 40 wpm is 40 minutes of typing, minus 8 minutes spoken.
        assert_eq!(stats.minutes_saved, 32);

        let later = chrono::NaiveDate::from_ymd_opt(2026, 3, 12).unwrap();
        assert_eq!(stats_on(&db, later).unwrap().streak_days, 0);
    }
}
