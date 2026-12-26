# معمارية الأربتراج الذرّي — نموذج C4 + القواعد والـ Policy

> الحالة: **تنفيذ فعلي قابل للتشغيل** في `arbitrage-lab/` (Rust، بدون تبعيات، **٣٤ اختبار ناجح** + clippy نظيف) — يشمل موديولي `decode` (فك حسابات DLMM الحقيقية) و`optimize` (تحجيم أمثل لدورة ثنائية المجمعات).
> **لا توقيع، لا مفاتيح، لا إرسال لـ RPC** من هذا المستودع. هدف التنفيذ على السلسلة هو `mohamedazooz/SOLANA-HFT` وحده.
> المصادر: `Solana-DeFi-Knowledge/` ( لقطات 2026-12-10 ) + تحقق أونلاين 2026-12-23 (`arbitrage-lab/SDK_PINS.md`).

---

## ٠) الفكرة في سطرين (للمبتدئ)
الأربتراج الذرّي = **اقتراض flash loan → سواب في مجمع遇上 سعر مختلف → سواب راجع → إعادة السداد + الرسم، كلها في معاملة Solana واحدة**. لو أي خطوة فشلت، السولانا يرجّع كل الحالة (atomicity)، فما تخسرش رأس المال بس تخسر رسوم الشبكة/الأولوية. **الربح مش مضمون**، والـ quote أو المحاكاة مش إثبات تنفيذ أو ربحية.

---

## ١) C4 — المستوى ١: السياق (Context)

```mermaid
flowchart LR
  Junior["أنت (Junior Dev)"] -->|تكتب اختبارات وتقرأ القواعد| Lab["arbitrage-lab (Rust)"]
  KB["Solana-DeFi-Knowledge<br/>+ docs/research"] -->|حقائق وصيغ وIDL| Lab
  Registry["npm / GitHub / docs.meteora.ag<br/>تحقق 2026-12-23"] -->|SDK pins| Lab
  Lab -->|قرار ALLOW_SHADOW / REJECT<br/>+ دفتر رسوم كامل| Report["تقرير قرار / سجل تدقيق"]
  Lab -.->|"لا يوقّع ولا يرسل"| Chain["Solana Devnet / Mainnet"]
  HFT["SOLANA-HFT (مستودع منفصل)"] -->|ينفّذ فعلياً بعد بوابات| Chain
  HFT -.->|يستعير القواعد والصيغ| Lab
```

**الحدود (Boundary):** `solana-info` = معرفة + قرار + تحقق فقط. `SOLANA-HFT` = بناء المعاملة، المحاكاة، التوقيع، الإرسال، والمخاطر الحيّة.

---

## ٢) C4 — المستوى ٢: الحاويات (Containers)

| الحاوية | المسؤولية | المدخلات | المخرجات |
|---|---|---|---|
| `arbitrage-lab` crate | policy + math + ledger + engine + CLI | `Snapshot` + `RouteLeg[]` + `FlashLoanTerms` + `ExecutionCosts` | `Decision {status, reasons, ledger, net_profit_raw}` |
| `Solana-DeFi-Knowledge/` | مصدر الحقائق (ميتورا / Kamino / HFT) | لقطات رسمية + IDLs + commits | أدلة مؤرخة وموسومة |
| `SDK_PINS.md` + `sdk-pins.json` | تثبيت إصدارات SDK والبرامج | npm registry + GitHub HEAD | إصدارات + integrity + commit SHA |
| `SOLANA-HFT` (خارجي) |Discovery/WS → Quote → Optimizer → Tx composer → Simulation → Send | لقطة حسابات حيّة | معاملة ذرّية (بعد بوابات) |

---

## ٣) C4 — المستوى ٣: المكوّنات (Components) داخل `arbitrage-lab/src/`

```mermaid
flowchart TD
  P["policy.rs<br/>Policy / RejectionCode / EvidenceLabel<br/>قائمة البرامج المسموحة + حدود CU/حجم/سعر"] --> E["engine.rs<br/>evaluate_route + validate_snapshot"]
  M["math.rs<br/>u128 checked: سعر البِن، الرسوم، تقسيم الرسم،<br/>رسوم Kamino U68F60"] --> D["dlmm.rs<br/>quote_exact_in متعدد البنات"]
  D --> Dem["demo.rs<br/>حالات تعليمية أوفلاين"]
  L["ledger.rs<br/>NormalizedQuote / FeeLedger / FlashLoanTerms / ExecutionCosts"] --> E
  E --> Dem
  Dem --> CLI["bin/arbitrage-lab.rs<br/>--demo --json --max-cu --tx-version"]
```

| ملف | ما يفعله بالضبط | قاعدة صارمة |
|---|---|---|
| `policy.rs` | `Policy::default()` بـ `mode=Shadow`, `tx_version=V1`, `max_slot_spread=0`, `max_compute_units=1_400_000`, `max_tx_bytes_v1=4096`, `max_inline_accounts_v1=64`, `min_net_profit_raw=1`, `safety_margin_bps=100` | أي محاولة فتح `live_signing` تُرفض بـ `LIVE_SIGNING_FORBIDDEN` |
| `math.rs` | `P_i=(1+bin_step/10000)^i`، `L=P·x+y`، `total_fee_rate=min(base+variable,10%)`، `dlmm_fee_split`، `kamino_flash_loan_fee` U68F60 | **لا `f64`**، كل العمليات `checked_*`، الناتج floor والمدخل المطلوب ceil |
| `dlmm.rs` | عبور متعدد البنات من `active_id`، تحديث `volatility_accumulator` بثلاثة أنظمة اضمحلال، بحث ثنائي صحيح لحجم كل بن، فصل Token-2022 transfer fee عن pool fee | `amount_left_raw > 0` يرفضه الـ engine تلقائياً؛ لا يخترع بذور PDAs |
| `decode.rs` | فكّ `LbPair` (904B) و`BinArray` (70 Bin × 144B) و`BinArrayBitmapExtension` من الـ IDL الرسمي، وتحويلها إلى مدخلات `quote_exact_in` عبر `SnapshotBundle` | Discriminator إلزامي؛ غياب المصفوفة = `IncompleteState`؛ اشتقاق PDA يُترك لـ SDK الرسمي في `SOLANA-HFT` |
| `ledger.rs` | كل مكوّن رسوم منفصل: `pool_fee`, `host_or_referral_fee`, `token_transfer_fee_in/out`, `flash_loan_fee`, `base_network_fee`, `priority_fee`, `jito_tip`, `resource_fee` | `None` = **UNKNOWN** وليس صفر؛ `embedded_in_quote` يمنع الخصم مرتين |
| `engine.rs` | فحص اللقطة، نفس الـ slot، البرامج المسموحة، CU/الحجم/عدد الحسابات، ترتيب borrow/repay، صافي الربح بعد كل الرسوم + هامش الأمان | أي غموض ⇒ `REJECT` مع كود سبب صريح |

