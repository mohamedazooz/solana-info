# قاعدة معرفة Raydium

هذا المجلد مرآة منظمة لوثائق Raydium الرسمية مع دليل تنقّل عربي. متن كل صفحة إنجليزي كما نُشر على الموقع. ملف `README.md` داخل كل قسم يلخص ما تقوله صفحاته وأين تقرأ، ولا يستبدل المتن الرسمي.

- تاريخ الجمع: 2026-12-15
- المصدر: https://docs.raydium.io
- تصحيحات 2026-12-20 مكتوبة في متن الصفحات لحدود المعاملة ورسوم AMM v4 وStable وCU. الفهرس: [../RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md](../RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md)
- هذه الشجرة نسخة متداخلة مع `SOLANA-HFT/main-knowledge/knowledge`
- صفحة البداية على الموقع: https://docs.raydium.io/introduction
- فهرس الموقع الذي اكتُشفت منه الصفحات: https://docs.raydium.io/llms.txt
- خريطة العناوين: https://docs.raydium.io/sitemap.xml

## الخلاصة

Raydium مجموعة برامج مستقلة على Solana، لا برنامج واحد: مجمعات AMM v4 وCPMM وCLMM وStable AMM، وتوزيع مكافآت Farm، وإطلاق LaunchLab الذي يتخرج إلى CPMM، وموجّه يجمعها في معاملة. التطبيق `raydium.io` والواجهات خارج السلسلة أمام هذه البرامج. العقود الدائمة واجهة على Orderly وليست برنامج Raydium. ربط OpenBook أُوقف، والوثائق توصي بـ CPMM للمجمعات الجديدة ثابتة الحاصل وتبقي AMM v4 للمجمعات القائمة. الشرح الأقصر لكل قسم داخل `README.md` في مجلده، والمتن الإنجليزي هو المرجع.

## كيف تستخدم هذا المجلد

1. ابدأ من [الخلاصة](SUMMARY.md) إذا أردت صورة البروتوكول كله، أو من هذا الملف إذا كنت تبحث عن صفحة.
2. افتح `README.md` داخل مجلد القسم لتعرف متى تقرأه وما الصفحات داخله.
3. افتح صفحة الموضوع. فوق المتن الإنجليزي ملخص عربي قصير، والمتن نفسه هو النص الرسمي.
4. الفهرس الكامل بكل الصفحات: [index.md](index.md).
5. سجل العناوين والمسارات المحلية: [sources.json](sources.json).

## فهرس الموضوعات

### الصفحة الرئيسية

هذه بوابة وثائق Raydium الرسمية. الصفحة الرئيسية توجّهك إلى بقية الأقسام: ما هو البروتوكول، المنتجات، دليل الاستخدام، وواجهات البرمجة.

- دليل القسم: [home/README.md](home/README.md) (1 ملفًا)

### Home

- [Raydium Documentation](home/index.md)

### المقدمة

يشرح هذا القسم ما هو Raydium، وكيف تتصل منتجاته ببعضها، وتاريخ الإصدارات، وموقعه بين بروتوكولات Solana. اقرأه أولًا إذا كنت جديدًا على الاسم أو على الفرق بين واجهة raydium.io والبرامج على السلسلة.

- دليل القسم: [introduction/README.md](introduction/README.md) (4 ملفًا)

### Welcome

- [Navigating the documentation](introduction/index.md)
- [What is Raydium](introduction/what-is-raydium.md)
- [History and milestones](introduction/history-and-milestones.md)
- [Ecosystem position](introduction/ecosystem-position.md)

### نظرة على البروتوكول

الهندسة المشتركة لكل منتجات Raydium: البرامج على السلسلة، حسابات الإعداد والسلطة، وما الذي تغيّر بين الإصدارات. اقرأه قبل صفحات الحسابات أو التعليمات الخاصة بمنتج واحد.

- دليل القسم: [protocol-overview/README.md](protocol-overview/README.md) (4 ملفًا)

### Protocol Overview

- [Protocol Overview](protocol-overview/index.md)
- [Architecture](protocol-overview/architecture.md)
- [Shared infrastructure](protocol-overview/shared-infrastructure.md)
- [Versions and migration](protocol-overview/versions-and-migration.md)

### دليل المستخدم

خطوات الواجهة للمستخدم: تجهيز المحفظة، أول عملية مبادلة، السيولة، إنشاء مجمع أو مزرعة، ومسارات LaunchLab وPerps من ناحية الاستخدام. هذا دليل مهام، وصفحات المنتجات تبقى مرجع السلوك على السلسلة.

- دليل القسم: [user-guide/README.md](user-guide/README.md) (29 ملفًا)

### Getting started

- [Trust & safety](user-guide/getting-started/trust-and-safety.md)
- [User Flows](user-guide/user-flows.md)
- [FAQ](user-guide/getting-started/faq.md)

### Getting started / First steps

- [Getting Started](user-guide/getting-started.md)
- [What you need](user-guide/getting-started/what-you-need.md)
- [Choosing a wallet](user-guide/getting-started/choosing-a-wallet.md)
- [Funding a wallet](user-guide/getting-started/funding-your-wallet.md)
- [Your first swap](user-guide/getting-started/first-swap.md)

### For Traders / Swap

- [Swap](user-guide/user-flows/swap.md)
- [Referrals & Blinks](user-guide/user-flows/referrals-and-blinks.md)

### For Traders / Perpetuals

