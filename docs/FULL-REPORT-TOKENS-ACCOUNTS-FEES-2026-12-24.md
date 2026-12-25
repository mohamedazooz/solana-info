# التقرير الكامل: التوكنز والحسابات والخصومات — فحص Mainnet قراءة-فقط 2026-12-24

> **النطاق:** تجميع وتحقق من تشغيلة 16:29 على Solana Mainnet-Beta عبر
> `arbitrage-lab/live-probe` (read-only) + إعادة حساب «بدون ATA».
> لم يُوقَّع ولم يُرسَل ولم يُبثّ أي شيء في أيٍّ من هذه الجولات.
> الإقراض/الربح بـ SOL/WSOL فقط (Kamino KLend وحده)؛ بناء Tx V1
> غير موقّع للتشخيص فقط؛ حساب صحيح مغلق (exact integer)؛
> تكلفة مجهولة = رفض fail-closed.
> **ملاحظة تصحيح مهمة:** مجمع الساق الثانية «DAMM_V2» هو
> **Meteora DAMM v2 (cp-amm)** وليس Raydium — برنامج
> `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG` (انظر القسم 3).
> أي إشارة سابقة لـ «Raydium DAMM» في صياغة السؤال غير دقيقة.
>
> **أدلة هذه المهمة (قراءة-فقط، 2026-12-24):** وثائق الجولة
> (`mainnet-scan-2026-12-24-1629.md`، `PROFIT-WITHOUT-ATA-RENT-2026-12-24.md`،
> `LIVE-BENCHMARK-HTTP-WS-2026-12-24-1713.md`،
> `MAINNET-NEGATIVE-RESULT-ONLINE-RESEARCH-2026-12-24.md`،
> `KAMINO-FLASH-LOAN-VERIFICATION.md`، `PROFIT-ACCOUNTING-SPEC.md`،
> `ARCHITECTURE-AUDIT.md`) + سجلات متاحة في المستودع الآن
> (`runtime-readonly.stdout.log` — تشغيلة لاحقة 17:54؛
> `runtime-readonly.20261224-ata-zero-known.stdout.log` — تشغيلة
> 17:23 بصيغة UTF-16) + قاعدة `data/arbitrage.db` (قراءة
> فقط، صفوف 13:36 — ليست 16:29) + قراءات Mainnet حية في هذه
> المهمة (`getAccountInfo` عبر RPC عام `api.mainnet-beta.solana.com`
> + DexScreener-by-mint). **سجل stdout الخاص بـ 16:29 نفسه
> اتكتب فوقه بتشغيلات لاحقة** — أرقام 16:29 أدناه منقولة من
> تقرير الجولة المحفوظ ومُعاد حسابها، وليست من السجل الحي الحالي.

---

## 1) ملخص الحكم (SUMMARY VERDICT)

- **ما فُحص:** جولة مسح/قياس واحدة 16:29:12–16:33:44 (+02:00)
  على Mainnet-Beta في وضع read-only (ثنائي
  `live-probe.exe` ‏4871168 بايت مبني 16:12:53؛ HEAD
  `e4202d91c90cbf7627060fee73f65d5e44048226`)، + إعادة حساب
  حساسية «بدون ATA» من حقولها المُصدَرة.
- **النتيجة الرئيسية:** لا فرصة رابحة قابلة للتنفيذ:
  `profitable_count: 0`، `best_route: null`، أفضل صافي
  مُقتبس **−4,383,096 وحدة خام** (= **−0.004383096 SOL**،
  **−43.83096%** من قرض 0.01 SOL) عند الحد الأدنى للقرض.
- **أفضل مسار تشخيصي (خاسر):** اقتراض **0.01 SOL**
  (10,000,000 وحدة خام WSOL) → مبادلة DLMM
  (`6WgCjNzuV4r3jXSiF3ge8oFnvKFpuKa7Q8sgncTCwBhw`):
  WSOL → **PLAY** → مبادلة DAMM v2
  (`7FZSueLX1r2T6vx8jzHyGfG4QH27JfYhrU7LehjVEbHS`):
  PLAY → WSOL → سداد Kamino. الناتج النهائي 9,701,564 وحدة
  خام WSOL؛ الإجمالي بعد رسوم المجمعات **−298,436** (سالب
  قبل أي رسوم شبكة أو Kamino)؛ الصافي مع ATA ‏−4,383,096؛
  **بدون ATA (S1) الصافي −304,536** (= −0.000304536 SOL،
  −3.04536%) — يبقى سالبًا.
- **المحاكاة التشخيصية:** فشل ذرّي عند تعليمة سداد Kamino
  (تعليمة 5): `InstructionError[5,Custom{1}]` =
  `insufficient funds`، بعد مبادلتين ناجحتين في المحاكاة،
  123,337 وحدة حساب مستهلكة من حد 450,000. صفر توقيع، صفر
  إرسال، صفر بث.
- **بوابات حاجبة مستقلة عن ATR:** انتشار لقطة 6 slots مقابل
  أقصى مسموح 0 (`synchronized=false`)؛ دورتا SPFA مرفوضتان
  بـ `insufficient_bin_liquidity` (لا BinArray مجلوب بعد
  −561 / ‏−491 في اتجاه المبادلة)؛ فحصا مسار ناقصان بـ20
  حسابًا مفقودًا لكلٍّ منهما.

---

## 2) التوكنز والعملات (TOKENS & COINS)

### 2.أ) عملة الاقتراض/الربح: SOL الأصلية مقابل WSOL

| البند | القيمة | المصدر / الحالة |
|---|---|---|
| SOL الأصلية (native) | العملة الأم للبلوكتشين؛ تُدفع بها رسوم الشبكة (lamports) | تعريف بروتوكولي |
| WSOL mint (canonical، موثّق في الكود ومتحقق على السلسلة في هذه المهمة) | `So11111111111111111111111111111111111111112` | **VERIFIED**: قراءة `getAccountInfo` في هذه المهمة — owner = `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` (SPL Token الكلاسيكي)، len ‏82 (لا إضافات)، decimals ‏9 عند offset ‏44، initialized ‏1. نفس العنوان في `sdk-pins.json` والكود (`SOL_MINT`/`WSOL_MINT`) |
| Token-2022 native SOL mint (مختلف! لا تخلط) | `9pan9bMn5HatX4EJdBwg9VgCa7Uz5HL8N1m5D3NdXejP` | موثّق في `arbitrage-lab/sdk-pins.json` (audit_2026_12_23_corrections) — **ليس** المستخدم في هذه الجولة |
| تحويل raw ↔ SOL | `raw / 10^9` (WSOL ‏9 decimals؛ 1 lamport = 1 وحدة خام WSOL) | تعريف + `PROFIT-ACCOUNTING-SPEC.md` (1:1 فقط لـ canonical WSOL بـ9 decimals) |
| احتياطي Kamino KLend للـ WSOL | `d4A2prbA2whesmvHaL88BH6Ewn5N4bTSU2Ze8P6Bc4Q` | **VERIFIED** في الكود (`KAMINO_SOL_RESERVE_MAIN`) + على السلسلة في هذه المهمة (owner = KLend، mint@128 = WSOL، decimals@272 = 9، token program@408 = SPL كلاسيكي، flash fee sf@4904 = 11529215046068) |
| المتاح في الاحتياطي وقت 16:29 | 286,309,056,254,146 ‏وحدة خام = **286309.056254146 SOL** | مُصدَر في تقرير الجولة |
| المتاح وقت قراءة هذه المهمة (لاحقًا في نفس اليوم) | 285,561,144,814,192 ‏وحدة خام = **285561.144814192 SOL** | قراءة حية في هذه المهمة — الرقم يتغير مع الإقراض/السداد؛ الفرق طبيعي (وقتان مختلفان) |
| رسم Kamino الوميضي | `11529215046068` بصيغة U68F60 ≈ **0.001% = 0.1 bps** من المبلغ الأصلي | **VERIFIED على السلسلة** (offset ‏4904) + الكود `math.rs:318`؛ انظر حسابه في القسم 4 |

