# كتالوج دوال ومعادلات Solana HFT

**التاريخ:** 2026-12-16  
**التصنيف:** تجميع من توثيق مُلتقَط. كل معادلة موسومة بمصدرها. هذه الصفحة ليست بديلاً عن الحساب الصحيح على الأعداد الصحيحة داخل البرنامج المُثبَّت.

التصنيفات:

- `OFFICIAL_DOCUMENTED`: الصيغة مكتوبة في صفحة البروتوكول الملتقطة.
- `DERIVED`: تركيب محاسبي مبني على تلك القواعد، وليس معادلة البرنامج نفسها.
- `ENGINEERING`: خوارزمية قرار للبوت، ليست رياضيات البروتوكول.
- `UNVERIFIED_INTEGER`: الصفحة تعرض الشكل المفهومي. التنفيذ على السلسلة يستخدم تقريبًا ثابت النقطة ويجب أخذه من الكود المُثبَّت، لا من هذه الصفحة.

## ما فُحص

عُدّت ملفات Markdown تحت `solana-info` (حوالي 2748 ملفًا، منها 2045 داخل `.firecrawl` وهي نسخ خام مكررة). قُرئت صفحات المعادلات والرسوم وخوارزميات المسار سطرًا بسطر. لم تُعَد كتابة مئات صفحات نقاط الـ API لأنها لا تضيف معادلة تسعير.

المصادر التي خرجت منها الدوال:

- `Solana-DeFi-Knowledge/02-METEORA/*formulas.md`
- `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/PROTOCOL-QUOTE-MATH.md`
- `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/RUST-HFT-WORKSPACE-AND-ALGORITHMS.md`
- `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`
- `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md`
- `knowledge/raydium/products/{cpmm,amm-v4,clmm,stable,routing}/*` و `products/algorithms/*`
- `knowledge/raydium/launch-tools/launchlab/bonding-curve.md`
- `knowledge/raydium/developer-guide/integration-guides/priority-fee-tuning.md`
- `knowledge/jito/block-engine/low-latency-transaction-send.md`
- `Anza-Docs/pages/implemented-proposals/transaction-fees.md`

## ما يحتاجه البوت الحالي فعلًا

الكرات الموجودة في `SOLANA-HFT`: Raydium CPMM و CLMM، Meteora DLMM و DAMM v2، Kamino flash loan، ثم البحث في الرسم البياني والتحجيم ودفتر الرسوم.

| الدالة | لازمة للمسار الحالي | موجودة في الكود |
| --- | --- | --- |
| CPMM exact-in / الرسوم / Token-2022 | نعم | `arb-raydium::cpmm_swap_base_input` |
| CLMM خطوة السعر والعبور | نعم | `clmm_math::{compute_swap_step, clmm_swap_exact_base_input, get_sqrt_price_at_tick}` |
| DAMM v2 مركّز ومركّب | نعم | `arb-damm-v2::{swap_concentrated, swap_compounding, fee_on_amount}` |
| DLMM سعر البِن والرسوم المتغيرة | نعم | عبر `MeteoraDlmmAdapter` ومكتبة Meteora المُثبَّتة، لا إعادة اشتقاق محلية |
| رسوم فلاش Kamino | نعم | مسار U68F60 داخل `arb-kamino-klend` حسب تدقيق 2026-12-11 |
| بحث الدورة وتحجيم القرض | نعم | `bellman_best_cycle`, `optimize_loan_amount`, `optimal_single_bin_borrow` |
| دفتر الربح ورسوم الشبكة | نعم | `arb-strategy::costs`, `required_final_leg_output`, `priority_fee_total_lamports` |
| AMM v4 و Stable و LaunchLab و DBC و DLMM Pro | فقط إذا دخلت هذه البرك إلى الكون | لا كريت مخصص |

لا تُنفَّذ صفقة من سعر لحظي أو من صيغة نيوتن ناعمة عبر حدود البِن أو التيك.

---

## 0. دوال مشتركة

### `mul_div_floor` / `mul_div_ceil`

**الوظيفة:** كل رسوم البروتوكولات نسبة على مقام ثابت. القسمة الصحيحة تقطع الباقي، والاتجاه يحدد من يدفع الباقي.

```text
floor(a * b / d) = (a * b) / d
ceil(a * b / d)  = (a * b + d - 1) / d     بشرط ألا يفيض الوسيط
```

**القاعدة العملية:** رسم التداول يُقرَّب لأعلى حتى لا يُحصَّل أقل من المستحق. تقسيم الرسم بين البروتوكول والصندوق يُقرَّب لأسفل، والباقي يبقى لـ LP. ناتج الـ exact-in يُقرَّب لأسفل. مدخل الـ exact-out يُقرَّب لأعلى حتى يبقى `k' >= k`.

`OFFICIAL_DOCUMENTED` في صفحات CPMM و AMM v4 و CLMM. في الكود: `arb-math::mul_div_floor` و `arb-raydium` `mul_div_floor_256` / `mul_div_ceil_256`.

### `token2022_transfer_fee`

**الوظيفة:** برنامج التوكن، لا البركة، يخصم رسمًا عند كل تحويل. منحنى البركة يرى ما وصل الخزينة فعلًا.

```text
fee(amount, epoch) = min(floor(amount * basis_points / 10_000), maximum_fee)
vault_received     = amount_in - fee_in(amount_in)
user_receives      = amount_out_gross - fee_out(amount_out_gross)
```

اختيار `basis_points` و `maximum_fee` من رسم الإيبوك الحالي: إذا `older.epoch <= clock.epoch` فالرسم الأحدث، وإلا الأقدم.

لعكس الرسم عندما يوجد سقف، القسمة المغلقة `ceil(net * 10_000 / (10_000 - bps))` تصلح فقط قبل اصطدام `maximum_fee`. بعد السقف يجب التكرار لأن الرسم يصير ثابتًا.

**حدود الانزلاق في Raydium:** الفحص على `amount_out_gross` الذي ترسله الخزينة، لا على ما يصل للمحفظة بعد رسم المينت. واجهة المستخدم تطرح رسم الخروج عند عرض «ستستلم».

`OFFICIAL_DOCUMENTED`: `knowledge/raydium/products/algorithms/token-2022-transfer-fees.md`.  
في الكود: `arb-strategy::costs::token2022_transfer_fee_ceil`.

AMM v4 لا يدعم Token-2022. CPMM يدعمه. CLMM يدعمه عبر `SwapV2`.

### `priority_fee_lamports`

**الوظيفة:** رسوم ترتيب داخل البلوك، منفصلة عن رسم التوقيع وعن بقشيش Jito.

من صفحة Anza «Deterministic Transaction Fees»: رسوم الأولوية = عدد وحدات الحساب × سعر وحدة الحساب بالميكرو-لامبورت.

```text
priority_fee_lamports = ceil(micro_lamports_per_cu * cu_limit / 1_000_000)
```

الميكرو-لامبورت = لامبورت / 1_000_000. هذه هي الصيغة في `RUST-HFT-WORKSPACE-AND-ALGORITHMS.md` وفي `arb-executor::priority_fee_total_lamports`.

**خطأ في مثال Raydium:** صفحة `transactions-and-fees.md` تكتب `10_000 × 300_000 = 3_000_000 µL = 0.003 SOL`. الجداء الصحيح `3_000_000_000` ميكرو-لامبورت = `3_000` لامبورت = `0.000003` SOL. لا تستخدم رقم 0.003 SOL من ذلك المثال.

