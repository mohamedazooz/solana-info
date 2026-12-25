# خطة بناء Arbitrage بطرق ربح حديثة باستخدام Flash Loans — 2026-12-24

> **المشرف:** تجميع 5 agents متوازيين (code-explorer، architect، rust-reviewer،
> harness-optimizer، comment-analyzer) + شريحة تنفيذ واحدة مُتحقق منها.
> **النطاق:** `solana-info/arbitrage-lab` (مختبر + `live-probe` قراءة فقط) ومرجع
> `SOLANA-HFT` للتنفيذ. **لا توقيع ولا بثّ Mainnet في هذا النطاق.**
> **لا ضمان ربحية:** آخر مسوحات Mainnet القرائية (WSOL report 2026-12-24) =
> صفر دورات رابحة بأسباب رفض موثّقة لكل مرشح.

## 1) جرد استخدامات الـ Flash Loan (كل ما وُجد فعلاً)

المقرض الوحيد المُكوَّد: **Kamino KLend** (`FlashLoanSource` trait في
`SOLANA-HFT/crates/arb-protocol-interface`، تنفيذ واحد
`arb-kamino-klend`). لا يوجد Marginfi/Save/Solend/Drift flash adapter
في أي ريبو — أي ذكر لهم في المعرفة سياق عام لا تنفيذ.

| # | الاستخدام | الحالة | الدليل |
|---|---|---|---|
| 1 | Kamino 2-hop atomic (قرار offline) | مُنفّذ (lab) | `arbitrage-lab/src/policy.rs`, `engine.rs`, `math.rs` (U68F60) |
| 2 | رسم فلاش U68F60 (min 1، `u64::MAX`=معطّل) | مُنفّذ ×3 نسخ | `math.rs:254`، `ledger.rs:217`، HFT `arb-kamino-klend` |
| 3 | 2-hop + محاكاة + توقيع/Jito (HFT) | مُنفّذ، مفعل افتراضياً Shadow | `arb-tx:861`، `arb-executor/engine.rs:786` |
| 4 | Multi-hop/SPFA cycles ‏N≥2 (حتى 6 في HFT) | مُنفّذ | `live-probe/graph.rs,optimizer.rs`؛ `arb-tx:1149` |
| 5 | Triangular cycles | مُنفّذ كجزء من #4 | `live-probe/graph.rs` SPFA |
| 6 | Cross-DEX ‏(Meteora↔Raydium…) | مُنفّذ | adapters في الريبوين |
| 7 | Split routing | **تشخيص فقط** — بلا tx wiring | `live-probe/optimizer.rs:655` `evaluate_split_routing` |
| 8 | DW-B fee-decay backrun ‏(DLMM) | مُنفّذ في probe فقط، unit-proven لا حيّ | `lazy_decay_sniper.rs`، `optimizer.rs find_decay_breakeven` |
| 9 | Whale-skew backrun trigger | Trigger/report فقط | `optimizer.rs compute_backrun_trigger` |
| 10 | JIT liquidity | **غائب** | لا كود ولا تصميم |
| 11 | Liquidation بفلاش | Doc-only (مثال upstream) | `Solana-DeFi-Knowledge/04-REFERENCES` |
| 12 | Collateral swap / refi / deleverage | Doc-only (Multiply upstream) | `01-KAMINO/flash-loans.md` |
| 13 | Kamino Multiply looping | Doc-only | `01-KAMINO/multiply*.md` |
| 14 | Stable-swap arb | جزئي/عام (venue موجود، بلا استراتيجية مخصصة) | HFT `arb-raydium-stable` |
| 15 | ‏Jupiter كساق فلاش | **ممنوع صراحة** | `live-probe/rpc.rs`: "NOT assumed composable" |
| 16 | Quote بلا فلاش (demo) | مُنفّذ للاختبار | `demo.rs` `require_flash_repay=false` |
| 17 | مقرضون آخرون | **غير موجودين — لا تُخترع** | trait واحد + impl واحد |
| 18 | قروض متزامنة متعددة | غائب/مقيد بروتوكولياً | بناء واحد borrow/repay لكل tx |

