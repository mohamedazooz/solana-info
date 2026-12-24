# جرد knowledge-main للدوال والقيم والمعادلات — أربيتراج ذري شامل

**التاريخ:** 2026-12-20  
**النوع:** أثر بحث Phase-1. ليس كود تنفيذ.  
**المصدر الأساسي المحدد:** `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge`  
**مساحة العمل المطلوبة:** `C:\Users\azoozz\Projects\solana-info` (لا تحتوي مجلدًا باسم `main-knowledge`)

هذا الملف يحفظ الجرد الكامل لأن التقرير لا يتسع لجداول 7014 ملفًا. التقرير النهائي يعيد الخلاصة المنظمة دون حذف البنود الجوهرية.

---

## 0. تحديد الموقع

| مرشح | المسار | داخل solana-info؟ | الحكم |
| --- | --- | --- | --- |
| `main-knowledge` | `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge` | لا | **المطابقة الاسمية الأقوى**. أربعة أركان: `.firecrawl`, `Anza-Docs`, `knowledge`, `Solana-DeFi-Knowledge` |
| نسخة احتياطية | `C:\Users\azoozz\Projects\_backups\SOLANA-HFT-20261218-phase0\root\untracked\main-knowledge` | لا | نسخة قديمة غير مفحوصة محتوى |
| `knowledge/` على `main` | `C:\Users\azoozz\Projects\solana-info\knowledge` | نعم | مرآة Raydium+Jito مطابقة بالتجزئة لـ `main-knowledge/knowledge` |
| `Solana-DeFi-Knowledge/` | داخل solana-info | نعم | بعد تصحيح 2026-12-20: الملفات المتداخلة متطابقة بعد تطبيع الأسطر؛ يبقى ملف فريد في كل نسخة |
| `Anza-Docs/` | داخل solana-info | نعم | 2173 ملفًا؛ صفحات `pages/` الـ 128 متطابقة بالتجزئة |
| `.firecrawl/` | داخل solana-info (gitignore) | نعم | 4342 ملفًا، نفس العدد |
| مسار API | `knowledge/raydium/api-reference/api-v3-endpoints/main/` | نعم | مجلد فرعي اسمه `main` داخل knowledge، ليس knowledge-main |
| كتالوج HFT | `solana-info/Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/HFT-FUNCTION-CATALOG.md` | نعم | موجود في solana-info فقط، غير موجود في main-knowledge |

دليل التسمية: `SOLANA-HFT/docs/audit/MAIN_KNOWLEDGE_GAP_REPORT.md` يعرّف `main-knowledge/` صراحة بأركانه الأربعة.

---

## 1. عدّ الملفات

الجذر: `C:\Users\azoozz\Projects\SOLANA-HFT\main-knowledge`  
الإجمالي: **7014** ملفًا. القائمة الكاملة: `docs/research/MAIN-KNOWLEDGE-FILE-LIST.txt`

| الركن | الملفات | أبرز الأنواع |
| --- | ---: | --- |
| `.firecrawl` | 4342 | 2045 `.md`, 1269 `.mdx`, 708 `.svg`, 67 `.json` |
| `Anza-Docs` | 2200 | 1229 `.rs`, 285 `.md`, 208 `.toml` |
| `knowledge` | 318 | 305 `.md`, 11 `.yaml`, 2 `.json` |
| `Solana-DeFi-Knowledge` | 154 | 98 `.md`, 16 `.ts`, 13 `.rs`, 13 `.json` |

حسب الامتداد الكلي: 2733 `.md`, 1270 `.mdx`, 1242 `.rs`, 731 `.svg`, 217 `.toml`, 156 `.sh`, 94 `.json`, 52 `.ts`.

`knowledge/raydium`: 303 ملفًا. `knowledge/jito`: 15 ملفًا. `Anza-Docs/pages`: 128 ملف Markdown.

---

## 2. حدود الفحص (صدق)

- **عُدّت كل الملفات** (7014).
- **قُرئت سطرًا بسطر صفحات الرياضيات/الرسوم/الخوارزميات/العقود** المذكورة في الجداول أدناه.
- **لم تُقرأ سطرًا بسطر:** 1229 ملف Rust داخل `Anza-Docs/agave` (عميل المدقق)، 4342 ملف `.firecrawl` (نسخ خام)، معظم صفحات API (~مئات)، تعليمات/حسابات DEX غير صفحات math/fees، IDL JSON الكامل.
- صفحات Meteora الملتقطة تحتوي كتل JSON ضخمة في آخر الملف؛ استُخرج المتن والصيغ، ولم تُعامل كتل Mintlify كمعادلات.
- لم يُشغَّل أي اختبار أو محاكاة أو معاملة.

---

## 3. جرد الدوال والمعادلات والخوارزميات

الأعمدة: الاسم | النوع | الملف:الأسطر | الغرض | المدخلات | المخرجات | الاعتماد | لازم للأربيتراج الذري؟ | المرحلة

### 3.1 مشترك / تقريب صحيح / Token-2022

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | اعتماد | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| اتجاه تقريب القسمة في CPMM | calculation note | `knowledge/raydium/products/cpmm/math.md:251-254` | الصفحة توثّق اتجاه التقريب فقط ولا تسمّي الدوال | قسمة صحيحة | floor/ceil حسب المسار | لا فيضان وسيط | نعم | quoting, accounting |
| `mul_div_floor` / `mul_div_ceil` | engineering/code identifiers | `solana-info/Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/HFT-FUNCTION-CATALOG.md` فقط | الاسمان غير موجودين في `main-knowledge` | `a,b,d` | حاصل floor/ceil | كتالوج فريد في solana-info | نعم كمرجع هندسي | quoting, accounting |
| `FEE_RATE_DENOMINATOR=1_000_000` | value | `cpmm/math.md:47`, `cpmm/fees.md:33,65` | مقام رسوم CPMM/CLMM | — | u64 | بروتوكول Raydium | نعم | quoting |
| `token2022_transfer_fee` | equation | `knowledge/raydium/products/algorithms/token-2022-transfer-fees.md:53-70,90-101` | رسم التحويل | `amount`, `transfer_fee_basis_points`, `maximum_fee`, `epoch` | `fee`, `vault_received`, `user_receives` | Clock.epoch، إعداد أحدث/أقدم | نعم | quoting, validation |
| اختيار رسم الإيبوك | algorithm | نفس الملف:77-80 | newer إذا `older.epoch <= clock.epoch` وإلا older | إعدادا الرسم، الإيبوك | `TransferFee` الحالي | Token-2022 | نعم | quoting |
| عكس الرسم مع سقف | algorithm | نفس الملف ~108-120 | exact-out مع transfer fee | `amount_out_exact`, إعداد الرسم | `amount_in` | تكرار بعد اصطدام `maximum_fee` | نعم إن وُجد exact-out | quoting, sizing |
| `get_transfer_fees` | function | `Solana-DeFi-Knowledge/04-REFERENCES/meteora-dbc-transfer-fee.rs:19-32` | اختيار رسم الداخل/الخارج حسب الاتجاه | إعدادا المينت، الإيبوك، `TradeDirection` | `(Option<TransferFee>, Option<TransferFee>)` | Token-2022 | نعم لـ DBC | quoting |

