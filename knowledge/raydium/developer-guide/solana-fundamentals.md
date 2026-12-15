---
source: https://docs.raydium.io/solana-fundamentals
markdown_source: https://docs.raydium.io/solana-fundamentals/index.md
title: "Solana Fundamentals"
section: developer-guide
nav: "Developer Guide / Solana fundamentals"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة فهرس بعنوان «Solana Fundamentals»، لا شرحًا مستقلًا للآلية. ترسل القارئ إلى الصفحات الفرعية بحسب المهمة، والمتن تحتها بطاقات وروابط. الصفحة تتناول Token-2022 إلى جانب سلوك المنتج. من عناوينها: Who this chapter is for، Chapter contents، Writing brief.

# Solana Fundamentals

> The minimum Solana primitives you need to understand the Raydium programs — account model, SPL / Token-2022, PDAs, CPIs, transactions, fees, and toolchain.

## Who this chapter is for

Developers and protocol researchers coming from other chains (EVM, Cosmos, Move) or new to Solana. End users can skip this chapter.

The goal is pragmatic: give the reader exactly what they need to read the Products and SDK chapters without surprises. This is not a general Solana tutorial — consult the official Solana docs for that.

## Chapter contents

> [card] [Account model](https://docs.raydium.io/solana-fundamentals/account-model.md)
>
> Accounts vs. programs, rent, account ownership, data vs. executable accounts, the "account-as-database-row" mental model.

> [card] [SPL Token and Token-2022](https://docs.raydium.io/solana-fundamentals/spl-token-and-token-2022.md)
>
> Classic SPL Token program vs. Token-2022, mint and token accounts, ATA, transfer-fee and other Token-2022 extensions that affect Raydium.

> [card] [Transactions and fees](https://docs.raydium.io/solana-fundamentals/transactions-and-fees.md)
>
> Instructions, transaction size limits, signers, compute budget, priority fees, the two categories of fees Raydium users pay (network + protocol).

> [card] [PDAs and CPIs](https://docs.raydium.io/solana-fundamentals/pdas-and-cpis.md)
>
> Program-derived addresses, seeds and bumps, cross-program invocation, invoke\_signed, the patterns Raydium uses for authority delegation.

> [card] [Programs and Anchor](https://docs.raydium.io/solana-fundamentals/programs-and-anchor.md)
>
> Program deployment, upgradable programs, Anchor framework, IDL, how to read a Raydium IDL file.

> [card] [Toolchain](https://docs.raydium.io/solana-fundamentals/toolchain.md)
>
> Solana CLI, SPL CLI, Anchor CLI, @solana/web3.js, @anchor-lang/core, solders/solana-py for Python. Minimum working setup.

## Writing brief

* Every page gives one worked example that is referenced later in a Raydium context.
* Token-2022 gets *first-class* treatment because CPMM supports it; transfer fees and freeze authority change swap math.
* Keep code short (`<30` lines) on these pages; full demos go under SDK & API.
* Link back to official Solana docs once, not repeatedly.


This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