### `nearest_rank_percentile` ثم ضبط الهبوط

**الوظيفة:** تقدير سعر الأولوية من عينات `getRecentPrioritizationFees` على الحسابات القابلة للكتابة (البركة الساخنة، لا المتوسط العام).

```text
رتبة أقرب = ceil(percentile_bps * n / 10_000)   وبحد أدنى 1
micro      = sorted[rank - 1]
```

مستويات Raydium المنشورة: Min 25، Low 50، Medium 60، High 75 للمراجحة الحساسة للوقت، و VeryHigh 95.

الضبط الذاتي المنشور: إذا معدل الهبوط أقل من 80% خلال 30 ثانية زِد السعر 10%. إذا أعلى من 95% انقص 5%. هذا `ENGINEERING` من دليل Raydium، وليس قاعدة البروتوكول. البوت الحالي يحوّل العينة إلى لامبورت عبر `estimate_priority_fee` ثم يضع سقفًا.

### `signature_fee_lamports`

**الوظيفة:** رسم الشبكة الأساسي، يُدفع حتى لو فشلت المعاملة.

صفحة Raydium تثبت `5_000` لامبورت لكل توقيع. صفحة Anza التي قُرئت تقول إن الرسم يتبع `lamports_per_signature` المرتبط بالبلوكهاش، ولا تعيد كتابة الرقم 5000 في المقطع المقروء. اعتبر 5000 قيمة موثّقة عند Raydium وقابلة للتغير مع رسوم الشبكة. في الكود: `arb-tx::estimate_signature_fee`.

### `net_profit` — دفتر واحد وطرح واحد

**الوظيفة:** الربح القابل للتنفيذ بعد كل تكلفة معروفة مرة واحدة.

```text
gross_raw = final_output_raw - initial_input_raw

net_quote = gross_quote
          - pool_fees_quote          # فقط إذا لم يكن الاقتباس صافيًا أصلًا
          - flash_fee_quote
          - token2022_fees_quote
          - signature_fee_quote
          - priority_fee_quote
          - jito_tip_quote
          - other_costs_quote
```

حوّل اللامبورت إلى عملة القرض بسعر نفس اللقطة، والتقريب ضد البوت. لا تجمع وحدات خام لعملات مختلفة. حقل غير معروف ليس صفرًا. البوابة: `net > min_profit` بعد التكاليف لا على الفارق الإجمالي.

`DERIVED` من `ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`. في الكود: `evaluate_loop`, `required_final_leg_output`, `build_double_entry_journal`.

---

## 1. الضرب الثابت `x * y = k`

مشترك بين Raydium CPMM و AMM v4 و DAMM v1 المتقلب و LaunchLab من النوع 0، مع اختلاف الرسوم وما يُستبعد من الرصيد.

### `spot_price`

```text
p = y / x
```

مشتقة `x*y=k` تعطي `|dy/dx| = y/x`. هذا سعر صفقة متناهية الصغر. أي حجم حقيقي يدفع سعرًا أسوأ.

### `cpmm_exact_in`

**الوظيفة:** المستخدم يدفع `amount_in` بالضبط ويستلم على الأقل `minimum_amount_out`.

```text
Δx_net = amount_in - trade_fee          # بعد رسم البركة، وبعد رسم Token-2022 على الداخل
amount_out = y * Δx_net / (x + Δx_net)    # قسمة لأسفل
require amount_out >= minimum_amount_out
```

الجبر المكافئ: `amount_out = y - (x*y)/(x+Δx_net)`.

**أثر سعري تقريبي لصفقات صغيرة بلا رسوم:** `impact ≈ 2 * Δx / x`. السعر الفعلي المدفوع `Δx/Δy`.

### `cpmm_exact_out`

```text
Δx_net = ceil(x * amount_out / (y - amount_out))
gross  = ceil(Δx_net * D / (D - trade_fee_rate))
```

السقف على `Δx_net` يمنع نزول `k` بسبب القطع. ثم يُنفخ المدخل برسم المينت إن وُجد.

### `curve_balance` — لا تسعّر من رصيد RPC الخام

```text
curve = raw_vault
      - protocol_fees
      - fund_fees
      - creator_fees          # CPMM
      - need_take_pnl         # AMM v4 و Stable، بدل الدلاء الثلاثة
```

`CollectProtocolFee` ينقص الرصيد الخام ولا يحرّك السعر. `k' = curve_x' * curve_y'` ويجب `k' >= k`. وسطاء الضرب `u128`.

### تقسيم رسم CPMM

المقام `FEE_RATE_DENOMINATOR = 1_000_000`. `protocol_fee_rate` و `fund_fee_rate` نسبة من رسم التداول لا من الحجم.

رسم المنشئ على المدخل:

```text
total_input_fee = ceil(amount_in * (trade_fee_rate + creator_fee_rate) / D)
creator_fee     = floor(total_input_fee * creator_fee_rate / (trade_fee_rate + creator_fee_rate))
trade_fee       = total_input_fee - creator_fee
```

رسم المنشئ على المخرج:

```text
trade_fee        = ceil(amount_in * trade_fee_rate / D)
amount_out_curve = curve_output(amount_in - trade_fee)
creator_fee      = ceil(amount_out_curve * creator_fee_rate / D)
amount_out       = amount_out_curve - creator_fee
```

ثم دائمًا:

```text
protocol_fee = floor(trade_fee * protocol_fee_rate / D)
fund_fee     = floor(trade_fee * fund_fee_rate / D)
lp_fee       = trade_fee - protocol_fee - fund_fee
```

حصة البروتوكول من رسم المنشئ تُؤخذ عند `CollectCreatorFee` لا أثناء السواب، فلا تدخل معادلة الاقتباس.

إذا كان على الداخل Token-2022: احسب `trade_fee` على `amount_actually_received` لا على مبلغ المستخدم.

### AMM v4 — نفس المنحنى ومقام مختلف

```text
amount_after_fee = amount_in - ceil(amount_in * swap_fee_numerator / swap_fee_denominator)
amount_out       = amount_after_fee * out_reserve / (in_reserve + amount_after_fee)
```

الافتراض المنشور: `25/10_000` رسم سواب (0.25%)، و `12/100` من هذا الرسم للبروتوكول (0.03% من الحجم) عبر `need_take_pnl`. الباقي 88% يبقى في `k`. لا صندوق. لا Token-2022. اقرأ `AmmInfo.fees` لأن بعض البرك القديمة تختلف. مصطلح دفتر الأوامر OpenBook أُزيل في ترقية 2026-07. الاحتياطيات = رصيد الخزينة ناقص PnL المستحق.

### `cpmm_observation_twap`

ليست سعر التنفيذ. كل فترة `MIN_OBSERVATION_INTERVAL`:

```text
price0_x32 = (vault1 << 32) / vault0
cumulative += price0_x32 * since_last
TWAP = (cumulative(t1) - cumulative(t0)) / (t1 - t0)
```

مبادلات متتالية في نفس السلوت قد تشترك في ملاحظة واحدة.

### راوتر Raydium

الراوتر لا يسعّر. يمرر ناتج القفزة مدخلًا للقفزة التالية ويفحص الناتج النهائي. لا رسم للراوتر نفسه. انزلاق قفزتين 1% ليس 2% بالضبط لأن الحجم الداخل للثانية أصغر. قفزات CLMM قد تحمل `limit_prices`: حد لكل قفزة على `sqrt_price_x64`. التعليمات الحالية (الوسوم 8 و 9) تجعل القائمة اختيارية. القديمة ترفض القائمة الفارغة.

