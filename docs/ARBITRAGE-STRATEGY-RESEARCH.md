# أفضل استراتيجية وخوارزمية للأربتراج الذرّي — بحث مُتحقق منه (2026-12-23)

> **الخلاصة أولاً:** لا توجد خوارزمية تحقق «أقصى ربح» مضموناً. الأدبيات (LVR/mزادات MEV) تُظهر أن المنافسة تُحوّل معظم
> الألفا إلى Tips ورسوم أولوية يأخذها الـ Block Producer. أفضل ما يمكن بناؤه عملياً هو **أدق تسعير + تحجيم أمثل +
> أعلى احتمال هبوط لكل lamport مدفوع** — ورفض كل ما عداه. لا وعود ربح.

---

## ١) الحل — عقباتنا الحالية ومساراتها الصحيحة

| العقبة (من التجارب الحقيقية) | الحل المعتمد |
|---|---|
| مسح `getProgramAccounts` الواسع يُرفض من المزوّدين (كبير جداً / 429 / بلا فهرسة) | اكتشاف عبر **Meteora DLMM Data API** (`dlmm.datapi.meteora.ag/pools`) أو فلاتر Quark للمينتات (offsets 88/120، 904B)، ثم جلب حسابات محددة فقط بـ `getMultipleAccounts`. |
| لقطة RPC متسلسلة قد تختلط فيها الـ Slots | Snapshot Builder بعلامات Slot: اشتراكات WebSocket لكل حساب، ولا Quote حتى اكتمال كل الحسابات عند **نفس الـ slot** (`max_slot_spread=0`). |
| Differential Quote مقابل الـ SDK لم يكتمل | مُتحقق جزئياً: فكّ الحسابات الحقيقية من الـ IDL وتسعيرها بـ `decode-quote`. الخطوة التالية مقارنة آلية مقابل `commons::quote_exact_in@1532e540` على نفس اللقطة. |
| التوقيع والإرسال محظوران في هذا المستودع | تنفيذ فعلي في `SOLANA-HFT` فقط بعد بوابات G5–G9 في `docs/ARBITRAGE-RUNBOOK.md`؛ هنا القرار والتحقق فقط. |
| CU/حجم المعاملة مع Transaction V1 | محاكاة المعاملة النهائية ⇒ حدّ CU = المستهلك + هامش (انظر §٤)، و`transactionConfig` صريح، وBase64 فوق 1232 بايت. |

---

## ٢) ماذا تقول الأبحاث والمصادر (مُتحقق منها فعلياً)

### أكاديمي — لماذا يتبخر الربح؟
- **LVR (Loss-Versus-Rebalancing):** ‏Milionis et al. صاغوا خسارة الـ LP أمام المراجعين الخارجيين. صيغة حديثة (arXiv:2505.05113):
  `ARB ≈ σ_b² / (2 + 1.716·γ/σ_b)` حيث σ_b تقلّب داخل البلوك وγ رسم الـ AMM — أي الأربتراج يوجد عندما يتجاوز تحرك السعر الخارجي الرسوم، وينكمش كلما ارتفع γ.
- **Diamond (arXiv:2210.10601):** مزاد حق التقاط الـ LVR بين الـ Arbitrageurs والـ Block Producers يقلّل LVR للـ LP — بمعنى آخر **المنافسة تُحرّك الربح نحو الـ Proposer/Tips**، فبيدك كـ Searcher أن تسترد جزءاً فقط إن كنت الأسرع/الأدق.
- **RVR (arXiv:2410.23404):** في >1000 تجربة محاكاة، الرسوم والغاز تقلب النتيجة؛ وحجم Noise Trading الصغير يحسّن اقتصاد الـ AMM. الدرس: **احسب كل التكاليف قبل أي قرار**.