---

## ٤) C4 — المستوى ٤: الكود (مسار بيانات واحد)

```
Snapshot(slot=531681263, accounts={...})
  + RouteLeg(A: WSOL→EVY9, output=849179579, pool_fee=10000)
  + RouteLeg(B: EVY9→WSOL, output=1100000, pool_fee=10000)
  + FlashLoanTerms(principal=1000000, fee=100, borrow_ix=1, repay_ix=4)
  + ExecutionCosts(5000 + 20000 + 10000 lamports, price=Q64/100)
        │
        ▼  evaluate_route()
  validate_snapshot() ──► نفس slot؟ كل الحسابات موجودة؟
        │
        ▼  build_fee_ledger()
  ١٣ مكوّن رسوم صريح (لا خصم مزدوج، لا UNKNOWN)
        │
        ▼  gross = 99900  →  net = 99900 − 20447 = 79453 ≥ 2
        ▼
  Decision { status: "ALLOW_SHADOW", reasons: [] }
```

---

## ٥) القواعد والـ Policy الكاملة (ما يجوز وما لا يجوز)

### قواعد المعرفة (`Solana-DeFi-Knowledge/AGENTS.md`)
1. اقرأ `README.md` + `AGENTS.md` + `KNOWLEDGE_INDEX.md` + `00-INDEX/COVERAGE.md` قبل أي تعديل.
2. كل ادعاء موسوم بـ `OFFICIAL_DOCUMENTED` / `SOURCE_CODE_VERIFIED` / `DERIVED_FORMULA` / `ENGINEERING_RECOMMENDATION` / `UNVERIFIED_VERSION_SENSITIVE`.
3. **ممنوع** اختراع بذور PDA، تخطيط حسابات، Program ID، نسبة رسوم، أو توقيع دالة SDK.
4. اللقطات دليل (evidence) مش أوامر تنفيذية؛ تحقق من البرنامج المنشور والـ SDK المثبّت قبل الكود.
5. مصدر أولي → مستودع SDK/البرنامج → بحث مستقل. احتفظ بالرابط والتاريخ و SHA.

### قواعد الاقتصاد والرسوم (`ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`)
6. **دفتر رسوم واحد، وخصم واحد**: `net = gross − pool_fees − flash_fee − token_transfer_fees − base_network − priority − jito_tip − resource_fee`.
7. الرسم المضمّن أصلاً في الـ quote **ما يتخصمش تاني** (`embedded_fee_components`).
8. **`unknown` مش صفر**: أي حقل رسوم/سعر تحويل مجهول ⇒ `REJECT`.
9. حساب الأرباح بالـ integer raw units فقط (`u128`)، مفيش `f64` في مسار التسعير أو المحاسبة.
10. حد الربح يُطبّق **بعد كل التكاليف + هامش أمان**، مش على الـ gross spread.
11. كل أرجل المسار من **نفس اللقطة غير القابلة للتغيير ونفس الـ slot** (`max_slot_spread = 0`).
12. رفض المسارات التي تتجاوز حدود الحسابات، حجم المعاملة، CU، السيولة، أو المخاطر **قبل** التنفيذ.

### قواعد التنفيذ على Solana (محدّثة 2026-12-23)
13. **Transaction V1 (SIMD-0385)**: ٤٠٩٦ بايت عبر `base64` فقط، ٦٤ عنوان inline، **لا ALT**، `transactionConfig` لازم يحدد `computeUnitLimit` و`loadedAccountsDataSizeLimit` صراحةً وإلا فشل فوري بـ 0 CU / 0 bytes؛ `priorityFee` إجمالي lamports؛ تعليمات ComputeBudget تصبح no-op تستهلك ١٥٠ CU؛ `getTransaction/getBlock` يحتاجان `maxSupportedTransactionVersion: 1`.
14. **Kamino KLend**: `flashBorrowReserveLiquidity` و`flashRepayReserveLiquidity` في **نفس المعاملة** كتعليمات top-level، والـ repay ياخد فهرس الـ borrow النهائي بعد إدراج أي ComputeBudget/ATA/memo/tip. الرسم = `U68F60` half-away-from-zero على `flashLoanFeeSf` الحيّ، `u64::MAX` يعني معطّل، `fee >= principal` ⇒ `BorrowTooSmall`.
15. **Meteora DLMM (`lb_clmm`)**: `swap2` exact-in، لازم تمرر `BinArray` المطلوبة + `BinArrayBitmapExtension` لو تجاوزت `-512…511`، و`remaining_accounts` للـ transfer hooks بترتيب صحيح، والـ quote لازم يستهلك كل المدخل (`amount_left == 0`).
16. **Meteora DLMM Pro**: برنامج منفصل تماماً (`dPro1D5…`)، tick 0.01%، **exact-in فقط**، حسابات بذيل متغيّر (ما تستخدمش `AccountDeserialize` العادي)، شرائح transfer-hook قبل tick arrays بترتيب العبور.
17. **Jito 2026**: Bundles حتى ٥ معاملات ذرّية بـ revert protection، تُرتّب بـ total fees/CU؛ DBI بصلاحية منفصلة؛ FullSend يتطلب tip مشروط (1M / 100k / 10k lamports حسب TPS 5/10/25). ShredStream أُوقف 2026-09-05.
18. **فصل off-chain عن on-chain**: الاكتشاف والتسعير والتحسين off-chain، والتنفيذ الذرّي on-chain فقط بعد إثبات كل القيود.

