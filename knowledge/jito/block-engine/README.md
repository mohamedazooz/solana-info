# Block Engine

مجموعة الشريط الجانبي **Block Engine**. صفحة واحدة طويلة: Low Latency Transaction Send.

اقرأها إذا كنت ترسل معاملة واحدة أو حزمة عبر Block Engine، أو تبحث عن عناوين المناطق، أو `sendTransaction` / `sendBundle` / حالة الحزمة / حسابات البقشيش، أو حدود المعدل، أو مكافحة sandwich، أو أرضية البقشيش.

المقدمة تقول إن الإرسال يمكن أن يكون عبر gRPC أو JSON-RPC. قسم API في الصفحة يوثّق طلبات JSON-RPC. لا يوجد في هذه الصفحة مرجع أساليب gRPC منفصل.

## الصفحات

| الصفحة | ماذا تجيب | الملف | الأصل |
| --- | --- | --- | --- |
| Low Latency Transaction Send | نظرة النظام، مزاد الحزم، واجهة JSON-RPC، مكتبات اللغات، sandwich mitigation، البقشيش، حدود المعدل، واستكشاف الأخطاء | [low-latency-transaction-send.md](low-latency-transaction-send.md) | https://docs.jito.wtf/lowlatencytxnsend/ |

## أقسام الصفحة

System Overview، API (Transactions وBundles)، Getting Started، Sandwich Mitigation، Tips، Rate Limits، Custom Rate Limit Request، Troubleshooting.

أساليب JSON-RPC الموثّقة في الصفحة: `sendTransaction`، `sendBundle`، `getBundleStatuses`، `getTipAccounts`، `getInflightBundleStatuses`.
