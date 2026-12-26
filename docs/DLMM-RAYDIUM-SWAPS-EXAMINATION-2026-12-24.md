# فحص سوابات DLMM ↔ Raydium في جولات Mainnet اليوم — 2026-12-24

> **التفسير المُعلن مسبقاً (قراءة شاملة لـ«الـ 3 سوابات بين DLMM وRaydium»):**
> فحص كل اقتران DLMM↔Raydium **موجود فعلاً أو مُقيَّم فعلاً** في جولات اليوم
> المسجلة: (أ) المسار ثنائي الساق عبر المجمعين في الاتجاهين، (ب) كل تركيبة
> DLMM×(Raydium: DAMM v2 / CPMM-standard / CLMM) تتشارك زوج توكنات أو مسار
> رسم بياني في الآثار، (ج) أي مسار ثلاثي الساق
> WSOL→A→B→WSOL يعبر ساق DLMM وساق Raydium على الأقل في الرسم/الآثار.
> **الخريطة الفعلية في الآثار:** اقترانان مُقيَّمان دقيقاً بالاتجاهين
> (DLMM↔DAMM_V2 على زوج PLAY/WSOL) + مرشح ثالث ملموس موجود في الجرد وغير
> مُقيَّم (DLMM×CLMM على زوج LEAR/WSOL). هذه الثلاثة هي الحالات الرئيسية
> أدناه. لا توجد أرقام مخترعة: كل عدد منقول من حقل مُصدَر في أثر محفوظ،
> أو من صيغة معروضة، أو موسوم «تقدير API».

## 0) المنشأ والآثار المتاحة فعلياً (صدق النطاق قبل الأرقام)

| الجولة | الأثر الخام المحفوظ في المستودع؟ | ما اعتُمد منه |
|---|---|---|
| 16:29 (`mainnet-scan-2026-12-24-1629.md`) | **لا** — الجولة كتبت على stdout فقط (بلا `--jsonl-out`)، ولم يُحفظ ملفها الخام | حقول منقولة حرفياً في وثيقة الجولة (تُسمى هنا «مُصدَر في وثيقة 16:29») |
| 17:13 (`LIVE-BENCHMARK-HTTP-WS-2026-12-24-1713.md`) | **لا** — «مخرجات الجولة حُفظت في ملف أداة خارج المستودع» | حقول منقولة في وثيقة الجولة؛ رفض `ata_borrow_raw` |
| 17:23 (`mainnet-scan-2026-12-24-1723-ata-excluded.md`) | **نعم** — `arbitrage-lab/live-probe/runtime-readonly.20261224-ata-zero-known.stdout.log` (10,138,538 بايت، UTF-16، JSON واحد) + `.stderr.log` | الحقول الكاملة أدناه مُستخرجة من هذين الملفين مباشرة |
| 17:53 (لاحقة، `runtime-readonly.stdout.log`) | نعم (4,897,681 بايت) | **خارج النطاق الرئيسي**: slot ‏485454888، `snapshot_slot_bin_arrays: 0`، `routes_evaluated: []`، `discovered_dlmm: []`. استُخدمت فقط لتأكيد نوع مجمع 928Xh (انظر §3) |

- قاعدة بيانات `data/arbitrage.db` (قراءة `mode=ro`): جدولاها
  `route_evaluations` (15 صفاً) و`optimizations` (5) و`simulations` (2)
  تحتوي **الاقتران نفسه فقط** (DLMM `6WgCj…` ↔ DAMM_V2 `7FZSue…`،
  بالاتجاهين) عند slots أقدم (485376403…485416168، قبل جولة 16:29).
  لا صفوف CLMM/CPMM. `required_net_profit_raw: 1` في صفوف DB تلك.
- وثيقة `docs/FULL-REPORT-TOKENS-ACCOUNTS-FEES-2026-12-24.md` (المهمة
  الموازية) **غير موجودة** وقت هذا الفحص (بحث Glob: ‏0 نتائج). لذلك
  الرموز أدناه من حقول `name` المُصدَرة في الآثار نفسها (مصدرها API
  اكتشاف — موسومة «API» وغير مُتحقق مستقلاً من هوية التوكن).
- **إصدارات SDK المثبتة** (`arbitrage-lab/sdk-pins.json` /
  `SDK_PINS.md`، مُتحقق 2026-12-23):
  DLMM `@meteora-ag/dlmm` ‏1.9.17 + `MeteoraAg/dlmm-sdk@60a7606d…`;
  DAMM v2 `@meteora-ag/cp-amm-sdk` ‏1.6.0.
  **فجوة تثبيت:** لا إدخالات Raydium (CPMM/CLMM) في الملفين — فلا مقارنة
  Raydium ضد SDK مثبتة ممكنة من هذه الوثائق؛ حُكم Raydium أدناه من
  حقول API المصدرة + غياب/وجود التقييم فقط.
- لم يُشغَّل أي بناء/اختبار/مسبار (قيد المهمة). كل إعادة الحساب هنا
  حساب صحيح على الحقول المُصدَرة (Python على الملفات المحفوظة).