- [Perpetuals](user-guide/user-flows/perpetuals.md)
- [Perpetuals trading basics](user-guide/user-flows/perpetuals-trading-basics.md)
- [Perpetuals order types](user-guide/user-flows/perpetuals-order-types.md)
- [Multi-collateral deposit](user-guide/user-flows/perpetuals-multi-collateral-deposit.md)
- [Perpetuals trading fees](user-guide/user-flows/perpetuals-trading-fees.md)

### For Liquidity Providers

- [Add or remove liquidity](user-guide/user-flows/add-remove-liquidity.md)
- [Burn & Earn (permanent liquidity lock)](user-guide/user-flows/burn-and-earn.md)
- [Claim rewards](user-guide/user-flows/claim-rewards.md)
- [Migrate AMM v4 → CPMM](user-guide/user-flows/migrate-amm-v4-to-cpmm.md)

### For Liquidity Providers / Pool Creation

- [Pool Creation](user-guide/user-flows/choosing-a-pool-type.md)
- [Create a CPMM pool](user-guide/user-flows/create-cpmm-pool.md)
- [Create a CLMM pool](user-guide/user-flows/create-clmm-pool.md)
- [Create a farm](user-guide/user-flows/create-farm.md)

### For Token Creators

- [LaunchLab overview](user-guide/user-flows/launchlab-overview.md)
- [Buying a LaunchLab token](user-guide/user-flows/buying-a-launchlab-token.md)
- [Creating a LaunchLab token](user-guide/user-flows/creating-a-launchlab-token.md)
- [Earn referral fees (LaunchLab)](user-guide/user-flows/earn-referral-fees-launchlab.md)
- [How creator fees work](user-guide/user-flows/how-creator-fees-work.md)
- [LaunchLab platforms](user-guide/user-flows/launchlab-platforms.md)

### المنتجات والرياضيات

مرجع المنتجات كما نشرته الوثائق: AMM v4، وCPMM، وCLMM، والمزارع، وPerps، وStable AMM، والتوجيه بين المجمعات، ثم فصل الخوارزميات. أرقام الرسوم والحسابات والتعليمات تُقرأ من صفحاتها، ولا تُستبدل بملخص هذا المجلد.

- دليل القسم: [products/README.md](products/README.md) (56 ملفًا)

### Products

- [Products](products/index.md)

### Products / AMM v4

- [AMM v4](products/amm-v4.md)
- [AMM v4 overview](products/amm-v4/overview.md)
- [AMM v4 accounts](products/amm-v4/accounts.md)
- [AMM v4 math](products/amm-v4/math.md)
- [AMM v4 instructions](products/amm-v4/instructions.md)
- [AMM v4 fees](products/amm-v4/fees.md)
- [AMM v4 code demos](products/amm-v4/code-demos.md)

### Products / CPMM

- [CPMM (Standard AMM)](products/cpmm.md)
- [CPMM overview](products/cpmm/overview.md)
- [CPMM accounts](products/cpmm/accounts.md)
- [CPMM math](products/cpmm/math.md)
- [CPMM instructions](products/cpmm/instructions.md)
- [CPMM fees](products/cpmm/fees.md)
- [CPMM code demos](products/cpmm/code-demos.md)

### Products / CLMM

- [CLMM](products/clmm.md)
- [CLMM overview](products/clmm/overview.md)
- [CLMM accounts](products/clmm/accounts.md)
- [Ticks and positions](products/clmm/ticks-and-positions.md)
- [CLMM math](products/clmm/math.md)
- [CLMM instructions](products/clmm/instructions.md)
- [CLMM fees and rewards](products/clmm/fees.md)
- [CLMM code demos](products/clmm/code-demos.md)

### Products / Farm / Staking

- [Farm / Staking](products/farm-staking.md)
- [Farm / Staking overview](products/farm-staking/overview.md)
- [Farm / Staking accounts](products/farm-staking/accounts.md)
- [Farm / Staking instructions](products/farm-staking/instructions.md)
- [Farm / Staking code demos](products/farm-staking/code-demos.md)

### Products / Perps

- [Raydium Perps](products/perps.md)
- [Trading basics](products/perps/trading-basics.md)
- [Order types](products/perps/order-types.md)
- [Collateral](products/perps/collateral.md)
- [Perps fees](products/perps/fees.md)
- [Perps code demos](products/perps/code-demos.md)

### Products / Stable AMM

- [Stable AMM](products/stable.md)
- [Stable AMM overview](products/stable/overview.md)
- [Stable AMM accounts](products/stable/accounts.md)
- [Stable AMM math](products/stable/math.md)
- [Stable AMM instructions](products/stable/instructions.md)
- [Stable AMM fees](products/stable/fees.md)
- [Stable AMM code demos](products/stable/code-demos.md)

### Products / AMM Routing

- [AMM Routing](products/routing.md)
- [Routing overview](products/routing/overview.md)
- [Routing accounts](products/routing/accounts.md)
- [Routing math](products/routing/math.md)
- [Routing instructions](products/routing/instructions.md)
- [Routing fees](products/routing/fees.md)
- [Routing code demos](products/routing/code-demos.md)

### Algorithms

- [Algorithms](products/algorithms.md)
- [Constant-product AMM](products/algorithms/constant-product.md)
- [Concentrated-liquidity math](products/algorithms/clmm-math.md)
- [Bonding curves](products/algorithms/bonding-curves.md)
- [Slippage and price impact](products/algorithms/slippage-and-price-impact.md)
- [Token-2022 transfer fees in swaps](products/algorithms/token-2022-transfer-fees.md)
- [Impermanent loss](products/algorithms/impermanent-loss.md)
- [Estimating CLMM APR](products/algorithms/clmm-apr.md)

