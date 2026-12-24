# منهج تعلّم الأربتراج الذرّي بلغة Rust (أنت Junior، وأنا بعلّمك خطوة بخطوة)

> القاعدة الذهبية: **ما تكتبش كود تنفيذ على السلسلة قبل ما تفهم الرسوم واللقطة والـ Policy وتنجح في كل تمارين المستوى ده.**
> كل تمرين له **أمر تحقّق** تشغّله بنفسك، و**معيار نجاح** واضح. ما تستخدمش محفظة حقيقية ولا مفاتيح في أي تمرين.

---

## المستوى ٠ — تشغيل ما اتعمل بالفعل (١٥ دقيقة)

**اللي هتعمله:**
```powershell
cd arbitrage-lab
cargo test
cargo clippy --all-targets
cargo run --quiet -- --demo
cargo run --quiet -- --demo --json
```

**أسئلة لازم تجاوب عنها قبل ما تنتقل:**
1. ليه الحالة رقم ١ `ALLOW_SHADOW` والحالة رقم ٢ `REJECT`؟ اذكر أكواد الرفض بالترتيب.
2. ليه الحالة رقم ٣ (سواب واحد بس) اترفضت رغم إنها استهلكت كل المدخل (`amount_left = 0`)؟
3. إيه الفرق بين `pool_fee` و`token_transfer_fee_out` في دفتر الرسوم؟

**معيار النجاح:** ٣٤ اختبار ناجح، صفر تحذيرات clippy، وفهمت إن `ALLOW_SHADOW` **مش** معناها «نفّذ».

---

## المستوى ١ — الرياضيات الصحيحة بـ `u128` (الواجب ١)

**اقرأ:** `arbitrage-lab/src/math.rs` + `Solana-DeFi-Knowledge/02-METEORA/dlmm-formulas.md`.

**الواجب (اكتبه بنفسك في `tests/my_math.rs`):**
1. احسب `base_fee_rate` لـ `base_factor = 1000`, `bin_step = 25`, `power = 0` وتأكد إنه `250_000` في precision `1e9`.
2. اختبر إن `dlmm_fee_amount(x, rate, fee_included=false)` دايمًا أكبر من نفس القيمة بـ `fee_included=true`.
3. اكتب اختبار يثبت إن أي تغيير في `volatility_accumulator` يغيّر `total_fee_rate` بس ما يتعدّاش `100_000_000`.
4. اكتب اختبار لـ `kamino_flash_loan_fee` بـ `flash_loan_fee_sf = 0` وبـ `u64::MAX`.

**أمر التحقّق:** `cargo test --test my_math`

**الغلط الشائع اللي لازم تتجنبه:** استخدام `f64` أو `* 0.01` — ده بيكسر التقريب (floor/ceil) ويخليك تربح في الورق وتخسر على السلسلة.

---

## المستوى ٢ — DLMM: البِنات والـ Bitmap (الواجب ٢)

**اقرأ:** `arbitrage-lab/src/dlmm.rs` + `02-METEORA/dlmm-accounts.md` + `04-REFERENCES/dlmm.md` (ثوابت `MAX_BIN_PER_ARRAY` و`BIN_ARRAY_BITMAP_SIZE`).

**الواجب:**
1. اكتب دالة `fn bin_id_for_array(array_index: i64, offset: usize) -> i32` معاكسة لـ `bin_array_index` واختبرها على `-1` و`0` و`1`.
2. ابنِ ٣ بنات بـ `bin_step_bps = 25` واختبر إن السعر بين بن وب التالي بيزيد بنسبة ~0.25%.
3. اختبر إن غياب بن في المنتصف بيرجّع `DlmmError::IncompleteState` **مش** `Ok` بسيولة صفر.
4. اختبر إن `protocol_share_bps = 500` يعطي حصة بروتوكول أقل من `2500` على نفس المبلغ.

**أمر التحقّق:** `cargo test --test arbitrage_dlmm`

---

## المستوى ٣ — دفتر الرسوم و«الخصم مرة واحدة» (الواجب ٣)

**اقرأ:** `arbitrage-lab/src/ledger.rs` + `03-ARBITRAGE-HFT/ATOMIC-ARBITRAGE-AND-FEE-LEDGER.md`.