**التوكنات (من حقول الآثار):** WSOL ‏`So11111111111111111111111111111111111111112`
(9 decimals، مُصدَر `borrow_decimals: 9`). توكن PLAY الوسيط:
`5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC` (اسمه `PLAY-SOL` في
`discovered_dlmm[].name` و`discovered_damm_v2[].name`؛ decimals ‏6 من
`dlmm_liquidity_profiles[6WgC…].token_x_decimals: 6`). توكن LEAR:
`6dC6bNpqqxgsdNPofHme2cCdfAsyu2P95x3pdHtApump` (`name: LEAR-SOL`؛
decimals ‏6 من بروفايل Em52). توكن HoYZ:
`HoYZYZFAvEZrGoKKJKSiCNTBAJu1uYGzBMMdVwd4ZPAD` (decimals **غير مُصدَر**
في أي أثر محفوظ — أثر 16:29 الخام غير موجود، و17:23 لا دورة له).

---

## 1) الحالة الرئيسية 1 (أ) — DLMM `6WgCj…` → DAMM_V2 `7FZSue…` (إلى الأمام)

المجمعان كاملان: DLMM ‏`6WgCjNzuV4r3jXSiF3ge8oFnvKFpuKa7Q8sgncTCwBhw`
(`pool_type: DLMM`، `name: PLAY-SOL`، `bin_step: 100`،
`fee_bps: 200.0` في `discovered_dlmm`)؛ DAMM_V2
`7FZSueLX1r2T6vx8jzHyGfG4QH27JfYhrU7LehjVEbHS` (`fee_bps: 100.0`).
الزوج: WSOL ↔ `5UPruf…` في المجمعين (نفس `token_x/token_y` المُصدَرين).

| البند (اسم الحقل حرفياً) | 16:29 | 17:23 (خام) |
|---|---|---|
| `leg1_pool` / `leg1_kind` | `6WgCj…` / `DLMM` | نفسه |
| `leg2_pool` / `leg2_kind` | `7FZSue…` / `DAMM_V2` | نفسه |
| `optimal_loan_raw` (`optimal_loan_human`) | 10000000 (0.01 SOL) | 10000004 (0.010000004 SOL) |
| `leg1_out_raw` | 2350200168 = ‏2350.200168 PLAY (6dp) | 2285852035 = ‏2285.852035 PLAY |
| `leg1_fee_raw` | 227000 | 210359 |
| `leg1_fee_rate_bps` | 227.0 (مُبلَّغ نصاً) | 210.54688 |
| `leg1_bins_crossed` | 1 | 2 |
| `leg2_out_raw` | 9701564 = ‏0.009701564 SOL | 9665602 = ‏0.009665602 SOL |
| `leg2_fee_raw` | 97996 | 97633 |
| `leg2_fee_rate_bps` | 100.0 | 100.0 |
| `kamino_flash_fee_raw` (`kamino_flash_fee_sf: 11529215046068`) | 100 | 100 |
| `base_network_fee_lamports` / `priority_fee_lamports` / `jito_tip_lamports` | 5000 / 18000 / 0 | 5000 / 1208 / 0 |
| `network_costs_in_borrow_raw` | 4084560 | 6000 |
| `gross_profit_raw` | −298436 | −334402 |
| `net_profit_raw` (`net_profit_human`) | **−4383096** (−0.004383096 SOL) | **−340502** (−0.000340502 SOL) |
| `search_evaluations` | 252 | 252 |
| `max_reachable_loan_raw` | 128630909906 (128.63 SOL) | 104572183869 (104.572183869 SOL) |
| `quote_error` / `note` | `null` / `no positive arbitrage spread after all live fees` | نفسه |
| `profitable` | `false` | `false` |

**إعادة حساب (صيغ معروضة، أعداد صحيحة):**
- الهوية: `9701564 − 10000000 = −298436` ✓؛
  `−298436 − 4084560 − 100 = −4383096` ✓ (16:29).
  `9665602 − 10000004 = −334402` ✓؛ `−334402 − 6000 − 100 = −340502` ✓ (17:23).
- بلا ATA (أساس S1 من `PROFIT-WITHOUT-ATA-RENT-2026-12-24.md`):
  ‏16:29 = ‏**−304536** (−0.000304536 SOL، −3.04536% من القرض) بعد حذف
  `2 × 2039280 = 4078560` (تفكيك مُستنتَج بالتطابق البلا باقٍ
  `4084560 = 2×2039280 + 5000 + 1000`، لا حقل تفصيلي مُصدَر — موسوم
  استنتاجاً في مصدره). ‏17:23 أصلاً على أساس `ata_borrow_raw: Some(0)`:
  الصافي −340502 **هو** الرقم بلا ATA (شبكة 6000 = 5000 أساس + 1000 CU بحدّ Jito).
- الإجمالي سالب قبل أي شبكة في الجولتين (−298.44bps ثم −334.40bps من القرض):
  رسوم المجمعين (~310bps مجمعة) تفوق الخلل السعري.
