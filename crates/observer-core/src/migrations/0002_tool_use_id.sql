-- Add tool_use_id so ToolResult events can match back to the tool_calls
-- row they correspond to.
ALTER TABLE tool_calls ADD COLUMN tool_use_id TEXT;
CREATE INDEX idx_tool_calls_tool_use_id ON tool_calls(tool_use_id);