### 3.2 Raydium CPMM

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ثابت `x·y=k` | equation | `cpmm/math.md:16-24` | حفظ حاصل الضرب بعد الرسوم | أرصدة المنحنى `x,y` | قيد `k'≥k` | نعم | quoting, validation |
| `curve_balance` | calculation | `cpmm/math.md:235-243`, `cpmm/fees.md:146-157` | استبعاد الرسوم المتراكمة | رصيد الخزينة الخام، `protocol/fund/creator_fees` | رصيد المنحنى | نعم | quoting |
| `take_fees_on_input` | function | `cpmm/fees.md:76-94` | رسم تداول+منشئ على الداخل | `amount_in`, المعدلات | `trade_fee, creator_fee, amount_in_after_fees` | نعم | quoting |
| `take_creator_fee_on_output` | function | `cpmm/fees.md:96-103` | رسم المنشئ على الخارج | `amount_out_swapped`, `creator_rate` | `(out_after, creator_fee)` | نعم | quoting |
| `split_trade_fee` | function | `cpmm/fees.md:105-115` | تقسيم protocol/fund | `trade_fee`, المعدلات | `protocol_fee, fund_fee` | نعم للدفتر | accounting |
| `is_creator_fee_on_input` | function | `cpmm/fees.md:125-133` | جهة رسم المنشئ | `creator_fee_on`, الاتجاه | bool | نعم | quoting |
| SwapBaseInput | equation | `cpmm/math.md:83-100` | exact-in | `amount_in`, `x,y`, الرسوم | `amount_out` | نعم | quoting |
| SwapBaseOutput | equation | `cpmm/math.md:130-148` | exact-out | `amount_out`, `x,y` | `gross_needed` | نعم إن دُعم | quoting, sizing |
| فحص الانزلاق | calculation | `cpmm/math.md:120-128,160-163` | حد أدنى/أقصى | `amount_out` أو `gross_needed` | قبول/رفض | نعم | validation |
| Observation/TWAP | algorithm | `cpmm/math.md:207-226` | سعر تراكمي | الخزائن، الوقت، الحلقة | `cumulative_*_x32` | لا للتسعير الفوري؛ نعم إن استُخدم أوراكل | discovery اختياري |
| `creator_fee_share` عند التحصيل | equation | `cpmm/fees.md:210-214` | تقسيم رسم المنشئ عند Collect | `creator_fee`, `share_rate` | `shared_amount, creator_amount` | لا لمسار السواب | accounting لاحق |
| قيم AmmConfig[0] الافتراضية | value | `cpmm/fees.md:42-50` | مرجع فقط؛ قابلة للتغيير | — | معدلات | يجب قراءتها حية لا تثبيتها | quoting |

برنامج CPMM: `CPMMoo8L3F4NbTegBCKVNunggL7H1ZpdTHKxQB5qKP1C` — `knowledge/raydium/reference/program-addresses.md:33`.

### 3.3 Raydium CLMM

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `sqrt_price_x64` | equation | `clmm/math.md:20-27`؛ `algorithms/clmm-math.md:20-34` | تمثيل السعر | `p` | Q64.64 | نعم | quoting |
| `get_sqrt_price_at_tick` | function | `clmm/math.md:30-35` | تحويل التيك | `tick` | `sqrt_price_x64` | نعم | quoting |
| مبالغ السيولة حسب النطاق | equation | `clmm/math.md:38-47` | amount0/amount1 | `L, sqrt_a, sqrt_b, sqrt_c` | كميات التوكن | لا للسواب؛ نعم لإدارة LP | خارج المسار |
| `compute_swap_step` المفاهيمي | algorithm | `clmm/math.md:62-98` | خطوة داخل تيك أو عبور | `sqrt_c, L, remaining, next tick` | `sqrt_c'`, in/out | نعم | quoting |
| رسوم الخطوة | equation | `clmm/math.md:102-110` | رسم + تقسيم | `step_input`, المعدلات | `step_fee`, حصص | نعم | quoting, accounting |
| `fee_growth_global` | equation | `clmm/math.md:114-116` | تراكم رسوم LP | `lp_portion, L` | نمو Q64.64 | لا لمسار الأربيتراج | خارج |
| `fee_growth_inside` | equation | `clmm/math.md:147-160` | رسوم المركز | التيكات والتيك الحالي | نمو داخل النطاق | لا | خارج |
| مكافآت CLMM | equation | `clmm/math.md:177-189` | انبعاثات | `emission, Δt, L` | `reward_owed` | لا | خارج |
| `match_limit_orders_at_tick` | algorithm | `clmm/math.md:243-285` | مطابقة أوامر الحد FIFO | حالة التيك، المتبقي | استهلاك المدخل | نعم إن وُجدت أوامر؛ وإلا رفض موثّق في كتالوج HFT | quoting |
| تسوية أمر الحد | equation | `clmm/math.md:289-294` | filled/output | لقطات الطور والنسبة | مبالغ | لا لمسار السواب | خارج |
| الرسم الديناميكي التربيعي | equation | `clmm/math.md:309-325`؛ `clmm/fees.md:105-111` | علاوة تقلب | `dynamic_fee_control, vol_acc, tick_spacing` | `fee_rate` مسقوف 10% | نعم | quoting |
| تحديث `vol_ref` / `vol_acc` | algorithm | `clmm/math.md:327-350`؛ `clmm/fees.md:86-102` | اضمحلال وتراكم | الوقت، التيك، المعاملات | حالة التقلب | نعم | quoting |
| `CollectFeeOn` 0/1/2 | value | `clmm/fees.md:54-66` | جهة الرسم | `fee_on`, الاتجاه | رسم على الداخل أو الخارج | نعم | quoting |
| `is_fee_on_input` | function | `clmm/fees.md:66-67` | فرع الرسم | `zero_for_one` | bool | نعم | quoting |
| حدود التيك | value | `algorithms/clmm-math.md:44` | `MIN_TICK,MAX_TICK=±443636` | — | نطاق | نعم | validation |
| سقف الرسم | value | `clmm/fees.md:110-113` | `MAX_FEE_RATE_NUMERATOR=100_000` | — | 10% | نعم | quoting |
| `DYNAMIC_FEE_CONTROL_DENOMINATOR=100_000` | value | `clmm/math.md:320` | مقام التحكم | — | — | نعم | quoting |
| `VOLATILITY_ACCUMULATOR_SCALE=10_000` | value | `clmm/math.md:321` | مقياس التراكم | — | — | نعم | quoting |