### صناعي — سولانا اليوم
- **Helius MEV Report:** الأربتراج الذرّي هو الشكل المهيمن على Solana، ومثال موثّق لفرصة SOL/USDC حقّق **$0.026 فقط** (2.11513 SOL ⇄ 45 USDC)؛ الخطر الرئيسي رسوم المحاولات المرتدة. ومقال اقتصاديات الـ Validators يذكر أن **58% من حساب الـcompute يُهدر في أربتراج فاشل** — لذلك المحاكاة-أولاً والـ Bundles ذات الـ Revert Protection ليست رفاهية.
- **Jito (وثائق رسمية):** الـ Bundles حتى 5 معاملات ذرّية، تُرتّب بالأعلى (Fees/CU)؛ DBI بصلاحيات منفصلة عن Block Engine؛ ‏FullSend بـ Tips مشروطة حسب الـ TPS (1M/100k/10k lamports عند 5/10/25 TPS).
- **Jupiter Swap API:** مسارا `order/execute` (مُدار بـ MM مع Last-Look) و`build` (تعليماتك أنت). ‏`forJitoBundle=true` يستبعد الـ DEXes غير المتوافقة. سعر الـ CU يُبنى من Percentiles سوقية (افتراضي 50th، و90th بوضع fast) مع محاكاة لحدّ CU.
- **Orca Whirlpools Guide:** محاكاة ⇒ `unitsConsumed + 100_000` هامش، وسعر أولوية من **وسيط آخر 150 بلوك** لرسوم الحسابات المعنية (`getRecentPrioritizationFees`).
- **Metaplex Umi:** هامش 10–20% فوق المستهلك؛ الحدّ الأعلى الزائد يُضعف الأولوية ويهدر بلوك-سبيس.
- **Kamino Swap (Active Simulation):** ثلاث مراحل محاكاة — عند جلب الـ Quote، وبعد 2.5 ثانية (تصفية المنتهي)، وعند التنفيذ — مبدأ عام ممتاز لأي Scanner.

### أوبن سورس (بملاحظات نقدية صريحة)
| المستودع | الفكرة | التحفظ |
|---|---|---|
| `buffalojoec/arb-program` | برنامج On-Chain ‏`TryArbitrage` ثنائي الـ Pool؛ فشل مقصود عند غياب الفرصة لاستغلال Preflight، و‏`concurrency/temperature`، وALT | تعليمي (Pirate Bootcamp) ويستخدم **f32** للحساب — ممنوع إنتاجياً |
| `0xNineteen/solana-arbitrage-bot` | Rust متعدد الـ DEXes | آخر Push في 2023 — مرجع تاريخي فقط |
| `katlogic/solana-arbitrage-bot` | Multi-hop + تحجيم ديناميكي + Geyser/gRPC/Shred | أسلوب «السبام» يحرق رسوم محاولات فاشلة، وgRPC مخالف لسياسة هذا المشروع (`AGENTS.md`: WebSocket مفضّل) |
| `ARBProtocol/solana-jupiter-bot` | توجيه عبر Jupiter Aggregator | خط أساس (Baseline) للأسعار، لا يبني مسارات ذرّية خاصة |

---

## ٣) الخوارزمية الموصى بها (من الاكتشاف إلى الهبوط)