### شروط الدخول إلى المرحلة الحيّة (Gates)
| البوابة | الحالة الحالية في المستودع |
|---|---|
| ٤٣ اختبار Rust لـ DLMM Pro (29 unit + 14 LiteSVM) | ✅ ناجحة على Rust 1.100.0؛ إعادة 1.94.0 معلّقة |
| Devnet quote smoke لـ DLMM Pro | ✅ `0.001 WSOL → 849.179579 EVY9` (وليس إثبات تنفيذ) |
| محاكاة + معاملة موقّعة على Devnet | ⏳ محفظة `J13x2a6E…` رصيدها ٠؛ faucet عام رجّع HTTP 410 |
| Devnet Kamino → DLMM → DLMM → Kamino | ✅ دليل تاريخي واحد فقط (slot `530093245`، 127,260 CU) |
| Differential quote مقابل SDK مثبّت + لقطة نفس الـ slot | ⏳ مطلوب |
| اختبارات multi-bin / bitmap extension / Token-2022 / WebSocket reconnect | ⏳ جزئياً في `arbitrage-lab`، ومطلوب في `SOLANA-HFT` |
| Canary Mainnet بدون توقيع | ✅ 2026-12-15: صفر توقيع، `above_min_profit=0` |

---

## ٦) إيه الاستفادة العملية (وليه نعمل كده أصلاً)

| الاستفادة | إزاي تتحقق | ليه مهمة |
|---|---|---|
| **ما تخسرش فلوس بسبب خطأ رياضي** | `u128 checked` + اختبارات التقريب + لا `f64` | خطأ floor/ceil واحد يحول ربح وهمي لـ خسارة فعلية |
| **ما تدفعش رسم مرتين** | `FeeLedger` + `embedded_fee_components` | أغلب خسائر الـ HFT من عدّ رسم مضمّن تاني |
| **ما تنفّذش على بيانات قديمة** | `max_slot_spread = 0` + رفض `None` slot | لقطة مختلطة = فرق سعر وهمي = عملية خاسرة |
| **ما تطلعش معاملة فاشلة** | حدود CU/حجم/حسابات + `amount_left == 0` + ترتيب Kamino | كل فشل يكلف رسوم أولوية ويفوّت فرصة |
| **تعلّم حقيقي من المصدر** | `arbitrage-lab` + تمارين `ARBITRAGE-CURRICULUM.md` | تبني فهم DLMM/Kamino قبل لمس كود التنفيذ |
| **جسر آمن لـ SOLANA-HFT** | `SDK_PINS.md` + صيغ موثّقة | تمنع نسخ ثوابت قديمة من لقطات 2026-12-10 |

**تحذير دائم:** أي quote أو LiteSVM أو محاكاة أو معاملة Devnet تاريخية **لا تثبت ربحية Mainnet**. لا تستخدم محفظة إنتاجية في التجارب.

---

## ٧) تصحيحات تدقيق المعرفة (٩٩/٩٩ ملف — 2026-12-23) المطبّقة على الكود

| التصحيح | التأثير على الكود | المكان |
|---|---|---|
| `protocol_share` لا يُثبّت: IDL default `500` bps، التوثيق `1000`/`2000` bps، والحد الأقصى `2500` | يُقرأ حيّاً من `LbPairParams::protocol_share_bps` ويُستخدم في `dlmm_fee_split` | `dlmm.rs`, `math.rs` |
| `MAX_BIN_PER_ARRAY = 70` (وصف IDL القديم «٦٠٠» خاطئ) والـ bitmap inline `-512…511` | `bin_array_index`, `bin_offset_in_array`, `requires_bitmap_extension` | `dlmm.rs` |
| غياب bin array = `IncompleteState` وليس سيولة صفر | `DlmmError::IncompleteState` | `dlmm.rs` |
| `amountLeft` خاص بـ DLMM Pro؛ الكلاسيكي `SwapQuote.consumedInAmount` و`Swap2Evt.amount_left` | توحيدهما في `NormalizedQuote.amount_left_raw` مع اشتراط `0` | `ledger.rs`, `engine.rs` |
| `So111…1112` هو WSOL القياسي وليس Token-2022 native SOL mint (`9pan9b…ejP`) | موثّق في `SDK_PINS.md` ومُستخدم في الـ fixtures | `demo.rs`, `SDK_PINS.md` |
| سقوف الرسوم مختلفة لكل منتج: كلاسيكي ١٠٪، DLMM Pro/DBC/DAMM v2 V1 ٩٩٪، DAMM v2 V0 ٥٠٪، DAMM v1 مقام `100_000` | `DLMM_MAX_FEE_RATE` لكلاسيكي فقط | `math.rs` |
| Transaction V1 هو المسار المعتمد في `SOLANA-HFT` (تصميمات v0+ALT أقدم) | `TxVersion::V1` افتراضي + حدود ٤٠٩٦/٦٤ | `policy.rs` |
| معرّفات إنتاج Rust: `dlmm-sdk@1532e540…` و`klend@686913ee…` | مثبّتة في `SDK_PINS.md` و`sdk-pins.json` | `arbitrage-lab/` |

---

## ٨) محرّك حجم الاقتراض التكيّفي — `BorrowOptimizer` (2026-12-24)

قرار معماري: تحجيم القرض مستقل عن اكتشاف الفرص. محرّك الاكتشاف يختار المسار، و`borrow_optimizer::optimize_borrow` يختار حجم القرض `L* = argmax P_net(L)` لهذا المسار.