برنامج CLMM: `CAMMCzo5YL8w4VFF8KVHrK22GGUsp5VTaW7grrKgrWqK` — `program-addresses.md:34`.  
حد عبور التيك المذكور: 8 tick arrays — `priority-fee-tuning.md:68`.

### 3.4 Raydium AMM v4 و Stable و Routing و LaunchLab

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| احتياطيات AMM v4 | calculation | `amm-v4/math.md:17-30` | طرح PnL | أرصدة الخزائن، `need_take_pnl_*` | `coin_reserve, pc_reserve` | فقط إن دخل الكون | quoting |
| `calc_total_without_take_pnl_no_orderbook` | function | `amm-v4/math.md:30` | احتياطي بعد إزالة OpenBook | حالة المجمع | إجمالي بلا PnL | نفس الشرط | quoting |
| SwapBaseIn AMM v4 | equation | `amm-v4/math.md:70-77` | exact-in | `amount_in`, الاحتياطيات، `swap_fee_*` | `amount_out` | نفس الشرط | quoting |
| SwapBaseOut AMM v4 | equation | `amm-v4/math.md:82-88` | exact-out | `amount_out` | `amount_in_gross` | نفس الشرط | quoting |
| رسوم AMM v4 | value | `amm-v4/math.md:38-52` | 25/10000 و pnl 12/100 | `AmmInfo.fees` | نسب | قراءة حية | quoting |
| شبكة أوامر تاريخية | algorithm | `amm-v4/math.md:91-116` | OpenBook grid — **أُزيل 2026-07** | عمق/موجة | أوامر | لا | تاريخي |
| Stable binary search | algorithm | `stable/math.md:18-43` | إيجاد قوس الجدول | نسب الاحتياطي، الجدول | `[min_idx,max_idx]` | فقط إن دخل الكون | quoting |
| Stable interpolation | equation | `stable/math.md:47-64` | سعر/احتياطي بين نقطتين | نقاط الجدول | `p,x,y` | نفس الشرط | quoting |
| Stable SwapBaseIn | algorithm | `stable/math.md:84-97` | تسعير من الجدول | `amount_in`, المضاعف | `dy_output` | نفس الشرط | quoting |
| `ModelDataInfo` حتى 50000 عنصر | value | `stable/math.md:29` | حجم الجدول | — | — | نفس الشرط | discovery |
| Router: لا رياضيات | algorithm | `routing/math.md:16-33` | CPI وتمرير الناتج | مسار، حسابات | ناتج نهائي | اختياري؛ البوت قد يستدعي المجمعات مباشرة | routing, tx |
| انزلاق متعدد القفزات | calculation | `routing/math.md:34-56` | تركيب الانزلاق | انزلاق كل قفزة | انزلاق فعّال | نعم | sizing, risk |
| `limit_prices` | value/algorithm | `routing/math.md:58-98` | حدود سعر CLMM | `sqrt_price_x64` لكل قفزة | رفض إن خرج | إن استُخدم الراوتر | validation |
| LaunchLab CP افتراضي | equation | `launchlab/bonding-curve.md:36-55` | منحنى باحتياطيات افتراضية | `V_q,V_b`, الاحتياطي الحقيقي | `base_out` | فقط لمسارات الإطلاق | quoting |
| LaunchLab سعر ثابت | equation | نفس الملف:58-66 | سعر ثابت | `virtual_quote/virtual_base` | سعر | نفس الشرط | quoting |
| LaunchLab خطي Q128 | equation | نفس الملف:68-116 | تكلفة تربيعية | `a_x128`, `x` | `quote(x), base(q)` | نفس الشرط | quoting |
| عتبة التخرج | equation | نفس الملف:141-155 | `quote_reserve_target` | معاملات المنحنى والرسوم | عتبة | اكتشاف التخرج فقط | discovery |
| ثابت المنتج المفاهيمي | equation | `algorithms/constant-product.md:16-66` | اشتراك CPMM/AMM v4 | احتياطيات، رسم | ناتج | نعم كمرجع | quoting |
| أثر السعر | equation | `algorithms/slippage-and-price-impact.md:28-36` | impact | سعر قبل/بعد | نسبة | نعم | risk |
| الانزلاق المحقق | equation | نفس الملف:38-46 | quoted vs actual | ناتجان | نسبة | نعم بعد التنفيذ | accounting, risk |

برامج: AMM v4 `675kPX9MHTjS2zt1qfr1NYHuzeLXfQM9H24wFSUt1Mp8`؛ Stable `5quBtoiQqxF9Jv6KYKctB59NT3gtJD2Y65kdnB1Uev3h`؛ LaunchLab `LanMV9sAd7wArD4vJFi2qDdfnVhFxYSUg6eADduJ3uj`؛ Router `routeUGWgWzqBWFcrCfv8tritsqukccJPu3q5GPP3xS` — `program-addresses.md:32-40`.

### 3.5 Meteora DLMM

المصدر: `Solana-DeFi-Knowledge/02-METEORA/dlmm-formulas.md`