---

## 2. Stable AMM — جدول لا معادلة مغلقة

**الوظيفة:** تسعير أزواج شبه ثابتة بمنحنى خطيّ قطعي يحدده الأدمن، لا `x*y=k`.

```text
target = (x_real * multiplier) / y_real
# بحث ثنائي على DataElement مرتبة: x صاعد، y نازل، price صاعد
p = p1 + (p2-p1) * (target-ratio1) / (ratio2-ratio1)
x = x1 + (x2-x1) * (target-ratio1) / (ratio2-ratio1)
y = y1 + (y2-y1) * (target-ratio1) / (ratio2-ratio1)
```

`SwapBaseIn`: حوّل المدخل إلى فضاء الجدول، اقرأ Y الجديد، `dy = y_old - y_new`، أرجع إلى الوحدات الحقيقية، ثم اطرح الرسم. الرسم المنشور `2/10_000 = 0.02%`. حتى 50_000 نقطة. البحث `O(log n)`.

`UNVERIFIED_INTEGER` لتفاصيل `get_dy_by_dx_base_in` في `raydium-stable`. لا كريت في البوت.

### DAMM v1 StableSwap — مفهومي فقط

```text
A * n^n * sum(x_i) + D = A * n^n * D + D^(n+1) / (n^n * product(x_i))
normalized = raw * token_multiplier
pegged_LST = LST_amount * LST_virtual_price
```

`n = 2`. `A` يعمّق السيولة قرب السعر المستهدف ويجعل الابتعاد أغلى. لا يوجد في الصفحة حلّ نيوتن الصحيح. `virtual_price = D / lp_mint_supply`، وللضرب الثابت `D = sqrt(x*y)`. رسم أدنى غير صفري للصفقات التي كان رسمها سيُقرَّب إلى صفر.

هذه برك إرث. لا تُدخلها في المسار الساخن إلا بمتجه اختبار ضد الـ SDK.

---

## 3. Raydium CLMM

السعر مخزن جذرًا في Q64.64 لأن كمية التوكن خطية في `sqrt(p)` لا في `p`.

### `sqrt_price_x64` و `tick_price`

```text
sqrt_price_x64 = floor(sqrt(p) * 2^64)
p              = (sqrt_price_x64 / 2^64)^2
price(tick)    = 1.0001^tick
sqrt(price)    ≈ 1.0001^(tick/2)
```

`tick` من `-443636` إلى `443636`. المسافة من طبقة الرسم: 1 عند 0.01%، 10 عند 0.05%، 60 عند 0.25%، 120 عند 1%. الموضع يجب أن يحاذي `tick_spacing`. التحويل في الكود بحث بِتّي: `get_sqrt_price_at_tick` / `get_tick_at_sqrt_price`. تحذير الصفحة: معاملة `sqrt(1.0001)` كأنه `1.00005` بالضبط تنحرف حتى نحو 0.6% عند `MAX_TICK`. التنفيذ الصحيح لا يستخدم هذا التقريب العشري.

### `amounts_from_liquidity`

لنطاق `[sqrt_lo, sqrt_hi]` وسيولة `L`. داخل النطاق البركة تشبه ضربًا ثابتًا باحتياطي وهمي `x = L/sqrt_p` و `y = L*sqrt_p`.

| مكان السعر | token0 | token1 |
| --- | --- | --- |
| فوق النطاق | 0 | `L * (sqrt_hi - sqrt_lo)` |
| داخل النطاق | `L * (sqrt_hi - sqrt_p) / (sqrt_p * sqrt_hi)` | `L * (sqrt_p - sqrt_lo)` |
| تحت النطاق | `L * (sqrt_hi - sqrt_lo) / (sqrt_lo * sqrt_hi)` | 0 |

العكس داخل النطاق، والسيولة هي الأصغر حتى لا يتجاوز أي طرف الميزانية:

```text
L0 = amount0 * sqrt_p * sqrt_hi / (sqrt_hi - sqrt_p)
L1 = amount1 / (sqrt_p - sqrt_lo)
L  = min(L0, L1)
```

### `compute_swap_step` — اتجاه 0 إلى 1، السعر ينزل

المدخل الصافي (بعد الرسم) حتى التيك التالي `sqrt_t < sqrt_c`:

```text
Δamount0 = L * (sqrt_c - sqrt_t) / (sqrt_c * sqrt_t)
Δamount1 = L * (sqrt_c - sqrt_t)
```

إذا المتبقي أقل من `Δamount0`:

```text
sqrt_c' = L * sqrt_c / (L + Δinput * sqrt_c)
Δout    = L * (sqrt_c - sqrt_c')
```

إذا المتبقي أكبر: اقفز إلى `sqrt_t`، أخرج `Δamount1`، ثم:

```text
L_new = L + liquidity_net * direction_sign
```

العبور لأعلى يجمع `liquidity_net`، ولأسفل يطرحه. `L` ثابت بين التيكات. ثقب سيولة (`L = 0`) يُتجاوز بلا استهلاك مدخل وبلا رسم. حد المستخدم `sqrt_price_limit` يجب أن يبقى داخل `[MIN_SQRT_PRICE_X64, MAX_SQRT_PRICE_X64]`.

الاتجاه 1 إلى 0 يعكس طرفي الجذر. exact-out يحل للمدخل بدل المخرج، والمدخل لأعلى والمخرج لأسفل.

### رسم الخطوة و `fee_on`

```text
step_fee     = ceil(step_input * trade_fee_rate / 1_000_000)
protocol     = floor(step_fee * protocol_fee_rate / 1_000_000)
fund         = floor(step_fee * fund_fee_rate / 1_000_000)
lp           = step_fee - protocol - fund
fee_growth_global_in += lp * 2^64 / L
```

`CollectFeeOn`: `0` من المدخل دائمًا، `1` الرسم دائمًا بـ token0، `2` دائمًا بـ token1. في الحالتين الأخيرتين قد يُخصم الرسم من المخرج. الوضع ثابت عند إنشاء البركة.

سقف الرسم الديناميكي 10% (`100_000 / 1_000_000`).

### `clmm_dynamic_fee`

```text
fee_total = trade_fee_rate
          + dynamic_fee_control * (vol_acc * tick_spacing)^2
            / (100_000 * 10_000^2)
```

ويُقص عند 10%.

```text
vol_ref = 0                                      إذا Δt > decay_period
        = vol_acc_prev * reduction_factor/10_000 إذا filter < Δt <= decay
        = vol_ref_prev                           إذا Δt <= filter

vol_acc = min(vol_ref + |t_ref - t_now| * 10_000, max_vol_acc)
t_ref   = floor(tick_current / tick_spacing)
```

التربيع يجعل الرسم يتبع مربع مسافة التيك. `filter_period` يمنع الذبذبة القصيرة من نفخ المجمع.

### `fee_growth_inside` وقلب الخارج

عند عبور التيك:

```text
fee_growth_outside = fee_growth_global - fee_growth_outside
```

داخل نطاق الموضع، حسب مكان `tick_current` بالنسبة للحدين (صيغة Uniswap v3 كما كتبتها صفحة CLMM):

```text
fee_growth_inside = fee_growth_global - fee_growth_below - fee_growth_above
tokens_owed += L * (inside_now - inside_last) / 2^64
```

الطرح على `u128` نمطي. حتى 3 مسارات مكافأة:

```text
reward_growth_global += emission_per_second * Δt * 2^64 / L
reward_owed = (inside_now - inside_last) * L / 2^64
```

