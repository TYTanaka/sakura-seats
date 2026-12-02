CREATE TABLE buyer_accounts (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    email text NOT NULL UNIQUE,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE buyer_sessions (
    token_hash text PRIMARY KEY,
    buyer_id bigint NOT NULL REFERENCES buyer_accounts(id),
    verified_at timestamptz NOT NULL,
    expires_at timestamptz NOT NULL
);
CREATE INDEX buyer_sessions_expiry ON buyer_sessions (expires_at);

ALTER TABLE email_challenges ADD COLUMN browser_key text;
CREATE INDEX email_challenges_browser ON email_challenges (browser_key)
    WHERE consumed_at IS NULL AND browser_key IS NOT NULL;

ALTER TABLE orders
    ADD COLUMN buyer_id bigint REFERENCES buyer_accounts(id),
    ADD COLUMN hold_request_key text,
    ADD CONSTRAINT orders_hold_request_buyer CHECK (hold_request_key IS NULL OR buyer_id IS NOT NULL);
CREATE UNIQUE INDEX orders_hold_request ON orders (hold_request_key)
    WHERE hold_request_key IS NOT NULL;