**الخلاصة:** القرض والربح كله بـ WSOL (الصورة المرمّزة من
SOL عبر mint)، والرسوم الشبكية تُدفع بـ lamports (SOL
أصلية). لا يُقترض ولا يُقاس ربح بأي عملة أخرى في هذه
الجولات — الدورات تُغلق إجباريًا بـ WSOL.

### 2.ب) زوج المسار الأفضل: التوكن الوسيط المشترك = PLAY

**فكّ حسابي المجمعين على السلسلة في هذه المهمة**
(نفس الـ offsets المستخدمة في `live-probe/src/decode.rs`:
DLMM `decode_lb_pair` — token_x@88، token_y@120،
reserve_x@152، reserve_y@184، oracle@552، active_id@76،
bin_step@80؛ DAMM v2 `decode_damm_v2_pool` — token_a@168،
token_b@200، vault_a@232، vault_b@264، cliff_fee@8،
protocol_fee%@48، collect_fee_mode@484، fee_version@486):

| المجمع | النوع (owner program) | token X/A mint | token Y/B mint | تفاصيل أخرى مقروءة |
|---|---|---|---|---|
| `6WgCjNzuV4r3jXSiF3ge8oFnvKFpuKa7Q8sgncTCwBhw` | DLMM — owner `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`، disc `[33,11,49,98,181,101,177,13]` ✓ يطابق `DLMM_LB_PAIR_DISC` | `5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC` | `So11111111111111111111111111111111111111112` (WSOL) | len ‏904؛ active_id ‏−534 (اليوم)؛ bin_step ‏100؛ status ‏0؛ collect_fee_mode ‏0 |
| `7FZSueLX1r2T6vx8jzHyGfG4QH27JfYhrU7LehjVEbHS` | DAMM v2 (Meteora cp-amm) — owner `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG`، disc `[241,154,109,4,17,177,109,188]` | `5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC` | `So11111111111111111111111111111111111111112` (WSOL) | len ‏1112؛ cliff_fee_numerator ‏10,000,000؛ protocol_fee ‏20%؛ collect_fee_mode ‏1؛ fee_version ‏1؛ pool_status ‏0 |

**التوكن الوسيط المشترك بين الساقين مؤكد بالفكّ على
السلسلة:** `5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC`
هو الطرف غير WSOL في المجمعين معًا. نفس التطابق يظهر في
مدخلات اكتشاف التشغيلتين اللاحقتين المحفوظتين
(17:23 و17:54): كلاهما يسجّل المجمعين باسم **PLAY-SOL**
وبنفس الـ token_x/token_y.

**حلّ هوية التوكن الوسيط:**

| الحقل | القيمة | المصدر |
|---|---|---|
| Mint | `5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC` | فكّ المجمعين على السلسلة (أعلاه) |
| Symbol | **PLAY** | DexScreener-by-mint (أدناه) + اسم الزوج PLAY-SOL في اكتشاف التشغيلات |
| Name | **Playmint** | DexScreener-by-mint: `baseToken.name` = "Playmint"، `symbol` = "PLAY" (استعلام 2026-12-24) |
| Decimals | **6** | قراءة mint على السلسلة (offset ‏44) في هذه المهمة: 6؛ supply ‏997,953,674,583,509 ‏وحدة خام |
| Token program | **SPL Token الكلاسيكي** `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` | مالك حساب الـ mint على السلسلة؛ len ‏82 = بلا أي إضافات Token-2022 ⇒ لا رسوم تحويل T22 ممكنة بنيويًا (مهم للقسم 4) |
| النوع | عملة ميموية/تداولية صغيرة السيولة (تصنيف بالقرينة — انظر أدناه) | سيولة المجمعين ~13–47k$ وparity الزوج حول SOL في اكتشاف التشغيلات؛ فئة discover: PLAY-SOL مدرج trending بعمر ~27.6 ساعة في تشغيلة 17:23 |

مصدر DexScreener (استُعلم في هذه المهمة، 2026-12-24):
أول زوج مُعاد لـ mint ‏`5UPruf...` هو مجمع DAMM نفسه
(`7FZSueLX...`، dexId ‏meteora):
https://dexscreener.com/solana/7fzsuelx1r2t6vx8jzhygfg4qh27jfyhru7lehjvebhs

**مطابقة عددية مع `leg1_out_raw` (حساب معروض):**

```
leg1_out_raw (16:29) = 2,350,200,168 وحدة خام PLAY
decimals(PLAY) = 6  ⇒  2,350,200,168 / 10^6 = 2,350.200168 PLAY
```

فحص اتساق تقريبي (ليس اقتباسًا): سعر الزوج في اكتشاف
التشغيلتين اللاحقتين ~4.1e-6 SOL/PLAY (4.117e-6 عند
17:23؛ 5.07e-6 في 17:54) — ‏2,350.2 × ‏4.1e-6 ≈ 0.00965
SOL، وهو قريب من الناتج النهائي 0.009701564 SOL بعد
الساق الثانية، بما يتوافق مع خسارة إجمالية صغيرة نسبيًا
(−2.98%) وليس خطأً فادحًا في الـ decimals. لو كان
decimals ‏9 لكان الناتج 2.35 PLAY فقط (≈0.0000096 SOL)
— مستحيل مع `leg2_out` المُصدَر. إذن decimals ‏6
متسق مع كل الأرقام المُصدَرة.

### 2.ج) توكنا دورتي SPFA المرفوضتين

كلتاهما دورات WSOL → توكن → WSOL من مجمع DLMM واحد
للساقين بنفس المجمع (مسار SPFA ثنائي الساق على مجمع
واحد)، رُفضتا لعدم كفاية سيولة BinArray الاتجاهية،
و`optimal_loan_raw: 0`:

| الدورة | التوكن الوسيط (mint كامل) | اسم/رمز محلول | Decimals + البرنامج | المجمع | دليل |
|---|---|---|---|---|---|
| ‏1 (انتشار API مقدّر ~4118bps) | `6dC6bNpqqxgsdNPofHme2cCdfAsyu2P95x3pdHtApump` | **Lear / LEAR** | 6 + **Token-2022** (`TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb`)، len ‏390 (إضافات موجودة) | DLMM `928XhExeqyuKA6GZMK1aiWSQJwXTZEKWm1vAoM9TSVPn` (token_x = LEAR، token_y = WSOL؛ active_id ‏−490 اليوم؛ bin_step ‏125؛ collect_fee_mode ‏1) | On-chain: سلاسل TokenMetadata داخل حساب الـ mint نفسه: `"Lear"`، `"LEAR"`، URI ‏`https://meta.uxento.io/data/56081425-e625-45fc-a035-e21667cc1ab9` + DexScreener `name="Lear", symbol="LEAR"` (أول زوج: مجمع `Em52UHb...`): https://dexscreener.com/solana/em52uhbtvydscdsywlhvdbq5933xuswr6gbjkehquj1b + اسم الزوج LEAR-SOL في اكتشاف التشغيلتين. **لاحظ:** نهاية الـ mint بـ `pump` وحدها ليست دليل اسم — الاسم هنا من metadata على السلسلة وDexScreener، وادعاء «أصل pump.fun» يبقى **استنتاجًا** غير مثبت بالمصادر أعلاه |
| ‏2 (انتشار API مقدّر ~3092bps) | `HoYZYZFAvEZrGoKKJKSiCNTBAJu1uYGzBMMdVwd4ZPAD` | **zpad / ZPAD** | 6 + **SPL كلاسيكي** (len ‏82) | DLMM `AHLqPkHuscTqiGjV42bEjt9rsxovUp2oibPGv3keJRmo` (فكّ في هذه المهمة: token_x = ZPAD، token_y = WSOL؛ active_id ‏−427 اليوم؛ bin_step ‏160؛ collect_fee_mode ‏0) | DexScreener `name="zpad", symbol="ZPAD"` (استعلام 2026-12-24) + اسم الزوج ZPAD-SOL في اكتشاف التشغيلات (pair_key ‏`HoYZ.../So111...`) |