- انتشار API (تقدير لا اقتباس): `current_price` ‏DLMM ‏4.11719723062e-06 مقابل
  DAMM ‏4.057542760163107e-06 → ‏`(4.11719723062−4.057542760163107)/4.057542760163107 ×10⁴ ≈ +147.0bps`
  (محسوب من الحقلين المُصدَرين). ‏147bps < ‏310bps رسوم ⇒ إجمالي سالب متوقع ✓ متسق.
- فحص التقريب/الوحدة لكل ساق:
  - DLMM: `leg1_fee_raw / مدخل WSOL` ‏= ‏227000/10000000 = **227.000bps** (16:29، مطابق
    تام لنسبة الرسوم المُبلَّغة)؛ 17:23 ‏= ‏210359/10000004 = **210.359bps** مقابل
    `leg1_fee_rate_bps: 210.54688` — **فارق ‏0.188bps** (المُبلَّغ أعلى). أي أن
    `leg1_fee_rate_bps` ليس ناتج قسمة `fee_raw` الخام على المدخل في هذه النقطة
    (على الأرجح معدل أقصى/متوسط عبر البنّين) — يُبلَّغ كملاحظة تقريب، لا يغيّر الحكم.
    الرسوم بالساق الأولى مأخوذة من مدخل WSOL (عملة الإدخال).
  - DAMM (هذه الساق الثانية): `leg2_fee_raw` بعملة **المخرج** WSOL:
    ‏97633 ≈ ‏`9665602/99 = 97632.34` (فرق ‏+0.66)؛ 16:29: ‏97996 مقابل
    ‏`9701564/99 = 97995.60` (فرق ‏+0.40). أي متسق مع
    `fee = ceil(out × 100/9900)` بحدّ ±1 وحدة خام حول إعادة الحساب
    (يُقدَّم كملاحظة حسابية لا كصيغة مثبتة من الكود).
- منحنى الحجم (17:23، `liquidity_curve` الخام كاملاً لهذا الاتجاه):

| قرض | `leg1_fee_rate` المُعاد (bps من المدخل) | `leg1_bins_crossed` | `leg2_out_raw`/القرض | `net_profit_raw` |
|---:|---:|---:|---:|---:|
| 0.01 SOL | 210.36 | 2 | 0.96656 | −340502 |
| 0.1 SOL | 210.53 | 2 | 0.96590 | −3417258 |
| 1 SOL | 210.55 | 2 | 0.96279 | −37229416 |
| 10 SOL | 232.80 | 8 | 0.90813 | −918811545 |
| 50 SOL | 332.55 | 37 | 0.70959 | −14520934266 |
| 100 SOL | 350.65 | 162 | 0.51985 | −48016143887 |
| 104.572183869 SOL | 351.45 | 198 | 0.50176 | −52103638775 |

  سلوك مزدوج موثق بالأرقام: رسم DLMM المتحرك يزحف 210.5→351.5bps مع عبور البنّات،
  وأثر DAMM السعري يظهر في تدهور نسبة المخرج/القرض (0.967→0.502) رغم ثبات
  شريحة رسمها 100bps. عند 16:29 نُشرت نقطتان فقط (0.1 SOL: ‏−7101406؛
  128.63 SOL: ‏−67848523871) وكلاهما سالب — الوحدات **لامبورت خام بوحدة
  الاقتراض** (WSOL ‏9 decimals؛ ‏−0.007101406 SOL و−67.848523871 SOL كما في
  الوثيقة — التحويل ÷10⁹ سليم).
- حكم الأهلية: `snapshot_meta.synchronized: false` في الجولتين (spread ‏6 ثم ‏3
  مقابل `max_allowed_slot_spread: 0`)؛ `best_route: null`؛ `profitable: false`.
  الاقتباس مكتمل حسابياً لكنه **غير مؤهل تنفيذياً** (لقطة غير متزامنة) وسالب أصلاً.
- المحاكاة والترميز: في الجولتين حُوكيت هذه الساق الأمامية تشخيصياً
  (`--simulate-anyway`): تعليمتا `Swap2` لـDLMM (`LBUZKhRx…`) وDAMM
  (`cpamdpZC…`) نجحتا داخل المحاكاة ثم فشلت تعليمة السداد 5
  (`FlashRepayReserveLiquidity`، `Custom: 1`، insufficient funds) —
  ‏CU ‏123337 (16:29) / ‏126441 (17:23، من stderr الخام). قبول البرنامجين
  للتعليمات دليل محاكاة أن الترميز مقبول حياً لهذا المسار؛ **لم تُعَد**
  مقارنة discriminator/حسابات ضد IDL مثبتة في هذا الفحص (قيد لا-بناء)،
  والاتجاه العكسي لم يُحاكَ قط.
- خلية Token-2022: لا حقول `transfer_fee`/امتدادات في مُدخل المسار
  (بحث الخام 17:23: ‏`transfer_fee` ×0). الاقتباس اكتمل ⇒ مسار الكود
  لم يرفض؛ **حالة امتدادات مينت PLAY غير مُصدَرة في الآثار — الخلية
  «غير مُتحقق منها من الآثار»**، لا «سليمة».