أوراكل Raydium يخزن `(timestamp, tick_cumulative)` فقط. لا يوجد `seconds_per_liquidity_cumulative` كما في Uniswap.

```text
tick_avg = (c2 - c1) / (t2 - t1)
```

### `match_limit_orders_at_tick`

عند عبور تيك فيه أوامر حد، تُملأ قبل منحنى الـ LP وبسعر التيك، FIFO حسب `order_phase`. الأمر الجديد لا يُملأ قبل انتهاء الدفعة الأقدم. المطابقة لا تحرّك `sqrt_price`. جزء الأمر الحد لا يدفع رسم LP. الرسم الديناميكي يبقى على جزء الـ LP.

```text
filled = total_amount * (1 - tick_now.unfilled_ratio_x64 / order.unfilled_ratio_x64)
         إذا tick_now.order_phase > order.order_phase وإلا 0
output = price_at(tick) * filled
```

التسوية `O(1)` عند `SettleLimitOrder`، لا تحويل لكل سواب. هذه خوارزمية موثّقة كشبه كود. طابقها مع برنامج CLMM قبل الاعتماد على ترتيب الخصم إذا تغيّر الإصدار.

---

## 4. Meteora DLMM — سُلّم بِنات بسعر ثابت

كل بِن سوق صغير بسعر ثابت. الأثر السعري يظهر فقط عند الانتقال إلى بِن آخر. هذا مختلف عن CLMM: داخل البِن المجموع ثابت لا الجداء.

### `bin_price`

```text
P_i = (1 + bin_step / 10_000) ^ i          # Q64.64 عبر get_price_from_id
```

`bin_step` بنقطة أساس. 25 تعني نحو 0.25% بين بِنين متجاورين. `UNVERIFIED_INTEGER`: القوة الصحيحة داخل البرنامج ليست `pow` عشريًا.

### `bin_liquidity` و `swap_bin`

```text
L = P * x + y
```

```text
X→Y exact-in:  out_y = floor(in_x * P)
Y→X exact-in:  out_x = floor(in_y / P)
X المطلوب:     in_x  = ceil(out_y / P)
Y المطلوب:     in_y  = ceil(out_x * P)
```

المخرج لأسفل والمدخل المطلوب لأعلى. السيولة الناقصة ترفض المسار. لا تُعامل مصفوفة البِن الغائبة كسيولة صفر.

### `dlmm_total_fee_rate`

المقام `1_000_000_000`. `MAX_FEE_RATE = 100_000_000` أي 10%. `10_000_000` يعني 1%.

```text
base_fee_rate = base_factor * bin_step * 10 * 10^base_fee_power_factor
variable_fee  = ceil(variable_fee_control * (vol_acc * bin_step)^2 / 100_000_000_000)
total         = min(base + variable, MAX_FEE_RATE)
```

إذا `variable_fee_control = 0` فالمتغير صفر.

```text
vol_acc = min(vol_ref + |index_ref - active_id| * 10_000, max_vol_acc)
```

| الزمن منذ آخر تحديث | `vol_ref` |
| --- | --- |
| أقل من `filter_period` | يبقى |
| بين الفلتر و `decay_period` | `vol_acc * reduction_factor / 10_000` |
| عند أو بعد `decay_period` | 0 |

### `dlmm_fee_amount` — وضع التحصيل يختار الصيغة

الرسم داخل المبلغ:

```text
fee = ceil(amount_with_fee * total_fee_rate / 1_000_000_000)
net = amount_with_fee - fee
```

الرسم يُضاف فوق مبلغ صافٍ:

```text
fee     = ceil(net * total_fee_rate / (1_000_000_000 - total_fee_rate))
gross   = net + fee
```

### تقسيم الرسم — ليس تكلفة إضافية على المتداول

إذا كان ناتج الاقتباس بعد الرسم الكلي، لا تطرح حصة البروتوكول أو المضيف مرة ثانية.

بروتوكول من سيولة صانع السوق: `floor(fee * protocol_share / 10_000)`. القياسي 1000 نقطة = 10% للبروتوكول و 90% للـ LP. بركة الإطلاق 2000 نقطة = 20% / 80%.

مضيف الإحالة: `floor(protocol_fee * 2_000 / 10_000)` أي 20% من رسم البروتوكول. بلا إحالة المضيف صفر.

برك أوامر الحد تقسم الرسم أولًا حسب مصدر السيولة، والتقريب لصالح صانع السوق:

```text
mm_fee  = ceil(trading_fee * mm_amount_in / total_amount_in)
lo_fee  = trading_fee - mm_fee
lo_maker = floor(lo_fee * 5_000 / 10_000)     # 50/50 ثابت
lo_protocol = lo_fee - lo_maker
```

### `liquidity_share` و `composition_fee`

للإيداع لا للسواب، لكن الاقتباس يجب ألا يخلطها مع رسم التداول:

```text
L_in = P * x_in + y_in
share = L_in                                          # بِن فارغ
      = floor(L_in * supply / L_bin)                  # بِن فيه سيولة
out_x = floor(share_removed * bin_x / supply)
```

رسم التركيب على البِن النشط غير الفارغ فقط:

```text
composition = floor(Δamount * fee * (1e9 + fee) / 1e9^2)
```

### `price_impact_guard`

```text
X→Y: حد أدنى للسعر = P_active * (10_000 - max_impact_bps) / 10_000
Y→X: حد أعلى فعّال = P_active * 10_000 / (10_000 - max_impact_bps)
```

### خوارزمية عبور البِن

1. ابدأ من البِن النشط وفي الاتجاه الصحيح.
2. املأ حتى نفاد سيولة المخرج في البِن أو نفاد المدخل.
3. انتقل إلى البِن التالي، ومعه مصفوفة البِن، وامتداد البِتماب إذا عُبر حد الخريطة الأساسية.
4. أعد حساب الرسم المتغير بعد حركة `active_id`.
5. اجمع المخرج الخام. طبّق Token-2022 على الطرفين كدالة منفصلة.
6. حالة ناقصة ترجع `IncompleteState` لا صفر.

نقاط الانكسار للتحجيم: حدود السيولة التراكمية، حدود مصفوفة البِن، سعة احتياطي الفلاش، عتبات المدخل في الرجل التالية. قيّم جهتي كل انقطاع. عيّن خشنًا ثم صفِّ بالأعداد الصحيحة. البحث الثنائي للـ exact-out فقط بعد إثبات الرتابة لهذا الوضع. لا نيوتن واحد عبر البِنات.

---

## 5. DLMM Pro — تيكات مثل CLMM لا بِنات DLMM

منتج مختلف. سعر التيك هندسي بأساس 1.0001، والسيولة مركزة. لا تُمرر حالة DLMM الكلاسيكي إلى هذا الاقتباس.

### `tick_price` و `sqrt_price_q64`

```text
P(i) = 1.0001^i                         # ذرات Y لكل ذرة X
sqrt_price = floor(sqrt(P) * 2^64)
P_ui = P * 10^(decimals_x - decimals_y)
```

التيك الحالي أكبر `i` حيث `P(i) <= P`، مع استثناء موثّق عند عبور هابط. التيكات المستخدمة مضاعفات `s`. التيك 0 هو `2^64` بالضبط. النطاق `-443636..443636`.

فهرس مصفوفة التيك، والقسمة نحو سالب ما لا نهاية:

```text
index = floor(floor(i / s) / 128)
```

