<!-- Source: https://docs.kamino.com/build/developers/overview
Retrieved: 2026-12-10T20:32:31.457Z
Classification: OFFICIAL_DOCUMENTATION -->

[Skip to main content](https://docs.kamino.com/build/developers/overview#content-area)

Developers

# Overview

Copy pageCopy page

The Kamino SDK, API, and Rust crate provide access to Earn vaults and Borrow markets

Copy pageCopy page

Users deposit assets into Earn vaults or supply them to Kamino’s lending markets as collateral to borrow against. Developers can integrate the same flows using the SDK’s composable methods for deposits, borrows, repayments, and withdrawals.

Using AI tools or building with LLMs? Use our [llms.txt](https://docs.kamino.com/llms.txt) for a structured index of the docs, and [skill.md](https://docs.kamino.com/skill.md) for Kamino’s full API and SDK capability reference.

## Integrate Kamino

Developers can integrate Kamino using the REST API, the TypeScript SDK, or the Rust interface crate.

[**REST API** \
\
REST API for vault lists, performance metrics, user positions, and transaction history.](https://api-docs.kamino.com/)

[**TypeScript SDK** \
\
Compose on-chain transactions for deposits, borrows, repayments, and withdrawals.](https://github.com/Kamino-Finance/klend-sdk)

[**Rust Interface Crate** \
\
Lightweight instruction builder for Rust bots and on-chain CPI.](https://crates.io/crates/klend-interface)

## Kamino Products

[**Borrow Markets** \
\
Earn by supplying assets](https://docs.kamino.com/build/borrow/index)

[**Earn Vaults** \
\
Earn interest on assets](https://docs.kamino.com/build/earn/index)

## Getting Started

Set up your development environment:

1

Install SDK

Install the Klend TypeScript SDK and Solana Kit packages.

```
npm i @kamino-finance/klend-sdk @solana/kit
```

2

Setup the RPC (optional)

Use a private RPC for reliability. Public RPCs are often rate-limited and can cause transaction failures.

Multiple RPC providers are available. [Helius](https://www.helius.dev/) is one option. @solana/kit is used for standardized RPC interactions with improved type safety and better handling of Solana transactions.

```
import { createSolanaRpc } from '@solana/kit';

const rpc = createSolanaRpc("https://api.mainnet-beta.solana.com");
```

3

Create or Import Wallet (optional)

Choose a method to create or import a wallet for signing transactions.

Alternatively, create a wallet using a browser wallet provider like [Phantom](https://phantom.app/).

ShowCreate with CLI

Use the Solana CLI to generate a new keypair file.

```
solana-keygen new -o wallet.json
```

ShowCreate with Solana Kit

Generate a new keypair programmatically using the Solana Kit.

```
import { generateKeyPairSigner } from "@solana/kit";

const signer = await generateKeyPairSigner();
console.log("address: ", signer.address);
```

ShowImport Keypair File

Import a wallet from an existing keypair file.

```
import { createKeyPairSignerFromBytes } from '@solana/kit';
import fs from 'fs';
import path from 'path';
import os from 'os';

const resolvedPath = path.resolve(
  filePath.startsWith("~") ? filePath.replace("~", os.homedir()) : filePath
);
const loadedKeyBytes = Uint8Array.from(
  JSON.parse(fs.readFileSync(resolvedPath, "utf8"))
);
const signer = await createKeyPairSignerFromBytes(loadedKeyBytes);
console.log(signer.address);
```

ShowImport Private Key

Import a private key from an existing browser wallet.

```
import { createKeyPairSignerFromBytes } from '@solana/kit';

// Get your private key from browser wallet (as Uint8Array or number array)
const privateKey = new Uint8Array([/* your private key bytes */]);
const signer = await createKeyPairSignerFromBytes(privateKey);
```
