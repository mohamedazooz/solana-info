# Runbook — من `arbitrage-lab` إلى تنفيذ ذرّي فعلي في `SOLANA-HFT`

> هذا المستودع (`solana-info`) **لا يوقّع ولا يرسل معاملات**. التنفيذ الحيّ يتم في `mohamedazooz/SOLANA-HFT` فقط، وبعد إغلاق البوابات بالترتيب.

## ١) خريطة الانتقال

```text
solana-info/arbitrage-lab (Rust, offline)
  ├─ policy.rs / math.rs / dlmm.rs / ledger.rs / engine.rs  ← قواعد وصيغ موثّقة
  ├─ SDK_PINS.md + sdk-pins.json                            ← تثبيت الإصدارات
  └─ 34 اختباراً + C4 + منهج تدريبي + Decoder/Optimizer + بحث استراتيجية
          │  (انسخ القواعد والصيغ، لا تنسخ كود المحاكاة كـ execution)
          ▼
SOLANA-HFT (مستودع منفصل)
  arb-ingestion (WebSocket) → arb-state (slot-coherent snapshot)
  → arb-meteora-dlmm (commons@1532e540…) + arb-kamino-klend (klend-interface@686913ee…)
  → arb-strategy (sizing/optimizer) → arb-tx (borrow/swap/repay)
  → arb-executor (simulate → admit → sign → submit)
```

**ممنوع** إنشاء crates مكررة (`arb-quote`, `arb-routing`, `arb-optimizer`, `arb-flashloan-*`): الوظائف موجودة بالفعل في `arb-*` المذكورة أعلاه (`03-ARBITRAGE-HFT/SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md:21-45`).

## ٢) البوابات بالترتيب (Fail-Closed)

| # | البوابة | التحقق | الحالة |
|---|---|---|---|
| G1 | فهم + اختبارات `arbitrage-lab` | `cargo test && cargo clippy --all-targets && cargo run -- --demo` | ✅ مكتملة |
| G2 | تثبيت الـ SDK والـ IDL | `arbitrage-lab/SDK_PINS.md` + `sdk-pins.json` | ✅ أونلاين 2026-12-23 + تاريخي |
| G3 | تثبيت blob SHA لـ `idls/dlmm.json` (مصدره `main` متحرك) | تحميل محدد بـ commit + حفظ SHA-256 | ⏳ مفتوح |
| G4 | Differential quote: `arbitrage-lab` مقابل `commons::quote_exact_in@1532e540` على لقطة واحدة بنفس الـ slot | ١٠ أحجام + حدود بنات/bitmap + Token-2022 | ⏳ Decoder + Snapshot→Quote منجز في `decode.rs` (cargo test + CLI `decode-quote`)؛ المقارنة الحيّة مقابل commons مطلوبة |
| G5 | اختبارات `SOLANA-HFT` محلياً (`cargo fmt`, `clippy`, `cargo test`) | مقارنة بـ 466 اختبار مسجّل على main | ⏳ مفتوح |
| G6 | Devnet simulation لمسار `Kamino FlashBorrow → DLMM → DLMM → FlashRepay` | تسجيل slot, blockhash, account set, CU, logs, simulation result | ⏳ محظور بـ faucet 410 / رصيد 0 |
| G7 | تنفيذ Devnet موقّع بمحفظة مؤقتة ممولة (0.2–0.5 Devnet SOL فقط) | مطابقة pre/post token deltas ودفتر الرسوم الكامل | ⏳ مفتوح |
| G8 | Mainnet **shadow only** (بدون توقيع) | `above_min_profit=0` + استقرار WebSocket/reconnect | ✅ جزئياً (canary 2026-12-15) |
| G9 | Canary موقّع بسقف صارم + مراجعة أمنية مستقلة | موافقة بشرية صريحة | ⏳ مفتوح |

## ٣) قواعد تنفيذ لا تُخالَف

