-- Add migration script here
CREATE TABLE idempotency_keys (
    key              TEXT        PRIMARY KEY,
    request          JSONB       NOT NULL,
    response_status  SMALLINT,
    response_body    JSONB,
    hits             INTEGER     NOT NULL DEFAULT 0,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE rejected_transfers (
    id               BIGINT      GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    from_account_id  BIGINT      NOT NULL REFERENCES accounts(id),
    to_account_id    BIGINT      NOT NULL REFERENCES accounts(id),
    amount           BIGINT      NOT NULL,
    reason           TEXT        NOT NULL CHECK (reason IN ('insufficient_funds')),
    idempotency_key  TEXT        NOT NULL REFERENCES idempotency_keys(key),
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now()
);