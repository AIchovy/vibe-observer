-- The parser now extracts UserPrompt events from user lines in JSONL.
-- Existing DBs were indexed without that extraction, so reset
-- backfill_state so the next launch re-reads every JSONL and emits
-- the missing UserPrompts. Dedup keys on raw_events prevent any other
-- event types from being re-inserted.
DELETE FROM backfill_state;
