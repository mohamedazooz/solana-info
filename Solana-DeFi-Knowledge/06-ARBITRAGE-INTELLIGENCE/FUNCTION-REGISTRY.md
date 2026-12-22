# Function Registry Specification

## Goal

Create a machine-readable and reviewable inventory of protocol functions used by the arbitrage engine. The registry is a traceability layer, not a replacement for source code or SDKs.

## Required record

Each function record should contain:

| Field | Meaning |
|---|---|
| `function_id` | Stable ID, e.g. `meteora.dlmm.quote_exact_in` |
| `protocol` | Protocol and product family |
| `operation` | Decode, quote, build, validate, fee, or route |
| `source_url` | Exact official source location |
| `source_revision` | Immutable Git commit/tag/package version |
| `program_id` | Deployed program ID, when relevant |
| `idl_revision` | IDL commit/hash and provenance |
| `sdk_crate` | Exact crate/package and version |
| `inputs` | Names, types, units, constraints, and source account |
| `outputs` | Names, types, units, and gross/net semantics |
| `accounts_read` | Account types, owners, discriminators, required offsets |
| `accounts_written` | Writable accounts and ordering constraints |
| `remaining_accounts` | Dynamic account requirements and ordering |
| `formula_ref` | Link to formula source and classification |
| `rounding` | Floor/ceil/fixed-point rules and overflow behavior |
| `fee_semantics` | Fee inclusion, denomination, allocation, and unknown fields |
| `token_extensions` | Token-2022 transfer fee/hooks and supported extensions |
| `code_location` | Exact implementation path and symbol in SOLANA-HFT |
| `test_refs` | Unit, property, differential, LiteSVM and fixture references |
| `last_verified` | Date and verification environment |
| `status` | Registry status below |
| `known_gaps` | Explicit unresolved issues |

## Status model

- `VERIFIED`: source/version pinned and implementation passes relevant differential and integration tests.
- `SOURCE_VERIFIED_NOT_INTEGRATED`: upstream source verified, no project adapter yet.
- `IMPLEMENTED_UNVERIFIED`: local implementation exists but parity is not proven.
- `DOCUMENTED_ONLY`: documentation captured; exact implementation not verified.
- `MISSING`: required function or account contract not implemented.
- `STALE`: source, SDK, IDL, or deployment changed since verification.
- `INCOMPATIBLE`: ABI, SDK family, token program, or runtime assumptions conflict.
- `NOT_IN_SCOPE`: explicitly excluded from the current supported route set.

Do not mark a function `VERIFIED` because it compiles or because a quote looks plausible. Verification requires a pinned reference and test evidence appropriate to the function.

## Suggested machine-readable layout

Keep the human-readable registry here and add generated records under `registry/` only after defining and validating a JSON Schema. One file per protocol/product is preferred over one giant file.

Example record (illustrative schema only):

```yaml
function_id: meteora.dlmm.quote_exact_in
protocol: meteora_dlmm
operation: quote
source_revision:
  repository: https://github.com/MeteoraAg/dlmm-sdk
  commit: "<immutable-commit-required>"
sdk:
  package: "<exact-crate>"
  version: "<pinned-version>"
inputs:
  - name: amount_in
    type: u64
    unit: raw_token_units
  - name: pool_state
    type: decoded_pool_state
outputs:
  - name: amount_out
    type: u64
    semantics: after_protocol_quote_fees
rounding: protocol_fixed_point_integer_rounding
status: IMPLEMENTED_UNVERIFIED
tests:
  differential: pending
  boundary_cases: pending
```

## Registry generation workflow

1. Discover source pages and repositories.
2. Pin a commit, tag, crate, package, and IDL hash.
3. Extract function signatures and account requirements from source/IDL, not prose alone.
4. Link formula documentation and classify it.
5. Match the upstream symbol to the actual SOLANA-HFT implementation.
6. Add test vectors and expected outputs.
7. Run differential tests against the pinned upstream SDK/program behavior.
8. Update status only with recorded evidence.
9. Re-run affected records when the source manifest changes.

## Critical distinction

A protocol SDK quote helper, a local adapter, an on-chain instruction builder, and a deployed program instruction are different interfaces. Record them separately even when names are similar.
