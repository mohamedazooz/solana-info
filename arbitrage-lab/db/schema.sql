-- Complete arbitrage-lab database schema (SQLite dialect).
-- Raw u128/i128 token amounts are stored as TEXT (SQLite ints are 64-bit).
-- Evidence labels follow Solana-DeFi-Knowledge/AGENTS.md discipline:
--   OFFICIAL_DOCUMENTED | SOURCE_CODE_VERIFIED | DERIVED_FORMULA |
--   ENGINEERING_RECOMMENDATION | UNVERIFIED_VERSION_SENSITIVE
-- No private keys, signatures, or transaction wires are stored (hashes only).

PRAGMA foreign_keys = ON;

-- ---------------------------------------------------------------------------
-- Discovered pools (one row per pool address; venue-normalized)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS pools (
    address          TEXT PRIMARY KEY,
    venue            TEXT NOT NULL CHECK (venue IN
                       ('DLMM','DAMM_V2','RAYDIUM_CLMM','RAYDIUM_CPMM','RAYDIUM_AMM_V4','RAYDIUM_STD')),
    program_id       TEXT NOT NULL,
    token_a_mint     TEXT,
    token_b_mint     TEXT,
    token_a_decimals INTEGER,
    token_b_decimals INTEGER,
    amm_config       TEXT,
    tick_spacing     INTEGER,
    bin_step         INTEGER,
    status           INTEGER,
    fee_on           INTEGER,
    created_at_ms    INTEGER,
    first_seen_at    TEXT NOT NULL DEFAULT (datetime('now')),
    last_seen_at     TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_pools_venue ON pools(venue);
CREATE INDEX IF NOT EXISTS idx_pools_pair ON pools(token_a_mint, token_b_mint);

-- ---------------------------------------------------------------------------
-- Slot-consistent pool snapshots (one immutable snapshot per (pool, slot))
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS pool_snapshots (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    pool_address     TEXT NOT NULL REFERENCES pools(address) ON DELETE CASCADE,
    slot             INTEGER NOT NULL,
    liquidity_raw    TEXT,
    sqrt_price_x64   TEXT,
    tick_current     INTEGER,
    active_bin_id    INTEGER,
    reserve_a_raw    TEXT,
    reserve_b_raw    TEXT,
    captured_at      TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (pool_address, slot)
);
CREATE INDEX IF NOT EXISTS idx_snapshots_pool_slot ON pool_snapshots(pool_address, slot DESC);

-- DLMM bin state at a snapshot slot
CREATE TABLE IF NOT EXISTS pool_bins (
    pool_address      TEXT NOT NULL REFERENCES pools(address) ON DELETE CASCADE,
    slot              INTEGER NOT NULL,
    bin_id            INTEGER NOT NULL,
    amount_x_raw      TEXT NOT NULL,
    amount_y_raw      TEXT NOT NULL,
    price_q64         TEXT,
    liquidity_supply  TEXT,
    PRIMARY KEY (pool_address, slot, bin_id)
);

-- CLMM tick boundaries at a snapshot slot (incl. limit-order cohorts)
CREATE TABLE IF NOT EXISTS pool_ticks (
    pool_address               TEXT NOT NULL REFERENCES pools(address) ON DELETE CASCADE,
    slot                       INTEGER NOT NULL,
    tick_index                 INTEGER NOT NULL,
    sqrt_price_x64             TEXT,
    liquidity_net_raw          TEXT,        -- signed i128 as TEXT
    liquidity_gross_raw        TEXT,
    limit_orders_unfilled_raw  TEXT NOT NULL DEFAULT '0',
    PRIMARY KEY (pool_address, slot, tick_index)
);

-- ---------------------------------------------------------------------------
-- Kamino reserves (flash-loan capacity + live fee scale factor)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS kamino_reserves (
    reserve_address    TEXT PRIMARY KEY,
    lending_market     TEXT NOT NULL,
    mint               TEXT NOT NULL,
    token_program      TEXT NOT NULL,
    supply_vault       TEXT,
    fee_vault          TEXT,
    available_raw      TEXT NOT NULL,       -- u128 as TEXT
    flash_loan_fee_sf  INTEGER,             -- U68F60 scale factor; NULL = unknown
    slot               INTEGER,
    updated_at         TEXT NOT NULL DEFAULT (datetime('now'))
);

-- ---------------------------------------------------------------------------
-- Market snapshot batches (slot coherence evidence per fetch)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS market_snapshots (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    slot           INTEGER NOT NULL,
    source         TEXT NOT NULL,           -- rpc label / ws label, never credentials
    accounts_count INTEGER NOT NULL,
    slot_spread    INTEGER NOT NULL DEFAULT 0,
    captured_at    TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (slot, source)
);

-- ---------------------------------------------------------------------------
-- Discovery observations (API-sourced pool metadata, append-only)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS pool_discovery (
    id               INTEGER PRIMARY KEY AUTOINCREMENT,
    pool_address     TEXT NOT NULL REFERENCES pools(address) ON DELETE CASCADE,
    venue            TEXT,
    name             TEXT,
    liquidity_usd    REAL,
    volume_24h_usd   REAL,
    current_price    REAL,
    source           TEXT NOT NULL,
    created_at       TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_discovery_pool ON pool_discovery(pool_address, created_at DESC);

-- ---------------------------------------------------------------------------
-- Quotes (exact-integer route quotes at a slot)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS quotes (
    id                INTEGER PRIMARY KEY AUTOINCREMENT,
    route_key         TEXT NOT NULL,
    borrow_mint       TEXT NOT NULL,
    amount_in_raw     TEXT NOT NULL,
    final_out_raw     TEXT,
    gross_raw         TEXT,                 -- signed i128 as TEXT
    slot              INTEGER,
    evidence_label    TEXT NOT NULL DEFAULT 'DERIVED_FORMULA'
                      CHECK (evidence_label IN ('OFFICIAL_DOCUMENTED','SOURCE_CODE_VERIFIED','DERIVED_FORMULA','ENGINEERING_RECOMMENDATION','UNVERIFIED_VERSION_SENSITIVE')),
    created_at        TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_quotes_route ON quotes(route_key, created_at DESC);

-- ---------------------------------------------------------------------------
-- Route evaluations (live-probe RouteEvaluation + pure optimizer outcome)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS route_evaluations (
    id                        INTEGER PRIMARY KEY AUTOINCREMENT,
    quote_id                  INTEGER REFERENCES quotes(id) ON DELETE SET NULL,
    leg1_pool                 TEXT,
    leg1_kind                 TEXT,
    leg2_pool                 TEXT,
    leg2_kind                 TEXT,
    borrow_mint               TEXT NOT NULL,
    borrow_decimals           INTEGER NOT NULL,
    optimal_loan_raw          TEXT NOT NULL,
    gross_profit_raw          TEXT,
    net_profit_raw            TEXT,
    expected_net_raw          TEXT,         -- NULL in quoted mode
    success_probability_bps   INTEGER,      -- NULL = quoted mode / unknown
    failure_cost_borrow_raw   TEXT,
    required_net_profit_raw   TEXT,
    profitable                INTEGER NOT NULL DEFAULT 0 CHECK (profitable IN (0,1)),
    search_evaluations        INTEGER,
    effective_hi_raw          TEXT,
    quote_error               TEXT,
    note                      TEXT,
    slot                      INTEGER,
    created_at                TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_evals_profitable ON route_evaluations(profitable, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_evals_slot ON route_evaluations(slot);

-- Borrow-optimizer detailed outcome (one per evaluation, 1:1 in practice)
CREATE TABLE IF NOT EXISTS optimizations (
    id                        INTEGER PRIMARY KEY AUTOINCREMENT,
    evaluation_id             INTEGER NOT NULL REFERENCES route_evaluations(id) ON DELETE CASCADE,
    objective_mode            TEXT NOT NULL CHECK (objective_mode IN ('quoted','expected')),
    best_loan_raw             TEXT NOT NULL,
    final_out_raw             TEXT,
    flash_fee_raw             TEXT,
    fixed_external_raw        TEXT,
    ata_raw                   TEXT,
    jito_tip_raw              TEXT,
    net_profit_raw            TEXT,
    expected_net_raw          TEXT,
    required_net_profit_raw   TEXT,
    evaluations_used          INTEGER,
    boundary_evaluated        INTEGER,
    marginal_delta_raw        TEXT,
    lo_raw                    TEXT,
    effective_hi_raw          TEXT,
    created_at                TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_opt_eval ON optimizations(evaluation_id);

-- Ordered legs of an evaluated route/multi-hop cycle
CREATE TABLE IF NOT EXISTS route_legs (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    evaluation_id  INTEGER NOT NULL REFERENCES route_evaluations(id) ON DELETE CASCADE,
    leg_index      INTEGER NOT NULL,
    pool_address   TEXT,
    venue          TEXT,
    input_mint     TEXT,
    output_mint    TEXT,
    amount_in_raw  TEXT,
    amount_out_raw TEXT,
    fee_raw        TEXT,
    bins_crossed   INTEGER,
    UNIQUE (evaluation_id, leg_index)
);

-- Explicit fee ledger components (unknown = NULL amount, never 0;
-- embedded_in_quote=1 components must never be subtracted again)
CREATE TABLE IF NOT EXISTS fee_components (
    id              INTEGER PRIMARY KEY AUTOINCREMENT,
    context_type    TEXT NOT NULL CHECK (context_type IN ('quote','evaluation')),
    context_id      INTEGER NOT NULL,
    component       TEXT NOT NULL,
    amount_raw      TEXT,                   -- NULL = unknown (fail-closed upstream)
    token           TEXT,
    embedded_in_quote INTEGER NOT NULL DEFAULT 0 CHECK (embedded_in_quote IN (0,1)),
    evidence_label  TEXT NOT NULL DEFAULT 'ENGINEERING_RECOMMENDATION',
    source          TEXT,
    created_at      TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_fees_context ON fee_components(context_type, context_id);

-- ---------------------------------------------------------------------------
-- Transaction simulations (read-only simulateTransaction evidence; no wires/keys)
-- ---------------------------------------------------------------------------
CREATE TABLE IF NOT EXISTS simulations (
    id                      INTEGER PRIMARY KEY AUTOINCREMENT,
    evaluation_id           INTEGER REFERENCES route_evaluations(id) ON DELETE SET NULL,
    cluster                 TEXT NOT NULL,  -- e.g. 'mainnet-beta' / 'devnet'
    tx_version              TEXT NOT NULL DEFAULT 'V1',
    wire_sha256             TEXT,           -- hash only, never the wire or keys
    cu_limit                INTEGER,
    priority_fee_lamports   INTEGER,
    units_consumed          INTEGER,
    success                 INTEGER NOT NULL DEFAULT 0 CHECK (success IN (0,1)),
    error                   TEXT,
    logs_tail               TEXT,
    latency_ms              INTEGER,
    created_at              TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS idx_sims_success ON simulations(success, created_at DESC);
CREATE INDEX IF NOT EXISTS idx_sims_eval ON simulations(evaluation_id);
