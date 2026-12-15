# مرجع واجهات API

كتالوج واجهات HTTP التي تشغّلها Raydium: الإصدار 3، وبناء معاملة المبادلة، وPerps، وخدمات LaunchLab، وIPFS، وبيانات المحفظة، والواجهات الأقدم. كل مسار ومعامل يبقى في صفحته ومواصفات OpenAPI.

## متى تقرأ هذا القسم

عندما تريد مسار HTTP أو معامل طلب أو مواصفات OpenAPI.

## مفاهيم تمر في هذه الصفحات

API v3، وTransaction API، وLaunchLab APIs، وOpenAPI.

## ملخص

الكتالوج الرسمي يعدّ إحدى عشرة خدمة HTTP. القراءة المجهولة تكفي لمعظمها. الاستثناء الذي تذكره صفحة الفهرس: منتدى LaunchLab يطلب رمز `ray-token` يصدره `launch-auth-v1` بعد توقيع المحفظة لرسالة زمنية، ثم يُرسل الرمز في ترويسة الطلب.

| الخدمة | المضيف على الشبكة الرئيسية | الوظيفة كما كتبتها الوثائق |
| --- | --- | --- |
| API v3 | `api-v3.raydium.io` | مجمعات ورموز وإعدادات. واجهة القراءة التي تعتمدها الواجهة والحزمة. |
| Transaction API | `transaction-v1.raydium.io` | بناء معاملة مبادلة أو سيولة على الخادم. مدخل المجمّعات. |
| Perps API | `api-perps-v1.raydium.io` | إعدادات وبيانات أصول واجهة العقود الدائمة. |
| LaunchLab Mint | `launch-mint-v1.raydium.io` | بحث الإصدارات وبياناتها. |
| LaunchLab History | `launch-history-v1.raydium.io` | سجل الصفقات وشموع السعر. |
| LaunchLab Forum | `launch-forum-v1.raydium.io` | تعليقات مرتبطة بإصدار، بتوقيع محفظة. |
| LaunchLab Auth | `launch-auth-v1.raydium.io` | إصدار رمز الجلسة من توقيع المحفظة. |
| Dynamic IPFS | `dynamic-ipfs.raydium.io` | بيانات وصفية تتغير مع حالة الموضع، ومنها صور مواضع CLMM. |
| Owner API | `owner-v1.raydium.io` | مواضع المحفظة والأرصدة والمكافآت القابلة للتحصيل. |
| API v1 | `api.raydium.io` | الواجهة الأقدم، ما زالت تعمل للعملاء الذين لم ينتقلوا. |
| Temp API | `temp-api-v1.raydium.io` | نقاط مؤقتة. الصفحة تقول إنها قابلة للتغيير بلا إشعار، وتعرض حاليًا ملخصات رسوم منشئ CPMM. |

كل خدمة لها مضيف devnet في الصفحة إلا Perps API وAPI v1. مواصفات OpenAPI الإحدى عشرة داخل `openapi/`، وبجانب كل ملف YAML ملاحظة عربية `*.summary.md` تصف عنوان الملف ووصفه كما هو منشور. المعاملات وأجسام الطلب تبقى في صفحة كل مسار.

متن الصفحات أدناه منقول من الوثائق الإنجليزية الرسمية كما نُشر في 2026-12-15. الأرقام والجداول تبقى في الصفحات الإنجليزية.

عدد الصفحات في هذا المجلد: 93.

## الصفحات

### Overview

- [API reference](index.md)
- [Raydium API v3](api-v3/overview.md)
- [Transaction API Overview](route-api-v2/overview.md)
- [Perps API Overview](perp-api-v1/overview.md)
- [Dynamic IPFS API](dynamic-ipfs-v1/overview.md)
- [Owner API](owner-api-v1/overview.md)
- [API v1](api-v1/overview.md)
- [Temp API](temp-api-v1/overview.md)

### Overview / LaunchLab APIs

- [LaunchLab Mint API](launch-mint-v1/overview.md)
- [LaunchLab History API](launch-history-v1/overview.md)
- [LaunchLab Forum API](launch-forum-v1/overview.md)
- [LaunchLab Auth API](launch-auth-v1/overview.md)

### API v3 / Main