## 2) الحالة الرئيسية 2 (أ) — العكسي: DAMM_V2 `7FZSue…` → DLMM `6WgCj…`

| البند | 16:29 | 17:23 (خام) |
|---|---|---|
| ترتيب الساقين | DAMM_V2 ثم DLMM (نفس المجمعين) | نفسه |
| `optimal_loan_raw` | 10000000 | 10000000 |
| `leg1_out_raw` (DAMM، WSOL→PLAY) | غير مُصدَر في وثيقة 16:29 | 2317706803 = ‏2317.706803 PLAY |
| `leg1_fee_raw` / `leg1_fee_rate_bps` | غير مُصدَر | 100000 / 100.0 |
| `leg2_out_raw` (DLMM، PLAY→WSOL) | غير مُصدَر | 9629393 = ‏0.009629393 SOL |
| `leg2_fee_raw` / `leg2_fee_rate_bps` | غير مُصدَر | 47668712 / 205.67188 |
| `leg2_bins_crossed` | غير مُصدَر | 1 |
| `gross_profit_raw` | غير مُصدَر | −370607 |
| `net_profit_raw` | **−4436314** | **−376707** (−0.000376707 SOL) |
| `search_evaluations` / `quote_error` | 252 / `null` (مُصدَر نصاً) | 252 / `null` |
| `max_reachable_loan_raw` | غير مُصدَر | 285897866072560 (= احتياطي كامينو المتاح كله) |

**إعادة حساب:** `47668712 / 2317706803 ×10⁴ = 205.67188bps` — **مطابق حرفياً**
لـ`leg2_fee_rate_bps` (رسم DLMM بعملة مدخله PLAY). رسم DAMM ‏`100000 = 10000000/100`
بالضبط (1% من مدخل WSOL)، ويبقى ‏`loan/100` في كل نقاط المنحنى الخام
(مثال 1000 SOL: ‏10000000000). ‏`9629393 − 10000000 = −370607` ✓ و
`−370607 − 6000 − 100 = −376707` ✓.
بلا ATA عند 16:29: **مشروط فقط** (مكونات العكسي غير مُصدَرة هناك):
لو تساوت الشبكة لكان ‏−4436314 + 4078560 = ‏−357754 — يبقى سالباً؛ وبحدّ
أقصى مطلق (حذف الشبكة كلها 4084560): ‏−351754 < 0. إذن لا انقلاب ممكن
بأي سيناريو ATA (استنتاج حسابي من حدّ أعلى، كما في وثيقة ATA).
منحنى العكسي الخام (17:23): سالب في كل النقاط ويتفاقم — DLMM كساق ثانية:
بنّات ‏1 عند ≤1 SOL ثم ‏6 (10) ‏20 (50) ‏33 (100) ‏92 (500) ‏119 (1000)؛
رسمه من المدخل: ‏205.67bps عند الحد الأدنى → ‏203.9 (10 SOL) →
‏315.3 (100 SOL) → ‏350.7 (1000 SOL) (محسوب من `leg*` الخام لكل نقطة).
المحاكاة: **لا توجد** للعكسي في أي جولة (المحاكاة للاتجاه الأفضل الأمامي فقط).
الأهلية: `profitable: false`، `best_route: null`، ولقطة غير متزامنة كسابقتها.
خلية Token-2022: كالحالة 1 — غير مُصدَرة.

**جولة 17:13 بينهما:** مُدخلا `routes_evaluated` رُفضا قبل أي تقييم:
`quote_error: "unknown cost component: ata_borrow_raw (fail-closed)"`،
`search_evaluations: 0`، `optimal_loan_raw: 0`، ‏`SIMULATION_NOT_ATTEMPTED`.
وثيقة 17:13 لا تُسمّي مجمعي المسارين؛ الرقم الوحيد المُصدَر صفر تقييم —
فلا أثر عددي DLMM/Raydium منها (أُصلح لاحقاً بـ`Some(0)` في 17:23).

## 3) الحالة الرئيسية 3 (ب) — LEAR: دورة SPFA بـDLMM×DLMM، وبديل Raydium CLMM موجود في الجرد غير مُقيَّم

**ما قُيِّم فعلاً (دورة SPFA ثنائية الساق، ليست DLMM×Raydium):**
- 16:29: ‏WSOL→`6dC6bN…pump`→WSOL، `spfa_negative_cycles: 2`، انتشار API
  تقديري ‏4118.092679349288bps، رُفضت: `hop 1 pool 928XhExeqyuKA6GZMK1aiWSQJwXTZEKWm1vAoM9TSVPn:
  incomplete liquidity across fetched BinArrays: no fetched bin beyond -561 in swap direction`.