| البند | القرار | المكان |
|---|---|---|
| دالة الهدف | **Quoted Net Profit فقط**: `Q(L)−L−flash(L)−fixed−ATA−jito(L)` بوحدة عملة الاقتراض؛ رسوم الـ pool/Transfer مضمّنة في `Q` ولا تُخصم مرتين. الـ Executable Expected (`p_s`، تكلفة الفشل) مؤجلة عمدًا | `borrow_optimizer.rs` |
| حدود `L` | `hi = min(policy_cap, Kamino reserve, liquidity)`؛ غياب الـ reserve = `MissingReserve` (fail-closed)؛ غياب سقف السيولة = probe (exponential+binary، محسوب في الميزانية) | `BorrowBounds` |
| البحث | geometric coarse (integer، بدون `f64`) ← مرشّحات حدود السيولة (استنفاد bin / عبور tick / clamp سعر DAMM) ← تقسيم تكيّفي حول **كل** قمم محلية (المنحنى piece-wise وغير محدّب) ← مسح ±4 حول الأفضل | `optimize_borrow` |
| الميزانية | `max_evaluations` افتراضي **256**، سقف صلب وعدّاد دقيق (cache misses) | `OptimizerConfig` |
| التكاليف المجهولة | `flash_fee_sf` / external / ATA كلها `Option` صريحة؛ أي `None` = `UnknownCost` — لا تتحول أبدًا لـ صفر | `NetCostTerms` |
| المنصات (quote level) | DLMM ثنائي الرجلين (`DlmmCycleRoute`)، DAMM v2 raw-S (`DammV2Route`)، Raydium CLMM active-range فقط (`RaydiumClmmRoute` يرفض ما بعد tick التالية)، Raydium CPMM net-vault (`RaydiumCpmmRoute`)، تركيب multi-hop (`MultiHopRoute`) | `venues.rs` |
| التحقق الحي | `live-probe --simulate-positive` يبني Tx V1 غير موقّعة ويستدعي `simulateTransaction` فعليًا (قراءة فقط، بلا توقيع/بث) ويطبع النتيجة الحقيقية | `live-probe/src/main.rs`, `rpc.rs` |

فجوات صريحة متبقية: مشي ticks متعددة في CLMM، اكتشاف/فك حسابات CPMM في live-probe (AmmConfig)، discriminators تعليمات الـ swap لكل منصة في `tx_builder` (حاليًا DLMM disc للجميع)، وهدف الـ Expected Value. الـ skill الحاكم: `adaptive-borrow-optimizer`.

### تحديث المرحلة الثانية (2026-12-24 لاحقًا) — إغلاق الفجوات

| الفجوة | الإغلاق | المكان |
|---|---|---|
| Executable Expected Value | `ExecutionExpectation{p_s_bps, C_f}` صريحان؛ الهدف النشط `E[P]=p_s·P_net−(1−p_s)·C_f`؛ مجهول = `UnknownCost` fail-closed؛ بوابة `required_net_profit_raw` من Policy (min + safety margin) | `borrow_optimizer.rs` |
| CLMM multi-tick | `RaydiumClmmMultiTickRoute`: عبور ticks بـ `liquidity_net` بإشارة الاتجاه، dynamic fee مكافئي بحد 10%، فشل مغلق خارج الـ ticks المجلبة ما لم `complete=true` | `venues.rs` |
| CPMM حي في live-probe | `LivePool::RaydiumCpmm` + فك `AmmConfig` (236B) + أرصدة vaults صافية؛ `venue_quote_supported` يشمل CPMM | `live-probe/src/{raydium,optimizer,main,discovery}.rs` |
| CLMM ticks حية | جلب tick arrays المجاورة (±2) وفك boundaries (`TickArrayState` 10240B) في مسارات اللقطة | `live-probe/src/{raydium,main}.rs` |
| ربط optimize_route | التحجيم كاملًا عبر `optimize_borrow` النقي (حذف f64 log-grid/ternary من مسار التحجيم؛ f64 للعرض فقط) + حقول EV في `RouteEvaluation` وخيارات CLI | `live-probe/src/{optimizer,main}.rs` |
| discriminators لكل منصة | DLMM/DAMM legacy `swap`، CPMM `swap_base_input`، CLMM `swap_v2` (41B)؛ metas اتجاهية كاملة لكل منصة (IDL-verified orders) | `live-probe/src/{tx_builder,main}.rs` |

فجوات متبقية بصراحة: مطابقة limit orders داخل CLMM غير مُنمذجة في الـ quote (LP curve فقط)، DLMM/DAMM يستخدمان legacy `swap` لا `swap2` (قيود Token-2022 hooks)، `p_s` مدخل صريح لا صيغة هبوط مُخترعة، ونتيجة التشغيل الحي تُبلَّغ حرفيًا في تقرير التسليم.

---

## ٩) إغلاق المراحل 0←2 (2026-12-24، قرار مستخدم: بلا سقف اصطناعي)