**ملاحظة Token-2022 عن LEAR (مهمة للتحقق):** حساب الـ
mint لـ LEAR يملكه برنامج Token-2022 وطوله 390 بايت
(إضافات موجودة) ويحتوي TokenMetadata (الاسم/الرمز/URI
مقروءة أعلاه). **مجموعة الإضافات الدقيقة** (transfer-fee
config/amount، transfer hook، non-transferable،
confidential transfer…) **لم تُفكّك بنجاح موثّق في هذه
المهمة** (محاولة TLV يدوية أعطت محاذاة غير موثوقة —
أُبقيت موسومة «غير محلولة» بدل تأكيد مخترع). أثره
العملي صفر على الحكم: الدورة رُفضت قبل أي اقتباس مكتمل
بسبب نقص سيولة BinArray، والمسبار fail-closed أمام أي
شروط T22 غير مجلوبة. أي رسوم تحويل T22 لـ LEAR =
**غير مُصدَرة وغير مُتحقق منها** (انظر القسم 4).

### 2.د) توكنات الرسم البياني (Graph) — الـ 11 توكنًا

- **حقيقة 16:29 المُصدَرة:** `unique_tokens_in_graph: 11`،
  `total_directed_edges_in_graph: 22`، كل الـ 11 عقدة في
  SCC حلقية واحدة، ‏0 مقصوصة.
- **قائمة الـ 11 mint حرفيًا غير موجودة في تقرير 16:29،
  وسجل stdout الخاص بها اتكتب فوقه** بتشغيلة 17:54
  (الملف الحالي `runtime-readonly.stdout.log` أحدث من
  16:29). بحثت في: `runtime-readonly.stdout.log` (تشغيلة
  لاحقة)،
  `runtime-readonly.20261224-ata-zero-known.stdout.log`
  (تشغيلة 17:23، UTF-16، ‏13 توكنًا/26 حافة — أرقام
  مختلفة عن 16:29)، `data/arbitrage.db` (صفوف 13:36
  بسلوتس أقدم 485376403–485416168 — ليست 16:29).
  **الحكم الصادق: قائمة الـ 11 توكنًا الخاصة بـ 16:29
  غير قابلة للاسترداد من الآثار المتاحة.** لا تُخترع.
- ما هو مؤكد أنه داخل/حول رسم 16:29 من تقرير الجولة
  نفسها (عناوين حرفية):

| Mint | Symbol/Name | Decimals | البرنامج | التصنيف (قرينة موسومة) |
|---|---|---|---|---|
| `So11111111111111111111111111111111111111112` | SOL (WSOL) | 9 | SPL كلاسيكي | عملة رئيسية (coin) — مرساة كل الدورات |
| `5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC` | PLAY / Playmint | 6 | SPL كلاسيكي | توكن تداولي صغير/ميموي (استنتاج من السيولة والعمر والفئة) |
| `6dC6bNpqqxgsdNPofHme2cCdfAsyu2P95x3pdHtApump` | LEAR / Lear | 6 | Token-2022 | توكن جديد (فئة discover: new، عمر ~12.7 ساعة عند 17:23) |
| `HoYZYZFAvEZrGoKKJKSiCNTBAJu1uYGzBMMdVwd4ZPAD` | ZPAD / zpad | 6 | SPL كلاسيكي | توكن تداولي صغير (استنتاج) |

  بقية الـ 7 عقد لم تُسمَّ في أي مصدر متاح. في تشغيلة
  17:23 (13 توكنًا) ظهرت أيضًا أسماء مثل USDC
  (`EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v`، ‏6
  decimals، عملة مستقرة) وشخصيات أخرى (ANT، ZEC،
  OPENAI...) داخل trending — لكنها **ليست** قائمة 16:29
  ولا يُجزم بعضويتها فيها.

### 2.هـ) أزواج Trending العشرون

- **16:29:** العدد فقط مُصدَر (`trending_discovery: 20`)؛
  القائمة نفسها غير موجودة في تقرير الجولة وسجلها
  اتكتب فوقه. **غير قابلة للاسترداد لتلك الجولة.**
- **قائمة 17:23 الكاملة مُصدَرة** في السجل UTF-16
  المحفوظ (`trending_discovery` بطول 20) — تُعرض هنا
  **كمصدر corroboration لاحق موسوم بجلاء**، وليست
  قائمة 16:29:

| # | الاسم (كما في السجل) | pair_key (mint/mint) |
|---|---|---|
| 1 | LEAR-SOL | `6dC6bNpqqxgsdNPofHme2cCdfAsyu2P95x3pdHtApump/So11111111111111111111111111111111111111112` |
| 2 | PLAY-SOL | `5UPrufCVfQRnBzpsUxzBmG9iCWLRmhM9VU1UHKJdhdqC/So11111111111111111111111111111111111111112` |
| 3 | WSOL-USDC | `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v/So11111111111111111111111111111111111111112` |
| 4 | SINGULARITY-ANT | `92qcsw2SDMN46NSgojZgNQTh6aySkwWUjZzu6NDkTwYh/ANTBTZQ1EUuTxUs3tfeampxdqTWPHmwyJmcWj4xoAyNe` |
| 5 | ZEC-ZPAD | `A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS/HoYZYZFAvEZrGoKKJKSiCNTBAJu1uYGzBMMdVwd4ZPAD` |
| 6 | ANT-USDC | `ANTBTZQ1EUuTxUs3tfeampxdqTWPHmwyJmcWj4xoAyNe/EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v` |
| 7 | OPENAI-CLANKER | `F8mgpdnore7BpgzNuQPizTfasCGpmYW1YwSiybeVvqGK/PreweJYECqtQwBtpxHL171nL2K6umo692gTm7Q3rpgF` |
| 8 | Qavvi-SOL | `F1GWmp725bKSEuMkc2sqiMyrzR3WqdbsGsmYoR1mpump/So11111111111111111111111111111111111111112` |
| 9 | USDC-BIRB | `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v/G7vQWurMkMMm2dU3iZpXYFTHT9Biio4F4gZCrwFpKNwG` |
| 10 | WSOL-NETCHY | `2dSSA3yXmQ2s6nWCMGVa9X2PPrbsWonLkB7MiqxFrLBv/So11111111111111111111111111111111111111112` |
| 11 | ZEC-Sophisticat | `A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS/FabCmrSGF1TFf9FzYpvEwi4Ugftn5E7Nfred3nJWRCAT` |
| 12 | WSOL-PUMP | `So11111111111111111111111111111111111111112/pumpCmXqMfrsAkQ5r49WcJnRayYRqmXz6ae8H7H9Dfn` |
| 13 | hSOL-PLEDGY | `E4wBTD7sWMYS1NihTuFkpJsEb9rKW5BswfhvystVhjKQ/he1iusmfkpAdwvxLNGV8Y1iSbj4rUy6yMhEA3fotn9A` |
| 14 | Pilly-SOL | `5b5prUum7FHfEhbsAkv2Y5SLxNu8xsg9p6PNhJ2kpump/So11111111111111111111111111111111111111112` |
| 15 | cbBTC-SOL | `So11111111111111111111111111111111111111112/cbbtcf3aa214zXHbiAZQwf4122FBYbraNdFqgw4iMij` |
| 16 | ANT-SA | `ANTBTZQ1EUuTxUs3tfeampxdqTWPHmwyJmcWj4xoAyNe/JB73qUVGVZ8EFbEnvAMp5ypfBDSPxrBFR4jRob7BJGqC` |
| 17 | WSOL-PUMPC | `CyUCqup5nzXtQzV2i5SKa5ah7213WgUB3UFau2gEdudT/So11111111111111111111111111111111111111112` |
| 18 | OPENAI-USDC | `EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v/PreweJYECqtQwBtpxHL171nL2K6umo692gTm7Q3rpgF` |
| 19 | WBTC-BIT | `3NZ9JMVBmGAqocybic2c7LQCJScmgsAZ6vQqTDzcqmJh/569Km53Gy6mgr5fvDAfFJS7WP2gnk6C5df1LzB92Dbit` |
| 20 | zANT-ZEC | `6beEYCVeDAYhyPJYDt6rXz7KUEfhsTyUh5aAxUmaP4Bv/A7bdiYdS5GjqGFtxf17ppRHtDKPkkRqbKtR27dxvQXaS` |