- 17:23 (خام): الدورة نفسها بحقول `spfa_onchain_verification[0]`:
  `tokens: [WSOL, 6dC6bN…, WSOL]`، `pools: [Em52UHbTVYdsCdSYwLhVDBQ5933xuSWR6gBJkehqUJ1b,
  928XhExeqyuKA6GZMK1aiWSQJwXTZEKWm1vAoM9TSVPn]`،
  `pool_names: [LEAR-SOL, LEAR-SOL]`، `hop_count: 2`،
  `cumulative_rate_after_fees: 1.469134385567664`،
  `net_spread_bps: 4691.34385567664` (تقدير API موسوم في الحقل
  `api_estimated_spread_bps` بالتوازي)،
  `quote_error: "hop 1 pool 928Xh… input_mint 6dC6bN…: DLMM limit-order quote failed:
  missing bin array: IncompleteState (never zero liquidity)"`،
  `onchain_verified: false`، `rejection_bucket: InsufficientLiquidity`،
  `optimal_loan_raw: 0`، `hop_traces: []` (لا مخرجات ساقين مُصدَرة)،
  `search_evaluations: 15`.
  نوع 928Xh ‏DLMM: مُصرَّح في وثيقة 16:29 («via DLMM pool 928Xh…») ومؤكد
  نص الخطأ «DLMM limit-order quote failed» في 17:23 ونص
  «insufficient directional DLMM liquidity» لذات المجمع في أثر 17:53 —
  لكنه **غير موجود** في أي مصفوفة `discovered_*` (17:23) ولا في
  `dlmm_liquidity_profiles` (الذان يغطيان Em52 فقط من هذه الدورة:
  `snapshot_complete: true`، ‏6 BinArrays مجلوبة، ‏420 بنّاً مفكوكاً،
  `active_bin_id: −676`، `token_x_decimals: 6`). أي: **ساق العودة
  (928Xh) بنّاتها غير مجلوبة في اللقطة** — والاقتباس الدقيق استحال
  (fail-closed صحيح: BinArray مفقود ≠ سيولة صفر).
  فحص اللقطة للدورة: `route_snapshot_checks[0].complete: false`،
  ‏7 حسابات مفقودة، `reason: missing required route accounts in snapshot`.
- المجمع المرشح الآخر من تقدير API ‏(`strategy_1_volatile_pairs`، 17:23):
  زوج LEAR/WSOL ‏`pool_count: 3`، `pool_a: Em52…`،
  `pool_b: F1JU39nxKEowUaMpUbrWzMMSJCqPLeqiMppknDYqBoDx`،
  ‏`raw_spread_bps: 49059.97`، `estimated_net_spread_bps: 48939.87` —
  **تقدير API فقط** (`six_strategy_coverage[1_volatile_discovery].quotes_completed: 0`).
  ‏F1JU39 غير موجود في `discovered_*` وأسطر stderr تُظهره ساقطاً ببوابة
  liveness («no populated bitmap for F1JU39…»). لا يُقدَّم كفرصة.

**بديل Raydium لنفس الزوج (موجود في الجرد، غائب عن التقييم):**
في `discovered_raydium_clmm`‏(17:23) يوجد مجمع CLMM واحد لنفس الزوج
‏{WSOL, LEAR}: ‏`2DDfUDAqFjeKJUJqNMQp6LfTQWKiGUDGWWZZ2HCsFPM8`
(`name: WSOL-LEAR`، `fee_bps: 200.0` API). وأيضاً `trending_discovery`
للـLEAR/WSOL يُصدَر: `venues: DLMM pool_count 1، DAMM_V2 ‏0،
RAYDIUM_STD ‏0 (quote_supported: False)، RAYDIUM_CLMM ‏1 (True)`.
**لكنه لم يُقيَّم:** لا إدخال له في `routes_evaluated` (الإدخالان الوحيدان
هما PLAY)، ولا في `spfa_negative_cycles` (الدورة المختارة Em52+928)،
ولا اقتباس/حالة تيك مُصدَرة له. هل كان في `live_pools` الرسمية أصلاً؟
**لا يمكن الجزم من الآثار**: لا قائمة حواف/مجمعات رسم مُصدَرة
(الحقول الوحيدة: `unique_tokens_in_graph: 13`،
`total_directed_edges_in_graph: 26` عند 17:23).
الحكم: **اقتران DLMM×CLMM على LEAR/WSOL موجود جرداً، غير مُقيَّم دقيقاً —
الحقل المانع: غياب قائمة حواف الرسم وحالة تيكات CLMM من اللقطة المُصدَرة.**

**دورة HoYZ (16:29 فقط):** ‏WSOL→`HoYZYZ…`→WSOL، انتشار API تقديري
‏3091.7844068964496bps، رُفضت: `hop 1 pool AHLqPkHuscTqiGjV42bEjt9rsxovUp2oibPGv3keJRmo:
incomplete liquidity across fetched BinArrays: no fetched bin beyond -491 in swap direction`.
عند 17:23 لا دورة HoYZ (دورة واحدة فقط)، وAHLqP غير موجود في أي
`discovered_*`. في جرد 17:23 التوكن HoYZ يظهر في مجمع CPMM واحد فقط
على زوج آخر: `A9rTKroQBbSGyRgvccuz3UU2A32sy9T24MzhFprq4LaF`
(`RAYDIUM_STD`، `name: ZEC-ZPAD`، يزاوج HoYZ مع `A7bdiYdS…` لا WSOL،
`fee_bps: 150.0` API) — أي **لا مجمع Raydium على ‏{WSOL, HoYZ} في جرد
17:23، ولا ساق Raydium ثانية مُصدَرة لدورة HoYZ في 16:29**. الحكم:
دورة DLMM أحادية المنشأ مرفوضة بحدود البنّات؛ اقتران DLMM×Raydium
لها **غير موجود في الآثار**.

