-- Only the structured observations survive a scan. Never cache user photos.
CREATE TABLE IF NOT EXISTS grade_observations (
    fingerprint text PRIMARY KEY,
    observation jsonb NOT NULL
);

CREATE TABLE IF NOT EXISTS dex_supplements (
    source text PRIMARY KEY,
    data jsonb NOT NULL,
    refreshed_at timestamp NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS arena_matches (
    code text PRIMARY KEY,
    host bigint NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    guest bigint REFERENCES users(id) ON DELETE CASCADE,
    state jsonb NOT NULL,
    updated_at timestamp NOT NULL DEFAULT now(),
    CHECK(host <> guest)
);
CREATE INDEX IF NOT EXISTS arena_activity ON arena_matches(updated_at);

-- Each stock row represents one specific physical lot. Nothing is minted on demand.
CREATE TABLE IF NOT EXISTS buy_orders (
    id bigserial PRIMARY KEY,
    customer bigint REFERENCES users(id) ON DELETE SET NULL,
    title text NOT NULL,
    amount bigint NOT NULL CHECK(amount>0),
    status text NOT NULL DEFAULT 'reserved' CHECK(status IN ('reserved','shipped','cancelled')),
    revealed int NOT NULL DEFAULT 0,
    created_at timestamp NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX IF NOT EXISTS buy_one_pending ON buy_orders(customer) WHERE status='reserved';

CREATE TABLE IF NOT EXISTS buy_stock (
    id bigserial PRIMARY KEY,
    kind text NOT NULL CHECK(kind IN ('collection','custom','pack')),
    title text NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 100),
    cents int NOT NULL CHECK(cents>0),
    cards text[] NOT NULL CHECK(cardinality(cards) BETWEEN 1 AND 500 AND array_position(cards,NULL) IS NULL),
    order_id bigint REFERENCES buy_orders(id),
    CHECK(kind!='custom' OR cardinality(cards)=1)
);
CREATE INDEX IF NOT EXISTS buy_assigned ON buy_stock(order_id);
ALTER TABLE buy_stock ADD COLUMN IF NOT EXISTS listed boolean NOT NULL DEFAULT true;