- [Get main statistics](api-v3-endpoints/main/get-main-statistics.md)
- [Get chain time offset](api-v3-endpoints/main/get-chain-time-offset.md)
- [Get estimated transaction fees](api-v3-endpoints/main/get-estimated-transaction-fees.md)
- [Get RAY stake pools](api-v3-endpoints/main/get-ray-stake-pools.md)
- [Get CLMM pool configurations](api-v3-endpoints/main/get-clmm-pool-configurations.md)
- [Get CPMM pool configurations](api-v3-endpoints/main/get-cpmm-pool-configurations.md)
- [Get CLMM dynamic-fee configurations](api-v3-endpoints/main/get-clmm-dynamic-fee-configurations.md)
- [Get CLMM limit-order configurations](api-v3-endpoints/main/get-clmm-limit-order-configurations.md)

### API v3 / Mint

- [Get default mint list](api-v3-endpoints/mint/get-default-mint-list.md)
- [Get mint info by IDs](api-v3-endpoints/mint/get-mint-info-by-ids.md)
- [Get mint prices](api-v3-endpoints/mint/get-mint-prices.md)

### API v3 / Pools

- [Get pool info by IDs](api-v3-endpoints/pools/get-pool-info-by-ids.md)
- [Get pools by LP mint](api-v3-endpoints/pools/get-pools-by-lp-mint.md)
- [List pools with pagination](api-v3-endpoints/pools/list-pools-with-pagination.md)
- [Get pools by token mint](api-v3-endpoints/pools/get-pools-by-token-mint.md)
- [List pools with advanced filters (v2)](api-v3-endpoints/pools/list-pools-with-advanced-filters-v2.md)
- [Get pool on-chain keys](api-v3-endpoints/pools/get-pool-on-chain-keys.md)
- [Get pool liquidity history](api-v3-endpoints/pools/get-pool-liquidity-history.md)
- [Get CLMM position history](api-v3-endpoints/pools/get-clmm-position-history.md)

### API v3 / Farms

- [Get farm info by IDs](api-v3-endpoints/farms/get-farm-info-by-ids.md)
- [Get farms by LP mint](api-v3-endpoints/farms/get-farms-by-lp-mint.md)
- [Get farm on-chain keys](api-v3-endpoints/farms/get-farm-on-chain-keys.md)

### API v3 / IDO

- [Get IDO pool keys](api-v3-endpoints/ido/get-ido-pool-keys.md)

### Transaction API / Compute

- [Compute swap quote (base input)](route-api-v2-endpoints/compute/compute-swap-quote-base-input.md)
- [Compute swap quote (base output)](route-api-v2-endpoints/compute/compute-swap-quote-base-output.md)

### Transaction API / Transaction

- [Build swap transaction (base input)](route-api-v2-endpoints/transaction/build-swap-transaction-base-input.md)
- [Build swap transaction (base output)](route-api-v2-endpoints/transaction/build-swap-transaction-base-output.md)

### Perps API / Main

- [Get perp market statistics](perp-api-v1-endpoints/main/get-perp-market-statistics.md)

### Perps API / Pool

- [Get default perp pool list](perp-api-v1-endpoints/pool/get-default-perp-pool-list.md)

### LaunchLab APIs / Mint API / Discovery

- [Search mints](launch-mint-v1-endpoints/discovery/search-mints.md)
- [Get featured top mint](launch-mint-v1-endpoints/discovery/get-featured-top-mint.md)
- [Get featured recent mints](launch-mint-v1-endpoints/discovery/get-featured-recent-mints.md)
- [List mints with sorting](launch-mint-v1-endpoints/discovery/list-mints-with-sorting.md)
- [List Bonk mints](launch-mint-v1-endpoints/discovery/list-bonk-mints.md)

### LaunchLab APIs / Mint API / Details

- [Get mint details](launch-mint-v1-endpoints/details/get-mint-details.md)
- [Get user mints](launch-mint-v1-endpoints/details/get-user-mints.md)

### LaunchLab APIs / Mint API / User Activity

- [Get user volume stats](launch-mint-v1-endpoints/user-activity/get-user-volume-stats.md)
- [Get user creation stats](launch-mint-v1-endpoints/user-activity/get-user-creation-stats.md)
- [Get referrer rewards](launch-mint-v1-endpoints/user-activity/get-referrer-rewards.md)

### LaunchLab APIs / Mint API / Configuration

- [Get platform config](launch-mint-v1-endpoints/configuration/get-platform-config.md)
- [Get platforms](launch-mint-v1-endpoints/configuration/get-platforms.md)
- [Get platforms v2](launch-mint-v1-endpoints/configuration/get-platforms-v2.md)

### LaunchLab APIs / Mint API / Creation

