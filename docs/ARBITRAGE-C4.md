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

