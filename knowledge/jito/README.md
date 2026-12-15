# قاعدة معرفة Jito Docs

نسخة محلية من مقالات [docs.jito.wtf](https://docs.jito.wtf/) كما نُشرت في 15 ديسمبر 2026. الأسماء التقنية تبقى بالإنجليزية كما على الموقع. النص تحت كل عنوان مأخوذ من الصفحات المنسوخة، وليس من مصادر خارج الموقع.

## ماذا تغطي هذه النسخة

الموقع توثيق Jito Labs على Read the Docs (المشروع `jito-docs`). تذييل الصفحة الرئيسية يقول إن آخر تحديث للموقع كان 6 نوفمبر 2026.

الصفحة الرئيسية تصف Jito كإرسال معاملات بزمن منخفض، مع أولوية لصانع السوق، وpreconfirmations، ودعم للمطورين. الجمهور المكتوب على الصفحة: التطبيقات، والمتداولون عاليو التردد، وخدمات إيصال المعاملات، ومن يحتاج إرسالًا منخفض الزمن أو حماية MEV أو ذرية بين المعاملات.

الشريط الجانبي الملتقط من الصفحة الرئيسية يقسم الوثائق إلى ثلاث مجموعات:

- **BAM:** FullSend، Bundles، Maker Priority (MPP)، Preconfirmations
- **Block Engine:** Low Latency Transaction Send
- **Legal:** Terms of Use وPrivacy Policy في صفحة واحدة

صفحة **ShredStream** (`/lowlatencytxnfeed/`) منشورة وفي خريطة الموقع، وليست ضمن هذا الشريط.

صفحتا Maker Priority وPreconfirmations على هذا الموقع ملخصان، وتكتبان أن التوثيق الكامل على bam.dev. نُسخ هنا نص docs.jito.wtf فقط.

## التغطية

| البند | العدد |
| --- | --- |
| روابط `firecrawl map` بحد 500 | 9 |
| صفحات وجدها `firecrawl x download` | 10 (التسع، بالإضافة إلى `sitemap.xml`) |
| مقالات نُسخ نصها إلى هذا الفهرس | 8 |
| فشل تنزيل ثم أُعيد سحبها بنجاح | 1: [https://docs.jito.wtf/legal/](https://docs.jito.wtf/legal/) (حد الطلبات في الدقيقة) |
| روابط بلا مقال يُنسخ | 4، مذكورة في «ما لم يُنسخ» |

المقالات الثمانية تطابق روابط الوثائق في الخريطة بعد استبعاد صفحة البحث الفارغة. `sitemap.xml` صف آلة، و`/genindex/` فهرس Sphinx فارغ، و`/opensearch/` يعيد صفحة «غير موجودة».

## الفهرس

### Home

صفحة توجيه. تسمّي المنتجات وتربط FullSend وBundles على هذا الموقع، وتربط Maker priority وPreconfirmations إلى bam.dev رغم وجود صفحتين محليتين لهما.

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| What is Jito? | ما هو Jito، لمن هو، وأسماء المنتجات على الصفحة الرئيسية | [home/what-is-jito.md](home/what-is-jito.md) | https://docs.jito.wtf/ |

شرح القسم: [home/README.md](home/README.md)

### BAM

أربع صفحات منتج تحت عنوان BAM في الشريط.

**FullSend** للمطبقات التي تريد إرسالًا منخفض الزمن وحجمًا عاليًا وخصوصية. الصفحة تطلب نموذج وصول، وتصف واجهة `sendTransaction` المتوافقة مع JSON-RPC على `https://mainnet.hudson.jito.wtf`، مع مفتاح `api_key` في الاستعلام. التسعير بقشيش إلزامي حسب حد TPS: 5 TPS تقابل 1,000,000 lamport، و10 TPS تقابل 100,000، و25 TPS تقابل 10,000. عناوين البقشيش «تُعطى عند منح الوصول» وليست مكتوبة في الصفحة.

**Bundles** لمن يحتاج حتى خمس معاملات تُنفَّذ بالترتيب وبشكل ذري: كلها تنزل أو لا شيء. الصفحة تقارن Direct Bundle Ingest (إلى عقدة BAM، بقائمة سماح) مع مسار Block Engine.

**Maker Priority (MPP)** لصنّاع السوق المسجّلين. معاملات تحديث السعر تذهب إلى Plugin TPU عبر UDP، وتُجدول أول الدفعة. الصفحة تشترط 1 lamport على الأقل لكل compute unit، وتقول إن التسجيل ليس ذاتي الخدمة.

**Preconfirmations** لتيار المعاملات التي التزم قائد BAM بتنفيذها قبل تقطيعها إلى shreds. الصفحة تصفها كالتزام لا كتنبؤ، وتقول إنها ليست نهائية، وإن الوصول عبر شركاء التوزيع (Helius وTriton) من غير حساب Jito.

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| FullSend | الإرسال، التسعير، المصادقة، المتصفح، المناطق، Ping، قوائم MEV، والموقّعون | [bam/fullsend.md](bam/fullsend.md) | https://docs.jito.wtf/fullsend/ |
| Bundles | تعريف الحزمة، وDBI مقابل Block Engine | [bam/bundles.md](bam/bundles.md) | https://docs.jito.wtf/bundles/ |
| Maker Priority (MPP) | كيف يعمل المسار، ولمن، وأين يُطلب التسجيل | [bam/maker-priority.md](bam/maker-priority.md) | https://docs.jito.wtf/mpp/ |
| Preconfirmations | ما الذي يثبته التيار، وما الذي لا يثبته، وكيف الوصول | [bam/preconfirmations.md](bam/preconfirmations.md) | https://docs.jito.wtf/preconfirmations/ |

شرح القسم: [bam/README.md](bam/README.md)

أقسام FullSend على الصفحة: Overview، Pricing، sendTransaction، sendTransactionWeb، Regional direct endpoints، Ping، MEV protection، Authorized signers.

### Block Engine

صفحة واحدة لمسار Block Engine: إرسال معاملة أو حزمة، والمزاد، والبقشيش، وحدود المعدل. الجمهور المكتوب: الباحثون (searchers) والتطبيقات وبوتات تيليغرام وغيرهم ممن يتصلون بـ Block Engine. المدققون في هذه الصفحة يشغّلون عميل Jito-Solana ويتصلون بـ Block Engine، وتُعاد بقشيش الحزم إلى المدققين ومخزّنيهم.

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| Low Latency Transaction Send | النظام، JSON-RPC، المكتبات، sandwich mitigation، البقشيش، المعدل، والأعطال | [block-engine/low-latency-transaction-send.md](block-engine/low-latency-transaction-send.md) | https://docs.jito.wtf/lowlatencytxnsend/ |

شرح القسم: [block-engine/README.md](block-engine/README.md)

أساليب JSON-RPC في الصفحة: `sendTransaction` على `/api/v1/transactions`، و`sendBundle` و`getBundleStatuses` و`getTipAccounts` و`getInflightBundleStatuses` على مسار الحزم `/api/v1`.

### ShredStream

صفحة تشغيل Jito ShredStream Proxy. أعلى الصفحة إشعار إيقاف بتاريخ **5 سبتمبر 2026** وإحالة إلى دليل DoubleZero. النسخ تم في 15 ديسمبر 2026 والصفحة كانت ما زالت على الموقع. الشريط الجانبي للصفحة الرئيسية لا يدرجها.

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| Low Latency Block Updates (Shredstream) | الـ shreds، تشغيل البروكسي، Docker، فك الـ shreds بـ gRPC، والجدار الناري | [shredstream/low-latency-block-updates.md](shredstream/low-latency-block-updates.md) | https://docs.jito.wtf/lowlatencytxnfeed/ |

شرح القسم: [shredstream/README.md](shredstream/README.md)

### Legal

شروط استخدام أدوات docs.jito.wtf وسياسة الخصوصية. تاريخ الشروط المكتوب: 24 يونيو 2025. بريد الخصوصية في الصفحة: privacy@jito.wtf.

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| Legal | Terms of Use وPrivacy Policy | [legal/terms-and-privacy.md](legal/terms-and-privacy.md) | https://docs.jito.wtf/legal/ |

شرح القسم: [legal/README.md](legal/README.md)

## ابحث حسب السؤال

كل سؤال تحته صفحة منسوخة تجيب عنه. الروابط الأصلية هي روابط الموقع. الملف المحلي هو النص الكامل.

| السؤال | أين الجواب |
| --- | --- |
| ما هو Jito ومن يستخدمه؟ | [What is Jito?](home/what-is-jito.md) — https://docs.jito.wtf/ |
| ما منتجات الصفحة الرئيسية؟ | FullSend وBundles وMaker priority وPreconfirmations في [What is Jito?](home/what-is-jito.md) |
| كيف أرسل معاملة FullSend؟ | `sendTransaction` في [fullsend.md](bam/fullsend.md) — https://docs.jito.wtf/fullsend/#sendtransaction |
| كيف أضع مفتاح FullSend؟ | معامل `api_key` على `https://mainnet.hudson.jito.wtf` — https://docs.jito.wtf/fullsend/#authentication |
| كم بقشيش FullSend حسب TPS؟ | جدول Pricing في [fullsend.md](bam/fullsend.md) — https://docs.jito.wtf/fullsend/#pricing |
| أين عناوين بقشيش FullSend؟ | الصفحة تقول إنها تُسلَّم عند منح الوصول: https://docs.jito.wtf/fullsend/#tip-addresses |
| كيف أرسل من المتصفح من غير كشف المفتاح؟ | `POST /api/v1/sendTransactionWeb` مع Authorized Signers — https://docs.jito.wtf/fullsend/#send-from-the-browser-sendtransactionweb |
| ما نقاط FullSend الإقليمية؟ | `ewr1` و`fra1` و`tyo1` على المنفذ 8443 — https://docs.jito.wtf/fullsend/#regional-direct-endpoints |
| كيف أسخّن اتصال FullSend؟ | `GET /api/v1/ping` من غير مصادقة — https://docs.jito.wtf/fullsend/#ping |
| كيف أدير قائمة MEV في FullSend؟ | `/mev-protection/custom-blacklist` و`/mev-protection/default-blacklist` — https://docs.jito.wtf/fullsend/#mev-protection |
| كيف أسجّل موقّعين من غير وضع المفتاح في العميل؟ | `/authorized-signers` — https://docs.jito.wtf/fullsend/#authorized-signers |
| ما هي الحزمة وما حدها؟ | حتى 5 معاملات، بالترتيب، ذرية — [bundles.md](bam/bundles.md) وhttps://docs.jito.wtf/lowlatencytxnsend/#what-are-bundles |
| ما الفرق بين DBI وBlock Engine؟ | جدول المسارين في [bundles.md](bam/bundles.md) — https://docs.jito.wtf/bundles/ |
| كيف أرسل حزمة عبر Block Engine؟ | `sendBundle` في [low-latency-transaction-send.md](block-engine/low-latency-transaction-send.md). صفحة Bundles تحيل إلى https://docs.jito.wtf/lowlatencytxnsend/#be-sendbundle-api |
| كيف أرسل معاملة واحدة عبر Block Engine؟ | `sendTransaction` على `/api/v1/transactions` — https://docs.jito.wtf/lowlatencytxnsend/#sendtransaction |
| كيف أصادق على Block Engine بـ UUID؟ | ترويسة `x-jito-auth` أو `?uuid=` — https://docs.jito.wtf/lowlatencytxnsend/#json-rpc-authentication-uuid |
| كيف أعرف حالة حزمة؟ | `getBundleStatuses` و`getInflightBundleStatuses` (الصفحة تذكر معرفة inflight خلال آخر 5 دقائق في استكشاف الأخطاء) |
| كيف أحصل على حسابات البقشيش؟ | `getTipAccounts`. الصفحة تقول إن هناك 8 حسابات وتطلب اختيار واحد عشوائيًا |
| ما الحد الأدنى لبقشيش Block Engine؟ | 1000 lamport للحزم، وفي استكشاف الأخطاء: الحد الأدنى للبقشيش 1000 lamport — https://docs.jito.wtf/lowlatencytxnsend/#tip-amount |
| أين أرضية البقشيش الحية؟ | `https://bundles.jito.wtf/api/v1/bundles/tip_floor` و`wss://bundles.jito.wtf/api/v1/bundles/tip_stream` ولوحة https://explorer.jito.wtf/tip-floor |
| ما حد المعدل الافتراضي؟ | طلب واحد في الثانية لكل IP لكل منطقة. الصفحة تقول إن الإرسال الافتراضي لم يعد يحتاج مفتاحًا معتمدًا — https://docs.jito.wtf/lowlatencytxnsend/#rate-limits |
| ماذا يعني خطأ `The supplied pubkey is not authorized to generate a token`؟ | قسم Authorization Issues: غالبًا حقل مفتاح المصادقة يُفحص من غير حاجة، والصفحة تقول استخدم Null أو None |
| كيف أطلب حد معدل أعلى؟ | تذكرة Discord المربوطة في الصفحة — https://docs.jito.wtf/lowlatencytxnsend/#custom-rate-limit-request |
| كيف أخفف sandwich على Block Engine؟ | مفتاح عام يبدأ بـ `jitodontfront` في المقدمة — https://docs.jito.wtf/lowlatencytxnsend/#sandwich-mitigation |
| ما مناطق Block Engine؟ | جدول Mainnet (Amsterdam, Dublin, Frankfurt, London, New York, Salt Lake City, Singapore, Tokyo) وTestnet (Dallas, New York) في [low-latency-transaction-send.md](block-engine/low-latency-transaction-send.md) |
| أي مكتبات لغة يذكرها الموقع؟ | jito-py-rpc وjito-js-rpc وjito-rust-rpc وjito-go-rpc في Getting Started |
| ما علاقة المدققين والمخزّنين بالبقشيش؟ | نظرة النظام: بقشيش الحزم يُعاد إلى المدققين ومخزّنيهم (stakers). لا توجد في الصفحات المنسوخة صفحة منتج تخزين أو JitoSOL |
| من هم الـ searchers هنا؟ | صفحة Bundles تذكر باحثًا أو تطبيقًا معتمدًا لـ DBI. صفحة Preconfirmations تحيل تفاصيل الباحث إلى bam.dev. لا توجد صفحة «دليل الباحث» مستقلة على هذا الموقع |
| ما هو MPP وكيف أُقبل؟ | [maker-priority.md](bam/maker-priority.md) — نموذج التسجيل، والإعداد الحي على `/api/v1/mpp/config` لكل عقدة BAM |
| ما هي Preconfirmations وهل هي نهائية؟ | التزام قائد BAM قبل الـ shreds، وليست نهائية — [preconfirmations.md](bam/preconfirmations.md) |
| كيف أصل إلى تيار Preconfirmations؟ | عبر Helius أو Triton كما كتبت الصفحة، من غير حساب Jito |
| كيف أشغّل ShredStream؟ | [low-latency-block-updates.md](shredstream/low-latency-block-updates.md) — مفتاح معتمد، UDP، `BLOCK_ENGINE_URL`، المناطق، `DEST_IP_PORTS` |
| هل صفحة ShredStream تقول إن الخدمة مستمرة؟ | الإشعار في أعلى الصفحة يحدد الإيقاف في 5 سبتمبر 2026 ويحيل إلى DoubleZero |
| أين gRPC في هذه النسخة؟ | مقدمة Block Engine تقول إن الإرسال يمكن أن يكون gRPC أو JSON-RPC، وقسم API يوثّق JSON-RPC. التفاصيل التنفيذية لـ gRPC في هذه النسخة هي منفذ فك shreds في صفحة ShredStream (`GRPC_SERVICE_PORT` و`shredstream.proto`) |
| أين REST خارج JSON-RPC الخاص بـ Block Engine؟ | أرضية البقشيش `GET https://bundles.jito.wtf/api/v1/bundles/tip_floor`، ومسارات FullSend (`sendTransaction` و`sendTransactionWeb` و`ping` وقوائم MEV والموقّعون) |
| ما الرسوم: priority fee مقابل tip؟ | FullSend: بقشيش إلزامي حسب TPS. Block Engine: لـ `sendTransaction` الصفحة توصي بتقسيم 70/30 بين priority fee وJito tip، ولـ `sendBundle` تقول إن بقشيش Jito هو الذي يهم. تحذير الصفحة: البقشيش لا يعطي أولوية عند قائد ليس Jito-Solana |
| لماذا تنزل معاملة ثم تفشل؟ | قسم Failed Transactions / Uncled Blocks في صفحة Block Engine |
| ما الشروط والخصوصية؟ | [terms-and-privacy.md](legal/terms-and-privacy.md) — https://docs.jito.wtf/legal/ |

## ما لم يُنسخ كصفحة معرفة

| الرابط | السبب |
| --- | --- |
| https://docs.jito.wtf/search/ | واجهة بحث Read the Docs. الملف الخام بلا مقال. محفوظ في `.firecrawl/docs.jito.wtf/search/index.md` |
| https://docs.jito.wtf/sitemap.xml | خريطة موقع XML عناوينها ملتصقة من غير شرطة (`docs.jito.wtfbundles`). ليست مقالًا |
| https://docs.jito.wtf/genindex/ | فهرس Sphinx عنوانه Index ثم تذييل الاستضافة، من غير مدخلات |
| https://docs.jito.wtf/opensearch/ و https://docs.jito.wtf/opensearch.xml | الصفحتان المعادتان تقولان إن الصفحة غير موجودة |
| bam.dev وصفحات Helius وTriton وDoubleZero | روابط خارجية كتبتها مقالات Jito كـ «توثيق كامل» أو شركاء. خارج نطاق docs.jito.wtf |
| صور `_images/` | بقيت روابطها داخل الماركدون (`dbi-flow.svg` و`systemdiagramv2.png` و`matrixtxnsv4.png`). لم تُنزَّل ملفات الصور |

لا توجد في الخريطة نسخ لغات `/zh` أو `/ja` أو `/fr` لتُستبعد.

## الملفات

```text
knowledge/jito/README.md
knowledge/jito/sources.json
knowledge/jito/home/
knowledge/jito/bam/
knowledge/jito/block-engine/
knowledge/jito/shredstream/
knowledge/jito/legal/
```

المرآة الخام: `.firecrawl/docs.jito.wtf/`. قائمة روابط الخريطة الأولى: `.firecrawl/docs.jito.wtf-urls.json`.

أمثلة المفاتيح في الصفحات هي عناصر نائبة من الموقع (`<YOUR_API_KEY>` و`<uuid>`)، وليست مفاتيح تشغيل.

## إعادة التشغيل

```text
workflow: firecrawl-knowledge-base
source: https://docs.jito.wtf/
goal: docs
depth: exhaustive
output_dir: .firecrawl/docs.jito.wtf/ and knowledge/jito/
```

أوامر هذه الجولة: `firecrawl map` بحد 500، ثم `firecrawl x download` بصيغة markdown وحد 200 والخيار `-y` من غير لقطات شاشة، ثم `firecrawl scrape` لصفحة Legal بعد حد المعدل، ولـ `/genindex/` و`/opensearch/`.