ثوابت السداد: borrow وrepay تعليمات top-level في نفس المعاملة (لا CPI)،
و`borrow_instruction_index` يُحسب من المتجه النهائي بعد ATA/tip
(`live-probe/tx_builder.rs`، `arb-tx/tests/compose.rs`).
قيود الأصل: `live-probe` = WSOL فقط كعملة اقتراض؛ HFT = أي reserve
قابل للفلاش؛ الـ lab القديم فيه سقف صلب `1e12` (يُزال لصالح توفر الـ reserve).

## 2) حدود الرانتيم الحاكمة (من Anza/Agave — الكود يفوز على المقال)

- Legacy/v0: ‏1232 بايت، ALT ‏(v0)، رسوم أولوية micro-lamports/CU عبر ComputeBudget.
- **Transaction v1 ‏(SIMD-0385، مفعّلة Mainnet ‏2026-09-15):** ‏4096 بايت،
  base64، بلا ALT، ≤64 عنواناً inline، الحدود في `transactionConfig`،
  الأولوية = **total lamports**، تعليمات ComputeBudget بلا أثر،
  القيمة غير المعيّنة = 0 وفشل فوري.
  الدليل: `Anza-Docs/agave/rpc/src/rpc.rs:3849` (base58 يبقى 1232)،
  `program-runtime/src/execution_budget.rs:26,35,40` ‏(CU ‏1.4M، heap ‏256KiB،
  loaded ‏64MiB). المصدر التاريخي 1232-only في
  `Anza-Docs/source/src/proposals/versioned-transactions.md` لا يُعدَّل؛
  الصحيح في `pages/` + `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md`.

## 3) المعادلة الموحّدة للربح (integer، بعملة الاقتراض)

```text
G = Qn(...Q2(Q1(L)))              exact integer quotes (رسوم DEX داخل Q مرة واحدة)
P_gross = G - L - FlashFee(L)     FlashFee = U68F60 من fee_sf الحي، min 1
C_lamports = 5_000 + priority_TOTAL + jito_tip + ATA_rent(إن وُجدت)
P_net = P_gross - C_B             C_B = تحويل lamports لعملة الاقتراض؛ بلا تحويل موثوق = رفض
E[P] = p_land*P_net - (1-p_land)*C_fail
Admission: P_net >= required_min + margin  AND  E[P] > 0
```

قواعد لا تُخالَف: رسم مجهول = `None` = رفض؛ رسم مضمّن في quote يُخصم
مرة واحدة؛ لقطة واحدة بنفس المصدر والـ slot (spread = 0) لكل الأرجل؛
Token-2022 بلا شروط مُجلبة فعلياً = رفض.

## 4) كتالوج الطرق الحديثة مرتّبة بالقيمة/الجدوى لهذا الكود

| # | الطريقة | جاهزية | ملاحظة حاسمة |
|---|---|---|---|
| 1 | 2-pool cross-DEX ذري | ~75% | كل القطع موجودة؛ ينقص إثبات landing + soak |
| 2 | DW-B fee-decay backrun | ~65% | ميزة فريدة هنا؛ لم يُثبت حيًّا بعد |
| 3 | Multi-hop SPFA/triangular | ~60% | WSOL-anchor مقصود حالياً في الـ probe |
| 4 | Long-tail/lazy sniper | ~55% | يحتاج allowlist + Token-2022 صارم |
| 5 | Stable/numeraire عام | ~45% | ix عام؛ يحتاج reserves حية لكل mint |
| 6 | Split routing | ~40% | Quote بلا tx wiring؛ يضاعف الحسابات |
| 7 | Collateral swap/refi | ~25% | بحث مستقل (obligations) |
| 8 | CEX-hedged | ~30% overlay / 0% ذري | منتج منفصل غير ذري |
| 9 | Liquidation | ~15% | لا scanner ولا builder — بحث جديد كلياً |
| 10 | JIT | ~5% | يحتاج تصميم bundling/inventory منفصل |