---

## 3) الحسابات (ACCOUNTS)

كل حساب في معاملة Tx V1 غير الموقّعة للمسار الأفضل
(Kamino borrow ← DLMM swap ← ‏DAMM v2 swap ← Kamino
repay). الحالة: **VERIFIED** = من آثار التشغيلة/ثوابت
الكود/قراءة على السلسلة في هذه المهمة؛ **DERIVED** =
اشتقاق PDA موصوف ومُتحقق الوجود حيث ذُكر؛ **NOT EMITTED**
= غير موجود في آثار 16:29 المتاحة.

### 3.أ) البرامج (Programs)

| البرنامج | العنوان الكامل | الدور | الحالة + مصدر |
|---|---|---|---|
| Kamino KLend | `KLend2g3cP87fffoy8q1mQqGKjrxjC8boSyAYavgmjD` | المقرض الوحيد (flash borrow/repay) | VERIFIED — `policy.rs:22` + owner احتياطي Kamino على السلسلة |
| Meteora DLMM (lb_clmm) | `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo` | الساق 1 (Swap2) | VERIFIED — `policy.rs:16` + owner مجمعي PLAY/LEAR/ZPAD على السلسلة |
| Meteora DAMM v2 (cp-amm) | `cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG` | الساق 2 (Swap2) | VERIFIED — `policy.rs:19` + owner مجمع PLAY على السلسلة. **ليس Raydium** |
| SPL Token (كلاسيكي) | `TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA` | تحويلات WSOL وPLAY وZPAD | VERIFIED — `main.rs:54` + مالك الـ mints + برنامج توكن احتياطي Kamino |
| Token-2022 | `TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb` | مالك mint ‏LEAR فقط في هذه الجولة | VERIFIED (مالك على السلسلة) — لا دور له في المسار الأفضل (PLAY كلاسيكي) |
| Associated Token Account | `ATokenGPvbdGVxr1b2hvZbsiqW5xWH25efTNsLJA8knL` | إنشاء ATA ‏idempotent عند الحاجة | VERIFIED من الكود — `tx_builder.rs:535`، `decode.rs:850` |
| System | `11111111111111111111111111111111` | تمويل إنشاء ATA + رسوم | قياسي (يظهر كمالك PDAs أدناه على السلسلة) |
| Memo (Anchor SPL) | `MemoSq4gqABAXKb96qnH8TysNcWxMyWCqXgDLGmfcHr` | حساب إلزامي في DLMM swap2 | VERIFIED من الكود — `main.rs:4819` |
| Instructions sysvar | `Sysvar1nstructions1111111111111111111111111` | فحص introspection لدى Kamino (borrow index) | VERIFIED من الكود — `tx_builder.rs:10` |

ثوابت SDK المثبتة للمقارنة (`arbitrage-lab/sdk-pins.json`،
تحقق 2026-12-23): `@meteora-ag/dlmm` ‏1.9.17،
`@meteora-ag/cp-amm-sdk` ‏1.6.0،
`@kamino-finance/klend-sdk` ‏14.1.1. «Observed» ≠
«verified» — التثبيتات أعلاه مذكورة للشفافية، ولم تُشغَّل
مقارنة SDK تفاضلية في هذه المهمة (القسم 7).

### 3.ب) حسابات Kamino (السوق/السلطة/الاحتياطي/الخزائن)

| الحساب | العنوان الكامل | الدور | الحالة |
|---|---|---|---|
| Lending market | `7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF` | سوق KLend الذي يحتوي الاحتياطي | VERIFIED — مقروءًا من offset ‏32 داخل حساب الاحتياطي على السلسلة في هذه المهمة |
| Market authority PDA | `9DrvZvyWh1HuAoZxvYWMvkf2XCzryCpGgHqrMjyDWpmo` | سلطة السوق الموقّعة داخليًا على السقوك | DERIVED (seeds: `["lma", lending_market]` تحت KLend؛ bump ‏248 في اشتقاق هذه المهمة) + **وجوده على السلسلة مُتحقق** (owner = System، lamports ‏1482568367) |
| Reserve (WSOL) | `d4A2prbA2whesmvHaL88BH6Ewn5N4bTSU2Ze8P6Bc4Q` | حساب الاحتياطي المُقترَض منه | VERIFIED (كود + سلسلة) — انظر القسم 2.أ |
| Reserve liquidity (supply) vault | `GafNuUXj9rxGLn4y79dPu6MHSuPWeJR6UtTWuexpGh3U` | خزنة سيولة/إيداع الاحتياطي (مصدر القرض) | VERIFIED — مقروءًا من offset ‏160 على السلسلة. (في ترتيب حسابات borrow/repay بالكود: `supplyVault`) |
| Fee vault | `3JNof8s453bwG5UqiXBLJc77NRQXezYYEBbk3fqnoKph` | خزنة تحصيل رسوم الوميض/المحيل | VERIFIED — مقروءًا من offset ‏192 على السلسلة |
| Referrer (×2، None) | حساب برنامج KLend نفسه كـ None placeholder | مرجع اختياري غائب | VERIFIED من ترتيب الكود — `tx_builder.rs:639-703` (موثق في `KAMINO-FLASH-LOAN-VERIFICATION.md`) |
| User transfer authority | **غير مُسمّى** (لا محفظة في وضع read-only) | الموقّع المقصود في البناء غير الموقّع | NOT EMITTED — التشغيلة بلا موقّع؛ البناء التشخيصي يستخدم payer/transfer-authority داخليًا غير مُصدَر عنوانه في تقرير 16:29 |

ترتيب حسابات تعليمتي borrow/repay (12 حسابًا، متماثلتان —
موثق كودًا): userTransferAuthority (signer)،
lendingMarketAuthority PDA، lendingMarket، reserve،
reserveLiquidityMint، supplyVault، userDestination/Source
ATA، feeVault، referrer(None)×2، instructions sysvar،
tokenProgram. ‏Repay يحمل المبلغ الأصلي + borrow index
ديناميكي (يُعاد حسابه بعد أي إنشاءات ATA).

### 3.ج) مجمعات المسار الأفضل وخزائنها وتبعياتها

