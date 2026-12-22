# Live Market-State Ingestion

## Separation of concerns

Knowledge ingestion and market ingestion are different systems.

- Knowledge ingestion is slow-path research: docs, Git repositories, SDKs, IDLs, changelogs, source manifests and tests.
- Market ingestion is continuous runtime data: pool accounts, vaults, bins, ticks, reserves, token mints, oracle/config accounts and slot metadata.

Do not scrape websites to obtain live pool state. Read chain state through the configured Solana RPC/WebSocket providers.

## Runtime data path

```text
Provider WebSocket subscriptions
          |
          v
Message validation / reconnect supervisor
          |
          v
Owner + discriminator + account decoder
          |
          v
Versioned AccountStore
          |
          v
Dependency index (account -> affected pools/routes)
          |
          v
Consistent immutable snapshot builder
          |
          v
Quote workers
```

HTTP RPC may be used for controlled bootstrap and recovery reads. Do not put repeated HTTP account polling or discovery requests into the quote hot path. Respect the project's no-gRPC constraint unless explicitly changed.

## Account record

At minimum store:

- Pubkey and owner program.
- Raw account bytes or safely retained decoded state.
- Data hash and decode schema/version.
- Slot and write version when provider/runtime exposes it.
- Receive timestamp and provider identity.
- Lamports, executable flag and rent metadata where relevant.
- Decode status and validation errors.
- Last update sequence and fork/rollback status.

A missing write version must be represented as unavailable, not fabricated. Do not assume all providers expose the same metadata.

## Snapshot invariants

1. Every quote leg uses one immutable snapshot.
2. Reject owner mismatch, discriminator mismatch, missing required account, stale state, duplicate/out-of-order update, slot regression, and known dead-slot/fork invalidation.
3. Define an explicit maximum slot skew policy for account sets. If required accounts cannot be made coherent, reject the quote.
4. Never silently fall back to stale RPC data.
5. Account updates invalidate only dependent pools/routes where possible.
6. Reconnect and resubscribe behavior must be tested; a connected socket is not proof that subscriptions are healthy.

## Subscription strategy

- Discover pools in a separate discovery process.
- Maintain protocol-specific filters and account dependency graphs.
- Subscribe to the minimum state required for quote correctness.
- Coalesce bursts without losing the newest valid update.
- Keep a bounded queue and expose lag/drop counters.
- Reconcile periodic bootstrap snapshots against stream state without blocking the hot path.

## Observability

Measure receive-to-decode, decode-to-snapshot, snapshot-to-quote, quote-to-plan, plan-to-simulation, submit-to-land, and opportunity age. Report p50/p95/p99 and counters for stale, missing, rejected, malformed, and reconnect events.

## Security and reliability

Do not store API secrets or signing keys in knowledge files. Use environment-based secret injection and provider-specific rate limits. A provider failover must preserve state freshness and subscription completeness; never treat round-robin selection as health-aware failover without evidence.