| الاسم | النوع | الأسطر | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `P_i=(1+bin_step/10000)^i` | equation | 34-43 | سعر البِن Q64.64 | `bin_id, bin_step` | `P` | نعم | quoting |
| `get_price_from_id` | function | 42 | تنفيذ السعر | نفسهما | Q64.64 | نعم | quoting |
| `L=P·x+y` | equation | 45-56 | سيولة البِن | `P,x,y` | `L` | نعم | quoting |
| exact-in X→Y / Y→X | equation | 59-65 | ناتج داخل البِن | المدخل، `P` | ناتج floor | نعم | quoting |
| exact-out العكسي | equation | 63-65 | المدخل المطلوب | الناتج، `P` | مدخل ceil | نعم إن دُعم | quoting |
| `total_fee_rate` | equation | 67-70 | سقف 10% | base+variable | معدل 1e9 | نعم | quoting |
| base fee | equation | 72-81 | `base_factor×bin_step×10×10^power` | معاملات الرسوم | معدل | نعم | quoting |
| variable fee | equation | 84-96 | تقلب تربيعي | control, accumulator, bin_step | معدل | نعم | quoting |
| تحديث volatility | algorithm | 97-111 | اضمحلال زمني | الفترات، المرجع | accumulator | نعم | quoting |
| fee included/excluded | equation | 113-135 | مبلغ الرسم | المبلغ، المعدل، Collect Fee Mode | fee / net / gross | نعم | quoting |
| protocol/LP split | equation | 150-167 | حصة البروتوكول bps | trading fee, protocol share | protocol/LP | دفتر | accounting |
| host fee | equation | 169-179 | 20% من رسم البروتوكول | protocol fee, referral | host | دفتر | accounting |
| تقسيم MM/limit-order | equation | 192-200+ | حسب مصدر السيولة | كميات MM والكلي | حصص | نعم إن وُجدت أوامر | quoting |
| حصص الإيداع/السحب | equation | 261-302 | LP | سيولة البِن | shares/amounts | لا | خارج |
| composition fee | equation | 304-324 | رسم تغيير التركيب | Δamount, total fee rate | رسم | لا للسواب | خارج |
| مكافآت التعدين | equation | 326-340 | انبعاث | الممول، المدة، سيولة البِن | reward/token | لا | خارج |
| Price Impact Guard | equation | 342-354 | حد أثر السعر | `P_active`, max bps | سعر أدنى/أقصى | نعم كحارس | risk, validation |
| `FEE_DENOMINATOR=1e9` | value | 30 | مقام الرسم | — | — | نعم | quoting |
| `MAX_FEE_RATE=1e8` | value | 31 | 10% | — | — | نعم | quoting |
| `HOST_FEE_BPS=2000` | value | 171 | 20% | — | — | دفتر | accounting |
| protocol share max 2500 | value | 32 | 25% | — | — | دفتر | accounting |

### 3.6 Meteora DAMM v2

المصدر: `02-METEORA/damm-v2-formulas.md:121-171`

| الاسم | النوع | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- |
| `x×y=k` | equation | ثابت المنتج | الاحتياطيات | قيد | نعم | quoting |
| `√P=√(B/A)` | equation | سعر جذري | الكميات | sqrt price | نعم | quoting |
| concentrated ΔA/ΔB | equation | سيولة مركزة | `L, √P, √Pmin, √Pmax` | كميات | نعم للسواب المركز | quoting |
| compounding `A0,B0` | equation | تهيئة المدى الكامل | `L, √P` | احتياطيات | تهيئة لا سواب | خارج |
| dead liquidity `100<<64` | value | سيولة ميتة | — | — | لا للتسعير | خارج |
| Total Fee Numerator | equation | base+dynamic مع سقف | المعدلات، السقف | numerator / 1e9 | نعم | quoting |
| included/excluded fee | equation | تقريب لأعلى | المبلغ، numerator | رسم / مبلغ شامل | نعم | quoting |
| protocol/referral/compounding split | equation | دفتر الرسوم | النسب المئوية وbps | حصص | دفتر | accounting |
| Dynamic Fee Numerator | equation | تقلب | accumulator, bin_step=1, control | numerator | نعم | quoting |
| قيود الديناميكي | value | `bin_step` يجب 1؛ control وmax_va ≤ `0xffffff` | — | — | نعم | validation |
| مكافآت التعدين | equation | reward per liquidity | الوقت، المعدل، السيولة | مكافأة المركز | لا | خارج |
| `swap` / `swap2` | function | تعليمات البرنامج | `SwapParameters(2)` | نتيجة السلسلة | نعم `swap2` | tx construction |
| دوال الإدارة الأخرى في `meteora-damm-v2-lib.rs:72-370` | function | تهيئة/سيولة/مكافآت | سياقات Anchor | Result | لا لمسار السواب | خارج |

### 3.7 Meteora DBC و DAMM v1 و Dynamic Vault

DBC `dbc-formulas.md:19-126`: قطاعات منحنى `x×y=k`، كمية الأساس/العرض عبر القطاع، عتبة الهجرة، سعر الهجرة، رسم كلي مسقوف 99%، جدولة/محدد معدل، رسم ديناميكي، تقسيم 20%/20%، رسوم الهجرة، فائض، متبقي، Token-2022.  
دوال المصدر: `quote_exact_in` (`meteora-dbc-quote-exact-in.rs:16-28`)، `quote_exact_out` (`...exact-out.rs:16-28`).  
لازم فقط إذا دخلت مجمعات DBC الكون. الهجرة ليست إثبات أن مجمع DAMM الوجهة قابل للتداول (`PROTOCOL-QUOTE-MATH.md:56`).

DAMM v1 `damm-v1-formulas.md:21-117`: ثابت المنتج، ناتج السواب المبسط، StableSwap مع `A`, تطبيع العشريات، تعديل فك ربط LST، حصة LP، السعر الافتراضي، رسوم التداول مع حد أدنى، APY، مزارع.  
`dynamic_amm_quote::compute_quote` مستدعى في `test_quote.rs:369`.  
`swap` في `MeteoraAg-damm-v1-sdk-programs-dynamic-amm-src-lib.rs:90`.  
برنامج: `Eo7WjKq67rjJQSZxS6z3YkapzY3eMj6Xy8X5EQVn5UaB`.  
لازم فقط إن دخل الكون. IDL قانوني مستقل غير ملتقط (`SOURCE-VERSION-MANIFEST.md:45,80`).