### أدوات الإطلاق (LaunchLab)

LaunchLab كما تصفه الوثائق: التداول على منحنى الترابط قبل التخرج، ثم الانتقال إلى مجمع، مع حسابات الإعداد العامة وإعداد المنصة والاستحقاق والتعليمات. تفاصيل الرسوم في صفحات القسم نفسه.

- دليل القسم: [launch-tools/README.md](launch-tools/README.md) (17 ملفًا)

### LaunchLab

- [LaunchLab](launch-tools/launchlab.md)
- [LaunchLab overview](launch-tools/launchlab/overview.md)
- [LaunchLab bonding curve](launch-tools/launchlab/bonding-curve.md)
- [LaunchLab accounts](launch-tools/launchlab/accounts.md)
- [LaunchLab GlobalConfig](launch-tools/launchlab/global-config.md)
- [LaunchLab PlatformConfig](launch-tools/launchlab/platform-config.md)
- [LaunchLab curve rules](launch-tools/launchlab/curve-rules.md)
- [LaunchLab vesting](launch-tools/launchlab/vesting.md)
- [LaunchLab instructions](launch-tools/launchlab/instructions.md)
- [LaunchLab code demos](launch-tools/launchlab/code-demos.md)
- [LaunchLab platforms](launch-tools/launchlab/platforms.md)
- [LaunchLab creator fees](launch-tools/launchlab/creator-fees.md)

### Token launch flow

- [Launch a token (LaunchLab)](launch-tools/user-flows/launch-token-launchlab.md)

### Tips & Gotchas

- [Tips & Gotchas](launch-tools/launchlab/tips-and-gotchas.md)
- [LaunchLab & CPMM fee reference](launch-tools/launchlab/tips-and-gotchas/launchlab-cpmm-fee-reference.md)
- [LP fee distribution](launch-tools/launchlab/tips-and-gotchas/lp-fee-distribution.md)
- [Redistribute creator fees](launch-tools/launchlab/tips-and-gotchas/redistribute-creator-fees.md)

### دليل المطوّر

ما يحتاجه المطوّر لقراءة برامج Raydium واستدعاءها: نموذج حسابات Solana، وSPL Token وToken-2022، وPDA وCPI، ثم البداية السريعة وحزمة TypeScript وواجهة REST وأدلة التكامل.

- دليل القسم: [developer-guide/README.md](developer-guide/README.md) (26 ملفًا)

### Solana fundamentals

- [Solana Fundamentals](developer-guide/solana-fundamentals.md)
- [Account model](developer-guide/solana-fundamentals/account-model.md)
- [Rent and reclaimable rent](developer-guide/solana-fundamentals/rent-and-reclaimable-rent.md)
- [SPL Token and Token-2022](developer-guide/solana-fundamentals/spl-token-and-token-2022.md)
- [Transactions and fees](developer-guide/solana-fundamentals/transactions-and-fees.md)
- [PDAs and CPIs](developer-guide/solana-fundamentals/pdas-and-cpis.md)
- [Programs and Anchor](developer-guide/solana-fundamentals/programs-and-anchor.md)
- [Toolchain](developer-guide/solana-fundamentals/toolchain.md)

### Quick start

- [Quick start](developer-guide/quick-start.md)
- [Swap from CLI](developer-guide/quick-start/swap-from-cli.md)
- [Deploy a CPMM pool](developer-guide/quick-start/deploy-cpmm-pool.md)
- [Deploy a CLMM pool](developer-guide/quick-start/deploy-clmm-pool.md)

### SDK & API

- [SDK & API](developer-guide/sdk-api.md)
- [TypeScript SDK](developer-guide/sdk-api/typescript-sdk.md)
- [REST API surface](developer-guide/sdk-api/rest-api.md)
- [Trade API](developer-guide/sdk-api/trade-api.md)
- [Anchor IDL](developer-guide/sdk-api/anchor-idl.md)
- [Rust CPI](developer-guide/sdk-api/rust-cpi.md)
- [Python integration](developer-guide/sdk-api/python-integration.md)
- [AI integration](developer-guide/sdk-api/ai-integration.md)

### Integration guides

- [Integration Guides](developer-guide/integration-guides.md)
- [Aggregator integration](developer-guide/integration-guides/aggregator.md)
- [Wallet integration](developer-guide/integration-guides/wallet-integration.md)
- [CPI from a custom program](developer-guide/integration-guides/cpi-integration.md)
- [Routing and MEV](developer-guide/integration-guides/routing-and-mev.md)
- [Priority fees and compute budget](developer-guide/integration-guides/priority-fee-tuning.md)

### الأمان ورمز RAY

سطح الأمان الذي توثقه Raydium: التدقيقات، مفاتيح الإدارة، مخاطر الأوراكل وToken-2022، ومسارات الهجوم والإفصاح. بعده صفحات رمز RAY: الرسوم، إعادة الشراء، الخزينة، والتخزين، كما كتبتها الوثائق.

- دليل القسم: [security-ops/README.md](security-ops/README.md) (13 ملفًا)

### Security & risk

- [Security & Risk](security-ops/security.md)
- [Audits](security-ops/security/audits.md)
- [Admin keys and multisig](security-ops/security/admin-and-multisig.md)
- [Oracle and token risks](security-ops/security/oracle-and-token-risks.md)
- [Attack vectors](security-ops/security/attack-vectors.md)
- [Responsible disclosure](security-ops/security/disclosure.md)

### RAY token & Protocol revenues