مثال الصفحة: تيك `-516` ومسافة `4` تعطي فهرس `-2`.

### كميات السيولة

نفس جدول CLMM على الجذر. الإيداع لأعلى والسحب لأسفل. `L` من ميزانيتين يُقرَّب لأسفل ويأخذ `min(Lx, Ly)`.

### `dlmm_pro_fee`

```text
f = min(f_base + f_dynamic, 990_000_000)     # سقف 99% لا 10%
fee = ceil(a * f / 1e9)
```

جدول الأساس بعد `n` فترات مسقوفة عند `N`:

```text
خطي:       c - r * n
أسي:       c * (1 - r/10_000)^n          # قوة Q64.64 بالتربيع المتكرر ثم قطع
زمني:      n = min(floor((t - t0) / T), N)
قيمة سوق:  n = min(floor((sqrt_P - sqrt_P0) * 10_000 / (sqrt_P0 * step)), N)
```

قبل التفعيل `n = N` (الرسم المستقر). في جدول القيمة السوقية، عند السعر الابتدائي أو تحته `n = 0` ما دام الجدول يعمل.

### ديناميكي DLMM Pro

المسافة تقريبية من الجذور، والقسمة تقطع:

```text
Δtick ≈ 20_000 * sqrt(P_a) / sqrt(P_b) - 20_000     # sqrt_a >= sqrt_b
v_a   = min(Δtick(P, P_ref) * 10_000 + v_r, v_max)
f_dyn = ceil(variable_fee_control * v_a^2 / 1e11)
```

الصفحة تبين أن التقريب قريب عند 1% (99 مقابل 99.51 تيك) ويبالغ عند 50% (4494 مقابل 4054). مرجع التقلب: بلا تغيير تحت الفلتر، `v_a * reduction/10_000` بين الفلتر والاضمحلال، وصفر بعده. يُصفَّر المرجع أيضًا إذا زاد عمره على ساعة.

### تقسيم الخطوة بين LP وأمر الحد

```text
fee_LP = ceil(fee * a_LP / (a_LP + a_LO))
fee_LO = fee - fee_LP
```

ثم بروتوكول من جزء LP بنقطة `p`، ونصف جزء الأمر للميكر. المضيف 20% من أساس محدد في الصفحة عند وجود إحالة، ثم حصة الشريك من الباقي. النمو العالمي:

```text
g_global += (fee_LP - floor(fee_LP * p / 10_000)) * 2^64 / L
fees_slot = L_slot * (g_inside - g_checkpoint) / 2^64
```

ائتمان الرسم يفيض على 64 بت. المكافأة تُثبَّت عند `2^64-1`.

أمر حد مملوء `a` عند سعر `P`: الآسك يستلم `floor(a*P)` من Y، والبِد `floor(a/P)` من X. المتداول يدفع السقف والميكر يأخذ الأرضية والبركة تبقي الفرق.

### TWAP

```text
c_new = c_old + (t - t_last) * tick_before
ī = (c2 - c1) / (t2 - t1)
P_bar = 1.0001^ī
```

لا كريت `dlmm-pro` في البوت. إضافته تتطلب محوّلًا مستقلًا وحسابات متغيرة الطول، لا إعادة استخدام DLMM.

---

## 6. DAMM v2

ضرب ثابت، إما على احتياطي كامل (مركب) أو محصور بين جذرين (مركّز).

### مركّز

```text
sqrt(P_min) <= sqrt(P) <= sqrt(P_max)
ΔA = L * (1/sqrt(P) - 1/sqrt(P_max))
ΔB = L * (sqrt(P) - sqrt(P_min))
```

الإيداع المطلوب لأعلى، والمخرج والسحب لأسفل. احمِ توكن A من تجاوز `u64::MAX`.

### مركب

```text
reserve_A * reserve_B = k
P = reserve_B / reserve_A
A0 = ceil(L / sqrt(P))
B0 = ceil(L * sqrt(P) / 2^128)
L_position = L - (100 << 64)          # سيولة ميتة تبقى في البركة
```

### الرسوم

المقام `1e9`. السقف حقل البركة لا ثابت عام في هذه الصفحة.

```text
total = min(base_numerator + dynamic_numerator, pool_fee_cap)
fee_included = ceil(amount * numerator / 1e9)
included     = ceil(excluded * 1e9 / (1e9 - numerator))
protocol     = floor(fee * protocol_fee_percent / 100)     # الافتراض 20
lp           = fee - protocol
compounding  = floor(lp * compounding_fee_bps / 10_000)    # 0 يبقي كل LP قابلًا للمطالبة
referral     = floor(protocol * referral_percent / 100)    # الافتراض 20 من البروتوكول
```

الديناميكي بنفس شكل DLMM، والصفحة تشترط `bin_step = 1` و `variable_fee_control` و `max_volatility_accumulator` بسقف `0xffffff`.

المكافأة لكل سيولة: `(elapsed * rate) / total_liquidity`. المعدل مقاس بـ `2^64` والنمو `U256` مقاس بـ `2^128` ويلتف. المعلّق فوق `u64::MAX` يُثبَّت.

في الكود: `swap_concentrated`, `swap_compounding`, `fee_on_amount`, `fee_in_period`, `split_lp_and_protocol`. لا تسعّر من `x*y=k` وحدها إذا كانت الحدود أو الرسم الديناميكي أو Token-2022 فعالة.

---

## 7. DBC — منحنى إطلاق متعدد القطع

كل قطعة نطاق سيولة مركزة.

```text
base_in_segment  = L * (1/sqrt(P_lower) - 1/sqrt(P_upper))
quote_in_segment = L * (sqrt(P_upper) - sqrt(P_lower))
migration_quote_threshold = sum_i L_i * (sqrt(P_i) - sqrt(P_{i-1}))
ready عندما quote_reserve >= threshold
```

رسوم المقام `1e9` والسقف `990_000_000` (99%).

```text
total = base + dynamic          # الديناميكي صفر إذا أُوقف
dynamic = ceil((vol_acc * bin_step)^2 * variable_fee_control / 100_000_000_000)
```

الأساس إما جدول (ثابت أو خطي أو أسي) أو محدد معدل يزيد مع حجم الشراء في نافذة الإطلاق.

تقسيم الصفحة: 20% بروتوكول من رسم التداول، ثم 20% من البروتوكول للإحالة، ثم الباقي بين الشريك والمنشئ حسب النسبة.

عند التخرج:

```text
migration_quote_amount = ceil(threshold * (100 - migration_fee_pct) / 100)
migration_fee = threshold - migration_quote_amount
surplus = quote_reserve - threshold
partner_and_creator_surplus = floor(surplus * 80%)
protocol_surplus = surplus - ذلك
```

رسم سيولة بروتوكول ثابت 0.2% عند الهجرة منفصل عن رسم الشريك. رسم إنشاء البركة بين 0.001 و 100 SOL، و 10% منه للبروتوكول.

Token-2022: منحنى الدخول هو ما تبقى بعد رسم مينت الدخول، وما يستلمه المستخدم هو مخرج المنحنى بعد رسم مينت الخروج. في exact-out يُنفخ المخرج ثم المدخل. جانب الهجرة يُودَع بالمبلغ بعد الرسم، والجانب الآخر يُقاس بنفس النسبة: الأساس لأعلى والاقتباس لأسفل.

لا كريت DBC. التخرج لا يعني أن بركة DAMM الوجهة جاهزة للتداول.

---

## 8. LaunchLab