Dynamic Vault: حسابات/تعليمات/مكتبة موثقة في `02-METEORA/dynamic-vault-*.md`. ليست منحنى تبادل مباشر؛ DAMM v1 يمر الأرصدة عبر الخزائن. خارج مسار الأربيتراج الحالي ما لم يُسعَّر DAMM v1.

### 3.8 Meteora DLMM Pro

المصدر: `02-METEORA/dlmm-pro-formulas.md`

| الاسم | النوع | الأسطر | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- |
| `P(i)=1.0001^i` و `sqrt_price` | equation | 21-26 | نعم إن دخل الكون | quoting |
| سيولة النطاق ومبالغ التوكن | equation | 44-55 | نعم | quoting |
| `L=min(Lx,Ly)` | equation | 54-55, 68-71 | لا للسواب | خارج |
| by-weight multiplier / bisection | algorithm | 73-75 | لا | خارج |
| رسم تداول مسقوف 99% | equation | 77-81 | نعم | quoting |
| جداول الرسم الخطي/الأسي زمني/قيمة سوقية | equation | 83-105 | نعم | quoting |
| رسم ديناميكي `Δtick` تقريبي | equation | 107-128 | نعم | quoting |
| تقسيم LP/LO/host/partner | equation | 130-154 | دفتر | accounting |
| نمو الرسوم لكل مركز | equation | 156-161 | لا | خارج |
| تمويل المكافآت | equation | 163-166 | لا | خارج |
| عوائد أوامر الحد | equation | 168-177 | نعم إن وُجدت أوامر | quoting |
| حصة صانع السوق | equation | 179+ | دفتر | accounting |
| Vesting | equation | 184 | لا | خارج |
| فهرس مصفوفة التيك والصورة النقطية | calculation | 189 | نعم | discovery, quoting |
| TWAT | equation | 194 | لا للتسعير الفوري | discovery اختياري |
| `quote_exact_in` Rust | function | `commons-src-quote.rs:322-348` | نعم | quoting |
| `validate_pool_can_swap` | function | نفس الملف:190-209 | نعم | validation |
| `swap_with_tick` | function | 213 | نعم | quoting |
| `is_next_tick_id` | function | 175-185 | نعم | quoting |
| `apply_swap_result` | function | 84 | نعم | quoting |
| `get_protocol_fee_sharing_result` | function | 115 و TS `quote-index.ts:248` | دفتر | accounting |
| `quoteExactIn` TS | function | `quote-index.ts:321` | نعم | quoting |
| `remaining_accounts_from_hooks` | function | `remaining_accounts.rs:22` و TS:25 | نعم مع Token-2022 hooks | tx construction |
| `reserveTransferLegs` / `getExtraAccountMetasForTransferHook` / `resolveInstructionHooks` | function | `transfer_hook.ts:25,70,113` | نعم مع hooks | tx construction |

برنامج: `dPro1D5wiqnGMH8vMDG23jh35btTHoWdyqXjqkqxe8n`؛ السجل: `regUFehW9oycnaV2auYyfqyYjKG1W1uLNT7rtUeemQr` — `SOURCE-VERSION-MANIFEST.md:20-21`.

### 3.9 Kamino flash loan

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `flash_loan` | function | `klend-interface/.../flash.rs:24-75` | بناء زوج الاقتراض/السداد | user, reserve, حسابات السيولة، المبلغ، فهرس الاقتراض، referrer اختياري | `(borrow_ix, repay_ix)` | نعم | tx construction |
| `flashBorrowReserveLiquidity` | function | codegen TS:43؛ برنامج lib.rs:442 | تعليمة اقتراض | `liquidityAmount: u64` + 12 حسابًا | Instruction | نعم | tx construction |
| `flashRepayReserveLiquidity` | function | codegen TS:45؛ برنامج:429 | تعليمة سداد | المبلغ + `borrowInstructionIndex: u8` | Instruction | نعم | tx construction |
| `flash_repay_checks` | function | `Solana-DeFi-Knowledge/04-REFERENCES/Kamino-Finance-klend-programs-klend-src-lending_market-flash_ixs.rs:18+` | تحقق السلسلة | السياق، الفهرس، المبلغ | قبول/رفض | نعم | validation |
| `flash_borrow_checks` / internal / matching_repay | function | نفس الملف:76,86,145 | منع CPI، تطابق، repay لاحق | التعليمات | قبول/رفض | نعم | validation |
| رسم الفلاش | calculation | `flash-loans.md:189`؛ التدقيق `SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md:73-81` | `flashLoanFeeSf` U68F60 | إعداد الاحتياطي، الأصل | رسم؛ `u64::MAX` = معطّل | نعم | sizing, accounting |
| اختيار احتياطي SDK | function | `swap_flash_borrow_selection.ts:78-162` | سيولة/نوع الاقتراض | احتياطيات، انزلاق، عشرية | مرشح | اختياري للرافعة؛ مسار الأربيتراج يحتاج أهلية الاحتياطي | discovery, sizing |
| دوال الرافعة | function | `flashBorrowType.ts:49+` | Multiply/leverage | مراكز | نوع الاقتراض | لا لمسار الفلاش البسيط | خارج |
| برنامج KLend | value | `KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD` | معرف | — | — | نعم | tx |
| Discriminators | value | عقد SDK:23,43 | `[135,231,...]` و `[185,117,...]` | — | 8 بايت | نعم | tx, validation |

قيود البرنامج الموثقة (`KAMINO-FLASH-LOAN-INSTRUCTION-CONTRACT.md:53-67`): لا CPI، فهرس صحيح، نفس البرنامج، نفس المبلغ، نفس الاحتياطي، تطابق الحسابات، اقتراض واحد وسداد واحد، الفهرس `u8`.

مثال التوثيق يذكر 0.001% لـ USDC على سوق SOL/BTC — **مثال سوق لا ثابت عالمي**.

