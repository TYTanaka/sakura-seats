CREATE TYPE order_status AS ENUM ('held', 'paid', 'expired');

CREATE TABLE event_settings (
    id boolean PRIMARY KEY DEFAULT true CHECK (id),
    sales_start timestamptz,
    sales_end timestamptz,
    publish_at timestamptz,
    approved_at timestamptz,
    published_at timestamptz,
    CHECK (sales_end IS NULL OR sales_start IS NULL OR sales_start < sales_end),
    CHECK (publish_at IS NULL OR (sales_end IS NOT NULL AND sales_end <= publish_at))
);
INSERT INTO event_settings DEFAULT VALUES;

CREATE TABLE seats (
    id text PRIMARY KEY,
    zone text NOT NULL CHECK (zone IN ('A','B','C','D','E','F','G','H','I','W')),
    floor smallint NOT NULL CHECK (floor IN (1, 2)),
    row_no smallint NOT NULL,
    seat_no smallint NOT NULL CHECK (seat_no > 0),
    section text NOT NULL,
    blocked_view boolean NOT NULL DEFAULT false,
    enabled boolean NOT NULL DEFAULT true,
    priority smallint NOT NULL,
    UNIQUE (row_no, section, seat_no)
);

CREATE TABLE orders (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    hold_token text NOT NULL UNIQUE,
    order_token text NOT NULL UNIQUE,
    status order_status NOT NULL DEFAULT 'held',
    zone text NOT NULL CHECK (zone IN ('A','B','C','D','E','F','G','H','I','W')),
    adults smallint NOT NULL CHECK (adults BETWEEN 0 AND 8),
    children smallint NOT NULL CHECK (children BETWEEN 0 AND 8),
    CHECK (adults + children BETWEEN 1 AND 8),
    special_seats text[] NOT NULL DEFAULT '{}',
    name text,
    email text,
    phone text,
    email_verified_at timestamptz,
    expires_at timestamptz NOT NULL,
    paid_at timestamptz,
    CHECK ((status = 'paid') = (paid_at IS NOT NULL)),
    CHECK (paid_at IS NULL OR (email IS NOT NULL AND email_verified_at IS NOT NULL))
);
CREATE INDEX orders_inventory ON orders (zone, status);
CREATE INDEX orders_email ON orders (email) WHERE status = 'paid';

CREATE TABLE payments (
    order_id bigint PRIMARY KEY REFERENCES orders(id),
    idempotency_key text NOT NULL UNIQUE,
    provider_reference text NOT NULL UNIQUE,
    amount_yen integer NOT NULL CHECK (amount_yen > 0)
);

CREATE TABLE tickets (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    order_id bigint NOT NULL REFERENCES orders(id),
    position smallint NOT NULL,
    seat_id text NOT NULL UNIQUE REFERENCES seats(id),
    child boolean NOT NULL,
    qr_token text NOT NULL UNIQUE,
    share_token text UNIQUE,
    checked_at timestamptz,
    UNIQUE (order_id, position)
);

CREATE TABLE email_challenges (
    token text PRIMARY KEY,
    email text NOT NULL,
    order_id bigint REFERENCES orders(id),
    code_mac text NOT NULL,
    expires_at timestamptz NOT NULL,
    attempts smallint NOT NULL DEFAULT 0,
    consumed_at timestamptz
);

CREATE TABLE rate_limits (
    bucket text PRIMARY KEY,
    started_at timestamptz NOT NULL,
    hits integer NOT NULL
);

CREATE TABLE outbox (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    dedupe_key text NOT NULL UNIQUE,
    recipient text NOT NULL,
    subject text NOT NULL,
    body text NOT NULL,
    attachment bytea,
    created_at timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE audit (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    actor text NOT NULL,
    action text NOT NULL,
    details text NOT NULL,
    created_at timestamptz NOT NULL DEFAULT now()
);