ثلاثة أشكال. التخرج عندما `quote_vault >= quote_reserve_target`.

### نوع 0 — ضرب ثابت باحتياطي وهمي

```text
(V_q + real_quote_after_fee) * (V_b + real_base_remaining - base_out) = V_q * V_b
base_out = (V_b + real_base_remaining) * quote_in_after_fee
           / (V_q + real_quote_in_after_fee)
price(s) = (V_q + real_quote_in(s)) / (V_b + real_base_remaining(s))
```

سعر الهامش عند التخرج هو سعر افتتاح CPMM.

### نوع 1 — سعر ثابت

```text
price = virtual_quote / virtual_base
```

### نوع 2 — سعر خطي، ميل Q128.128

```text
a_x128 = (virtual_quote << 64) | virtual_base
quote(x) = ceil(a_x128 * x^2 / 2^129)
base(q)  = floor(sqrt(q * 2^129 / a_x128))

BuyExactIn   Δbase  = base(real_quote + Δquote) - real_base
BuyExactOut  Δquote = quote(real_base + Δbase) - real_quote
SellExactIn  Δquote = real_quote - quote(real_base - Δbase)
SellExactOut Δbase  = real_base - base(real_quote - Δquote)    # يجب > 0
spot_q64     = a_x128 * real_base / 2^64
```

قراءة `virtual_base` وحده كميل Q64 قديم تعطي سعرًا أصغر بنحو `2^64`. الذيل المسطح آخر `≈ S/(2F)` وحدة أساس لا يضيف اقتباسًا. شراء جزئي داخل الذيل يُرفض. شراء كل المتبقي يُحصَّل عليه وحدة اقتباس واحدة.

```text
gross_fee = ceil(quote_in_gross * buy_numerator / buy_denominator)
```

ثم يُقسم على `lp_share` و `protocol_share` و `creator_share`. حصة LP تبقى في الخزينة.

التسليم لـ CPMM:

```text
cpmm_quote = quote_vault - protocol_fees - creator_fees
cpmm_base  = base_vault
```

للنوع 0 السعر متصل. للمنحنى التربيعي متوسط التكامل أعلى من سعر الهامش، فقفزة التسليم متوقعة.

---

## 9. فلاش Kamino

**الوظيفة:** قرض يُرد في نفس المعاملة. الفهرس الذي يُمرر للرد هو موضع تعليمة الاقتراض في قائمة التعليمات النهائية.

أهلية الاحتياطي كما في التدقيق: المالك برنامج KLend المُثبَّت، فك الاحتياطي ناجح، الحالة Active، `flash_loan_fee_sf != u64::MAX`، ليس في طوارئ، السيولة المتاحة تغطي الأصل، والأصل موجب.

الحساب في الكود U68F60 بنصف بعيد عن الصفر، وأرضية وحدة خام واحدة إذا كان الرسم غير صفر. `fee >= principal` يُرفض `BorrowTooSmall`. الرسم صفر أو المبلغ صفر يأخذ فرع الصفر الصريح. لا نسبة عامة مكتوبة في صفحات Kamino التي قُرئت. لا تستبدل هذا بعائم.

```text
repay = principal + flash_fee(reserve_config, principal)
```

ترتيب المُجمِّع الحالي:

1. تحويل بقشيش اختياري.
2. `FlashBorrowReserveLiquidity`.
3. السوابات بالترتيب، وناتج كل قفزة هو مدخل التالية.
4. `FlashRepayReserveLiquidity` بفهرس الاقتراض الفعلي.

إذا وُجد البقشيش قبل الاقتراض فالفهرس 1، وإلا 0. لا تثبّت الفهرس خارج المُجمِّع.

### بداية دافئة لبِن واحد فقط

CPMM باحتياطي `Xa, Ya` ورسم `fa`، ثم بِن DLMM واحد بسعر `Pb` ورسم `fb`، ورسم فلاش `ffl`:

```text
dx    = Xa * Δ * (1-fa) / (Ya + Δ*(1-fa))
Yout  = dx * Pb * (1-fb)
Profit(Δ) = Yout - Δ*(1+ffl) - C

Δ_unc   = (sqrt(Xa*Ya*Pb*(1-fa)*(1-fb)/(1+ffl)) - Ya) / (1-fa)
Δ_drain = Bin_in * Ya / ((1-fa) * (Xa - Bin_in))
Δ_hint  = min(Δ_unc, Δ_drain)
```

`ENGINEERING` وبداية فقط. لا تصلح لعدة بِنات ولا لـ CLMM ولا لمسار متعدد. الحجم النهائي من محرك الاقتباس الصحيح. في الكود: `optimal_single_bin_borrow`.

---

## 10. خوارزميات القرار

### `marginal_rate` ثم `bellman_best_cycle`

كل اتجاه بركة ضلع من مينت إلى مينت. عند تغير حساب أبطل المسارات التابعة فقط.

```text
w(edge) = -ln(marginal_rate)
```

دورة مجموع أوزانها سالب تعني أن السعر الهامشي النظري يربح. بلمان-فورد لا يرى العمق ولا الرسوم غير الخطية ولا Token-2022 ولا الفلاش ولا تكلفة المعاملة. لا إرسال من هذه الإشارة.

ابدأ بدورتين. أضف ثلاثة أرجل بعد قياس الحسابات ووحدات الحساب والتأخير. في الكود: `bellman_best_cycle`.

### `compose_quotes`

```text
x_next = Q_i(x, snapshot)          # نفس السلوت، نفس الأعداد الصحيحة، نفس التقريب
```

### `optimize_amount`

```text
Pi(x) = value(cycle_quote(x) - x - flash_fee(x))
      - network_cost(x) - tip(x) - risk_buffer(x)
```

قيود: سيولة كل رجل، سقف القرض، الكسور العشرية، حجم المعاملة، ميزانية الحساب، حد أدنى للربح.

الخوارزمية: حدود من انكسارات البِن أو التيك، تقييم جهتي الانقطاع، مسح خشن، ثم بحث صحيح. كل مرشح يمر على اقتباس البروتوكول لا على مشتقة ناعمة. في الكود: `optimize_loan_amount` و `optimize_analytical_route` و `dlmm_boundary_candidates` / `clmm_boundary_candidates`.

### `decision_score`

```text
Score(x) = quoted_profit(x)
         - λ_state * state_risk
         - λ_latency * latency_risk
         - λ_fill * fill_risk
```

العقوبات تقدير داخلي لا رسوم بروتوكول. حدود الخسارة والتعرض مفاتيح صلبة منفصلة عن الدرجة. في الكود: `RiskGate`, `check_price_impact_bps`, `KillSwitch`.

### `expected_value`

```text
EV = net_profit_raw * p_num / p_den
```

في الكود: `expected_value`. الاحتمال عامل هبوط، لا يُضاف إلى دفتر الرسوم.

---

## 11. Jito — خوارزمية مزاد لا معادلة سعر

من `low-latency-transaction-send.md`:

- الحزمة حتى 5 معاملات، تُنفَّذ بالترتيب وذرّيًا.
- مزاد كل 50 مللي ثانية.
- الحزم التي تتقاطع أقفالها `(w,w)` أو `(r,w)` أو `(w,r)` في مزاد واحد. القراءة-القراءة المتبادلة في مزادات منفصلة.
- الترتيب داخل المزاد بكفاءة البقشيش مقابل وحدات الحساب المطلوبة.
- المحرك يرسل أعلى تركيبة تدفع حتى سقف وحدات حساب.