- [RAY](security-ops/ray.md)
- [Protocol fees](security-ops/ray/protocol-fees.md)
- [Buybacks](security-ops/ray/ray-buybacks.md)
- [Treasury](security-ops/ray/treasury.md)
- [Staking](security-ops/ray/ray-staking.md)
- [Protocol metrics & analytics](security-ops/ray/protocol-metrics-and-analytics.md)
- [White paper](security-ops/ray/ray-token-white-paper.md)

### مرجع واجهات API

كتالوج واجهات HTTP التي تشغّلها Raydium: الإصدار 3، وبناء معاملة المبادلة، وPerps، وخدمات LaunchLab، وIPFS، وبيانات المحفظة، والواجهات الأقدم. كل مسار ومعامل يبقى في صفحته ومواصفات OpenAPI.

- دليل القسم: [api-reference/README.md](api-reference/README.md) (93 ملفًا)

### Overview

- [API reference](api-reference/index.md)
- [Raydium API v3](api-reference/api-v3/overview.md)
- [Transaction API Overview](api-reference/route-api-v2/overview.md)
- [Perps API Overview](api-reference/perp-api-v1/overview.md)
- [Dynamic IPFS API](api-reference/dynamic-ipfs-v1/overview.md)
- [Owner API](api-reference/owner-api-v1/overview.md)
- [API v1](api-reference/api-v1/overview.md)
- [Temp API](api-reference/temp-api-v1/overview.md)

### Overview / LaunchLab APIs

- [LaunchLab Mint API](api-reference/launch-mint-v1/overview.md)
- [LaunchLab History API](api-reference/launch-history-v1/overview.md)
- [LaunchLab Forum API](api-reference/launch-forum-v1/overview.md)
- [LaunchLab Auth API](api-reference/launch-auth-v1/overview.md)

### API v3 / Main

- [Get main statistics](api-reference/api-v3-endpoints/main/get-main-statistics.md)
- [Get chain time offset](api-reference/api-v3-endpoints/main/get-chain-time-offset.md)
- [Get estimated transaction fees](api-reference/api-v3-endpoints/main/get-estimated-transaction-fees.md)
- [Get RAY stake pools](api-reference/api-v3-endpoints/main/get-ray-stake-pools.md)
- [Get CLMM pool configurations](api-reference/api-v3-endpoints/main/get-clmm-pool-configurations.md)
- [Get CPMM pool configurations](api-reference/api-v3-endpoints/main/get-cpmm-pool-configurations.md)
- [Get CLMM dynamic-fee configurations](api-reference/api-v3-endpoints/main/get-clmm-dynamic-fee-configurations.md)
- [Get CLMM limit-order configurations](api-reference/api-v3-endpoints/main/get-clmm-limit-order-configurations.md)

### API v3 / Mint

- [Get default mint list](api-reference/api-v3-endpoints/mint/get-default-mint-list.md)
- [Get mint info by IDs](api-reference/api-v3-endpoints/mint/get-mint-info-by-ids.md)
- [Get mint prices](api-reference/api-v3-endpoints/mint/get-mint-prices.md)

### API v3 / Pools

- [Get pool info by IDs](api-reference/api-v3-endpoints/pools/get-pool-info-by-ids.md)
- [Get pools by LP mint](api-reference/api-v3-endpoints/pools/get-pools-by-lp-mint.md)
- [List pools with pagination](api-reference/api-v3-endpoints/pools/list-pools-with-pagination.md)
- [Get pools by token mint](api-reference/api-v3-endpoints/pools/get-pools-by-token-mint.md)
- [List pools with advanced filters (v2)](api-reference/api-v3-endpoints/pools/list-pools-with-advanced-filters-v2.md)
- [Get pool on-chain keys](api-reference/api-v3-endpoints/pools/get-pool-on-chain-keys.md)
- [Get pool liquidity history](api-reference/api-v3-endpoints/pools/get-pool-liquidity-history.md)
- [Get CLMM position history](api-reference/api-v3-endpoints/pools/get-clmm-position-history.md)

### API v3 / Farms

- [Get farm info by IDs](api-reference/api-v3-endpoints/farms/get-farm-info-by-ids.md)
- [Get farms by LP mint](api-reference/api-v3-endpoints/farms/get-farms-by-lp-mint.md)
- [Get farm on-chain keys](api-reference/api-v3-endpoints/farms/get-farm-on-chain-keys.md)

### API v3 / IDO

- [Get IDO pool keys](api-reference/api-v3-endpoints/ido/get-ido-pool-keys.md)

### Transaction API / Compute

- [Compute swap quote (base input)](api-reference/route-api-v2-endpoints/compute/compute-swap-quote-base-input.md)
- [Compute swap quote (base output)](api-reference/route-api-v2-endpoints/compute/compute-swap-quote-base-output.md)

### Transaction API / Transaction

- [Build swap transaction (base input)](api-reference/route-api-v2-endpoints/transaction/build-swap-transaction-base-input.md)
- [Build swap transaction (base output)](api-reference/route-api-v2-endpoints/transaction/build-swap-transaction-base-output.md)

### Perps API / Main

- [Get perp market statistics](api-reference/perp-api-v1-endpoints/main/get-perp-market-statistics.md)

### Perps API / Pool

- [Get default perp pool list](api-reference/perp-api-v1-endpoints/pool/get-default-perp-pool-list.md)

### LaunchLab APIs / Mint API / Discovery