### 3.10 دفتر الربح والتوجيه والتحجيم

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| قيد الذرية | algorithm | `ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md:4-16` | اقتراض→سواب→سداد في معاملة واحدة | التعليمات | نجاح كلي أو تراجع | نعم | execution |
| دفتر الرسوم | equation | نفس الملف:18-46 | ربح صافٍ | كل الرسوم والتكاليف مرة واحدة | `net_profit` | نعم | accounting |
| بوابات الربح | algorithm | نفس الملف:47-53 | حد أدنى بعد التكاليف | `net_profit_raw, min_profit_raw` | قبول/رفض | نعم | risk |
| عقد الاقتباس المعياري | contract | نفس الملف:54-67؛ `PROTOCOL-QUOTE-MATH.md:64-75` | مخرجات المحوّل | حالة المجمع | Quote موحّد | نعم | quoting |
| تحجيم المسار | algorithm | ATOMIC:69-78؛ RUST-HFT:32-36 | بحث صحيح محدود | لقطة، سيولة، حدود | الحجم الأمثل | نعم | sizing |
| بحث الرسم البياني | algorithm | `RUST-HFT-WORKSPACE-AND-ALGORITHMS.md:17-23` | دورات مرشحة | حواف المجمعات | دورات | نعم | discovery, routing |
| `w=-ln(marginal_rate)` | equation | نفس الملف:21-23 | غربلة Bellman-Ford | السعر الحدي | دورة سالبة نظرية | غربلة فقط لا تنفيذ | discovery |
| تركيب الاقتباس | equation | نفس الملف:25-30 | `x_next=Q_i(x,snapshot)` | المبلغ، اللقطة | مبلغ تالٍ | نعم | quoting |
| هدف التحسين | equation | نفس الملف:34 | `Pi(x)` | اقتباس الدورة، الرسوم، التكاليف | ربح | نعم | sizing |
| درجة القرار | equation | نفس الملف:38-42 | عقوبات مخاطر | الربح والمخاطر | Score | نعم | risk |
| رسوم الأولوية | equation | نفس الملف:46-47 | `ceil(CU_limit * micro_lamports / 1e6)` | الحد والسعر | lamports | نعم لـ legacy/v0 | execution, accounting |
| سداد الفلاش | equation | نفس الملف:49-50 | أصل+رسم | إعداد حي، الأصل | مبلغ السداد | نعم | accounting, execution |
| دلتا الأرصدة | equation | نفس الملف:54-56 | `post-pre` لكل مينت | أرصدة | Δ | نعم | accounting |
| نموذج البِن الواحد المغلق | equation | التدقيق:117-137 | warm start فقط | احتياطيات CPMM، سعر البِن، الرسوم | `Δ_final` | استرشادي لا تنفيذي | sizing |
| `required_final_leg_output` | function | التدقيق:96-103 | أرضية الساق الأخيرة | السداد، التكاليف، الحد الأدنى | حد أدنى للناتج | نعم | validation, risk |

### 3.11 الشبكة وJito وميزانية الحوسبة

| الاسم | النوع | الدليل | الغرض | مدخلات | مخرجات | لازم؟ | المرحلة |
| --- | --- | --- | --- | --- | --- | --- | --- |
| رسوم التوقيع | calculation | `Anza-Docs/pages/implemented-proposals/transaction-fees.md:16` | حسب عدد التوقيعات | عدد التوقيعات، سعر التوقيع | lamports | نعم | accounting |
| رسوم الأولوية legacy/v0 | equation | نفس الملف:16؛ `priority-fee-tuning.md:30-32` | CU × السعر | الحد، micro-lamports | lamports | نعم إن لم يُستخدم v1 | execution |
| حد 1232 بايت | value | `transactions-and-fees.md:61` | سقف legacy/v0 | حجم المعاملة | رفض | نعم لتلك الصيغ | tx, validation |
| صلاحية blockhash ~150 slot | value | نفس الملف:26,212 | حداثة | blockhash | رفض إن قديم | نعم | execution |
| ALT | algorithm | نفس الملف:75-82 | ضغط الحسابات | جداول منشورة | معاملة v0 أصغر | نعم لـ v0 | tx |
| معايير CU تقريبية | value | `priority-fee-tuning.md:40-67` | ميزانية تقريبية ±15% | نوع التعليمة | CU | قياس فعلي ألزم | simulation |
| حشو CU ~25% | calculation | نفس الملف:89 | هامش | الاستهلاك المتوقع | الحد | نعم | tx |
| `sendBundle` | function/API | `jito/.../low-latency-transaction-send.md:188-212` | حتى 5 معاملات ذرية | معاملات base64، ترميز | `bundle_id` | نعم إن استُخدمت الحزم | execution |
| حد أدنى للبقشيش 1000 lamport | value | `knowledge/jito/README.md:124` | أرضية الحزمة | — | — | نعم | execution |
| تقسيم 70/30 | business rule | `low-latency-transaction-send.md:629-638` | أولوية/بقشيش لـ sendTransaction | إجمالي الرسوم | جزءان | توصية لا ثابت بروتوكول | execution |
| `sendBundle`: البقشيش فقط يهم | business rule | نفس الملف:648-650 | مزاد الحزمة | tip | ترتيب | نعم | execution |
| `tip_floor` / `tip_stream` | API | نفس الملف:654-679 | أرضية حية | — | نسب مئوية | نعم | execution, risk |
| حد المعدل 1 req/s | value | نفس الملف:688-692 | لكل IP/منطقة | — | 429 | نعم | execution |
| `jitodontfront` | algorithm | نفس الملف:553-610؛ README:129 | تخفيف الساندويتش | حساب للقراءة يبدأ بالبادئة | حماية جزئية | موصى | execution, risk |
| لا ALT لحسابات البقشيش | constraint | نفس الملف:625 | قيد Jito | حساب التيب | — | نعم | tx |
| FullSend tip حسب TPS | value | `bam/fullsend.md:57-65` | 5 TPS→1e6 lamports إلخ | حد TPS | tip إلزامي | فقط إن استُخدم FullSend | execution |
| `MAX_COMPUTE_UNIT_LIMIT=1_400_000` | value | `agave/program-runtime/src/execution_budget.rs:26` | سقف CU | — | — | نعم | validation |
| `DEFAULT_INSTRUCTION_COMPUTE_UNIT_LIMIT=200_000` | value | نفس الملف:31 | افتراضي legacy/v0 | — | — | نعم | tx |
| `MAX_HEAP_FRAME_BYTES=256KiB` | value | نفس الملف:35 | كومة | — | — | نعم | validation |
| `MAX_LOADED_ACCOUNTS_DATA_SIZE_BYTES=64MiB` | value | نفس الملف:40-41 | بيانات الحسابات المحمّلة | — | — | نعم | validation |
| `MAX_INSTRUCTION_STACK_DEPTH=5` / SIMD-0268=`9` | value | نفس الملف:8-10 | عمق CPI | — | — | نعم | validation |
| `DEFAULT_INVOCATION_COST=946` | value | نفس الملف:21 | تكلفة استدعاء | — | CU | نعم للقياس | simulation |

