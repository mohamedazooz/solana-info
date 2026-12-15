---
source: https://docs.raydium.io/quick-start
markdown_source: https://docs.raydium.io/quick-start/index.md
title: "Quick start"
section: developer-guide
nav: "Developer Guide / Quick start"
collected: 2026-12-15
---

> **ملخص:** هذه الصفحة «Quick start». ثم تتناول العناوين: Prerequisites، The three scripts، After this chapter، Version banner.

# Quick start

> Three scripts that swap, create a CPMM pool, and create a CLMM pool with an initial position — real on-chain output, minimum config. The swap and CPMM scripts are paste-and-go; the CLMM flow takes a few extra steps.

> [!NOTE]
>
> **What this chapter is.** Three end-to-end scripts that each perform a real on-chain operation against Raydium. The swap and CPMM scripts are single files you paste, configure with env vars, and run. The CLMM script is a multi-file flow — see its own page for what that involves. Use these to validate your setup before building anything bigger.
>
> **What this chapter is not.** Reference documentation. For the full builder API, parameter reference, and corner cases, see [SDK & API](https://docs.raydium.io/sdk-api.md) and the per-product `code-demos` pages.

## Prerequisites

Run this once:

```bash icon="terminal" theme={null}
mkdir raydium-quickstart && cd raydium-quickstart
npm init -y
npm install @raydium-io/raydium-sdk-v2 @solana/web3.js @solana/spl-token bn.js
```

You need:

* **Node 18+** with ESM support (`"type": "module"` in `package.json` or `.mjs` extension).
* **A Solana keypair** at `~/.config/solana/id.json` (or anywhere — set `KEYPAIR`). See [`solana-fundamentals/toolchain`](https://docs.raydium.io/solana-fundamentals/toolchain#solana-cli) for generating a keypair.
* **A funded wallet.** The swap script needs only its input amount plus a small cushion — a CPMM swap costs \~0.0015 SOL in network fees (see [`reference/fee-comparison`](https://docs.raydium.io/reference/fee-comparison#network-fees-per-typical-operation)), plus one-time rent if the swap has to open a token account for you. Creating a pool costs more: the CPMM script alone carries a \~0.15 SOL one-time pool-creation fee before seed liquidity or rent. See each script's own Setup section for the current figure before funding your wallet.
* **An RPC URL.** Free public RPC works for testing; for anything more than a smoke test, use a paid provider.

Set these once per shell:

```bash icon="terminal" theme={null}
export RPC_URL="https://api.mainnet-beta.solana.com"
export KEYPAIR="$HOME/.config/solana/id.json"
```

> [!NOTE]
>
> **Cluster.** All three scripts default to mainnet. Devnet needs `RPC_URL=https://api.devnet.solana.com` plus `cluster: "devnet"` inside the script — for the two pool-creation scripts, that's not the only change; see each script's own Setup section for what else has to move. Be aware that pool seed liquidity on devnet is sparse; expect to mint your own test tokens.

## The three scripts

> [card] [Swap from CLI](https://docs.raydium.io/quick-start/swap-from-cli.md)
>
> Quote and execute a swap through a CPMM pool — the fastest way to confirm your setup works.

> [card] [Deploy a CPMM pool](https://docs.raydium.io/quick-start/deploy-cpmm-pool.md)
>
> Create a new CPMM pool for a token pair you choose, seeded with initial liquidity at the 0.25% fee tier.

> [card] [Deploy a CLMM pool](https://docs.raydium.io/quick-start/deploy-clmm-pool.md)
>
> Create a new CLMM pool and open an initial concentrated position, at the lowest fee tier by default.

## After this chapter

Each script prints its on-chain result — a swap quote and transaction link, new pool addresses, or a new position and its NFT — and a single line pointing at the next page in the [SDK & API](https://docs.raydium.io/sdk-api.md) chapter for the operation it performed. When you're ready to write your own integration:

* **Backends and bots** → [Trade API](https://docs.raydium.io/sdk-api/trade-api.md).
* **Frontends and full-control apps** → [TypeScript SDK](https://docs.raydium.io/sdk-api/typescript-sdk.md).
* **On-chain composition** → [Rust CPI](https://docs.raydium.io/sdk-api/rust-cpi.md).
* **Picking among them** → the comparison table at the top of [SDK & API](https://docs.raydium.io/sdk-api.md).

## Version banner

```text theme={null}
SDK:       @raydium-io/raydium-sdk-v2@0.2.64-alpha   (pin advanced 2026-09-09)
Programs:  see /reference/program-addresses
Cluster:   mainnet-beta (also runs on devnet with the change noted above)
Verified:  2026-09-09 (checked against 0.2.64-alpha source and the demo repo)
```

If a script breaks on a newer SDK version, check the SDK's release notes — the builder return shapes have evolved between minor releases.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
