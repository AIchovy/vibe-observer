-- Generic key-value table for user-facing preferences (mode, subscription
-- pricing, etc.). Kept separate from pricing_models / config so it's easy
-- to extend without schema migrations every time we add a knob.
CREATE TABLE user_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- Defaults. The app will auto-detect API key presence on first launch
-- and may update mode accordingly.
INSERT INTO user_settings (key, value, updated_at) VALUES
    ('user_mode', 'auto',       '1970-01-01T00:00:00Z'),
    ('subscription_plan', 'team', '1970-01-01T00:00:00Z'),
    ('subscription_monthly_usd', '200', '1970-01-01T00:00:00Z');