1. **لقطة واحدة**: `getSlot` مرة واحدة، ثم كل حسابات المسارات من نفس الـ context slot؛ ارفض أي اختلاف (`max_slot_spread = 0`).
2. **Kamino**: `flashBorrowReserveLiquidity` ثم السوابات ثم `flashRepayReserveLiquidity` كتعليمات top-level؛ احسب `borrowInstructionIndex` **بعد** تجميع المتجه النهائي (tip/compute-budget/ATA/memo قد تزاحه). الرسم `U68F60` من `reserve.state.config.fees.flashLoanFeeSf` الحيّ، لا ثابت 0.001%.
3. **Meteora DLMM**: `swap2`، مرّر كل `BinArray` المطلوبة بترتيب العبور + `BinArrayBitmapExtension` خارج `-512…511`، و`remaining_accounts` للـ transfer hooks أولاً ثم البنات؛ رفض أي quote لا يستهلك كل المدخل.
4. **Transaction V1 (SIMD-0385)**: 4096 بايت `base64`، 64 عنوان inline، **بدون ALT**، اضبط `computeUnitLimit` و`loadedAccountsDataSizeLimit` صراحةً في `transactionConfig` (التفريط = 0 وفشل فوري)، و`priorityFee` إجمالي lamports؛ لا تعتمد على ComputeBudget instructions.
5. **Jito**: Bundles حتى ٥ معاملات ذرّية بـ revert protection، تُرتّب بـ total fees/CU؛ tips مستقلة عن priority fee؛ ShredStream متوقف منذ 2026-09-05.
6. **دفتر الرسوم**: كل مكوّن منفصل، لا خصم مزدوج لرسم مضمّن، `unknown` ≠ 0، وكل التحويلات بـ integer ثابت من نفس اللقطة.

## ٤) المصادر الأونلاين والمفتوحة المعتمدة

| المصدر | الاستخدام |
|---|---|
| `https://docs.meteora.ag/llms.txt` | فهرس التوثيق الرسمي الكامل (تحقق 2026-12-23) |
| `https://registry.npmjs.org/@meteora-ag/dlmm/latest` | `1.9.17` + integrity |
| `https://registry.npmjs.org/@meteora-ag/dlmm-pro-sdk/latest` | `0.2.0` + integrity |
| `https://registry.npmjs.org/@kamino-finance/klend-sdk/latest` | `14.1.1` + `gitHead` |
| `https://api.github.com/repos/MeteoraAg/dlmm-sdk/commits/HEAD` | `60a7606d…` (`MINIMUM_LIQUIDITY` / program 0.13.1) |
| `https://solana.com/docs/core/transactions/versioned-transactions` | حدود Transaction V1 و SIMD-0385 |
| `https://docs.jito.wtf/bundles_` و `fullsend_` | Bundles / tips / DBI |
| `solana-foundation/solana-dev-skill` (MCP `gh-solana-dev-skill`) | الـ stack الافتراضي 2026: `@solana/kit`, Codama, LiteSVM/Mollusk/Surfpool |
| `buffalojoec/arb-program`، `coral-xyz/sealevel-attacks`، `MeteoraAg/cpi-examples` | أنماط أربتراج ذرّي وأخطاء أمنية شائعة |

> يُفضّل `@solana/kit` على `@solana/web3.js` v1 للمشاريع الجديدة؛ Gill يُستخدم فقط لترجمة كود قائم.

## ٥) الإجابة على «إيه اللي ممكن نستفيد منه وإزاي وليه؟»

- **نستفيد من الـ ٩٩ ملف معرفة** عشان ما نخترعش ولا ننسخ أرقام قديمة: كل ثابت له مصدر وتاريخ وتصنيف.
- **نستفيد من `arbitrage-lab`** كـ «محاكي قرارات» قبل أي سطر كود تنفيذي: بيمنع الأخطاء المنطقية (خصم مزدوج، slot مختلف، رسوم مجهولة، تجاوز CU/حجم).
- **نستفيد من `SDK_PINS.md`** عشان نربط النسخ الصح (وليس أحدث نسخة عمياء): الفرق بين `dlmm@1.9.17` و`dlmm-pro-sdk@0.2.0` و`klend-sdk@14.1.1` ولقطات ديسمبر ١٠ هو الفرق بين تنفيذ يشتغل وتنفيذ يفشل على السلسلة.
- **نستفيد من `SOLANA-HFT`** كنقطة تنفيذ حيّة بعد البوابات: فيه بالفعل الكرامات والـ adapters وإثبات Devnet تاريخي واحد، فالهدف **التحقق وسد الفجوات** مش إعادة البناء.

> **لا وعود ربح:** المعاملة التاريخية في slot `530093245` والـ quote على Devnet لا يثبتان ربحية Mainnet ولا عمق سيولة ولا استقرار landing.
