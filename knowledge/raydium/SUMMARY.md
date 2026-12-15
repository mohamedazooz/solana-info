# خلاصة وثائق Raydium

هذا تلخيص عربي لمرآة الوثائق الرسمية المجموعة في 2026-12-15. الأرقام والجداول وعناوين البرامج تبقى في الصفحات المرتبطة. ابدأ من [README.md](README.md) إذا كنت تبحث عن صفحة بعينها.

## ما هو Raydium

الوثائق تصف Raydium كمجموعة عقود على Solana، غير وصائية، تشغّل المبادلة والمجمعات ومواضع السيولة وإطلاق الرموز. [raydium.io](https://raydium.io) هو التطبيق الذي يستخدم هذه العقود. Raydium ليس برنامجًا واحدًا: كل عملية (مبادلة، إيداع، حصاد مزرعة) تدخل برنامجًا واحدًا، والواجهة خارج السلسلة هي التي تجعلها تبدو منتجًا واحدًا. اقرأ [ما هو Raydium](introduction/what-is-raydium.md) ثم [المعمارية](protocol-overview/architecture.md).

## المنتجات

- **AMM v4** مجمع حاصل ضرب ثابت من 2021. كان هجينًا مع دفتر OpenBook، ثم أُزيل ذلك الربط والمبادلة تمضي على المنحنى فقط. الوثائق لا توصي به للمجمعات الجديدة. [نظرة](products/amm-v4/overview.md) و[رسومه](products/amm-v4/fees.md).
- **CPMM** نفس المعادلة بلا دفتر أوامر، مع دعم Token-2022. هذا هو الافتراضي للمجمعات الجديدة ثابتة الحاصل. [نظرة](products/cpmm/overview.md).
- **CLMM** سيولة داخل نطاق سعري (تيكات). الموضع يحصّل الرسوم فقط والسعر داخل النطاق، ويُمثَّل بـ NFT لا برمز LP. [نظرة](products/clmm/overview.md) و[التيكات](products/clmm/ticks-and-positions.md).
- **Farm** يوزع مكافآت على من يحجز رمز سيولة أو أصلًا واحدًا. v6 هو جيل الإنشاء الحالي، وv3 وv5 إرث. [نظرة](products/farm-staking/overview.md).
- **Stable AMM** منحنى للأصول المرتبطة، منفصل عن CPMM. [نظرة](products/stable/overview.md).
- **التوجيه** يركّب عدة مجمعات في معاملة واحدة ولا يأخذ رسمًا لنفسه؛ كل قفزة تدفع رسم مجمعها. [نظرة](products/routing/overview.md).
- **الخوارزميات** تشرح الحاصل الثابت، ورياضيات السيولة المركزة، ومنحنيات الترابط، والانزلاق، ورسوم Token-2022، والخسارة غير الدائمة. [الفهرس](products/algorithms.md).

AMM v4 ليس ملغى. المجمعات القديمة تبقى، والانتقال إلى CPMM اختيار. [الإصدارات](protocol-overview/versions-and-migration.md).

## LaunchLab والعقود الدائمة

LaunchLab بيع على منحنى ترابط من غير أن يضع المنشئ سيولة الاقتباس سلفًا. عند حد التخرج تنتقل السيولة إلى مجمع CPMM. الإطلاقات الجديدة تتخرج إلى CPMM. [نظرة](launch-tools/launchlab/overview.md) و[المنحنى](launch-tools/launchlab/bonding-curve.md).

واجهة Perps على `perps.raydium.io` دفتر أوامر تشغّله Orderly، وليست برنامج مجمع Raydium. [بداية الاستخدام](user-guide/user-flows/perpetuals.md).

## كيف تقرأ المجلد

1. صورة عامة: [المقدمة](introduction/README.md) ثم [نظرة البروتوكول](protocol-overview/README.md).
2. استخدام الواجهة: [دليل المستخدم](user-guide/README.md). أول قاعدة أمان فيه: لا تشارك عبارة الاسترداد.
3. بناء أو قراءة حساب: [المنتجات](products/README.md) ثم [دليل المطوّر](developer-guide/README.md).
4. إطلاق رمز: [أدوات الإطلاق](launch-tools/README.md).
5. عنوان برنامج أو رسم أو خطأ: [المرجع](reference/README.md). عناوين البرامج في صفحة واحدة: [Program addresses](reference/program-addresses.md).
6. مسار HTTP: [مرجع API](api-reference/README.md). ملفات OpenAPI في `api-reference/openapi/` وبجانب كل ملف ملاحظة `.summary.md`.
7. تدقيق وصلاحيات ورمز RAY: [الأمان](security-ops/README.md).

كل صفحة إنجليزية تبدأ بملخص عربي قصير بعد البيانات الوصفية. الملخص دليل، والمتن الرسمي هو ما تحته.
