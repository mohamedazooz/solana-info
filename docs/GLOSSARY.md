# Solana research glossary

This glossary is a navigation aid, not a substitute for versioned protocol documentation. Definitions should be expanded with source links and examples as the knowledge base grows.

| Term | Working definition | Research notes |
|---|---|---|
| Account | State stored at an address on Solana | Distinguish owner program, data layout and lamports |
| Anchor | Framework and tooling for Solana programs | Pin framework and IDL versions |
| AMM | Automated market maker | Inspect invariant, fees, liquidity and oracle dependencies |
| ATA | Associated Token Account | Derive from owner, mint and token program |
| Bundle | Ordered group of transactions submitted through a block-engine workflow | Ordering and inclusion are not guaranteed |
| Compute units | Meter for program execution cost | Record requested and consumed units |
| CPI | Cross-program invocation | Trace caller/callee and signer privileges |
| DEX | Decentralized exchange | Separate pool design, routing and aggregator behavior |
| Epoch | Protocol-defined period used for network operations | Check current schedule and epoch-specific semantics |
| Fork / slot | Chain production and scheduling concepts | Use slot, block height and commitment precisely |
| Jito | Solana MEV/block-engine ecosystem | Verify current architecture from official docs |
| Lamport | Smallest SOL denomination | 1 SOL = 1,000,000,000 lamports |
| Liquid staking | Tokenized claim on staked assets | Analyze validator set, redemption and depeg risks |
| Mint | Token issuance account/state | Check authorities, extensions and token program |
| MEV | Value arising from transaction ordering/inclusion | Distinguish theoretical, gross and realized outcomes |
| PDA | Program-derived address | Derivation depends on seeds, program ID and bump |
| Priority fee | Optional fee mechanism for transaction scheduling | Distinguish requested compute limit and price |
| Program | Executable on-chain code identified by a program ID | Verify upgrade authority and deployed binary |
| RPC | Remote procedure call interface to a Solana node | Check provider limits, commitment and data retention |
| SIMD | Solana Improvement Document | Track proposal status and activation separately |
| Slot | A unit in the leader schedule | Not every slot necessarily contains a produced block |
| SPL Token | Token program ecosystem and interfaces | Identify legacy Token Program vs Token-2022 |
| Stake-weighted QoS | Network scheduling mechanism weighted by stake | Consult current protocol/client docs |
| TVL | Total value locked, a provider-defined metric | Definitions differ; inspect assets, prices and double counting |
| Validator | Node participating in consensus | Compare stake, client, vote credits and performance |
| Wallet | Key-management application or address interface | Never collect seed phrases or private keys |