| الحساب | العنوان الكامل | الدور / الملكية | الحالة |
|---|---|---|---|
| DLMM pool (الساق 1) | `6WgCjNzuV4r3jXSiF3ge8oFnvKFpuKa7Q8sgncTCwBhw` | LbPair ‏PLAY/WSOL — owner DLMM | VERIFIED (سلسلة، هذه المهمة). ‏33 حسابًا فريدًا في رسالة V1 المبنية — العدد الكلي مُصدَر، القائمة الحرفية غير مُصدَرة |
| DLMM reserve_x (PLAY) | `5QUCespPfCta188yxrHYNrMoqJpXJxCedYiJrGbFHyuX` | خزنة PLAY داخل المجمع (token account، mint ‏PLAY ‏6 dec) | VERIFIED — offset ‏152 على السلسلة |
| DLMM reserve_y (WSOL) | `ASLGbdjN6V2ZneyzX5mMEGNtvBh8tPwQ7fH7eGCXeWF4` | خزنة WSOL داخل المجمع (mint ‏WSOL ‏9 dec) | VERIFIED — offset ‏184 |
| DLMM oracle | `8a3jxF7Bw5pKEM8HVM3h8vy6MHhHUg1ZQ7NL9mWDUijw` | Oracle تقلب/السعر للمجمع | VERIFIED — offset ‏552 على السلسلة (اليوم) |
| DLMM bin array (الحالة الحالية) | `9Ruug6KmDmC1qAyT7StNyxL7nJMpfejBvQj1hSNiCJw3` | BinArray للفهرس ‏−8 (active_id ‏−534 اليوم ⇒ ‏⌊−534/70⌋ = ‏−8) — owner DLMM | DERIVED (seeds: `["bin_array", lb_pair, i64_le(-8)]`؛ bump ‏250) + **وجوده مُتحقق على السلسلة**. ⚠ عند اقتباس 16:29 عُبر ‏bin واحد (مُصدَر) لكن **عنوان/فهرس الـ bin array الدقيق وقتها NOT EMITTED** — القيمة أعلاه للحالة اليوم فقط |
| DLMM bitmap extension | placeholder = برنامج DLMM نفسه | مطلوب فقط خارج النافذة المضمّنة ‏−512..511؛ فهرس ‏−8 داخل النافذة | VERIFIED سلوك كود — `main.rs:4897-4917` (بدون extension يُمرَّر program id) |
| DLMM event authority PDA | `D1ZN9Wj1fRSUQfCjhvnu1hqDMT7hzjzBBpi12nVniYD6` | ‏`__event_authority` تحت DLMM (bump ‏255) | DERIVED + وجود مُتحقق على السلسلة |
| DAMM v2 pool (الساق 2) | `7FZSueLX1r2T6vx8jzHyGfG4QH27JfYhrU7LehjVEbHS` | Pool ‏PLAY/WSOL — owner cp-amm | VERIFIED (سلسلة، هذه المهمة) |
| DAMM token_a vault (PLAY) | `9RuVjaNpABxzjxc4DHj31CgpYZJktESX1rMUCzJMV6Qj` | خزنة A (mint ‏PLAY ‏6 dec) | VERIFIED — offset ‏232 على السلسلة |
| DAMM token_b vault (WSOL) | `3rpMHf5fpRZcjCnNh4CTDpwG9tjz5w9CSg1A3gEc28Tf` | خزنة B (mint ‏WSOL ‏9 dec) | VERIFIED — offset ‏264 |
| DAMM pool authority | `HLnpSz9h2S4hiLQ43rnSD9XkcUThA7B8hQMKmDaiTLcC` | سلطة المجمع ( PDA ثابت بالكود) | VERIFIED من الكود — `main.rs:4820` |
| DAMM event authority PDA | `3rmHSu74h1ZcmAisVcWerTCiRDQbUrBKmcwptYGjHfet` | ‏`__event_authority` تحت cp-amm (bump ‏255) | DERIVED + وجود مُتحقق على السلسلة |

ترتيب Metas الساق 1 (DLMM swap2، `main.rs:4919-4958`):
pair(w)، bitmap_ext(w)، reserve_x(w)، reserve_y(w)،
input_ATA(w)، output_ATA(w)، token_x(ro)، token_y(ro)،
oracle(w)، program(ro)، payer(signer)، token_program_x(ro)،
token_program_y(ro)، memo(ro)، event_authority(ro)،
program(ro)، [hook slices إن وُجدت]، bin arrays (w)
بالترتيب الاتجاهي.

ترتيب Metas الساق 2 (DAMM v2 swap2، `main.rs:4961-4973`):
pool_authority(ro)، pool(w)، input_ATA(w)،
output_ATA(w)، token_a_vault(w)، token_b_vault(w)،
token_a(ro)، token_b(ro)، payer(signer)،
token_program_a(ro)، token_program_b(ro)، program(ro)،
event_authority(ro)، program(ro).

### 3.د) حسابات توكن المستخدم (ATAs) والسياق العام للمعاملة

| الحساب | العنوان | الدور | الحالة |
|---|---|---|---|
| User/source WSOL ATA (وجهة القرض ومصدر الساق 1) | **غير مُصدَر** | ‏ATA الموقّع المقصود لعملة WSOL ‏9 dec — اشتقاقه: PDA ‏[owner, SPL Token, WSOL] تحت ATA program | NOT EMITTED في آثار 16:29 (لا محفظة مستخدمة أصلًا في read-only؛ وجوده غير مُتحقق — وهذا أصل افتراض «أسوأ حالة ATA» في القسم 4) |
| Intermediate PLAY ATA | **غير مُصدَر** | ‏ATA لعملة PLAY ‏6 dec (مخرج الساق 1 ومدخل الساق 2) | NOT EMITTED (نفس السبب) |
| Destination WSOL ATA | نفس حساب مصدر WSOL (دورة مغلقة) | مستقبِل ناتج الساق 2 ومصدر سداد Kamino | NOT EMITTED (نفس السبب) |
| Jito tip account | — | تلميح ‏0 مطبق في هذه الجولة (`non-positive profit before tip`) فلا حساب تلميح مفعّل في الأثر | VERIFIED غيابًا من القرار المُصدَر؛ أرضية p50 ‏1064 لامبورت مُصدَرة كمعلومة فقط |
| Priority fee (V1) | **داخل إعدادات الرسالة** (إجمالي lamports في message config) | ‏18000 لامبورت مُصدَرة في إعدادات رسالة V1 المبنية | VERIFIED من تقرير الجولة (Tx V1 ‏0x81، بلا ALT، 6 تعليمات، 33 حسابًا فريدًا، رسالة 1301 بايت) |
| Recent blockhash | **غير مُصدَر** | ‏Blockhash حديث في الرسالة غير الموقّعة | NOT EMITTED في تقرير 16:29 (لا قيمة له ولا يحتاجها التحليل — لم تُبث المعاملة أصلًا) |
| Compute budget | حد ‏450000 وحدة (من سطر المحاكاة: «123337 من 450000») | سقف CU في البناء التشخيصي | VERIFIED من تقرير الجولة |

### 3.هـ) حسابات مجمعي دورتي SPFA

| المجمع | العنوان الكامل | النوع | token_x / reserve_x | token_y / reserve_y | BinArray حالي مشتق (DERIVED، اليوم) |
|---|---|---|---|---|---|
| LEAR DLMM (hop 1) | `928XhExeqyuKA6GZMK1aiWSQJwXTZEKWm1vAoM9TSVPn` | DLMM (سلسلة، هذه المهمة) | LEAR `6dC6...pump` / reserve `HzPK2U2amWoGiQnPHXAAw658sREn3PnnSVM46diqMKkp` | WSOL / reserve `5SzzyJQoNn3YnhbrbMmEoXycGfgANeA9wnWiY48WFHK6` | active ‏−490 ⇒ فهرس ‏−7 ⇒ `3kodD2yTsF31pyPFgavmEd9Z9S2qspwUhPVGdDMxjcja` (اشتقاق PDA؛ وجوده لم يُفحص في هذه المهمة) |
| ZPAD DLMM (hop 1) | `AHLqPkHuscTqiGjV42bEjt9rsxovUp2oibPGv3keJRmo` | DLMM (سلسلة، هذه المهمة) | ZPAD `HoYZ...ZPAD` / reserve `947THE9xkp1YiF3355x8z7CjytEt2Ax5zQsHK2qFmtte` | WSOL / reserve `4kWN4sVubkARA7U1n538KV8o1yGDdiu7HdoPJdBnZwSt` | active ‏−427 ⇒ فهرس ‏−7 ⇒ `9ZGXUNgPWk8zAXZNLHTAGizf4LN1YeEQaBMydRzgQWm1` (اشتقاق؛ وجوده لم يُفحص هنا) |

