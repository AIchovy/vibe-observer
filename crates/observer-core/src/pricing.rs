use anyhow::{Context, Result};
use chrono::NaiveDate;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

const EMBEDDED_PRICING: &str = include_str!("pricing.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PricingFile {
    pub version: String,
    pub models: Vec<ModelPrice>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelPrice {
    pub model_id: String,
    pub valid_from: NaiveDate,
    pub input_per_mtok: f64,
    pub output_per_mtok: f64,
    pub cache_read_per_mtok: f64,
    pub cache_write_per_mtok: f64,
}

/// Load the embedded pricing file (always succeeds for valid bundle).
pub fn embedded() -> Result<PricingFile> {
    serde_json::from_str(EMBEDDED_PRICING).context("parsing embedded pricing.json")
}

/// Sync the given pricing into the `pricing_models` table (idempotent upsert).
pub fn sync_into_db(conn: &Connection, pricing: &PricingFile) -> Result<usize> {
    let tx = conn.unchecked_transaction()?;
    let mut count = 0usize;
    for m in &pricing.models {
        tx.execute(
            "INSERT INTO pricing_models
                (model_id, valid_from, input_per_mtok, output_per_mtok,
                 cache_read_per_mtok, cache_write_per_mtok)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(model_id, valid_from) DO UPDATE SET
                 input_per_mtok = excluded.input_per_mtok,
                 output_per_mtok = excluded.output_per_mtok,
                 cache_read_per_mtok = excluded.cache_read_per_mtok,
                 cache_write_per_mtok = excluded.cache_write_per_mtok",
            params![
                m.model_id,
                m.valid_from.to_string(),
                m.input_per_mtok,
                m.output_per_mtok,
                m.cache_read_per_mtok,
                m.cache_write_per_mtok,
            ],
        )?;
        count += 1;
    }
    tx.commit()?;
    Ok(count)
}

/// Compute USD cost given token usage and a model+date. Picks the latest pricing
/// row with `valid_from <= as_of_date`. Returns 0.0 if no pricing row matches
/// (unknown model — surface upstream rather than guess).
pub fn cost_usd(
    conn: &Connection,
    model_id: &str,
    as_of_date: NaiveDate,
    input_tokens: u64,
    output_tokens: u64,
    cache_read_tokens: u64,
    cache_write_tokens: u64,
) -> Result<f64> {
    // Longest-prefix match: real Claude Code model IDs include a `-YYYYMMDD`
    // release suffix (e.g. `claude-haiku-4-5-20251001`). Pricing rows are keyed
    // by the canonical base id (e.g. `claude-haiku-4-5`). Match by prefix so
    // suffixed IDs resolve to their family's pricing.
    let row: Option<(f64, f64, f64, f64)> = conn
        .query_row(
            "SELECT input_per_mtok, output_per_mtok, cache_read_per_mtok, cache_write_per_mtok
             FROM pricing_models
             WHERE valid_from <= ?2
               AND ?1 LIKE model_id || '%'
             ORDER BY LENGTH(model_id) DESC, valid_from DESC
             LIMIT 1",
            params![model_id, as_of_date.to_string()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .ok();

    let Some((inp, out, cr, cw)) = row else {
        return Ok(0.0);
    };
    let cost = (input_tokens as f64) * inp / 1_000_000.0
        + (output_tokens as f64) * out / 1_000_000.0
        + (cache_read_tokens as f64) * cr / 1_000_000.0
        + (cache_write_tokens as f64) * cw / 1_000_000.0;
    Ok(cost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn open() -> rusqlite::Connection {
        let tmp = tempfile::tempdir().unwrap();
        let db_path = tmp.path().join("t.db");
        // Leak the tempdir to keep the file alive for the test duration.
        std::mem::forget(tmp);
        db::open_at(&db_path).unwrap()
    }

    #[test]
    fn embedded_parses() {
        let p = embedded().unwrap();
        assert!(p.models.iter().any(|m| m.model_id == "claude-opus-4-7"));
    }

    #[test]
    fn sync_is_idempotent() {
        let conn = open();
        let pricing = embedded().unwrap();
        let n1 = sync_into_db(&conn, &pricing).unwrap();
        let n2 = sync_into_db(&conn, &pricing).unwrap();
        assert_eq!(n1, n2);

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM pricing_models", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count as usize, pricing.models.len());
    }

    #[test]
    fn cost_uses_pricing_valid_at_date() {
        let conn = open();
        sync_into_db(&conn, &embedded().unwrap()).unwrap();
        // 1M input tokens of opus-4-7 = 15.0 USD per embedded pricing.
        let c = cost_usd(
            &conn,
            "claude-opus-4-7",
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            1_000_000,
            0,
            0,
            0,
        )
        .unwrap();
        assert!((c - 15.0).abs() < 1e-9);
    }

    #[test]
    fn date_suffixed_model_resolves_via_prefix() {
        let conn = open();
        sync_into_db(&conn, &embedded().unwrap()).unwrap();
        // Claude Code reports the model as `claude-haiku-4-5-20251001`; pricing
        // is keyed by `claude-haiku-4-5`. The lookup must resolve via prefix match.
        let c = cost_usd(
            &conn,
            "claude-haiku-4-5-20251001",
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            1_000_000,
            0,
            0,
            0,
        )
        .unwrap();
        // 0.8 per mtok input for haiku-4-5 per embedded pricing.
        assert!((c - 0.8).abs() < 1e-9, "got {c}");
    }

    #[test]
    fn unknown_model_costs_zero() {
        let conn = open();
        sync_into_db(&conn, &embedded().unwrap()).unwrap();
        let c = cost_usd(
            &conn,
            "claude-imaginary-9000",
            NaiveDate::from_ymd_opt(2026, 6, 1).unwrap(),
            10_000_000,
            0,
            0,
            0,
        )
        .unwrap();
        assert_eq!(c, 0.0);
    }
}