- [Submit mint creation](launch-mint-v1-endpoints/creation/submit-mint-creation.md)
- [Get random mint](launch-mint-v1-endpoints/creation/get-random-mint.md)
- [Submit transaction](launch-mint-v1-endpoints/creation/submit-transaction.md)

### LaunchLab APIs / Mint API / Vesting

- [Get vesting by IDs](launch-mint-v1-endpoints/vesting/get-vesting-by-ids.md)
- [Get pool vesting](launch-mint-v1-endpoints/vesting/get-pool-vesting.md)
- [Get owner vesting](launch-mint-v1-endpoints/vesting/get-owner-vesting.md)

### LaunchLab APIs / History API / Candle Data

- [Get kline (candlestick) data](launch-history-v1-endpoints/candle-data/get-kline-candlestick-data.md)

### LaunchLab APIs / History API / Trades

- [Get trade history](launch-history-v1-endpoints/trades/get-trade-history.md)

### LaunchLab APIs / Forum API / Comments

- [Post a comment on a pool](launch-forum-v1-endpoints/comments/post-a-comment-on-a-pool.md)
- [Get comments for a pool](launch-forum-v1-endpoints/comments/get-comments-for-a-pool.md)
- [Get a specific comment by ID](launch-forum-v1-endpoints/comments/get-a-specific-comment-by-id.md)

### LaunchLab APIs / Auth API / Token Management

- [Request authentication token with signature](launch-auth-v1-endpoints/token-management/request-authentication-token-with-signature.md)
- [Request token using Ledger transaction](launch-auth-v1-endpoints/token-management/request-token-using-ledger-transaction.md)
- [Validate authentication token](launch-auth-v1-endpoints/token-management/validate-authentication-token.md)
- [Revoke authentication token](launch-auth-v1-endpoints/token-management/revoke-authentication-token.md)

### Dynamic IPFS API / CLMM Position

- [Get CLMM position metadata](dynamic-ipfs-v1-endpoints/clmm-position/get-clmm-position-metadata.md)

### Dynamic IPFS API / Locked Positions

- [Get locked CLMM position metadata](dynamic-ipfs-v1-endpoints/locked-positions/get-locked-clmm-position-metadata.md)
- [Get locked CPMM position metadata](dynamic-ipfs-v1-endpoints/locked-positions/get-locked-cpmm-position-metadata.md)

### Owner API / Position

- [Get stake positions for a wallet](owner-api-v1-endpoints/position/get-stake-positions-for-a-wallet.md)
- [Get locked CLMM positions for a wallet](owner-api-v1-endpoints/position/get-locked-clmm-positions-for-a-wallet.md)

### Owner API / Pool Creation

- [Get pools created by a wallet](owner-api-v1-endpoints/pool-creation/get-pools-created-by-a-wallet.md)

### Owner API / IDO

- [Get IDO participation info for a wallet](owner-api-v1-endpoints/ido/get-ido-participation-info-for-a-wallet.md)

### API v1 / Ray Token

- [Get RAY total supply](api-v1-endpoints/ray-token/get-ray-total-supply.md)
- [Get RAY circulating supply](api-v1-endpoints/ray-token/get-ray-circulating-supply.md)

### Temp API / Temporary

- [List a wallet's currently-parked CLMM limit orders](temp-api-v1-endpoints/temporary/list-a-wallets-currently-parked-clmm-limit-orders.md)
- [List a wallet's historical CLMM limit orders](temp-api-v1-endpoints/temporary/list-a-wallets-historical-clmm-limit-orders.md)
- [List the on-chain event log for one or more limit-order PDAs](temp-api-v1-endpoints/temporary/list-the-on-chain-event-log-for-one-or-more-limit-order-pdas.md)
- [Get accumulated creator fees for a wallet](temp-api-v1-endpoints/temporary/get-accumulated-creator-fees-for-a-wallet.md)

### OpenAPI Specs

- [api-v3](openapi/api-v3.yaml)
- [route-api-v2](openapi/route-api-v2.yaml)
- [perp-api-v1](openapi/perp-api-v1.yaml)
- [launch-mint-v1](openapi/launch-mint-v1.yaml)
- [launch-history-v1](openapi/launch-history-v1.yaml)
- [launch-forum-v1](openapi/launch-forum-v1.yaml)
- [launch-auth-v1](openapi/launch-auth-v1.yaml)
- [dynamic-ipfs-v1](openapi/dynamic-ipfs-v1.yaml)
- [owner-api-v1](openapi/owner-api-v1.yaml)
- [api-v1](openapi/api-v1.yaml)
- [temp-api-v1](openapi/temp-api-v1.yaml)