## 5) المعمارية المستهدفة والمراحل

```text
arbitrage-lab (pure core)          live-probe (read-only)            SOLANA-HFT (execution)
venues exact quotes        ──►     discovery + SPFA funnel    ──►    arb-* adapters + executor
ledger/borrow_optimizer            same-slot snapshot                Shadow default
policy fail-closed                 DW-B phase-2 requote              mainnet-live hard-refused
        └──────── shadow recorder: unsigned v1 + simulate + JSON ◄────────┘
```

| مرحلة | المحتوى | بوابة خروج |
|---|---|---|
| P0 قراءة/إثبات (الآن) | Quotes + ledger + بناء unsigned + simulate | Quote↔simulate parity؛ funnel reconciled؛ أسباب رفض لكل مرشح |
| P1 Shadow soak | 2-pool + DW-B في Shadow ‏(HFT) | صفر mismatch غير مفسّرة؛ عدّاد DW-B حي معروف؛ لا submit |
| P2 Devnet canary | توقيع Devnet فقط بمبالغ اختبار | Landing + reconcile؛ معايرة `p_land` حقيقية |
| P3 Mainnet canary | مبالغ دنيا | كل بوابات §7 مغلقة + موافقة بشرية صريحة ورفع الحظر الصلب بقرار مستقل |

## 6) الشريحة المُنفّذة الآن (2026-12-24، `arbitrage-lab` فقط)

نفّذها عامل التنفيذ تحت إشراف بعد تقارير الـ 5 agents:

1. **كسر ترجمة `fee_on_input`:** المواقع الإنتاجية كانت مُهاجرة أصلاً؛ أُصلح
   الاستخدامان المتبقيان في الاختبارات (`tests/arbitrage_snapshot.rs`،
   وfixture `NormalizedQuote` في `tests/arbitrage_engine.rs` أُعيد لحقله `fee_on_input: bool`).
2. **ازدواج رسم الفلاش (A1):** `src/engine.rs` كان يطرح الرسم مرتين
   (`gross = final - repay` ثم طرح الـ ledger الشامل للرسم). الآن الأساس
   `principal` فقط والرسم يُطرح مرة واحدة عبر الـ ledger.
   اختبار انحدار: `flash_fee_is_subtracted_exactly_once_in_engine_net`
   (final=2000, principal=1000, fee=10 ⇒ net=980؛ القديم 970). **ناجح.**
3. **Fail-closed للترميز:** `live-probe/src/tx_builder.rs`
   `encode_swap_leg_data` يرجع `Err` للبرنامج المجهول (حُذف الـ fallback
   الصامت لترميز Meteora القديم) والبيلدرات صارت `Result` متسلسلة.
4. **ميزانية V1:** `compile_v1_transaction_unsigned` يرفض CU خارج
   `1..=1_400_000` وloaded خارج `1..=64MiB` قبل البناء، وتحويلات
   `as u8/u16` الصامتة بقت `try_from` مُتحققاً. اختبار حدود جديد ناجح.
5. **حارس DAMM Token-2022:** أعلام `token_*_t22_fetched`؛ الاقتباس يفشل
   مغلقاً إن لم تُجلب شروط التحويل فعلياً. أثر جانبي موثّق: مسار إدخال
   الكاش المباشر في `main.rs` (~2071) صار ميتاً وظيفياً حتى يُمرَّر عبر
   `build_damm_live_pools` — آمن لكنه يحتاج توصيلاً لاحقاً.