## 4) البند (ب) الموسع — تقاطعات DLMM×(DAMM/CPMM/CLMM) على نفس الزوج

**قمع التقييم (كل الجولات):** `routes_evaluated` في 16:29 و17:23 =
إدخالان فقط، هما حالتا §1–§2. ‏`six_strategy_coverage` (17:23 خام):
‏S1 ‏`pools_considered: 1261, candidates_evaluated: 409, quotes_completed: 0`
(تقديرات API تُغذي SPFA ولا تُقتبس دقيقاً)؛ S2/S4/S5/S6 مجمعاتها ‏3/3/3/3.
‏`candidate_registry`: 17:23 ‏`total_discovered: 1, evaluated_count: 0,
profitable_count: 0, rejected_quote_failure: 1`؛ 16:29 ‏`2/0/0` مع
‏`insufficient_bin_liquidity: 2`. إذن **عدد الاقترانات DLMM×Raydium
المُقيَّمة دقيقاً في اليوم كله = ‏1 زوج مجمعات (باتجاهين)**.

**عند 16:29 تحديداً** (`discovered_dlmm: 4` بعد سقوط liveness ‏29؛
`discovered_raydium_standard: 2653`؛ `discovered_raydium_clmm: 2324`؛
رسم ‏11 توكناً/22 حافة): المجمعات الأربعة المُسمّاة في وثيقة 16:29 هي
‏6WgCj (PLAY)، ‏928Xh (LEAR)، ‏AHLqP (HoYZ) + رابع غير مُسمّى في الوثيقة.
مصفوفات `discovered_*` وحافات الرسم لعام 16:29 **غير محفوظة** (لا أثر
خام) ⇒ **عدّ التقاطعات على رسم 16:29 غير قابل للإعادة من الآثار**؛
الحقول المانعة باسمها: مصفوفات `discovered_raydium_standard/discovered_raydium_clmm`
وحواف الرسم في مخرجات 16:29. المُصدَر فقط: لا تقييم لأي CLMM/CPMM
(قائمة `routes_evaluated` كاملة في الوثيقة = الإدخالان أعلاه).

**عند 17:23 (الأثر الخام الوحيد القابل للعدّ):** عدّ مجمعات على **نفس
الزوج غير المرتب** داخل مصفوفات `discovered_*` (جرد API، **ليس** رسم
اللقطة المفكوك — التمييز جوهري). لكل زوج فريد بين مجمعات DLMM الـ15:

| زوج التوكنات (DLMM) | DAMM_V2 | CPMM (RAYDIUM_STD) | CLMM (RAYDIUM_CLMM) | مُقيَّم دقيقاً؟ |
|---|---:|---:|---:|---|
| PLAY/WSOL (6WgCj) | 1 (‏7FZSue) | 0 | 0 | **نعم — الحالتان 1–2** |
| LEAR/WSOL (Em52) | 0 | 0 | 1 (‏2DDfUD) | لا (§3) |
| SOL/USDC (‏2 DLMM) | 8 | 3 | 14 | لا |
| ANT/USDC (‏2 DLMM) | 0 | 1 | 4 | لا |
| NETCHY/WSOL | 0 | 1 | 0 | لا |
| PUMP/WSOL (‏2 DLMM) | 0 | 0 | 3 | لا |
| cbBTC/WSOL (‏2 DLMM) | 0 | 0 | 1 | لا |
| OPENAI/USDC (‏2 DLMM) | 0 | 0 | 3 | لا |
| Qavvi/WSOL، Pilly/WSOL | 0 | 0 | 0 | لا (لا نظير جرداً) |

أمثلة مجمعات Raydium على نفس الزوج (من الخام، `fee_bps` حقول API):
SOL/USDC ‏CPMM ‏`58oQChx4…` (25bps) وCLMM ‏`3ucNos4N…` (4bps)؛
ANT/USDC ‏CPMM ‏`GLcA6nms…` (25bps)؛ NETCHY/WSOL ‏CPMM
‏`Enr437pG…` (150bps)؛ PUMP/WSOL ‏CLMM ‏`45ssPkUQ…` (10bps).
كلها **جرداً فقط**: لا واحد منها في `routes_evaluated` ولا اقتباس دقيق
مُصدَر لها في أي جولة اليوم، ومعظمها (عدا مجمعَي PLAY وDLMM اللقطة)
ليس حتى في `dlmm_liquidity_profiles`/لقطة البنّات. لا تُقدَّم رسوم
API هذه كرسوم اقتباس.

## 5) البند (ج) — الطرق ثلاثية الساق (3 swaps) العابرة DLMM+Raydium