| المرحلة | الإغلاق | المكان |
|---|---|---|
| 0 — سلامة البناء | الترجمة كانت سليمة أصلًا (75 اختبارًا حيًا)؛ أخطاء «الـ11» كانت Clippy لا ترجمة، وادعاء تكرار `read_i32` داخل `raydium.rs` غير دقيق (تعريف واحد في كل من `decode.rs` و`raydium.rs`). أُصلحت 5 مخالفات Clippy نقية + 11 حية؛ الآن `cargo test` (55 نقي + 77 حي) و`clippy -D warnings` نظيفة في الكرايتين. حُفظ الـ WIP السابق في commit `e4202d9` قبل أي إصلاح | `borrow_optimizer.rs`, `live-probe/src/{decode,tx_builder,ws_stream,main,optimizer}.rs` |
| 1 — توحيد المحسّن | `verify_multi_hop_cycle` لم يعد يستخدم log-grid/ternary؛ التحجيم الآن عبر `optimize_borrow` نفسه (مسار 2-leg وmulti-hop بمحرك واحد)، مع إعادة تقييم الحجم الفائز عبر `eval_cycle` للدفتر. `MultiHopRoute` يحوّل حدود وسقف كل leg لاحق إلى وحدات اقتراض بعكسٍ‏ (inverse quotes) عبر البادئة، مع مرشّحات `x−1/x/x+1`؛ السقف متحقق منه بالبناء (أكبر مدخل مُقاس فعليًا داخل حد الـ leg). لا سقف سياسة اصطناعي: `policy_cap=u128::MAX` في المسارين، والسقف الفعلي = min(الاحتياطي، سيولة المسار) | `venues.rs` (`invert_prefix_*`), `live-probe/src/optimizer.rs` (`LiveCycleRoute`) |
| 1 — قبول مزدوج | اختبار exhaustive مرجعي مستقل: مطابقة تامة مع الحل الشامل على المجال المختبر (قمة عند حدّ leg لاحق لا يصلها المحسّن إلا عبر العكس)، إضافة إلى هامش الربح المطلوب | `tests/arbitrage_borrow_optimizer.rs` |
| 2 — DLMM differential | `DlmmCycleRoute` النقي يطابق `LivePool::Dlmm` الحي **تطابقًا تامًا** (0 raw) عند تساوي الأسعار/الحالات، عبر أحجام أحادية ومتعددة bins وحالة اللا-سيولة | `live-probe/src/optimizer.rs` (اختبار) |
| 2 — DAMM v2 differential | `DammV2Route` يطابق `quote_damm_v2_exact_in` الحي تطابقًا تامًا في الاتجاهين، مع/بدون رسوم ديناميكية، شاملًا تشبّع حدود السعر `sqrt_min/max` ورتابة الخرج | `live-probe/src/optimizer.rs` (اختبار) |
| 2 — CLMM حدود دقيقة | عند حدّ tick الأول: تطابق تام مع مسار active-range تحت العبور، استمرار segment ثانٍ فوقه، رتابة عبر النطاق، و`final_out(b1+1)=None` عند نقص البيانات (fail-closed) | `tests/arbitrage_borrow_optimizer.rs` |
| 2 — CPMM Token-2022 | أُضيف سقف `maximum_fee` (`token_*_t22_max_fee_raw`) واختيار فترة الـ epoch (`transfer_fee_terms_for_epoch`، الأحدث عند بلوغ epochها) في النقي والحي؛ رسوم التحويل تُحسب وتُقصم عند الدخول والخروج. التقريب الحالي ceil (متحفظ، انحراف ≤1 raw عن صيغة floor في الكتالوج — بانتظار مصدر SPL). الجلب الحي لشروط المينت (فك `TransferFeeConfig`) مؤجل للمرحلة 3؛ حتى حينها يمرّر المسار الحي `(0, MAX)` صراحة بدل صفر مضمن | `venues.rs`, `live-probe/src/{raydium,optimizer,main}.rs` |

فجوات متبقية بصراحة بعد هذه الدفعة: (1) جلب وفك شروط Token-2022 من حسابات المينت في اللقطة الحية (مرحلة 3)؛ (2) مطابقة limit orders في CLMM؛ (3) ‏`cargo fmt --check` متسخ مسبقًا في live-probe كاملًا (مئات الفروقات قبل هذه الدفعة) — لم يُعاد تنسيق شامل عمدًا لتجنّب ضجيج غير مرتبط؛ (4) لم تُبنَ معاملات حقيقية ولم تُوقَّع/تُبثّ — القراءة فقط كما هو مقيّد.

---

## ١٠) إغلاق فجوات ما بعد المراحل 0←2 (2026-12-24، دفعة «سدّ كل الفجوات»)

| الفجوة | الإغلاق | الدليل |
|---|---|---|
| جلب شروط Token-2022 حيًا | `decode_mint_transfer_fee_terms`/`mint_transfer_fee_terms` في `decode.rs` (TLV من offset 166، نوع 1، قيم 108B؛ layout **SOURCE_CODE_VERIFIED** من `spl-token-2022-interface 3.1.1` المحلي: authorities 32+32 بلا tag ‏(MaybeNull transparent)، withheld@64، older@72، newer@90)؛ الربط في `build_cpmm_live_pools`: مينتات Token-2022 تُجلب وتُفكّ بشروط epoch من `getEpoch` (`rpc::get_current_epoch`)، وأي فشل (حساب مفقود/epoch مجهول/TLV مشوّه) **يتخطّى الـ pool** — لا تسعير CPMM برسوم مجهولة أبدًا. مينتات الـ legacy (`token_*_program` من PoolState) لا تحتاج جلبًا | `live-probe/src/{decode,rpc,main}.rs`؛ 3 اختبارات decode جديدة |
| تقريب رسوم T22 ‏(ceil مقابل floor) | **حُسمت لصالح ceil**: `TransferFee::calculate_fee` في المصدر الرسمي نفسه = `min(ceil(amount×bps/10⁴) maximum_fee)` — صيغة الكتالوج (floor) مُبطَلة بهذا المصدر. أُضيف اختبار مبلغ فردي (150.01←151) | `venues.rs` (`capped_t22_fee`) + اختبار نقي |
| مطابقة limit orders في Raydium CLMM | نُمذجت في `RaydiumClmmMultiTickRoute` بترتيب محاكي الـ SDK الرسمي (`swapSimulator.ts`: خطوة LP إلى الـ tick ← `matchLimitOrder` عند سعر الـ tick الدقيق ← تطبيق `liquidity_net` عند استنفاد الكوهورت): قدرة الصانع بوحدات مخرج التاجر (`orders_amount+part_filled`)، تحويلان بسعري floor/ceil كما في `getLimitOrderOutput/Input`، وحدود/سقف يشملان استهلاك الصانع. فكّ حي: `orders_amount@124` + `part_filled@132` في `TickState` (SDK `TickLayout`)، وtick بلا سيولة LP لكن بأوامر يُحتسب initialized. اختبار يدوي نظيف عند سعر 1.0 (استنفاد دقيق عند +500_000، وفشل مغلق عند +500_001) | `venues.rs`, `live-probe/src/raydium.rs` (+ربط main.rs المتزامن) |
| إثبات ربح حي | **مُحاوَل فعليًا وقُرئ حرفيًا**: تشغيل قراءة-فقط واحد محدود (`--watch-secs 5 --simulate-positive`، pipeline ~196s، discovery ~175s، exit 0): النتيجة `"best_route": null` و`no positive arbitrage spread after all live fees`، وبوابة المحاكاة لم تُفعّل لغياب أي مسار مربح صافيًا. صفر فرص مثبتة في هذه النافذة — وهو الحكم الصحيح، لا إشارة وهمية | خرج التشغيل في جلسة التنفيذ (غير مُلزَم في المستودع) |