- [Search mints](api-reference/launch-mint-v1-endpoints/discovery/search-mints.md)
- [Get featured top mint](api-reference/launch-mint-v1-endpoints/discovery/get-featured-top-mint.md)
- [Get featured recent mints](api-reference/launch-mint-v1-endpoints/discovery/get-featured-recent-mints.md)
- [List mints with sorting](api-reference/launch-mint-v1-endpoints/discovery/list-mints-with-sorting.md)
- [List Bonk mints](api-reference/launch-mint-v1-endpoints/discovery/list-bonk-mints.md)

### LaunchLab APIs / Mint API / Details

- [Get mint details](api-reference/launch-mint-v1-endpoints/details/get-mint-details.md)
- [Get user mints](api-reference/launch-mint-v1-endpoints/details/get-user-mints.md)

### LaunchLab APIs / Mint API / User Activity

- [Get user volume stats](api-reference/launch-mint-v1-endpoints/user-activity/get-user-volume-stats.md)
- [Get user creation stats](api-reference/launch-mint-v1-endpoints/user-activity/get-user-creation-stats.md)
- [Get referrer rewards](api-reference/launch-mint-v1-endpoints/user-activity/get-referrer-rewards.md)

### LaunchLab APIs / Mint API / Configuration

- [Get platform config](api-reference/launch-mint-v1-endpoints/configuration/get-platform-config.md)
- [Get platforms](api-reference/launch-mint-v1-endpoints/configuration/get-platforms.md)
- [Get platforms v2](api-reference/launch-mint-v1-endpoints/configuration/get-platforms-v2.md)

### LaunchLab APIs / Mint API / Creation

- [Submit mint creation](api-reference/launch-mint-v1-endpoints/creation/submit-mint-creation.md)
- [Get random mint](api-reference/launch-mint-v1-endpoints/creation/get-random-mint.md)
- [Submit transaction](api-reference/launch-mint-v1-endpoints/creation/submit-transaction.md)

### LaunchLab APIs / Mint API / Vesting

- [Get vesting by IDs](api-reference/launch-mint-v1-endpoints/vesting/get-vesting-by-ids.md)
- [Get pool vesting](api-reference/launch-mint-v1-endpoints/vesting/get-pool-vesting.md)
- [Get owner vesting](api-reference/launch-mint-v1-endpoints/vesting/get-owner-vesting.md)

### LaunchLab APIs / History API / Candle Data

- [Get kline (candlestick) data](api-reference/launch-history-v1-endpoints/candle-data/get-kline-candlestick-data.md)

### LaunchLab APIs / History API / Trades

- [Get trade history](api-reference/launch-history-v1-endpoints/trades/get-trade-history.md)

### LaunchLab APIs / Forum API / Comments

- [Post a comment on a pool](api-reference/launch-forum-v1-endpoints/comments/post-a-comment-on-a-pool.md)
- [Get comments for a pool](api-reference/launch-forum-v1-endpoints/comments/get-comments-for-a-pool.md)
- [Get a specific comment by ID](api-reference/launch-forum-v1-endpoints/comments/get-a-specific-comment-by-id.md)

### LaunchLab APIs / Auth API / Token Management

- [Request authentication token with signature](api-reference/launch-auth-v1-endpoints/token-management/request-authentication-token-with-signature.md)
- [Request token using Ledger transaction](api-reference/launch-auth-v1-endpoints/token-management/request-token-using-ledger-transaction.md)
- [Validate authentication token](api-reference/launch-auth-v1-endpoints/token-management/validate-authentication-token.md)
- [Revoke authentication token](api-reference/launch-auth-v1-endpoints/token-management/revoke-authentication-token.md)

### Dynamic IPFS API / CLMM Position

- [Get CLMM position metadata](api-reference/dynamic-ipfs-v1-endpoints/clmm-position/get-clmm-position-metadata.md)

### Dynamic IPFS API / Locked Positions

- [Get locked CLMM position metadata](api-reference/dynamic-ipfs-v1-endpoints/locked-positions/get-locked-clmm-position-metadata.md)
- [Get locked CPMM position metadata](api-reference/dynamic-ipfs-v1-endpoints/locked-positions/get-locked-cpmm-position-metadata.md)

### Owner API / Position

- [Get stake positions for a wallet](api-reference/owner-api-v1-endpoints/position/get-stake-positions-for-a-wallet.md)
- [Get locked CLMM positions for a wallet](api-reference/owner-api-v1-endpoints/position/get-locked-clmm-positions-for-a-wallet.md)

### Owner API / Pool Creation

- [Get pools created by a wallet](api-reference/owner-api-v1-endpoints/pool-creation/get-pools-created-by-a-wallet.md)

### Owner API / IDO

- [Get IDO participation info for a wallet](api-reference/owner-api-v1-endpoints/ido/get-ido-participation-info-for-a-wallet.md)

### API v1 / Ray Token

- [Get RAY total supply](api-reference/api-v1-endpoints/ray-token/get-ray-total-supply.md)
- [Get RAY circulating supply](api-reference/api-v1-endpoints/ray-token/get-ray-circulating-supply.md)

### Temp API / Temporary