**في رسم التشغيل الفعلي: لا توجد أي دورة ثلاثية مُصدَرة أو مُقيَّمة.**
الأدلة: الحقول المُصدَرة للرسم هي عدّادات فقط
(`unique_tokens_in_graph`/`total_directed_edges_in_graph`:
‏11/22 عند 16:29، ‏13/26 عند 17:23، ‏15/32 عند 17:53) بلا قائمة حواف؛
و`spfa_negative_cycles` المُصدَرة في الجولات الثلاث **كلها
`hop_count: 2`** (16:29: دورتان PLAY-DLMM×DLMM/HoYZ؛ 17:23: دورة
LEAR واحدة؛ 17:53: دورتان LEAR وSOL/USDC DLMM×DLMM).
الحقل المانع لتعداد دورات الرسم الثلاثية: **لا `graph_edges` ولا
قائمة `live_pools` مُصدَرة في أي أثر** — التعداد الكامل مستحيل من
المُصدَر، وأي قائمة مخترعة ستكون تلفيقاً.

**على مستوى جرد 17:23 (الحد الأقصى القابل للإثبات من الآثار):**
- المسار ‏WSOL→PLAY→LEAR→WSOL **مستحيل حتى جرداً**: لا مجمع في أي
  مصفوفة `discovered_*` يزاوج ‏{5UPruf…, 6dC6bN…} مباشرة (بحث شامل
  بالمصفوفات الأربع: ‏0 نتائج)، ولا مجمع يزاوج ‏{PLAY, USDC} (‏0).
  فلا ساق وسطى PLAY→LEAR ولا PLAY→USDC موجودة في الجرد.
- المسار ‏WSOL→LEAR→USDC→WSOL **موجود جرداً بأكثر من تركيبة**، مثالاً
  واحداً مُسمّى: ساق1 WSOL→LEAR عبر DLMM ‏Em52 (أو CLMM ‏2DDfUD)،
  ساق2 LEAR→USDC عبر CLMM ‏`Ahb637Kkfymqms742vbejbU5g5XCFNcDm2wduk4LxxJY`
  (`name: LEAR-USDC`، `fee_bps: 100.0` API — المجمع الوحيد على هذا الزوج
  في الجرد)، ساق3 USDC→WSOL عبر أي من مجمعات SOL/USDC الجردية
  (§4: DLMM×2، DAMM×8، CPMM×3، CLMM×14). لكن **لا اقتباس دقيقاً لأي
  ساق CLMM/CPMM مُصدَر**، ولا حالة تيكات/بنّات لهذه المجمعات في
  اللقطة المُصدَرة (`dlmm_liquidity_profiles` يغطي مجمعَي DLMM فقط،
  و`hop_traces: []` للدورة الوحيدة المُتحقق منها). الحكم:
  **موجودة جرداً، غير قابلة للتقييم من الآثار** — الحقول المانعة:
  غياب حواف الرسم + غياب حالة تيكات CLMM/خزائن CPMM في اللقطة،
  وغياب أي `hop_traces` غير فارغ لأي دورة في الجولات الثلاث.
- ملاحظة حدود: حتى لو وُجدت دورة ثلاثية سالبة الانتشار في الرسم،
  بروفايل DLMM المُصدَر يثبت أن ساق العودة لزوج LEAR (928Xh) خارج
  البنّات المجلوبة أصلاً — فأي مسار عبره محكوم بـIncompleteState في
  هذه اللقطة (لا «سيولة صفر»، ولا مخرجات ملفقة).

## 6) مقارنة اقتصادية DLMM مقابل Raydium (من الأرقام المُصدَرة فقط)

| الوجه | DLMM (مُقتبس دقيقاً) | DAMM_V2 — Raydium فعلياً Meteora ‏(مُقتبس دقيقاً) | CPMM/CLMM ‏(Raydium صِرف) |
|---|---|---|---|
| شريحة الرسم | متحركة: قاعدة ‏200bps ‏(PLAY) / ‏100bps ‏(LEAR) + متغير؛ مُقتبسة ‏205.67–227.0bps عند الحد الأدنى، تزحف إلى ‏~351bps مع الحجم/عبور البنّات؛ ‏`strategy_3` ‏(17:23): PLAY ‏`base_fee_bps: 200, stale/live_total_fee_bps: 205.67188, fee_decay_bps_saved: 0.0`؛ LEAR ‏`base 100 → total 268.75` | ثابتة ‏100bps في كل النقاط والاتجاهين (‏`fee_raw = loan/100` بساق الإدخال؛ وبساق المخرج ‏≈`out/99` ±1) | **لا اقتباس دقيق واحد في اليوم**؛ حقول `fee_bps` جردية API فقط (مثال: SOL/USDC ‏CPMM ‏25، CLMM ‏4؛ LEAR ‏CLMM ‏200) — لا تُعمَّم |
| الأثر مع الحجم | بنّات معبورة ‏1–2 (‏0.01 SOL) → ‏198 (‏104.57 SOL أمامي)؛ الرسم المتحرك يتصاعد معها | لا بنّات؛ الأثر في نسبة المخرج/المدخل: ‏0.967 → ‏0.502 عند ‏104.57 SOL (أمامي) — تدهور سعري لا رسمي | غير مُصدَر إطلاقاً (لا منحنى، لا تيكات) |
| نتيجة اليوم | ساقٌ في كل المسارات الخاسرة؛ رسمها وحده (~205bps+) يفوق انتشار PLAY ‏API (~147bps) | رسمها 100bps ثابت؛ مجموع الساقين ~310bps > الانتشار ⇒ إجمالي سالب في الاتجاهين وكل الأحجام | غائبة عن التقييم: الاقترانات موجودة جرداً (§4) بلا أولوية/تغطية اقتباس في التصميم الحالي للجولات |