البقشيش تحويل مستقل إلى حساب البقشيش. لا يُدمج في رسوم الأولوية. في الكود: `TipTransfer`, `clamp_tip_to_floor`, `JitoBundleDispatcher`.

Shredstream: الصفحة الملتقطة تقول إن الإيقاف في 5 سبتمبر 2026. تاريخ هذه الكتابة 16 ديسمبر 2026، أي بعد ذلك الموعد. لا تبنِ مسار بيانات جديد عليه. سياسة المستودع أصلًا WebSocket لا gRPC.

---

## 12. عقد الاقتباس الموحّد

كل محوّل يرجع، والحقول المجهولة تبقى `unknown`:

- المينت الداخل والخارج، ونمط ExactIn أو ExactOut، والمبلغ المطلوب.
- المدخل المستهلك، والمخرج قبل رسم التوكن وبعده.
- رسم البركة وعملته، وهل هو على المدخل، ودقة المقام.
- حصص البروتوكول والإحالة والمنشئ كتقسيم لا كطرح ثانٍ.
- رسوم Token-2022 للطرفين وحسابات الـ hook.
- الأثر السعري وسعر النهاية وحد الانزلاق.
- الحسابات وعلامات الكتابة ومرشحي LUT.
- سلوت السياق ونسخة الحساب وإصدار الـ SDK.

---

## ما لم يُستخرج كدالة تسعير

- 291 صفحة Raydium أغلبها نقاط API وإرشادات استخدام. المعادلات في صفحات `products/*/math` و `fees` و `algorithms` و LaunchLab.
- 14 صفحة Jito: المزاد والتيب وShredstream. لا منحنى تبادل.
- 97 صفحة Solana-DeFi-Knowledge: المعادلات في ملفات `*formulas*` والتركيب في `03-ARBITRAGE-HFT`. الباقي حسابات وتعليمات وتدقيق.
- 285 صفحة Anza: الدالة المالية ذات الصلة هي رسوم الأولوية و `lamports_per_signature`. لم تُقرأ كل صفحة وقت تشغيل.
- `.firecrawl` (2045) نسخ خام للمواقع، لا مصدر معادلات جديد بعد الصفحات الملتقطة أعلاه.
- لم يُغيَّر كود `SOLANA-HFT` عند كتابة هذا الكتالوج. إعادة كتابة هذه الدوال داخل الكرات الموجودة تكرر تنفيذًا مُختبَرًا. أي فجوة (DBC، LaunchLab، AMM v4، Stable، DLMM Pro) محوّل جديد مع اختبار فرق ضد الـ SDK، لا نسخ هذه الصفحة إلى `f64`.

---

## مطابقة الكتالوج على `C:\Users\azoozz\Projects\SOLANA-HFT`

أُضيف هذا القسم في 2026-12-16 بعد إعادة نص الكتالوج. المطابقة على كرات `crates/` الحية، لا على `.worktree-pr97-measurement` ولا على نسخ `main-knowledge`. لم يُعدَّل كود البوت.

الحكم لكل دالة: **مطبّق** على مسار exact-in، **مطبّق عبر المكتبة المثبتة**، **مرفوض عمدًا**، **خارج مسار المراجحة**، أو **غير موجود**.

### 0. المشترك

| دالة الكتالوج | الحكم | الدليل |
| --- | --- | --- |
| `mul_div_floor` / `mul_div_ceil` | مطبّق | `crates/arb-math/src/lib.rs` السطران 70 و 80. CPMM يستخدم `ceil_div` / `floor_div` في `cpmm.rs`. CLMM يستخدم `mul_div_ceil_u128` داخل `compute_swap_step` |
| `token2022_transfer_fee` | مطبّق على أطراف السواب | `arb-raydium/src/lib.rs` `transfer_fee`. CPMM يخصم الداخل قبل المنحنى والخارج بعد `gross_out` في `quote_exact_in`. DAMM v2 عبر `transfer_fee_excluded`. DLMM داخل `commons::quote_exact_in` عند المراجعة `1532e540` |
| نفس الرسم على مينت سيولة Kamino | مرفوض إذا كانت النقاط غير صفر | `arb-kamino-klend/src/lib.rs` `validate_liquidity_mint_extensions` |
| `priority_fee_lamports` | مطبّق | `arb-executor/src/priority_fee.rs` `priority_fee_total_lamports`: `div_ceil(1_000_000)` |
| `nearest_rank_percentile` | مطبّق | نفس الملف، رتبة `ceil(p * n / 10_000)` بحد أدنى 1 |
| ضبط الهبوط 80% ثم ±10% | غير موجود | لا دالة بهذا المنطق في `crates/` |
| `signature_fee` | مطبّق كإعداد | `arb-tx/src/lib.rs` `estimate_signature_fee` يضرب عدد الموقعين في السعر المُمرَّر. الافتراض في `arb-config/src/lib.rs` هو `lamports_per_signature: 5_000` والسقف `10_000` |
| `net_profit` | مطبّق بالقاعدة الصحيحة | `arb-strategy/src/lib.rs` `evaluate_loop`: `gross = leg_b.amount_out - total_repayment` ثم يطرح تكلفة اللامبورت فقط. التعليق في الدالة يقول إن رسوم البركة داخل `amount_out` أصلًا |

### 1. الضرب الثابت

| دالة الكتالوج | الحكم | الدليل |
| --- | --- | --- |
| CPMM exact-in وتقسيم المنشئ والبروتوكول والصندوق | مطبّق | `cpmm_swap_base_input` في `arb-raydium/src/cpmm.rs` يطابق صيغ المدخل والمخرج لرسم المنشئ |
| `curve_balance` | مطبّق | `load_quote_state` يسعّر من الرصيد بعد خصم protocol و fund و creator |
| Token-2022 على CPMM | مطبّق | `quote_exact_in` يحسب `actual_amount_in` ثم رسم الخروج على `gross_out` |
| CPMM exact-out | غير موجود | لا `quote_exact_out` ولا `swap_base_output` في `crates/` |
| TWAP الملاحظة | الحساب مطلوب للمعاملة، والسعر غير مستخدم | `observation_key` يُفحص مالكه ويُمرر في التعليمات. لا قراءة لـ `cumulative_*` |
| AMM v4 | غير موجود | لا محوّل |
| راوتر برنامج Raydium و `limit_prices` | غير موجود | سلسلة القفزات في `evaluate_loop` و `bellman_best_cycle` تستدعي محولات البرك مباشرة |

### 2. Stable و DAMM v1

غير موجودين في `crates/`. لا بحث جدول ولا ثابت StableSwap.

### 3. CLMM

| دالة الكتالوج | الحكم | الدليل |
| --- | --- | --- |
| `get_sqrt_price_at_tick` / خطوة السواب / `liquidity_net` | مطبّق لمسار exact-in | `clmm_math/tick_math.rs`, `swap_step.rs` `compute_swap_step`, `swap.rs` `clmm_swap_exact_base_input` |
| `fee_on` 0 و 1 و 2 | مطبّق | `ClmmPoolState::is_fee_on_input`. الرسم من المخرج في فرع `compute_swap_step` عندما `is_fee_on_input == false` |
| الرسم الديناميكي التربيعي داخل المشي | مطبّق | `ClmmDynamicFeeInfo::fee_rate` و `update_accumulator`. `swap.rs` يعيد الحساب عند حدود `tick_spacing` |
| النموذج التحليلي مع رسم ديناميكي أو Token-2022 نشط | مرفوض، والاقتباس الصحيح يستمر | `analytic_curve_profile` يرجع `None` |
| أوامر الحد | مرفوضة | `swap.rs` يرجع `tick with limit orders crossed`. الاختبار `golden_limit_order_tick_is_rejected_on_the_same_snapshot` |
| exact-out | غير موجود | تعليق `swap_step.rs` يحدد فرع exact-input فقط |
| `fee_growth_inside` والمكافآت وأوراكل التيك | خارج مسار المراجحة | لا دالة تسوية لمستحقات الـ LP في مسار الاقتباس |