6. **إكمالات عمل متزامن (شفافية):** الحقول الناقصة `DecodedBin`
   (limit-order) وتحديث نداءات `dlmm_fee_split` في اختبارات الرياضيات
   أُكملت بأدنى حد لتستقيم الترجمة؛ و`#[allow(dead_code)]` واحدة على
   الـ wrapper التجريبي مطابقة لأخواتها. الشجرة كانت تتغير أثناء العمل.

**تحقق مُشاهَد:** `cargo test --all-targets` في الـ lab = **64 ناجح**؛
`cargo clippy -- -D warnings` = نظيف؛ في `live-probe`:
`cargo test --all-targets` = **86 ناجح** وclippy نظيف.
`cargo fmt` لم يُشغَّل (سيعيد تشكيل ملفات المستخدم المتسخة).

## 7) نتائج حرجة لم تُنفّذ بعد (مسجّلة، لا مخبأة)

| البند | الخطورة | الحالة |
|---|---|---|
| بوابة profitable في probe بلا حد ربح أدنى ‏(A2) | متوسطة | مفتوح — أثره عدّادات funnel مضلّلة |
| عبارة "VERIFIED POSITIVE ON-CHAIN" لاقتباس محلي ‏(A3) | وثائق | مفتوح — يُعاد تسميتها `locally_quoted` |
| رسم أولوية v1 مشتق legacy في probe ‏(A4) | متوسطة | مفتوح — signal فقط حالياً، يُستبدل بمقدّر landed-total |
| Demo يطلع ComputeBudget تحت v1 ‏(A5) | منخفضة | مفتوح |
| `lending_market_authority_pda` fallback صامت ‏(~499) | عالية | مفتوح — يرجع عنوان السوق نفسه عند الفشل |
| `borrow_idx as u8` بتر في multi-hop builder | منخفضة | مفتوح |
| وثائق HFT: حظر Mainnet الصلب غائب، حدود خسارة موصوفة كسقوف وهي `UNLIMITED_CAP`، خلط processed/confirmed ‏(A6/A7/S1–S5) | عالية وثائقياً | مفتوح في ريبو HFT — الكود يفوز، الوثائق تُصحّح هناك |
| Shadow soak ‏≥24h–7d ومراجعة أمنية مستقلة وإثبات Jito DBI | بوابات P1/P3 | مفتوحة |

## 8) تقييم الجاهزية (بعد الدمج)

| الهدف | الجاهزية |
|---|---|
| `solana-info` كمختبر قرار/بحث | ~70% بعد إصلاحات الشريحة |
| `live-probe` قياس Mainnet قراءة فقط | ~70% (أسباب رفض صادقة؛ صفر رابح آخر مسح) |
| `SOLANA-HFT` Shadow/محاكاة | مهيأ للـ soak (بواباته التقنية موجودة) |
| Devnet canary محدود | ~60% |
| Mainnet canary/إنتاج | **غير جاهز** — حظر صلب في الكود + بوابات §7 |

## 9) الـ Harness (عمل المشرف في هذه الجولة)

Baseline ‏(Agent 4): Hooks ‏2، Evals ‏3، Routing ‏4، Context ‏4،
Safety ‏3، Docs-sync ‏5 من 10. طُبّق في هذه الجولة: `AGENTS.md` جذري
في `solana-info`، سكربت `scripts/harness_audit.py` ‏(stdlib، بلا
subprocess، يفحص أسماء المتغيرات فقط) + خطوة CI، وملفات
`.cursor/agents/` الأربعة. **لم يُطبّق:** أي جراحة `.env` أو أسرار
(P2 اقتراح للمشرف البشري — التكرار ومفاتيح LIVE موثّقة في التقرير).
تشغيل محلي للسكربت (2026-12-24) رجع **EXIT=1 متعمداً**: مسك تكرار
`TELEGRAM_BOT_TOKEN` ومفاتيح LIVE في `envFile` الـ MCP — ده بالضبط
شرط P2. في CI نظيف (بلا `.env`) التحذيرات فقط لا فشل.