## 7) حقائق مؤكدة / استنتاجات / غير محسوم

**مؤكد (حقول مُصدَرة في آثار محفوظة أو وثائق جولات):** كل أرقام §1–§3
الحرفية وربطياتها (المعادلتان مغلقتان بلا باقٍ في الاتجاهين والجولتين)؛
‏`routes_evaluated` = إدخالان فقط في 16:29 و17:23، ورفض `ata_borrow_raw`
عند 17:13؛ كل دورات SPFA المُصدَرة ثنائية الساق DLMM×DLMM وكلها
‏`onchain_verified: false`؛ عدم وجود 928Xh/AHLqP في مصفوفات جرد 17:23؛
وجود CLMM ‏2DDfUD وCLMM ‏Ahb637 وفئة CPMM ‏A9rTKro في جرد 17:23؛
غياب أي مجمع {PLAY,LEAR} أو {PLAY,USDC} في الجرد؛ فشل محاكاة الاتجاه
الأمامي عند السداد في الجولتين مع نجاح تعليمتي Swap2 قبله.

**استنتاجات (موسومة حيث وردت):** تفكيك شبكة 16:29 إلى ‏2×ATA+أساس+CU
(في مصدر ATA، لا حقل)؛ قراءة `leg2_fee_raw` ‏(DAMM) كـ≈`out/99` ±1
(ملاحظة حسابية)؛ تفسير فارق ‏0.188bps في `leg1_fee_rate_bps` الأمامي
17:23؛ نسبة انتشار PLAY ‏API‏ ‏147bps من حقلَي `current_price`.

**غير محسوم / قيود صريحة:**
1. أثرا 16:29 و17:13 الخامان غير محفوظين في المستودع — كل أرقامهما هنا
   منقولة من وثيقتي الجولتين لا من JSON أصلي؛ تقاطعات رسم 16:29
   الثلاثية/CLMM/CPMM **غير قابلة للإعادة** (الحقول المانعة في §4–§5).
2. قائمة حواف الرسم و`live_pools` غير مُصدَرة في أي جولة ⇒ لا تعداد
   لدورات ثلاثية الرسم، ولا يقين إن كان CLMM ‏2DDfUD داخل الرسم المفكوك.
3. خلايا Token-2022 لكل مينت (PLAY/LEAR/HoYZ) غير مُصدَرة؛ decimals
   ‏HoYZ مجهول من الآثار؛ رموز PLAY/LEAR من أسماء API جردية غير
   مُتحقق مستقلاً (وثيقة التوكنات الموازية غائبة وقت الفحص).
4. لا مقارنة ترميز ضد IDL مثبتة أُعيد تشغيلها (قيد لا-بناء/no-build)،
   ولا SDK Raydium مثبت في `sdk-pins.json` أصلاً؛ دليل الترميز الوحيد
   نجاح تعليمتي Swap2 في محاكاة الجولتين (للاتجاه الأمامي فقط).
5. مستويات commitment لكل مسار غير مُصدَرة؛ قيمة
   `required_net_profit_raw` في الجولات غير مقروءة من الوثائق
   (‏DB الأقدم تُظهر ‏1) — لا تؤثر في أي حكم هنا لأن كل صافي سالب.
6. أثر 17:53 اللاحق (`runtime-readonly.stdout.log`) جولة منفصلة
   بـ`routes_evaluated: []` وبنّات غير متسقة slot — ذُكر فقط لتأكيد
   نوع 928Xh، ولم تُبنَ عليه أي حقيقة اقتصادية.

**الخلاصة بسطر:** في جولات اليوم كلها، اقتران DLMM↔Raydium الوحيد
المُقتبس دقيقاً هو PLAY (DLMM `6WgCj…` ↔ DAMM_V2 `7FZSue…`) بالاتجاهين —
خاسر إجمالياً قبل الشبكة في الاتجاهين وكل الأحجام، ومع ATA وبدونها؛
واقتران LEAR (DLMM×CLMM) موجود جرداً فقط، ودورة LEAR/HoYZ المُقيَّمة
DLMM×DLMM سقطت بعجز بنّات مجلوبة؛ ولا مسار ثلاثي الساق عابراً
DLMM+Raydium مُصدَر أو قابل للتقييم من الآثار المحفوظة.