### 4. DLMM

المعادلات ليست معاد اشتقاقها في `arb-meteora-dlmm`. المحول يستدعي `commons::quote_exact_in` من `dlmm-sdk` مراجعة `1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1`.

قراءة تلك الدالة في checkout الكارجو:

- تخصم رسم Token-2022 من المدخل قبل المشي: `calculate_transfer_fee_excluded_amount`.
- تمشي البِن النشط، وتحدّث مجمّع التقلب، وتستدعي `swap_exact_in_quote_at_bin`.
- مصفوفة غائبة ترجع `Active bin array not found` أو `Pool out of liquidity`، والمحول يرفضها أو يوسّع عدد المصفوفات. لا يحوّلها إلى سيولة صفر.
- الناتج المُرجَع `amount_out` بعد خصم رسم الخروج.
- أوامر الحد داخل DLMM تمر عبر `get_max_amount_out_with_limit_orders` في المكتبة. هذا مختلف عن رفض أوامر حد CLMM.

المحول يخزن `quote.amount_out` كما رجع من المكتبة، ويسجل رسم التحويل في الدفتر. `evaluate_loop` لا يطرحه مرة ثانية.

حارس الأثر في الكتالوج (`P * (10_000 - bps) / 10_000`) غير موجود في `quote.rs` لهذه المراجعة. الأثر في البوت هو `|exec - spot| / spot` بالنقاط في `MeteoraDlmmAdapter::quote_exact_in`، ثم `check_price_impact_bps` يرفض إذا تجاوز الحد. رسم التركيب وحصص الإيداع خارج مسار السواب.

### 5 و 7 و 8. DLMM Pro و DBC و LaunchLab

غير موجودة كمحولات. نسخ معرفة داخل المستودع (`Solana-DeFi-Knowledge` و `main-knowledge`) ليست مسار تنفيذ.

### 6. DAMM v2

| دالة الكتالوج | الحكم | الدليل |
| --- | --- | --- |
| `swap_concentrated` / `swap_compounding` | مطبّق لـ exact-in | `arb-damm-v2/src/swap_math.rs` |
| رسم داخل المبلغ أو فوق المخرج | مطبّق | `quote_exact_in` يفرع على `fees_on_input` ثم `fee_on_amount` |
| أساس زمني خطي وأسي، وأساس قيمة سوقية خطي وأسي، ورسم ديناميكي | مطبّق في الاقتباس | `fees.rs` `total_trading_fee_numerator` و `variable_fee` بالسقف `+ 99_999_999_999 / 100_000_000_000` |
| RateLimiter | مرفوض | `BASE_FEE_MODE_RATE_LIMITER` يرجع خطأ ولا يسعّر |
| النموذج التحليلي | أضيق من الاقتباس | `analytic_curve_profile` يرجع `None` إذا كان الديناميكي مهيأ أو الوضع ليس زمنيًا خطيًا أو أسيًا، أو إذا وُجد Token-2022 |
| سيولة ميتة `100 << 64` ومكافآت الـ LP | خارج التسعير | معادلة تهيئة وإيداع، لا سواب |

### 9. Kamino والبداية الدافئة

`calculate_origination_fee` في `arb-kamino-klend/src/lib.rs`: `Fraction::from_bits(flash_loan_fee_sf)`، ضرب، حد أدنى `Fraction::ONE`، `round()` نصف بعيد عن الصفر، ورفض `BorrowTooSmall` إذا الرسم لا يقل عن الأصل. الصفر يبقى صفرًا. `flash_fee_fraction_for` يعيد `(sf, 2^60)` كنصيحة حجم فقط.

`optimal_single_bin_borrow` في `arb-strategy/src/single_bin.rs` يبني نفس الجذر `sqrt(Xa*Ya*α*rate*β*γ)` ثم `min` مع سقف تفريغ البِن. الدالة بداية. الحجم المُرسَل يمر على `quote_exact_in`.

### 10. القرار

| دالة الكتالوج | الحكم | الدليل |
| --- | --- | --- |
| `x_next = Q_i(x)` | مطبّق | `evaluate_loop` يمرر `leg_a.amount_out` إلى الرجل الثانية. `bellman_best_cycle` يمرر ناتج كل ضلع |
| `optimize_loan_amount` وحدود البِن/التيك | مطبّق | `optimizer.rs` و `bamos.rs` `dlmm_boundary_candidates` / `clmm_boundary_candidates` |
| `w = -ln(marginal_rate)` ثم بلمان-فورد | غير موجود بهذا الشكل | `bellman_best_cycle` برمجة ديناميكية على اقتباس exact-in لمبلغ ثابت. المرشح الهامشي دالة أخرى: `marginal_spread_filter` |
| `required_final_leg_output` | مطبّق | `tx_limits.rs`: السداد + (الإجمالي − الصافي) + الحد الأدنى للربح |
| `Score` بعقوبات λ | جزئي | `RiskGate` و `KillSwitch` و `check_price_impact_bps` بوابات صلبة. لا توجد في الكود المقروء دالة تجمع `λ_state` و `λ_latency` و `λ_fill` في درجة واحدة |
| `expected_value` | مطبّق | `arb-strategy/src/evaluation.rs` |

### 11. Jito

البقشيش تحويل منفصل: `TipTransfer` في `arb-tx`، و `clamp_tip_to_floor` في `arb-executor/src/tip_floor.rs`، و `dynamic_tip_lamports` في `evaluation.rs`. `JitoBundleDispatcher` يرسل الحزمة. مزاد الـ 50 مللي ثانية وكفاءة البقشيش مقابل وحدات الحساب يعملان داخل Block Engine، لا داخل هذا المستودع. Shredstream غير موصول، ومسار البيانات في البوت WebSocket.

### 12. عقد الاقتباس

`ProtocolQuote` في `arb-protocol-interface/src/lib.rs` يحمل المخرج، والرسم، ورسم البروتوكول، ورسم المنشئ، ورسوم Token-2022، والأثر، والحسابات، والسلوت. الواجهة الوحيدة هي `quote_exact_in`. لا فرع ExactOut. حقول الأثر قد تبقى `None`، و `check_price_impact_bps` يرفض الرجل المجهولة بدل اعتبارها صفرًا.

### الخلاصة

الكتالوج أوسع من البوت. المسار الحي يطبّق exact-in لأربع برك (CPMM، CLMM، DLMM عبر المكتبة المثبتة، DAMM v2) مع قرض Kamino ودفتر لا يطرح رسم البركة مرتين. داخل هذا المسار ثلاثة رفضات متعمدة: أوامر حد CLMM، و RateLimiter في DAMM v2، ومينت سيولة Kamino برسم تحويل غير صفري. exact-out غير موجود لأي بروتوكول. AMM v4 و Stable و DAMM v1 و LaunchLab و DBC و DLMM Pro غير موصولين. بحث `-ln` وضبط الأولوية الذاتي 80% مكتوبان في الكتالوج وغير موجودين في الكود.