حالة التحقق وقت الإغلاق: نقية **57 اختبارًا** (23 محسّن) + حية **80 اختبارًا**، وClippy `-D warnings` نظيف في الكرايتين. **تنبيه تشغيلي:** لوحظت جلسة متزامنة أخرى تعدّل `main.rs`/`tx_builder.rs` وتشغّل الثنائي أثناء هذه الدفعة؛ دُمجت تعديلاتها (فكّ حقول الأوامر + ربطها في `main.rs`) دون فقدان أي عمل، وبقيت الحالة المشتركة خضراء كاملة — لكن يُنصح بعدم تشغيل جلستين كاتبتين على نفس الشجرة، ومراجعة أي عمل متزامن غير مُلزَم قبل الـ commit الختامي.

---

## ١١) مراجعة اتجاهات الأربتراج/السواب/السيولة (2026-12-24)

تتبّع كامل لقرارات الاتجاه: توجيه الـ route ← اتجاه السواب لكل منصة ← اتجاه مشي السيولة (bins/ticks) ← جانب اقتطاع الرسوم.

**سليم كما هو (مُتحقق بالقراءة + اختبارات differential):**

| الاتجاه | الحكم |
|---|---|
| DLMM bins | `swap_for_y` ‏(X→Y) يمشي تنازليًا مستهلكًا `amount_y`؛ العكس تصاعديًا مستهلكًا `amount_x` — نقي وحي متطابقان، وسعر الـ bin ‏`P=(1+step)^id` ‏(Y لكل X). الجلب الاتجاهي في `main.rs` يعكس نفس التوجيه (input=X ← اتجاه −1) |
| DLMM cycle | `cycle_quote` يعكس الاتجاه في الرجل الثانية (`!forward_is_x_to_y`)؛ شرط التوجيه الموحّد للبركيتين موثّق الآن على `DlmmCycleRoute` (المسار الحي محصّن لأنه يوزّع حسب الـ input mint الفعلي ويرفض عدم التطابق) |
| DAMM v2 | ‏A→B ينزّل ‏√P ويخرج B ‏(`L(S−S')/2¹²⁸`)؛ B→A يرفعه — differential تام في الاتجاهين شاملًا التشبع |
| CLMM ticks | ‏`zero_for_one` ‏(token0→token1) ينزّل السعر؛ عبور الـ tick صعودًا `L+=liquidity_net` وهبوطًا `L−=`؛ ترتيب الـ ticks المجلبة الأقرب أولًا في الاتجاهين؛ ‏`fee_on` ‏(عمل متزامن): ‏FromInput/Token0Only/Token1Only باتجاه رسوم صحيح حسب `isFeeOnInput` |
| CPMM vaults | ‏`input_is_0` يبدّل (in,out) والرسوم المعلّقة بالجانب الصحيح؛ رسوم التداول دائمًا على الإدخال |
| توجيه الـ route | تسلسل التوكنات في `verify_multi_hop_cycle` + فحص الـ mint في كل hop ‏(fail-closed)؛ ‏`TwoLegRoute` يمرّر mint الوسط للرجل الثانية فتفشل التسعيرة عند أي عدم تطابق |

**أخطاء اتجاه وُجدت وأُصلحت في هذه المراجعة:**

| # | الخطأ | الأثر | الإصلاح |
|---|---|---|---|
| 1 | **رسوم creator في CPMM على المخرجات**: ‏`creator_fee_on=OnlyToken0` مع سواب 1→0 (أو العكس) كانت تُتخطى تمامًا (تُطوى في معدل الإدخال بشرط خاطئ) | مخرجات مُبالغ فيها (ربح وهمي) على تلك البرك | نموذج كامل باتجاهين في `venues.rs` (مدمجة على الإدخال بسقف واحد وتقسيم نسبي، أو مقتطعة من مخرج المنحنى بـ ceil ثم رسوم T22 على المحوَّل فعليًا) + تمرير حي من `creator_fee_on`/`enable_creator_fee` + اختبارات يدوية للاتجاهين. حُذفت نسخة CPMM المكررة في `raydium.rs` (حساب saturating متباين، غير مستخدمة إنتاجيًا) لتبقى مصدر واحد |
| 2 | **تقلب DLMM عبر الـ bins**: النقي كان يجمع ‎+10_000‎ لكل عبور (يزيد حتى عند الاقتراب من bin المرجع)، والحي كان يعيد الحساب من المرجع الخام بلا decay | رسوم خاطئة بعد أول عبور في أنظمة الـ decay/الاتجاه نحو المرجع (انحراف محافظ غالبًا لكن غير مطابق للبرنامج) | الصيغة الموثقة `min(decayed_ref + \|index_ref−bin\|×10⁴, max)` تُعاد عند كل bin في الكرايتين (`decayed_volatility_reference`/`volatility_at`) + حدود أمامية بمعدل كل bin؛ اختبارا نقي وحي بمسار نحو المرجع عبر نافذة الـ decay |
| 3 | **احتياطي CLMM بلا ticks مجلبة**: كان يستخرج منحنى النطاق النشط بلا سقف (تجاوز أي tick مُهيّأ تالٍ بسيولة قديمة) | مخرجات مُبالغ فيها عند عبور منتصف الـ range بلا جلب | المقيّد الآن بسعر الـ tick الأقرب بدرجة spacing في اتجاه السواب عبر المسار النقي المقيّد أصلًا (`next_tick_sqrt_price_x64`) ويفشل مغلقًا خارجه؛ اختبار اتجاهين |