**الواجب:**
1. ابنِ `FeeLedger` فيه `pool_fee_raw = Some(100)` و`embedded_fee_components = {"pool_fee"}` وتأكد إن `explicit_total_raw` **ما يحسبهاش**.
2. خلّي `token_transfer_fee_out_raw = None` وتأكد إن `unknown_components()` فيه الاسم وإن القرار `REJECT` بـ `UNKNOWN_FEE`.
3. احسب `net_profit_raw` لطريق من رجلين يدوياً بالأرقام الصحيحة وقارنه بنتيجة `evaluate_route`.

**أمر التحقّق:** `cargo test --test arbitrage_engine`

---

## المستوى ٤ — Policy وحدود Solana الحيّة (الواجب ٤)

**اقرأ:** `arbitrage-lab/src/policy.rs` + `docs/ARBITRAGE-C4.md` قسم ٥ + `knowledge/RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md`.

**الواجب:**
1. شغّل `cargo run --quiet -- --demo --max-cu 10000` وسجّل أي حالات اترفضت بـ `CU_LIMIT_EXCEEDED`.
2. شغّل `cargo run --quiet -- --demo --tx-version v0` واشرح ليه حد الحجم اتغيّر من ٤٠٩٦ لـ ١٢٣٢ بايت.
3. اكتب اختبار يثبت إن `allow_live_signing = true` دايمًا بيرجّع `LIVE_SIGNING_FORBIDDEN`.
4. اكتب اختبار يثبت إن `max_slot_spread != 0` مرفوض من `Policy::validate()`.

**أمر التحقّق:** `cargo test --test arbitrage_engine && cargo clippy --all-targets`

---

## المستوى ٥ — Kamino Flash Loan وترتيب التعليمات (الواجب ٥)

**اقرأ:** `03-ARBITRAGE-HFT/KAMINO-FLASH-LOAN-INSTRUCTION-CONTRACT.md` + `SOLANA-HFT-FLASH-LOAN-INTEGRATION-AUDIT.md:60-105`.

**الواجب:**
1. اكتب اختبار يثبت إن تبديل ترتيب `flashBorrowReserveLiquidity` و`flashRepayReserveLiquidity` بيرجّع `INVALID_INSTRUCTION_ORDER`.
2. اكتب اختبار يثبت إن إدراج تعليمة `compute_budget` قبل الـ borrow بيخلي فهرس الـ repay لازم يتحدّث (غيّر `borrow_ix_index`/`repay_ix_index` وشوف النتيجة).
3. اشرح في ٥ أسطر ليه `flashLoanFeeSf == u64::MAX` معناه «flash loans معطّلة» مش «رسم مجاني».

---

## المستوى ٦ — Differential Quote مقابل الـ SDK المثبّت (الواجب النهائي)

**الشرط:** تثبيت `sdk-pins.json` + `SDK_PINS.md`، واستخدام **لقطة حسابات واحدة بنفس الـ slot**.

**الواجب (خارج هذا المستودع، في بيئة اختبار منفصلة):**
1. ثبّت `@meteora-ag/dlmm@1.9.17` و`MeteoraAg/dlmm-sdk@1532e540…` و`Kamino-Finance/klend@686913ee…`.
2. خُد لقطة `LbPair + BinArrays + BitmapExtension + Clock + Mint` عند **نفس الـ slot**.
3. قارن `arbitrage_lab::dlmm::quote_exact_in` مقابل `commons::quote::quote_exact_in` على ١٠ أحجام مختلفة عبر حدود البنات والـ bitmap، وسجّل الفروق في ملف تقرير.
4. **لا توقّع ولا ترسل معاملة** في هذه المرحلة؛ المحاكاة/التنفيذ بواباتهم في `docs/ARBITRAGE-RUNBOOK.md`.

**معيار النجاح:** تقرير فيه slot، الأحجام، الفروق بالـ raw units، وشرح لأي فرق (تقريب/توقيت تحديث الرسم المتغير).

---

## جدول التقدّم (اعمله بنفسك)

| المستوى | الأمر | ✅ |
|---|---|---|
| ٠ | `cargo test && cargo run --quiet -- --demo` | ☐ |
| ١ | `tests/my_math.rs` | ☐ |
| ٢ | `bin_id_for_array` + IncompleteState | ☐ |
| ٣ | دفتر رسوم + عدم الخصم المزدوج | ☐ |
| ٤ | `--max-cu` / `--tx-version` + Policy | ☐ |
| ٥ | ترتيب Kamino + فهرس الـ repay | ☐ |
| ٦ | Differential quote تقرير | ☐ |
