# دليل المطوّر

ما يحتاجه المطوّر لقراءة برامج Raydium واستدعاءها: نموذج حسابات Solana، وSPL Token وToken-2022، وPDA وCPI، ثم البداية السريعة وحزمة TypeScript وواجهة REST وأدلة التكامل.

## متى تقرأ هذا القسم

عندما تكتب تكاملًا أو تقرأ حالة على السلسلة أو تستدعي برنامجًا عبر CPI.

## مفاهيم تمر في هذه الصفحات

PDA، وCPI، وToken-2022، وحزمة raydium-sdk-v2، وواجهة REST، وIDL.

## ملخص

القسم يفرّق بين من يستخدم الواجهة ومن يستدعي البرامج. أساسيات Solana هنا للمطوّر: نموذج الحسابات، والإيجار القابل للاسترداد، وSPL Token وToken-2022، ورسوم المعاملة، وPDA وCPI، وAnchor، وسلسلة الأدوات. البداية السريعة تثبّت `@raydium-io/raydium-sdk-v2` مع `@solana/web3.js` ثم تمشي مبادلة من سطر الأوامر أو إنشاء مجمع CPMM أو CLMM.

صفحة SDK تضع خمسة مسارات: واجهة Trade للخوادم والبوتات، وحزمة TypeScript للواجهات التي تريد تحكمًا كاملًا، وCPI من برنامج Rust للتركيب على السلسلة، وREST للقراءة، ثم Python وتكامل أدوات الذكاء. أدلة التكامل تغطي المجمّع، والمحفظة، والاستدعاء من برنامج خاص، والتوجيه وMEV، وضبط رسوم الأولوية وميزانية الحوسبة.

متن الصفحات أدناه منقول من الوثائق الإنجليزية الرسمية كما نُشر في 2026-12-15. الأرقام والجداول تبقى في الصفحات الإنجليزية.

عدد الصفحات في هذا المجلد: 26.

## الصفحات

### Solana fundamentals

- [Solana Fundamentals](solana-fundamentals.md)
- [Account model](solana-fundamentals/account-model.md)
- [Rent and reclaimable rent](solana-fundamentals/rent-and-reclaimable-rent.md)
- [SPL Token and Token-2022](solana-fundamentals/spl-token-and-token-2022.md)
- [Transactions and fees](solana-fundamentals/transactions-and-fees.md)
- [PDAs and CPIs](solana-fundamentals/pdas-and-cpis.md)
- [Programs and Anchor](solana-fundamentals/programs-and-anchor.md)
- [Toolchain](solana-fundamentals/toolchain.md)

### Quick start

- [Quick start](quick-start.md)
- [Swap from CLI](quick-start/swap-from-cli.md)
- [Deploy a CPMM pool](quick-start/deploy-cpmm-pool.md)
- [Deploy a CLMM pool](quick-start/deploy-clmm-pool.md)

### SDK & API

- [SDK & API](sdk-api.md)
- [TypeScript SDK](sdk-api/typescript-sdk.md)
- [REST API surface](sdk-api/rest-api.md)
- [Trade API](sdk-api/trade-api.md)
- [Anchor IDL](sdk-api/anchor-idl.md)
- [Rust CPI](sdk-api/rust-cpi.md)
- [Python integration](sdk-api/python-integration.md)
- [AI integration](sdk-api/ai-integration.md)

### Integration guides

- [Integration Guides](integration-guides.md)
- [Aggregator integration](integration-guides/aggregator.md)
- [Wallet integration](integration-guides/wallet-integration.md)
- [CPI from a custom program](integration-guides/cpi-integration.md)
- [Routing and MEV](integration-guides/routing-and-mev.md)
- [Priority fees and compute budget](integration-guides/priority-fee-tuning.md)