في تشغيلة 17:23 يظهر مجمع DLMM ثانٍ لـ LEAR اسمه
`Em52UHbTVYdsCdSYwLhVDBQ5933xuSWR6gBJkehqUJ1b` (الساق
الأولى في دورة تلك التشغيلة) — ذُكر للسياق فقط، دوره
ليس من جولة 16:29.

**قاعدة البيانات كشاهد مستقل أقدم:** `data/arbitrage.db`
يحتوي 15 صف `route_evaluations` للزوج PLAY نفسه
(سلوتس 485376403–485416168، ختم 13:36) كلها سالبة
(صافي ‏−260,443 إلى ‏−384,233 بلا ATA) وصفّي
`simulations` (منهما خطأ مطابق ‏`InstructionError[5,Custom{1}]`
بـ 117142 CU) — يؤكد النمط لا أرقام 16:29 نفسها.

---

## 4) الخصومات/الرسوم بندًا بندًا (DEDUCTIONS/FEES)

الأصل: قرض **L = 10,000,000 وحدة خام** (= 0.01 SOL).
كل الأرقام أعداد صحيحة خام بوحدة الاقتراض (WSOL/لامبورت
على 1:1) ما لم يُذكر خلافه. الحسابات التحويلية:
‏SOL = ‏raw ÷ 10^9؛ ‏bps من القرض = ‏raw ÷ ‏10^7 × ‏10000…‏
عمليًا: ‏bps = ‏raw / 1000 عند L ‏= 10^7.

### 4.أ) جدول الخصومات الكامل (16:29، كما هو مُصدَر/مُستنتج موسومًا)

| # | البند | خام (raw) | SOL | %/bps من القرض | الأساس وكيف حُسب | حالة الدليل |
|---|---|---|---|---|---|---|
| 0 | القرض نفسه (أصل لا يُحسب ربحًا أبدًا) | 10,000,000 | 0.01 | 100% | الحد الأدنى `min_loan_lamports` | مُصدَر |
| 1 | **رسم ساق DLMM** (مضمّن داخل الاقتباس — لا يُخصم ثانية) | 227,000 | 0.000227 (بوحدة مدخل WSOL) | 2.27% = **227.0 bps** | رسم ديناميكي وقت الاقتباس على bin واحد (مُصدَر: bins ‏1): ‏227,000 = 10^7 × ‏227/10000 تمامًا بلا بقايا تقريب. الدقة: الرقم المُصدَر نفسه؛ آلية variable-fee الداخلية (ceil على vfc·(acc·step)²/1e11) موثقة بالمصادر في `MAINNET-NEGATIVE...` §5 — لم يُعَد حسابها تفاضليًا من SDK في هذه المهمة | مُصدَر |
| 2 | **رسم ساق DAMM v2** (مضمّن داخل الاقتباس) | 97,996 | 0.000097996 (بوحدة مخرج WSOL) | ≈**100.0 bps** (مُصدَر) | ‏base fee ‏100bps («fee_bps: 100.0» في اكتشاف التشغيلتين؛ cliff_numerator ‏10^7 على السلسلة اليوم). ملاحظة تقريب: الناتج قبل الرسم = 9,701,564+97,996 = ‏9,799,560؛ ‏1% منه = ‏97,995.6 ⇒ الرسم المُصدَر 97,996 = **ceil** ‏(متسق مع تقريب رسم لأعلى على الناتج — اتجاه آمن لطرف التكلفة؛ ملاحظة حسابية لا إثبات داخلي) | مُصدَر + ملاحظة حسابية |
| — | **الناتج النهائي** `final_out` | 9,701,564 | 0.009701564 | 97.01564% | `leg2_out_raw` مُصدَر | مُصدَر |
| — | **الإجمالي بعد رسوم المجمعات** `gross = final_out − L` | **−298,436** | −0.000298436 | **−2.98436% (−298.436 bps)** | سالب **قبل** أي رسوم شبكة/Kamino — الرسوم المجمعة (~327bps بترجمة العملات) تفوق الخلل السعري المتبقي بمرتبة عشرات bps | مُصدَر/مشتق مباشر |
| 3 | **رسم Kamino الوميضي** | 100 | 0.0000001 | 0.001% = **0.1 bps** | `ceil_half_away(L × sf / 2^60)` بحد أدنى 1: ‏(10^7 × 11529215046068 + 2^59) >> 60 = ‏100 — الصيغة في `math.rs:318-339` (تقريب نصف لأعلى على **الرسم نفسه** = اتجاه آمن). الـ sf ‏11529215046068 مُتحقق على السلسلة اليوم (offset ‏4904) — وهو نفس ثابت الكود. `u64::MAX` كان سيعني «معطّل» (FlashLoansDisabled) | مُصدَر + صيغة كود + سلسلة |
| 4 | **رسم الشبكة الأساسي** (لكل توقيع) | 5,000 | 0.000005 | 0.05% = 5 bps | `base_network_fee_lamports` مُصدَر (5000 لامبورت لكل توقيع — ثابت سولانا) | مُصدَر |
| 5 | **رسم الأولوية** (إعلامي في وضع Jito — انظر أدناه) | 18,000 | 0.000018 | 0.18% = 18 bps بالقيمة الاسمية | ‏40,000 microlamports/CU × ‏450,000 CU حد / ‏10^6 = ‏18,000 **تمامًا** — التسوية حسابية دقيقة (450,000 حدّ CU موثق من سطر المحاكاة)، لكن **في وضع Jito الافتراضي الأولوية إعلامية والملزم هو base + min_cu** (`PROFIT-ACCOUNTING-SPEC.md`) — الدليل: لو حُسبت الأولوية لكان `network_costs` ‏4,101,560 لا 4,084,560. لذلك تُعرض هنا ولا تُخصم مرتين | مُصدَر (القيمة) + تسوية (الاستخدام) |
| 6 | **حد CU الأدنى (Jito mode)** | 1,000 | 0.000001 | 0.01% = 1 bp | مكوّن داخل `network_costs_in_borrow_raw` — **استنتاج** من التفكيك بلا باقٍ (البند 8) + افتراضي كود `min_cu_fee` ‏1000 | استنتاج قوي (تطابق عدد صحيح) |
| 7 | **تلميح Jito** | 0 (مُطبق) | 0 | 0% | قرار `strategy_5_jito_bid_decision`: ‏`approved:false`، ‏`reason: non-positive profit before tip`، أرضية p50 ‏1064 لامبورت مُصدَرة (لم تُستخدم). `other_costs_lamports: 23000` = ‏5000+18000 ✓ | مُصدَر |
| 8 | **إيجارات ATA (×2)** — أسوأ حالة: إنشاء ATA جديدين | 2 × 2,039,280 = **4,078,560** | 0.00407856 | 40.7856% = 4078.56 bps | إيجار إعفاء حساب Token ‏165 بايت ×2. **استنتاج لا حقيقة مُقتبسة:** JSON أورد الكليّ 4,084,560 فقط؛ والتفكيك ‏4,084,560 = 4,078,560 + 5,000 + 1,000 تام بلا باقٍ. لا يوجد حقل يقول «ATA count = 2» حرفيًا — يبقى فرضية قوية أدق تفسير وحيد موثق | **استنتاج** (موسوم) |
| 9 | **تكاليف الشبكة بوحدة الاقتراض** `network_costs_in_borrow_raw` (الكلي المُصدَر) | 4,084,560 | 0.00408456 | 40.8456% | ‏= ‏بند 8 ‏(4,078,560) + ‏بند 4 ‏(5,000) + ‏بند 6 ‏(1,000). **الباقي 6,000 = 5,000 + 1,000 غير مفصّل في الـ JSON نفسه** — تفكيكه استنتاج كما أعلاه، ويجب التصريح بذلك | كلي مُصدَر، تفصيل مستنتج |
| 10 | **رسوم تحويل Token-2022** | **0 لبنى المسار** | 0 | 0% | PLAY وWSOL كلاهما SPL كلاسيكي بلا إضافات (len ‏82 على السلسلة) ⇒ لا transfer-fee ممكن بنيويًا في هذا المسار. (SPEC: أي T22 خارجي يُشحن مرة واحدة بوحدة الاقتراض إن لم يكن مضمنًا بالاقتباس — هنا لا ينطبق). أما LEAR (T22) فدورته رُفضت قبل الاقتباس ورسومها **غير مُصدَرة/غير مُتحقق منها** | مُتحقق بنيويًا للمسار الأفضل؛ غير محسوم لـ LEAR |

