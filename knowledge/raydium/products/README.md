# المنتجات والرياضيات

مرجع المنتجات كما نشرته الوثائق: AMM v4، وCPMM، وCLMM، والمزارع، وPerps، وStable AMM، والتوجيه بين المجمعات، ثم فصل الخوارزميات. أرقام الرسوم والحسابات والتعليمات تُقرأ من صفحاتها، ولا تُستبدل بملخص هذا المجلد.

## متى تقرأ هذا القسم

عندما تريد الحسابات أو التعليمات أو الرسوم أو أمثلة الكود لمنتج بعينه.

## مفاهيم تمر في هذه الصفحات

AMM v4، وCPMM، وCLMM، والتيك، وطبقة الرسوم، والمزرعة، وStable AMM، والتوجيه.

## ملخص

صفحة المنتجات جدول اختيار، ثم كل منتج له نظرة وحسابات ورياضيات وتعليمات ورسوم وأمثلة كود.

- AMM v4 حافظ على `x · y = k`. كان يضع جزءًا من منحناه كأوامر على OpenBook، ثم أُزيل هذا الاعتماد من البرنامج. يبقى للمجمعات والتكاملات القائمة.
- CPMM تنفيذ أصلي لنفس المعادلة على Solana: خزينتان ورمز سيولة، بلا دفتر أوامر، ويدعم رسوم النقل في Token-2022. الوثائق توصي به لكل مجمع جديد ثابت الحاصل.
- CLMM يودع المزود داخل نطاق سعري. داخل النطاق يكون رأس المال أكثف، وخارجه لا يحصّل رسومًا ويتحول إلى رصيد من جهة واحدة. السعر يُتتبع بالتيكات.
- Farm يوزع مكافآت على من يحجزون رمز سيولة أو أصلًا واحدًا. v6 هو الجيل الحالي.
- Perps عقود دائمة عبر واجهة Raydium وعلى شبكة Orderly: رافعة وأنواع أوامر وضمان.
- Stable AMM منحنى للأزواج المرتبطة، وليس خيار الإنشاء الافتراضي في الواجهة اليوم.
- التوجيه يركّب عدة مجمعات Raydium في مسار واحد. دعم Token-2022 يتبع المجمع الذي يمر به المسار.

فصل الخوارزميات يشرح الحاصل الثابت، ورياضيات السيولة المركزة، ومنحنيات الترابط، والانزلاق وأثر السعر، ورسوم النقل في Token-2022، والخسارة غير الدائمة، وتقدير عائد CLMM. النسب والمقامات تُقرأ من صفحات الرسوم و[مقارنة الرسوم](../reference/fee-comparison.md).

متن الصفحات أدناه منقول من الوثائق الإنجليزية الرسمية كما نُشر في 2026-12-15. الأرقام والجداول تبقى في الصفحات الإنجليزية.

عدد الصفحات في هذا المجلد: 56.

## الصفحات

### Products

- [Products](index.md)

### Products / AMM v4

- [AMM v4](amm-v4.md)
- [AMM v4 overview](amm-v4/overview.md)
- [AMM v4 accounts](amm-v4/accounts.md)
- [AMM v4 math](amm-v4/math.md)
- [AMM v4 instructions](amm-v4/instructions.md)
- [AMM v4 fees](amm-v4/fees.md)
- [AMM v4 code demos](amm-v4/code-demos.md)

### Products / CPMM

- [CPMM (Standard AMM)](cpmm.md)
- [CPMM overview](cpmm/overview.md)
- [CPMM accounts](cpmm/accounts.md)
- [CPMM math](cpmm/math.md)
- [CPMM instructions](cpmm/instructions.md)
- [CPMM fees](cpmm/fees.md)
- [CPMM code demos](cpmm/code-demos.md)

### Products / CLMM

- [CLMM](clmm.md)
- [CLMM overview](clmm/overview.md)
- [CLMM accounts](clmm/accounts.md)
- [Ticks and positions](clmm/ticks-and-positions.md)
- [CLMM math](clmm/math.md)
- [CLMM instructions](clmm/instructions.md)
- [CLMM fees and rewards](clmm/fees.md)
- [CLMM code demos](clmm/code-demos.md)

### Products / Farm / Staking

- [Farm / Staking](farm-staking.md)
- [Farm / Staking overview](farm-staking/overview.md)
- [Farm / Staking accounts](farm-staking/accounts.md)
- [Farm / Staking instructions](farm-staking/instructions.md)
- [Farm / Staking code demos](farm-staking/code-demos.md)

### Products / Perps

- [Raydium Perps](perps.md)
- [Trading basics](perps/trading-basics.md)
- [Order types](perps/order-types.md)
- [Collateral](perps/collateral.md)
- [Perps fees](perps/fees.md)
- [Perps code demos](perps/code-demos.md)

### Products / Stable AMM

- [Stable AMM](stable.md)
- [Stable AMM overview](stable/overview.md)
- [Stable AMM accounts](stable/accounts.md)
- [Stable AMM math](stable/math.md)
- [Stable AMM instructions](stable/instructions.md)
- [Stable AMM fees](stable/fees.md)
- [Stable AMM code demos](stable/code-demos.md)

### Products / AMM Routing

- [AMM Routing](routing.md)
- [Routing overview](routing/overview.md)
- [Routing accounts](routing/accounts.md)
- [Routing math](routing/math.md)
- [Routing instructions](routing/instructions.md)
- [Routing fees](routing/fees.md)
- [Routing code demos](routing/code-demos.md)

### Algorithms

- [Algorithms](algorithms.md)
- [Constant-product AMM](algorithms/constant-product.md)
- [Concentrated-liquidity math](algorithms/clmm-math.md)
- [Bonding curves](algorithms/bonding-curves.md)
- [Slippage and price impact](algorithms/slippage-and-price-impact.md)
- [Token-2022 transfer fees in swaps](algorithms/token-2022-transfer-fees.md)
- [Impermanent loss](algorithms/impermanent-loss.md)
- [Estimating CLMM APR](algorithms/clmm-apr.md)
