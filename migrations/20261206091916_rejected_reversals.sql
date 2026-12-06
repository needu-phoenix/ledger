-- Add migration script here
ALTER TABLE rejected_transfers
    ADD COLUMN kind TEXT NOT NULL DEFAULT 'transfer'
        CHECK (kind IN ('transfer', 'reversal')),
    ADD COLUMN reverses_id BIGINT REFERENCES transactions(id),
    ADD CONSTRAINT rejected_transfers_kind_matches_reverses
        CHECK ((kind = 'reversal') = (reverses_id IS NOT NULL));

ALTER TABLE transactions
    ADD CONSTRAINT transactions_kind_matches_reverses
        CHECK ((kind = 'reversal') = (reverses_id IS NOT NULL));