**فجوة زمنية مهمة:** صفحات Raydium الملتقطة 2026-12-15 ما زالت تقول 1232 بايت وComputeBudget instructions. البحث الخارجي في 2026-12-20 يثبت تفعيل Transaction v1 (SIMD-0385) في 2026-09-15: حجم 4096، بلا ALT، حدود الموارد في config، والقيمة غير المعيّنة = 0. مصدر agave داخل main-knowledge يحتوي إشارات v1 (`rpc/src/rpc.rs:3852-3853` حد base64 لـ 4096). صفحات `Anza-Docs/pages` الـ 128 لا تتضمن صفحة SIMD-0385 مخصصة ضمن القائمة المفهرسة.

---

## 4. خريطة مدخلات/مخرجات إنشاء الأربيتراج الذري الشامل

### اكتشاف discovery
- **مدخلات:** قائمة البرامج/المجمعات، اشتراكات الحسابات، mint pair universe، حالة المجمع (احتياطي/تيك/بِن/bitmap)، أهلية احتياطي Kamino (`status`, `flash_loan_fee_sf`, السيولة المتاحة، emergency).
- **مخرجات:** رسم موجّه، دورات 2..N، تبعيات الحسابات، مرشحون بعد غربلة السعر الحدي.
- **ناقص في المعرفة كتنفيذ:** لا يوجد محرك اكتشاف داخل main-knowledge؛ الموجود وصف هندسي.

### تسعير quoting
- **مدخلات لكل ساق:** لقطة متسقة بالـ slot، اتجاه السواب، المبلغ، إعداد الرسوم الحي، حالة الرسم الديناميكي والساعة، بيانات المينت وToken-2022، مصفوفات التيك/البِن والامتداد، وضع تحصيل الرسم، وجود referral.
- **مخرجات:** `amount_out`/`amount_in` بوحدة خام، تفصيل الرسوم، أثر السعر، الحسابات المطلوبة، slot، إصدار المصدر. المجهول = unknown لا صفر.

### تحجيم sizing
- **مدخلات:** دالة الاقتباس المركّبة، حدود السيولة، حد اقتراض الفلاش، نقاط انقطاع البِن/التيك/جدول الرسوم، التكاليف الخارجية.
- **مخرجات:** حجم صحيح يعظّم الربح الصافي بعد كل التكاليف.
- الصيغة المغلقة للبِن الواحد استرشادية فقط.

### توجيه routing
- **مدخلات:** الدورات المرشحة، قيود الحسابات والحجم وCU، توافق البرامج.
- **مخرجات:** مسار مرتب. راوتر Raydium لا يعيد التسعير.

### محاكاة simulation
- **مدخلات:** الرسالة النهائية كاملة، الحسابات، حدود الموارد، blockhash.
- **مخرجات:** نجاح/فشل، السجلات، CU المستهلك، تغيّر الأرصدة، loaded accounts size.

### بناء المعاملة tx construction
- **مدخلات:** ترتيب: إعداد موارد → إعداد حسابات/ATA/WSOL → FlashBorrow → السوابات → FlashRepay → tip داخل نفس المعاملة. فهرس الاقتراض بعد التثبيت. Token program الصحيح. remaining accounts للـ hooks. صيغة المعاملة (legacy/v0/v1).
- **مخرجات:** رسالة موقّعة ضمن حدود الحجم والحسابات.

### تحقق validation
- تطابق مبالغ/حسابات الفلاش، عدم CPI، أرضية الساق الأخيرة، اتساق الـ slot، حدود الانزلاق/الأثر، رفض الحالة الناقصة، حدود الحجم/CU/الحسابات.

### تنفيذ execution
- محاكاة ثم إرسال. Jito: tip، حد المعدل، حالة الحزمة. لا إرسال بلا موافقة في هذا المشروع البحثي.

### مخاطر risk
- حالة قديمة، انجراف الرسوم الديناميكية، Token-2022، أوامر الحد، حدود الخسارة، مفتاح إيقاف، عقوبات الكمون. الدرجة لا تستبدل الحدود الصلبة.

### محاسبة accounting
- دفتر لكل رسم على حدة، تحويل تكاليف اللامبورت بسعر نفس اللقطة، عدم طرح رسم مضمّن مرتين، مطابقة Δ الأرصدة بعد الهبوط.

---

## 5. القيم المثبتة وتصنيفها

| القيمة | التصنيف | الدليل | ملاحظة |
| --- | --- | --- | --- |
| معرفات برامج Raydium/Kamino/Meteora/WSOL | protocol constant | `program-addresses.md`, `SOURCE-VERSION-MANIFEST.md` | تحقق حي قبل التوقيع |
| مقامات الرسوم 1e6 / 1e4 / 1e9 / 10000 bps | protocol constant | صفحات math/fees | تختلف حسب البرنامج |
| `MAX_FEE_RATE` 10% أو 99% | protocol constant | DLMM vs DLMM Pro/DBC | لا تخلط |
| رسوم AMM v4 25/10000 | protocol default | `amm-v4/math.md:48-51` | اقرأ `AmmInfo.fees` |
| AmmConfig الافتراضي 2500/120000/40000 | business rule قابلة للتغيير إداريًا | `cpmm/fees.md:42-50` | لا تثبّت في مسار حي |
| مثال فلاش 0.001% | test/example | `flash-loans.md:189` | ليس ثابتًا لكل احتياطي |
| حد Jito 1000 lamport و 1 req/s و 5 tx | protocol/provider constant | صفحات Jito | |
| تقسيم 70/30 | business recommendation | Jito sendTransaction | |
| RPC mainnet/devnet في أمثلة Kamino | env-specific | `flash-loans.md:144-145` | |
| `https://api.devnet.solana.com` في smoke | env-specific مع افتراضي | `devnet-dlmmpro-smoke.mjs:7` | |
| مسار keypair في مثال Kamino | env-specific | `flash-loans.md:140` | |
| `pki-goog-roots.pem` | legitimate CA bundle داخل agave | `Anza-Docs/agave/storage-bigtable/src/pki-goog-roots.pem` | ليس سر مستخدم؛ لم يُطبع المحتوى |
| مفاتيح API | لم يُعثر على سر حي في الملفات المقروءة | صفحات FullSend تذكر `api_key` كمعامل | لا تُطبع |
| معايير CU في جداول Raydium | engineering estimates | `priority-fee-tuning.md` | صفحة CPI الحية تقول إن تقديرات أقدم كانت أعلى 5–7× |
| حد 1232 بايت في وثائق Raydium الملتقطة | protocol constant قديم نسبيًا | `transactions-and-fees.md:61` | v1 = 4096 بعد 2026-09-15 |

