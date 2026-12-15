# BAM

مجموعة الشريط الجانبي المسماة **BAM** في الصفحة الرئيسية. أربع صفحات منتج. الصفحات المحلية لـ Maker Priority وPreconfirmations ملخصات، وتقول إن التوثيق الكامل على bam.dev. هذا الفهرس ينسخ ما نُشر على docs.jito.wtf فقط.

اقرأ هذا القسم إذا كنت تبني إرسالًا عالي المعدل، أو حزمًا ذرية إلى قادة BAM، أو تحديثات صانع سوق، أو تريد تيار الالتزامات قبل انتشار الـ shreds.

## الصفحات

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| FullSend | إرسال `sendTransaction` بزمن منخفض، التسعير حسب TPS، إرسال المتصفح، النقاط الإقليمية، قوائم MEV، والموقّعون المصرّح لهم | [fullsend.md](fullsend.md) | https://docs.jito.wtf/fullsend/ |
| Bundles | ما هي الحزمة (حتى 5 معاملات، ذرية وبالترتيب)، والفرق بين Direct Bundle Ingest وBlock Engine | [bundles.md](bundles.md) | https://docs.jito.wtf/bundles/ |
| Maker Priority (MPP) | مسار UDP منفصل لصنّاع السوق المسجّلين، وجدولة أعلى الدفعة | [maker-priority.md](maker-priority.md) | https://docs.jito.wtf/mpp/ |
| Preconfirmations | تيار المعاملات التي التزم قائد BAM بتنفيذها، وما ليس نهائية، وكيف يكون الوصول عبر الشركاء | [preconfirmations.md](preconfirmations.md) | https://docs.jito.wtf/preconfirmations/ |

## أقسام FullSend

Overview، Pricing، sendTransaction، Send from the browser (`sendTransactionWeb`)، Regional direct endpoints، Ping، MEV protection، Authorized signers.

## أقسام Bundles

Direct Bundle Ingest (DBI)، Block Engine bundles. صفحة Bundles تحيل `sendBundle` إلى [Low Latency Transaction Send](https://docs.jito.wtf/lowlatencytxnsend/#be-sendbundle-api).

## أقسام Maker Priority

How it works، Who it is for، Learn more.

## أقسام Preconfirmations

What a preconfirmation is, and is not، How to get access، Learn more.