- [List a wallet's currently-parked CLMM limit orders](api-reference/temp-api-v1-endpoints/temporary/list-a-wallets-currently-parked-clmm-limit-orders.md)
- [List a wallet's historical CLMM limit orders](api-reference/temp-api-v1-endpoints/temporary/list-a-wallets-historical-clmm-limit-orders.md)
- [List the on-chain event log for one or more limit-order PDAs](api-reference/temp-api-v1-endpoints/temporary/list-the-on-chain-event-log-for-one-or-more-limit-order-pdas.md)
- [Get accumulated creator fees for a wallet](api-reference/temp-api-v1-endpoints/temporary/get-accumulated-creator-fees-for-a-wallet.md)

### OpenAPI Specs

- [api-v3](api-reference/openapi/api-v3.yaml)
- [route-api-v2](api-reference/openapi/route-api-v2.yaml)
- [perp-api-v1](api-reference/openapi/perp-api-v1.yaml)
- [launch-mint-v1](api-reference/openapi/launch-mint-v1.yaml)
- [launch-history-v1](api-reference/openapi/launch-history-v1.yaml)
- [launch-forum-v1](api-reference/openapi/launch-forum-v1.yaml)
- [launch-auth-v1](api-reference/openapi/launch-auth-v1.yaml)
- [dynamic-ipfs-v1](api-reference/openapi/dynamic-ipfs-v1.yaml)
- [owner-api-v1](api-reference/openapi/owner-api-v1.yaml)
- [api-v1](api-reference/openapi/api-v1.yaml)
- [temp-api-v1](api-reference/openapi/temp-api-v1.yaml)

### المرجع والموارد

جداول البحث: عناوين البرامج، رموز الأخطاء، مقارنة الرسوم، دعم Token-2022، المسرد، ملفات IDL، سجل التغييرات، ثم الهوية البصرية والأدوات المجتمعية والترخيص.

- دليل القسم: [reference/README.md](reference/README.md) (35 ملفًا)

### Reference

- [Reference](reference/index.md)
- [Program addresses](reference/program-addresses.md)
- [Error codes](reference/error-codes.md)
- [Fee comparison](reference/fee-comparison.md)
- [Token-2022 support matrix](reference/token-2022-support.md)
- [Glossary](reference/glossary.md)

### Reference / IDL files

- [IDL files](reference/idl.md)
- [LaunchLab IDL](reference/idl/launchlab.md)
- [CPMM IDL](reference/idl/cpmm.md)
- [CLMM IDL](reference/idl/clmm.md)

### Reference / Changelog

- [Changelog](reference/changelog.md)
- [2026-12-07 — LaunchLab: new fee-vault addresses in three steps, and a precise linear curve](reference/changelog/2026-12-07-launchlab-fee-vault-migration.md)
- [2026-10-30 — CPMM: InitializeV2 opens the creator fee to every pool creator](reference/changelog/2026-10-30-cpmm-initialize-v2.md)
- [2026-10-22 — CLMM: CreateCustomizablePoolV2 opens multi-pool creation to everyone](reference/changelog/2026-10-22-clmm-customizable-pool-v2.md)
- [2026-09-30 — CLMM: Anchor 1.0, excess-lamports recovery, and fixed fee owners](reference/changelog/2026-09-30-clmm-anchor-1-and-excess-lamports.md)
- [2026-09-19 — CPMM: the protocol takes a share of the creator fee](reference/changelog/2026-09-19-cpmm-creator-fee-protocol-share.md)
- [2026-09-09 — LaunchLab: Anchor 1.0, excess-lamports recovery, and the end of the transition gates](reference/changelog/2026-09-09-launchlab-anchor-1-and-excess-lamports.md)
- [2026-09-09 — CPMM: Anchor 1.0, excess-lamports recovery, and fixed fee owners](reference/changelog/2026-09-09-cpmm-anchor-1-and-excess-lamports.md)
- [2026-09-09 — AMM v4: Solana 3.0 dependencies and excess-lamports recovery](reference/changelog/2026-09-09-amm-v4-solana-3-and-excess-lamports.md)
- [2026-08-31 — LaunchLab: platform curve rules replace the curve-parameter whitelist](reference/changelog/2026-08-31-launchlab-platform-curve-rules.md)
- [2026-08-27 — LaunchLab: platform holds the withdraw-withheld authority from mint creation](reference/changelog/2026-08-27-launchlab-token2022-withheld-authority.md)
- [2026-08-26 — LaunchLab: platform fee rate cap raised to 500 bps](reference/changelog/2026-08-26-launchlab-platform-fee-rate-cap.md)
- [2026-08-24 — LaunchLab: Token-2022 quote mints](reference/changelog/2026-08-24-launchlab-token2022-quote-mint.md)
- [2026-08-17 — LaunchLab: CPMM-only launches and platform config controls](reference/changelog/2026-08-17-launchlab-cpmm-only-platform-config.md)
- [2026-08-17 — CLMM: restricted-issuer position NFT freezing](reference/changelog/2026-08-17-clmm-restricted-position-nft-freeze.md)
- [2026-08-17 — CPMM: permissionless creator-fee collection](reference/changelog/2026-08-17-cpmm-permissionless-creator-fee-collection.md)
- [2026-07-30 — CLMM: permissioned multi-pools and limit-order frozen-account guard](reference/changelog/2026-07-30-clmm-permissioned-pools.md)
- [2026-07-22 — AMM v4: remove OpenBook / Serum dependency](reference/changelog/2026-07-22-amm-v4-openbook-removal.md)
- [2026-06-22 — Stable AMM: remove dead OpenBook (market) code](reference/changelog/2026-06-22-stable-amm-openbook-cleanup.md)
- [2026-05-18 — CLMM: limit orders, single-sided fee, dynamic fee](reference/changelog/2026-05-18-clmm-limit-orders.md)
- [2026-04-26 — Initial publication](reference/changelog/2026-04-26-initial-publication.md)

### Resources

- [Resources](reference/resources.md)
- [Brand kit](reference/resources/brand-kit.md)
- [Community tools](reference/resources/community-tools.md)
- [License](reference/resources/license.md)

## مسرد

التعريفات المعتمدة في الصفحة الرسمية [Glossary](reference/glossary.md). القائمة التالية أسماء تتكرر في الوثائق، بصياغة مختصرة مأخوذة من تلك الصفحة. الأرقام والجداول تبقى في الصفحات المرتبطة ولا تُعاد هنا.

- **AMM v4** — أول مجمع حاصل ضرب ثابت (2021). كان يتصل بـ OpenBook ثم أُوقف ذلك الربط، ولم يعد الخيار الذي توصي به الوثائق للمجمعات الجديدة. [AMM v4 overview](products/amm-v4/overview.md)
- **CPMM** — مجمع الحاصل الثابت الأحدث (2024)، وهو ما تشير إليه الوثائق بديلًا لـ AMM v4 في المجمعات الجديدة. [CPMM overview](products/cpmm/overview.md)
- **CLMM** — صانع سوق بسيولة مركزة: الإيداع داخل نطاق سعري، والموضع يحصّل الرسوم عندما يكون السعر داخل النطاق. [CLMM overview](products/clmm/overview.md)
- **Tick** — مستوى سعر منفصل في CLMM. الموضع يمتد على مدى من التيكات. [CLMM math](products/algorithms/clmm-math.md)
- **Tick spacing** — المسافة بين التيكات القابلة للاستخدام، وترتبط بطبقة الرسوم. العلاقة الرقمية في صفحة الرياضيات نفسها.
- **Fee tier** — نسبة رسوم المبادلة التي يعرضها المجمع. جدول المقارنة الرسمي: [Fee comparison](reference/fee-comparison.md)
- **Constant product** — ثابت المجمع `x × y = k`. [Constant-product AMM](products/algorithms/constant-product.md)
- **LaunchLab** — منصة إطلاق الرموز: تداول على منحنى ترابط ثم تخرج إلى مجمع CPMM. [LaunchLab overview](launch-tools/launchlab/overview.md)
- **Bonding curve** — دالة تحدد السعر من العرض قبل التخرج. [Bonding curve](launch-tools/launchlab/bonding-curve.md)
- **Graduation** — بلوغ حد التمويل ثم الانتقال التلقائي إلى مجمع CPMM.
- **Farm** — برنامج يوزع مكافآت على من يحجزون رموز السيولة أو أصلًا واحدًا. الوثائق تصف v6 كالجيل الحالي وv3/v5 كإرث. [Farm overview](products/farm-staking/overview.md)
- **OpenBook** — دفتر الأوامر الذي كان Serum. ربط AMM v4 به أُوقف. CPMM وCLMM لم يرتبطا به.
- **PDA** — عنوان مشتق من برنامج وبذور، بلا مفتاح خاص، والبرنامج يوقّع له عبر `invoke_signed`. [PDAs and CPIs](developer-guide/solana-fundamentals/pdas-and-cpis.md)
- **Token-2022** — برنامج الرموز الأحدث، مع الامتدادات. [SPL Token and Token-2022](developer-guide/solana-fundamentals/spl-token-and-token-2022.md)
- **Slippage** — الفرق بين كمية المخرج المقتبسة والكمية الفعلية. [Slippage and price impact](products/algorithms/slippage-and-price-impact.md)
- **Impermanent loss** — فرق قيمة حصة السيولة عن الاحتفاظ بالرمزين عند تغيّر السعر. [Impermanent loss](products/algorithms/impermanent-loss.md)
- **LP token** — رمز حصة المزود في مجمع CPMM أو AMM v4. مواضع CLMM تُمثَّل بـ NFT لا برمز LP.
- **AmmConfig** — حساب إعداد لـ CPMM/CLMM يحدد طبقة الرسوم وحصة رسوم البروتوكول.
- **Protocol fee** — جزء رسوم المبادلة الذي لا يذهب إلى مزودي السيولة. [Protocol fees](security-ops/ray/protocol-fees.md)
- **RAY** — رمز Raydium نفسه. [RAY](security-ops/ray.md)

## التغطية

- عناوين sitemap كلها (مع نسخ اللغات): 3738
- الصفحات الإنجليزية في sitemap: 267
- صفحات Markdown الإنجليزية في llms.txt التي نُزّلت: 267
- ملفات OpenAPI المرتبطة من الفهرس: 11
- ما فشل تنزيله: 0

نسخ اللغات لم تُنسخ لأنها نسخ محلية للصفحات الإنجليزية نفسها. من خريطة الموقع استُبعدت البادئات ar وde وes وfr وid وja وko وpt وru وtr وvi وzh (267 عنوانًا لكل منها) وzh-Hant (197) مع zh-hant (70). المجموع المستبعد 3471 عنوانًا. الصفحات الإنجليزية الـ 267 جُمعت كلها.

طريقة الاكتشاف التي جمعت المتن: `https://docs.raydium.io/llms.txt` لفهرس الصفحات الإنجليزية بصيغة Markdown، و`sitemap.xml` للتحقق من العدد ونسخ اللغات. الملفات نُزّلت من عناوين `.md` الرسمية مباشرة. من كل صفحة أُزيلت مقدمة البحث الآلي المتكررة وفقرة «Documentation Index» فقط. المتن، والأمثلة، والجداول بقيت كما نُشرت.

## تجربة Firecrawl

أُعيدت التجربة في 2026-12-15. الحساب مسجّل الدخول، والرصيد لم يعد صفرًا.

- `firecrawl --status` و`firecrawl credit-usage`: رصيد متبقٍ 1389 من 1000، والدورة من 2026-12-07 إلى 2027-01-07.
- `firecrawl map "https://docs.raydium.io" --limit 500 --json -o .firecrawl/docs.raydium.io-urls.json` نجح. الملف فيه 500 عنوانًا فقط لأن هذا حد الأمر. منها 385 نسخة لغة و111 عنوانًا إنجليزيًا فريدًا. كل هذه العناوين الإنجليزية موجودة في المجلد، و156 صفحة إنجليزية محلية لم تدخل النتيجة لأن الحد امتلأ بنسخ اللغات.
- `firecrawl x download "https://docs.raydium.io" --format markdown --limit 320 --exclude-paths "/ar,/de,/es,/fr,/id,/ja,/ko,/pt,/ru,/tr,/vi,/zh,/zh-Hant,/zh-hant" --include-paths` لأقسام الوثائق الإنجليزية، مع `-y`. الأداة وجدت 3747 صفحة ثم حاولت 274 صفحة. النتيجة المكتوبة في خرج الأمر: `Completed: 9/274 succeeded, 265 failed`. الفشل رسالة حد الطلبات في الدقيقة (`Rate limit exceeded`)، ورمز الخروج كان 0 رغم ذلك. النسخ التسع محفوظة في `.firecrawl/docs.raydium.io-firecrawl-download/` ولم تُستبدل النسخ المحلية. المرآة الكاملة بقيت في `.firecrawl/docs.raydium.io/`.
- ملف رصيد لاحق داخل مجلد التجربة يذكر 1375 رصيدًا متبقيًا.

المحاولة الثانية في 2026-12-15 أكملت النسخ الناقصة بأمر `firecrawl scrape`، لأن `download` لا يستأنف ويعيد الإرسال دفعة واحدة. الصفحات نُقلت ستًا ستًا مع انتظار نحو 65 ثانية بين الدفعات، إلى `.firecrawl/docs.raydium.io-firecrawl-download/` فقط. لم تُمس صفحات `knowledge/raydium`.

- قبل هذه المحاولة: 1375 رصيدًا. بعدها: 1300.
- الدفعة الأولى حفظت 69 صفحة ثم توقفت: `products/perps/code-demos` أعاد `Rate limit exceeded`، وبعد انتظار 60 ثانية تكرر الحد فتوقف الأمر. `products/farm-staking/code-demos` فشل مرة بـ `read ECONNRESET`.
- إعادة واحدة للباقي حفظت صفحة المزرعة، ثم تكرر حد الطلبات على صفحة perps code-demos بعد انتظار 60 ثانية، فتوقف التنزيل. لم تُفتح دفعة ثالثة.
- النسخ المطابقة لعناوين الصفحات الإنجليزية الـ 267: 75. ما زال بلا نسخة Firecrawl: 192. المقارنة في `.firecrawl/docs.raydium.io-firecrawl-download/COMPARE.md`: لا فرق جوهري في الصفحات التي وصلت. لم تُضف صفحة إنجليزية جديدة إلى قاعدة المعرفة.

المحاولة الثالثة في 2026-12-15 بدأت 19:14 بالتوقيت المحلي (+02) وتوقفت 19:15. `firecrawl --status` و`firecrawl credit-usage` نجحا قبل البدء: الحساب مسجّل الدخول، والرصيد 1300 من 1000، والدورة من 2026-12-07 إلى 2027-01-07. لم يُستخدم تسجيل دخول تفاعلي. الاستئناف كان بـ `.firecrawl/paced_scrape.py` إلى `.firecrawl/docs.raydium.io-firecrawl-download/` فقط. مسار الأمر الذي استدعاه Python هو `C:\Users\azoozz\AppData\Roaming\npm\firecrawl.cmd`، واستدعاؤه نجح. الانتظار بين الدفعات صار 60 ثانية بعد كل 6 طلبات. هذه المحاولة لم تبلغ انتظار ما بين الدفعات: أول عنوان ناقص، `https://docs.raydium.io/products/perps/code-demos`، أعاد حد الطلبات في 19:14:26. بعد انتظار 60 ثانية تكرر الحد في 19:15:30، فتوقف الأمر. لم يُطلب عنوان آخر، ولم تُنسخ صفحات اللغات.

- قبل هذه المحاولة: 1300 رصيدًا. بعدها: 1298. أُرسل طلبان ولم يُحفظ ملف صفحة.
- المحفوظ في هذه المحاولة: 0. النسخ المطابقة لعناوين الصفحات الإنجليزية الـ 267 بقيت 75. ما زال بلا نسخة Firecrawl: 192.
- `COMPARE.md` أُعيد توليده بعد التوقف: 75 مطابقة، 192 ناقصة، ولا فرق جوهري في الصفحات الموجودة.
- ملفات `knowledge/raydium` بقيت كما هي: 303 ملفًا، منها 291 Markdown، والحجم 2607473 بايت، وتجزئة المحتوى قبل المحاولة وبعدها واحدة.

اتصال Context.dev انقطع في جولة الجمع الأولى ولم يُستخدم لتنزيل الصفحات.

### صفحات لم تُجمع

لا توجد صفحة إنجليزية من فهرس llms.txt فشل تنزيلها في هذه الجولة.

روابط خارجية مذكورة في فهرس الوثائق ولم تُنسخ إلى هذا المجلد:

- https://raydium.io
- https://github.com/raydium-io

## إعادة التشغيل

```
workflow: firecrawl-knowledge-base
source: https://docs.raydium.io
goal: reference
depth: exhaustive
output_dir: knowledge/raydium and .firecrawl/docs.raydium.io
```