**متبقٍّ بصراحة:** (أ) الرسوم الديناميكية في CLMM تُمرَّر كلقطة تقلب ثابتة عند بداية السواب (عمل الجلسة المتزامنة) — محاكي الـ SDK يحدّث المتراكم عند كل حدّ spacing أثناء المشي، فالسوابات الكبيرة العابرة لعُقد كثيرة قد تُسعَّر برسوم أقل من البرنامج (اتجاه غير آمن محدود بمعدل الزيادة)؛ النمذجة الكاملة للخطوات المقيّدة بالـ spacing عمل لاحق. (ب) حدود الـ decay عند التساوي (‏`>` مقابل `>=`) في `clmm_effective_volatility` مقابل SDK — انحراف خطوة واحدة عند حدود الفترة. (ج) منصة AMM v4 أضافتها الجلسة المتزامنة أثناء هذه المراجعة (تسعيرها الأساسي بلا انعكاس اتجاه ظاهر: coin→pc يبدّل الاحتياطيين) — لم تُراجَع بعمق بعد، وتبقى metas بنائها في main من عملهم.

حالة التحقق: نقية **62 اختبارًا** + حية **83 اختبارًا**، Clippy `-D warnings` نظيف في الكرايتين. الجلسة المتزامنة ما زالت تكتب في `main.rs`/`venues.rs`/`tx_builder.rs` أثناء المراجعة (أُصلح خطأ ترجمة عابر واحد في كودها بـ venues) — الحالة المشتركة خضراء عند كل فحص، لكن يُمنع الـ commit الختامي قبل علم مصير أعمالها.

---

## ١٢) بلان مطابقة SDK الكاملة — مراجعة مدخلات/مخرجات كل دالة (2026-12-24)

المصادر المعتمدة: قاعدة المعرفة المحلية كاملة للمواضع ذات الصلة (`03-ARBITRAGE-HFT` كاملة، `02-METEORA` الأساسية، `raydium/products/{clmm,cpmm,amm-v4,algorithms}`) + مصادر SDK الرسمية الحية (MeteoraAg/dlmm-sdk commons، MeteoraAg/cp-amm، raydium-sdk-V2 swapSimulator/swapMath/pool/layout، spl-token-2022-interface 3.1.1). قاعدة العمل: أي تعارض بين المعرفة الملتقطة ومصدر SDK يُحسم لصالح SDK ويُوثَّق.

| # | البند | الخلل الحالي مقابل SDK | الإصلاح |
|---|---|---|---|
| P1 | DAMM v2: جانب رسوم `CollectFeeMode` | كودنا يقتطع الرسوم من الإدخال دائمًا؛ البرنامج: BothToken=على المخرجات دائمًا، OnlyB/Compounding=على الإدخال فقط في B→A ‏(`FeeMode::get_fee_mode`) | مصفوفة الاتجاه في النقي والحي + سقف رسوم حسب `fee_version` (‏50%/99% من 1e9 بدل سقف DLMM ‏10%) + رفض عند تجاوز الـ clamp ‏(`amount_left>0` ⇒ `None`/Err لا تشبع) + أنماط الرسوم الأساسية (Time/MarketCap schedulers مقابل cliff ثابت) + تحديث تقلب ديناميكي عند بدء السواب (`update_references`) |
| P2 | DLMM: ‏`fee_on_input` ومرجع التقلب وطبقات الملء | ‏(أ) القيمة المخزنة لا تعكس `CollectFeeMode::OnlyY` الاتجاهي؛ (ب) `volatility_at` لا يصفّر `index_reference=active_id` بعد `filter_period` كما في `update_references`؛ (ج) الملء النسبي بدل الطبقات MM←processed←open بعكس ‏Rounding::Up وتقسيم رسوم SDK | (أ) حقل `collect_fee_mode` + دالة لكل اتجاه؛ (ب) مرجع فعّال بعد التصفير؛ (ج) طبقات وحقول Bin كاملة (`processed@128`، ‏`ask_side@140` من Codama types) |
| P3 | CLMM: رسوم ديناميكية داخل السواب | لقطة ثابتة عند البداية؛ المحاكي يحدّث المتراكم عند كل حدّ spacing بخطوات مقيّدة (`getSpacingBoundedPrice` + `updateDynamicFeeIndex` + `updateReference` عند البداية) | نقل كامل في المسار متعدد الـ ticks النقي (تقسيم عند حدود spacing، رسم لكل خطوة من المتراكم الحالي) وتمرير حي كامل الحقول |
| P4 | AMM v4 | الصيغة مطابقة للوثائق؛ ينقص بوابة `status` | فكّ status@0 وبوابة القيم المسموحة للسواب |
| P5 | مسح مدخلات/مخرجات بقية الدوال | — | فحص منهجي (rounding/overflow/fail-closed/float) على `math.rs`/`borrow_optimizer.rs`/`policy.rs`/`ledger.rs`/`engine.rs` ومسارات الاقتباس الحية، وإصلاح ما يثبت |

**حالة التنفيذ (نفس اليوم):** P1 مغلق (مصفوفة جانب رسوم DAMM ‏BothToken=على المخرجات دائمًا، سقف `fee_version`، جداول Time/MarketCap، تقلب ديناميكي بـ `update_references`، رفض `amount_left>0` عند الـ clamp، وT22 بمسارين؛ فكّ حي كامل الحقول + بوابة `t22_fetched` من الجلسة المتزامنة). P2 مغلق (‏`collect_fee_mode` الاتجاهي بدل الثابت، تصفير مرجع التقلب بعد الـ filter، ملء طبقات MM←processed←open بعكس Rounding::Up وتقسيم رسوم SDK — باختبارات يدوية الطرفين ودifferential حي). P3 مغلق في النقي (مشي ديناميكي مقيّد بالـ spacing يحاكي حلقة SDK: ‏`updateReference` عند البداية، متراكم لكل خطوة فرعية، صانعون بمعدل الخطوة — مطابق لمحاكاة Python حرفية 56_842_043) والتمرير الحي الكامل من الجلسة المتزامنة؛ ملاحظة: مسار `fee_on` على المخرجات يطبق الرسوم على إجمالي المخرج (تقريب موثّق ‏DERIVED). P4 مغلق (بوابة `status` لـ AMM v4 بالقيم الموثقة 1/6/7+open_time). P5 مغلق كمسح: لا unwrap/float في مسارات التسعير النقية؛ التشبّعات المتبقية على مرشّحات حدود أو سقوف موثّقة. التحقق: نقية **67** + حية **87** اختبارًا، Clippy `-D warnings` نظيف في الكرايتين. تبقّى مفتوحًا بصراحة: جلب شروط T22 لمينتات DLMM/CLMM الحية (نفس نمط DAMM: fetched flags + fail-closed — يحتاج تمريرًا في مسارات الجلب بملفات الجلسة المتزامنة)، ومراجعة AMM v4 العميقة خارج الصيغة والبوابة، وShadow soak حسب خطة التسجيل §5.

