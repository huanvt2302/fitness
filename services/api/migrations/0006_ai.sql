-- The AI coach (F22). What is sent to a provider and what it answers is never stored here.

-- Only the operator's command adds rows.
CREATE TABLE admins (
  person_id UUID PRIMARY KEY REFERENCES profiles(id) ON DELETE CASCADE,
  granted_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE ai_settings (
  id BOOLEAN PRIMARY KEY DEFAULT true CHECK (id),
  is_on BOOLEAN NOT NULL,
  provider TEXT NOT NULL CHECK (provider IN ('GOOGLE','ANTHROPIC','OPENAI','COMPATIBLE')),
  address TEXT NOT NULL CHECK (length(address) <= 200),
  model TEXT NOT NULL CHECK (length(model) <= 200),
  -- Encrypted with AI_SECRET, together with the provider and address it belongs to.
  api_key BYTEA,
  daily_limit INTEGER NOT NULL CHECK (daily_limit BETWEEN 1 AND 50),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Numbers only, for the daily limit and the owner's costs. Kept for 60 days. The day is the UTC day.
CREATE TABLE ai_usage (
  person_id UUID NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  day DATE NOT NULL,
  requests INTEGER NOT NULL CHECK (requests >= 0),
  input_tokens BIGINT NOT NULL DEFAULT 0,
  output_tokens BIGINT NOT NULL DEFAULT 0,
  PRIMARY KEY (person_id, day)
);

CREATE INDEX ai_usage_by_day ON ai_usage (day);