**التسوية الكاملة (إضافة معروضة):**

```
gross              = -298,436
- network_costs    = -4,084,560      (يشمل 2×ATA + 5,000 + 1,000)
- kamino_fee       =       -100
- jito_tip         =          0
= net_profit_raw   = -4,383,096 raw  (= -0.004383096 SOL، -43.83096%)
```

حصص الخسارة الصافية: تكاليف الشبكة 93.19% (منها إيجارات
ATA ‏93.05% من الصافي وحده)، الإجمالي السالب بعد رسوم
المجمعات 6.81%، Kamino ‏0.0023%. «Gross > 0 ليس ربحًا» —
وهنا حتى الـ gross سالب. شرط الربحية (صافي > 0 و≥
`required_net_profit_raw` = حد سياسة + هامش أمان) غير
مستوفًى بأي مقياس، وقيمة البوابة نفسها غير مقروءة في
الجولات (لا أثر لها على الحكم لأن كل الصافيات سالبة بعمق).

**ملاحظة سياسة محدثة (مهمة زمنيًا):** تفكيك 16:29 أعلاه
هو سلوك ذلك الثنائي (بناء 16:12). لاحقًا في نفس اليوم
صُحّح حساب ATA من PnL إلى متطلب تمويل منفصل
(إيجار قابل للاسترداد لا تكلفة مستهلكة —
`PROFIT-ACCOUNTING-SPEC.md` الحالي)، وتشغيلة 17:23
أصدرت `network_costs_in_borrow_raw: 6,000` وصافي
‏−340,502 لنفس الزوج بلا ATA. الإصلاح لا يقلب أي حكم
(القسم 4.ب).

### 4.ب) دفتر «بدون ATA» (تحليل الحساسية التشخيصي — ليس ربحًا قابلًا للتنفيذ)

سيناريوهات من `PROFIT-WITHOUT-ATA-RENT-2026-12-24.md`
(أعيد حسابها مستقلًا هنا من الحقول الخام وتطابقت):

| السيناريو | ما حُذف | الحساب | الصافي (raw) | SOL | % من القرض | رابح؟ |
|---|---|---|---|---|---|---|
| كما هو (16:29) | — | −298,436 − 4,084,560 − 100 | −4,383,096 | −0.004383096 | −43.83096% | لا |
| **S1 — حذف إيجاري ATA فقط** ⭐ (الأكثر دفاعًا) | 4,078,560 | −4,383,096 + 4,078,560 | **−304,536** | −0.000304536 | **−3.04536%** | **لا** |
| S2 — حذف كل تكاليف الشبكة (حدّ أعلى نظري) | 4,084,560 | −4,383,096 + 4,084,560 | −298,536 | −0.000298536 | −2.98536% | لا |

S2 يحذف تكاليف شبكة حقيقية غير قابلة للاسترداد (أساس +
حد CU) فهو حدّ حساسية أعلى لا دفتر بدون ATA صافي — لا
يُسوَّق ربحًا أبدًا. التفسير (A) «ATA موجودة مسبقًا ⇒
S1 دفتر تنفيذ حقيقي» مشروط بتحقق على السلسلة من وجود
ATA لمحفظة منفذة — **لم يُتحقق في أي جولة** (لا محفظة).

**الاتجاه العكسي** (DAMM ← DLMM، نفس الحد الأدنى):
صافي مُصدَر ‏−4,436,314 مع ATA. مكوّناته غير مُصدَرة،
فأرقام بدون ATA له **مشروطة فقط** (لو تساوت الشبكة/
الوميض): S1 ‏−357,754 / حدّ S2 ‏−351,754 — وسالبة حتى
بالحدّ الأعلى (−4,436,314 + 4,084,560 = −351,754 < 0).
لا انقلاب في أي اتجاه.

**حسب الحجم** (إيجار ATA ثابت لا يعتمد على الحجم،
فالإضافة ثابتة لكل صف):

| حجم القرض | مع ATA (مُصدَر) | S1 بدون ATA ‏(+4,078,560) | S2 ‏(+4,084,560) | ينقلب؟ |
|---|---|---|---|---|
| 0.01 SOL ‏(10,000,000) | −4,383,096 | −304,536 | −298,536 | لا |
| 0.1 SOL ‏(100,000,000) | −7,101,406 ‏(−0.007101406 SOL) | −3,022,846 ‏(−0.003022846 SOL) | −3,016,846 | لا |
| 128.63 SOL ‏(128,630,909,906 = الحد الأقصى القابل للوصول) | −67,848,523,871 ‏(−67.848523871 SOL) | −67,844,445,311 ‏(−67.844445311 SOL) | −67,844,439,311 | لا (بفارق ~67.8 SOL) |

المنحنى الكامل بين النقاط غير مُصدَر (لا `curve[]`)؛
النص المُصدَر «كل الأحجام أكبر أسوأ» + اختيار الحد
الأدنى في الاتجاهين يكفي للجواب: الحد الأدنى هو الأفضل
أصلًا، وحذف ثابت 0.00408 SOL لا يغيّر إشارة أي نقطة.

### 4.ج) ملاحظات تقريب (Rounding) — فحص اتجاهات

| العملية | الاتجاه | الحكم |
|---|---|---|
| رسم Kamino: ‏(L·sf + 2^59) >> 60، حد أدنى 1 | نصف لأعلى على **التكلفة** | ✅ آمن (لا floor على تكلفة) — `math.rs:330-334` |
| رسم DAMM ‏97,996 مقابل ‏97,995.6 | ceil متسق | ✅ ملاحظة حسابية (لا يوجد floor مُثبت على تكلفة) |
| رسم DLMM ‏227,000 | بلا بقايا (مضبوط بـ bps) | ✅ لا تقريب مخفي عند هذا الحجم |
| تحويل lamports ↔ raw (WSOL 9dec) | 1:1 تام | ✅ بلا فقد |
| أي floor مطبق على تكلفة؟ | لم يُرصد في هذا المسار | لا مخالفة مُثبتة؛ الفحص التفاضلي الكامل ضد SDK المثبت لم يُشغَّل في هذه المهمة (القسم 7) |

---

## 5) لماذا النتيجة سالبة؟