**تحديث إغلاق (نفس اليوم، دفعة «أكمل»):** جلب T22 لـ DLMM/CLMM حيًا اكتمل بالتكامل مع الجلسة المتزامنة: حقول `token_x/token_y_t22` ‏(DLMM) و`token_0/token_1_t22` ‏(CLMM) على `LivePool`، والبناءات الثلاثة لكل منصة تتخطى البركة عند غياب الشروط (fail-closed، لا تسعير صفري)، و`resolve_dlmm_t22_terms`/`resolve_clmm_t22_terms` بمالك صارم (SPL ⇒ ‏(0,MAX)، ‏T22 ⇒ فكّ epoch، غيره ⇒ غائب)؛ التطبيق: T22-إدخال مستثنى قبل رسوم البركة في كل المنصات الأربع، وT22-إخراج على المحوَّل فعليًا بعد رسوم البركة، بسقوف `maximum_fee` ‏(نقي: معاملات أزواج `(bps,Option<max>)` في DLMM ومساري CLMM، وحدود أمامية عبر `t22_gross_up_amount`). رسوم CLMM على المخرجات الآن **لكل خطوة** (LP وMaker منفصلًا) في المسار غير الديناميكي أيضًا، مطابقًا `computeSwapStep`/`matchLimitOrder`، بدل الخصم الإجمالي الختامي. التحقق: نقية **68** + حية **98** اختبارًا، Clippy نظيف في الكرايتين؛ الجلسة المتزامنة أعادت هيكلة `quote_dlmm_live` إلى `DlmmQuoteState` (بما فيه T22) أثناء الدفعة ودمجت عمل الطرفين دون فقدان — ما زال يُنصح بعدم الـ commit الختامي المختلط قبل حسم ملكية الشجرة.

حالة كل بند تُحدَّث هنا عند إغلاقه. الإصلاحات السابقة (§11) تُعاد التحقق ولا تُكسر.

---

## ١٣) Transfer Hooks في DLMM swap2 (2026-12-24، دفعة «أكمل»)

| البند | الإغلاق | الدليل |
|---|---|---|
| فك برنامج الـ hook | `decode_mint_transfer_hook_program`: امتداد TLV نوع 14 (64B: authority@+0، program_id@+32، enum من spl-token-2022 12.0.0)؛ برنامج صفري = hook معطّل (`None`)؛ TLV مشوّه = fail-closed | `live-probe/src/decode.rs` + اختبار offsets |
| ترميز slices | `RemainingAccountsSlice{accounts_type u8, length u8}` بالترتيب X ثم Y (parse order من `dlmm-rust-cpi.md`)؛ الأنواع الصالحة للسواب فقط X=0/Y=1؛ غير DLMM مع slices = خطأ fail-closed | `live-probe/src/tx_builder.rs` (`encode_swap_leg_data`) + اختبار ترميز |
| حسابات الـ hook في الـ metas | حساب برنامج الـ hook نفسه كحساب slice وحيد (نمط DLMM TS SDK عند رجوع resolve فارغًا: `getExtraAccountMetasForTransferHook`)، قبل الـ bin arrays؛ الـ slices تصل للـ builder عبر `SwapLegSpec.hook_slices` و`FlashArbTxParams.leg{1,2}_hook_slices` | `live-probe/src/main.rs` (DLMM metas + composer) |
| قبول الـ composer | مينت intermediate مُهيّأ يُقبل فقط بين رجلَي DLMM؛ غير ذلك رفض fail-closed. DLMM مع مينتات T22 تُقبل فقط برسوم تحويل صفرية حالية (فك epoch-selected) | `live-probe/src/main.rs` |

**حدود صريحة:** الـ hooks التي تحتاج `ExtraAccountMetaList` PDAs محلولة (اكتشاف بمحاكاة متكررة كما في `resolveExtraAccountMetasForExecute`) غير مُنمذجة — محاكاتها تفشل مغلقًا عند التنفيذ بدل بناء ناقص صامت. التحقق الحي لمسار hook فعلي لم يُجرَّب بعد (لا بركة DLMM مُهيأة في المسار الثابت الحالي).

## Addendum — 2026-12-24 end-to-end audit

Full audit (knowledge ingestion, CodeRabbit rounds 1-2, optimizer/accounting parity fixes, Kamino/TxV1 verification, bounded live read-only runs) is recorded in: `KNOWLEDGE-BASE-INDEX.md`, `ONLINE-RESEARCH-SOURCES.md`, `ARCHITECTURE-AUDIT.md`, `KAMINO-FLASH-LOAN-VERIFICATION.md`, `DYNAMIC-BORROW-OPTIMIZER.md`, `PROFIT-ACCOUNTING-SPEC.md`, `DLMM-FEE-DECAY-RESEARCH.md`, `TRANSACTION-V1-VERIFICATION.md`, `TEST-RESULTS.md`, `IMPLEMENTATION-CHANGELOG.md`, `FINAL-READINESS-REPORT.md` (all in `docs/`). Headline: DAMM B->A bound, CLMM limit-order inverse, ledger/objective parity, snapshot required-accounts expansion, getEpochInfo repair, WS reload/invalidation, and ATA PnL treatment corrected (recoverable rent excluded; payer funding separate) with regression tests (pure 71 + live 109 passing, clippy/fmt clean); Orca/Phoenix/PumpSwap remain absent; no live simulation achieved (zero profitable routes in both bounded runs, fail-closed NOT_ATTEMPTED).