```
1) Discovery     : قائمة مجمعات عبر Data API (liquidity/volume) + تحديثات WS موسومة بالـ Slot
2) Snapshot      : Builder ينتظر اكتمال {LbPair, BinArrays, BitmapExt, Mints, Clock, Reserve}
                   عند Slot واحد — وإلا REJECT صامتاً بالرفض (لا صفر وهمي)
3) Route search  : رسم توكنات/مجمعات:
                     • أولاً دورة ‏A→B→A (الأبسط والأعلى يقيناً — الإثبات التاريخي في مستودعنا)
                     • ثم مثلثات ‏A→B→C→A عبر Bellman-Ford على -log(price) ثم K مسارات بسيطة (Yen)
                       مع حصر الـ Intermediate Tokens في الأعلى سيولة فقط
4) Quote         : محركات صحيحة لكل بروتوكول (DLMM bins / DLMM Pro ticks / CPMM / CLMM)
                   بأرقام صحيحة فقط، Differential-Tested مقابل الـ SDK الرسمي
5) Sizing        : بحث Breakpoint-aware (منسّخ ومُختبر في arbitrage-lab/src/optimize.rs):
                     Grid ‏128 نقطة ← Ternary داخل أفضل قوسين ← فحص ±4 صحيح شامل
                   الهدف صافي الربح بعد رسوم المجمعات المضمّنة (لا تُخصم مرتين)
6) Admission EV  : EV = p_land × net_after_all_costs − expected_failed_cost
                   شروط: net ≥ min_profit + safety_margin، amount_left=0،
                   price_impact ≤ حدّك، CU/حجم/حسابات ضمن الحدود، slot موحّد
7) Tip bidding   : في المزادات (Jito Bundles) ارفع الـ Tip ككسر من الربح المتوقع
                   (عملياً حتى ~50–90% من صافي الربح في المنافسة الشديدة) —
                   لكن أبداً بما يجعل الصافي بعد الـ Tip دون حدّك الأدنى
8) Execution     : محاكاة المعاملة النهائية حرفياً (ASM بثلاث مراحل)
                   CU_limit = consumed + هامش (10–20% أو +100k على نهج Orca)
                   سعر الأولوية: Percentile من الرسوم الحديثة (وسيط 150 بلوك افتراضياً؛
                   ~90th عند السرعة كما في Jupiter fast) — وفي V1 إجمالي Lamports لا معدل ‏/CU
                   bundle ذرّي مفضّل (Revert Protection) وإلا ‏Staked RPC بمعاملة واحدة
9) Reconcile     : قارن الـ Deltas الفعلية بالدفتر؛ أي انحراف ⇒ خفّض الحجم/أوقف المسار
```

### ملاحظات تنفيذية حاسمة
- **`f32` ممنوع** في أي مسار تسعير/محاسبة (خطأ المثال التعليمي الشهير) — `u128` Checked فقط.
- الرسوم المضمّنة في الـ Quote لا تُخصم مجدداً؛ و`unknown` ≠ صفر.
- الـ Priority Fee والـ Jito Tip **مستقلان**: الأول للـ Validators المحليين، والثاني لمزاد الـ Bundle. ‏`MEV-Protect`/Sender يوفّر مسارات بديلة — قِس الـ Landing Rate قبل التعميم.
- ShredStream أُوقف (2026-09-05) — البدائل: BAM/DBI وMaker Priority وDoubleZero؛ ووكلاؤنا في المستودع يفضّلون WebSocket على gRPC أصلاً.

---

## ٤) أين تكمن الميزة فعلياً (ولماذا قد لا تكون في الكبار)؟
- **على أزواج SOL/USDC الكبرى** المنافسة شرسة والهامش يُبتلع بالـ Tips — لا تتوقع عوائد مجدية هناك دون بنية تحتية من الطراز الأول (استضافة قرب الـ Leader، ‏Staked Bandwidth، ‏Low-CU برامج).
- **الأزواج الطويلة الذيل**: منافسة أقل وهوامش أوسع، لكن مخاطر أعلى (Token-2022 Hooks، سيولة رقيقة، Honeypots) — بوابات الـ Policy في `arbitrage-lab/src/policy.rs` وُجدت تحديداً لهذا.
- **الدقة والسرعة أرخص من رأس المال**: Quote مطابق للسلسلة + تجنّب المحاولات الفاشلة (58% هدر!) = ميزة قابلة للقياس قبل أي رأس مال حقيقي.

## ٥) المصادر (تم جلبها والتحقق منها 2026-12-23)
- arXiv:2505.05113, arXiv:2210.10601, arXiv:2410.23404 — نماذج LVR/RVR والمزادات.
- Helius: Solana MEV Report + Validator Economics Primer + Priority Fee API + Sender/MEV-Protect.
- Jito Docs: Bundles (DBI/Block Engine)، FullSend (Tips حسب TPS).
- Jupiter Developers: Swap API (Build/Order/Execute، Percentiles، `forJitoBundle`).
- Orca Whirlpools Send-Transaction Guide؛ Metaplex Umi Optimal Transactions؛ Kamino Swap ASM.
- GitHub: `buffalojoec/arb-program`، `0xNineteen/solana-arbitrage-bot`، `katlogic/solana-arbitrage-bot`، `ARBProtocol/solana-jupiter-bot`.
- داخلياً: `Solana-DeFi-Knowledge/03-ARBITRAGE-HFT/*` و`docs/ARBITRAGE-C4.md`.