الإجمالي بعد رسوم المجمعات سالب أصلًا (−298,436 ≈
−298bps): رسوم الساقين (~327bps مجتمعة بترجمة العملات)
تفوق أي خلل سعري متبقٍ بمرتبة عشرات bps — فلا «near
miss» ابتلعتها رسوم الشبكة. أسوأ-حالة إيجارات ATA
‏(4,078,560) تضخّم الخسارة عند الحد الأدنى لكن حذفها لا
يعبر بالصافي صفرًا أبدًا. وبوابات الأهلية (انتشار لقطة
6>0، نقص سيولة BinArray، 20 حساب مسار مفقود) كانت
ستحجب أي مرشح أصلًا قبل وصول ATA إلى أي قرار.

## 6) سياق التشغيلة الكامل (مختصر، بمصادرها)

- **القمع:** اكتشاف ‏9979 مجمعًا (DLMM ‏4 ناجية بعد
  بوابة liveness أسقطت 29؛ DAMM v2 ‏4998؛ Raydium
  قياسي 2653؛ CLMM ‏2324) + ‏trending ‏20 زوجًا. رسم:
  ‏11 توكنًا/22 حافة، ‏2 دورتي SPFA مكتشفتين،
  ‏registry ‏2/0/0 (مكتشفة/مقيّمة/رابحة)،
  ‏`insufficient_bin_liquidity: 2`.
- **اللقطة:** pools عند slot ‏485432698 وBinArrays عند
  ‏485432704 (spread ‏6 > أقصى ‏0 ⇒ `synchronized:false`)،
  `bin_array_batch_consistent:true`، مصدر RPC واحد
  (`SHYFT_API_KEY_DERIVED` وقتها؛ اسم فقط).
- **الاستراتيجيات الست:** مُصدَرة حرفيًا في تقرير
  الجولة §4 (قيمتها «الأفضل» للاستراتيجية 1 ‏2.24e22
  حارسة/غير مهيأة — استنتاج الجولة — ولا تُقدَّم فرصة).
- **المحاكاة:** `InstructionError[5,Custom{1}]`
  ‏(insufficient funds عند `FlashRepayReserveLiquidity`،
  ‏KLend) بعد نجاح DLMM Swap2 وDAMM Swap2 في السجلات؛
  123,337/450,000 CU (27.4%)؛ بناء V1 ‏1301 بايت رسالة
  / ‏1365 كليًا من 4096، ‏6 تعليمات، ‏33 حسابًا فريدًا،
  متوسط بناء ‏260.59µs (100 مرة)؛
  `submission_performed:false`، `broadcast_performed:false`.
- **الأزمنة:** discovery ‏239,645ms (88.7%)،
  pipeline كلي ‏270,282ms داخلي / ‏271,929ms جداري،
  decode ‏5,447ms، optimize ‏125ms.
- **تشغيلات لاحقة للسياق (ليست 16:29):** 17:13 رُفض
  المساران fail-closed لجهالة مكوّن `ata_borrow_raw`
  (0 تقييم، لا سلك)؛ 17:23 بعد تصحيح ATA إلى صفر
  معروف: أفضل صافي −340,502 (شبكة 6,000، Kamino ‏100)،
  spread ‏3>0، ولا رابح. كل الجولات الثلاث: الحكم
  الصفري متماسك.

## 7) المصادر وعدم اليقين

**مصادر لكل توكن (استُعلمت 2026-12-24):**

| التوكن | المصدر | الرابط/القراءة |
|---|---|---|
| PLAY (`5UPruf...`) | DexScreener-by-mint + فكّ المجمعين + mint owner/decimals على السلسلة | https://dexscreener.com/solana/7fzsuelx1r2t6vx8jzhygfg4qh27jfyhru7lehjvebhs (name ‏Playmint، symbol ‏PLAY) |
| LEAR (`6dC6...pump`) | TokenMetadata داخل الـ mint على السلسلة (`Lear`/`LEAR`/URI) + DexScreener + فكّ مجمع `928Xh...` | https://dexscreener.com/solana/em52uhbtvydscdsywlhvdbq5933xuswr6gbjkehquj1b |
| ZPAD (`HoYZ...`) | DexScreener-by-mint + فكّ مجمع `AHLqP...` على السلسلة | name ‏zpad، symbol ‏ZPAD (أول زوج مُعاد: Raydium) |
| WSOL / Kamino | فكّ احتياطي Kamino على السلسلة (market@32، mint@128، vaults، avail@224، decimals@272، token_prog@408، sf@4904) | قراءات هذه المهمة عبر `getAccountInfo` (RPC عام؛ أسماء مفاتيح `.env` فقط — `HELIUS_RPC_URL` كان اسم المختار في تشغيلة 17:13، ولم تُطبع أي قيمة سرية هنا) |

**قراءات RPC المنفذة في هذه المهمة:** `getAccountInfo`
(حسابات المجمعات الأربعة، احتياطي Kamino، الـ mints
الأربعة، PDAs BinArray/EventAuthority/LMA — مع تحقق
وجود لـ PLAY BinArray وEventAuthorityَيه وLMA) +
استعلامات DexScreener-by-mint الثلاثة + قراءة
`data/arbitrage.db` (sqlite read-only) + تحليل سجلات
UTF-8 ‏(17:54) وUTF-16 ‏(17:23). لا كتابة كود، لا بناء،
لا تشغيل للمسبار.

**ما لم يُحلّ / غير مُصدَر (صريحًا):**

1. قائمة الـ 11 توكنًا وقائمة trending العشرين الخاصة
   **بجولة 16:29** تحديدًا — سجلها اتكتب فوقه؛ البحث
   في السجلين الحاليين وقاعدة البيانات لا يعيدها.
2. تفصيل `network_costs_in_borrow_raw: 4,084,560` في
   JSON الأصلي (الكلي فقط) — تفكيك ATA 2× ‏مستنتج
   بتطابق تام لا مُقتبس؛ الباقي 6,000 (5,000+1,000)
   مستنتج كذلك.
3. عنوانا/فهرس BinArray الدقيق وقت اقتباس 16:29
   (عدد الـ bins ‏= 1 مُصدَر، العنوان لا)؛ عناوين
   ATA المستخدم وقيمة الـ blockhash — NOT EMITTED.
4. مجموعة إضافات Token-2022 الدقيقة لـ LEAR
   (transfer-fee/hook/non-transferable/confidential…)
   ورسوم تحويلها المحتملة — فكّ TLV لم يكتمل بثقة في
   هذه المهمة؛ أُبقيت «غير محلولة» (fail-closed ساري).
5. مقارنة تفاضلية كاملة ضد SDK المثبت
   (`@meteora-ag/dlmm` ‏1.9.17 / ‏cp-amm-sdk ‏1.6.0)
   عند نفس الـ slot — لم تُشغَّل؛ أرقام الاقتباس
   منقولة من تقرير الجولة ومُعاد حساب تسوياتها فقط.
6. مستويات commitment لكل مسار، وقيمة
   `MIN_NET_PROFIT_LAMPORTS` (أسماء فقط في `.env`)،
   ومكوّنات الاتجاه العكسي، والمنحنى الكامل بين
   نقاط الحجم الثلاث — كلها غير مُصدَرة في الجولات.
7. وجود ATA لأي محفظة منفذة على السلسلة (لا محفظة في
   وضع read-only) — تفسير S1 ‏(A) يبقى مشروطًا.

**حقائق مؤكدة / استنتاجات / فرضيات:** مؤكد = حقول
الجولات المُصدَرة + فكّ السلسلة وقراءات هذه المهمة +
ثوابت الكود المقتبسة. استنتاج = تفكيك شبكة 16:29،
تسوية ‏40,000×450,000، اتساق ceil لرسم DAMM،
تصنيفات «ميموي/جديد». فرضية/غير محسوم = قائمة 16:29
العشرون/الأحد عشر، إضافات LEAR، أي ربحية مستقبلية.