---

## 6. الفجوات والتعارضات

حالة ما بعد التصحيح في 2026-12-20. الخطة: `docs/research/MAIN-KNOWLEDGE-CORRECTION-PLAN.md`.

1. **main-knowledge غير موجود داخل solana-info.** الشجرة الاسمية تبقى `SOLANA-HFT/main-knowledge`. وُثّق الوضع المزدوج في README.
2. **فروقات Solana-DeFi-Knowledge الـ 53** عولجت. إعادة المقارنة بعد التصحيح: الملفات الـ 53 متطابقة بالتجزئة (`same=53 diff=0`). المقارنة المطبّعة للشجرة كاملة: `same=154 diff=0` مع ملف فريد في كل نسخة. التجزئة الخام ما زالت تختلف في بعض الملفات بسبب CRLF مقابل LF؛ المحتوى بعد التطبيع واحد.
3. **الملفات الفريدة محفوظة:** `HFT-FUNCTION-CATALOG.md` في solana-info فقط؛ `CODE-COMPARISON-2026-12-15.md` في main-knowledge فقط.
4. **حد 1232 مقابل v1 4096:** بعد متابعة قلب الملفات، متن الصفحات المنسّقة يذكر الحدين حسب إصدار المعاملة. فهرس التشغيل: `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md` و`Anza-Docs/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md`.
5. **أولوية v1 = إجمالي lamports.** متن دفتر الرسوم وصفحة الرسوم يميّزان legacy/v0 عن v1.
6. **v1 يمنع ALT.** مكتوب في متن صفحات الحجم.
7. **CU:** جدول `priority-fee-tuning.md` موسوم في المتن كتقديرات. القياس الحي المذكور بتاريخ 2026-09-09: CPMM swap حوالي 23k. لم تُخترع أرقام جديدة.
8. **AMM v4 fund:** متن `routing/math.md` يقول الآن 88% LP / 12% protocol وبلا fund share.
9. **Stable:** متن الراوتر و`program-addresses.md` يقولان lookup table.
10. **رسم فلاش Kamino:** المثال 0.001% ليس ثابتًا عالميًا. الرسم من `flashLoanFeeSf`. `flash_ixs.rs` لا يحسب الرسم ويمنع CPI. المسار الفعلي للملف الملتقط موثّق.
11. **DBC `main`:** سُجّل أن الفرع متحرك. لا يوجد pin في المانيفست. لم يُخترع commit.
12. **DAMM v1 IDL:** الادعاء السابق بأن الـ IDL غير ملتقط لم يعد صحيحًا. الملف `04-REFERENCES/MeteoraAg-damm-v1-sdk-ts-client-src-amm-idl.json` موجود في النسختين. غياب IDL على الـ PDA يبقى حقيقة منفصلة.
13. **لا محوّلات موثقة كمنفذة داخل المعرفة** لعدة برامج. المعرفة ليست محركًا. هذا خارج نطاق التصحيح.
14. **CLMM/CPMM exact-out** موثقان رياضيًا؛ التنفيذ خارج هذا الجرد.
15. **أوامر حد CLMM** ما زالت قيد اقتباس يحتاج محاكاة أو رفض.
16. **Mintlify JSON:** حُذف الذيل من صفحات `Solana-DeFi-Knowledge` بعد التحقق أن المتن والصيغ باقية. صفحة `01-KAMINO/borrow-user-obligation.md` كانت التقاط 404؛ الحجم السابق كان من JSON.
17. **لا عقد موحّد نهائي** يربط كل البرامج مع v1 وJito. خارج نطاق التصحيح.
18. **Orca/Whirlpool وغيرها** غير موجودة كأركان في main-knowledge.
19. **Anza pages** لم تُحوَّل إلى دليل v1 كامل. أُضيف errata تشغيلي وتصحيح على صفحة v0 التاريخية. لم تُعد كتابة 1229 ملف Rust.
20. **CPI لفlash Kamino ممنوع** حسب المصدر الملتقط.

---

## 7. ما نُفِّذ لاحقًا وما بقي

نُفِّذ تصحيح المعرفة في 2026-12-20 وفق `MAIN-KNOWLEDGE-CORRECTION-PLAN.md`. بقي خارج النطاق:

- لا كود محرك.
- لا تحقق حي للمعدلات أو المعرفات على السلسلة.
- لا جرد دالة-بدالة لـ 1229 ملف agave ولا لـ 4342 ملف firecrawl.
- لم تُقارن نسخة `_backups/.../main-knowledge`.
- لم تُقرأ كل صفحات تعليمات/حسابات Raydium API.
- لا pin لـ DBC لأن المانيفست لا يحتوي commit.
- ذيل Mintlify حُذف من صفحات المعرفة المنسّقة في متابعة قلب الملفات.

---

## 8. مصادر البحث الخارجي

- https://solana.com/upgrades/larger-transaction-sizes — تفعيل txv1 في 2026-09-15 وحد 4096.
- https://github.com/solana-foundation/solana-improvement-documents/blob/main/proposals/0385-transaction-v1.md — config mask والقيم الافتراضية صفر.
- https://solana.com/developers/docs/core/transactions/versioned-transactions — أولوية v1 إجمالي lamports؛ ComputeBudget يصبح no-op.
- https://docs.raydium.io/integration-guides/cpi-integration — قياس CU أحدث (~23k لـ CPMM swap) وتحذير من تقديرات أعلى.
- مقالات معمارية MEV/flash-loan استُخدمت كسياق فقط وليست مصدر حقيقة مقابل مصدر البرنامج الملتقط.
