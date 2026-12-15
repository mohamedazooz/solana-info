# المرجع والموارد

جداول البحث: عناوين البرامج، رموز الأخطاء، مقارنة الرسوم، دعم Token-2022، المسرد، ملفات IDL، سجل التغييرات، ثم الهوية البصرية والأدوات المجتمعية والترخيص.

## متى تقرأ هذا القسم

عندما تبحث عن عنوان برنامج أو رمز خطأ أو تعريف مصطلح أو تغيير مؤرخ.

## مفاهيم تمر في هذه الصفحات

عناوين البرامج، ورموز الأخطاء، والمسرد، وIDL، وسجل التغييرات.

## ملخص

هذا قسم بحث لا قسم شرح منتج. صفحة عناوين البرامج هي المكان الوحيد الذي تُحدَّث فيه معرفات البرامج. الصفحة نفسها تقول إن AMM v4 وFarm v3/v5 يبقيان للمجمعات والمواضع القائمة، وإن الإنشاء الجديد يذهب إلى CPMM وCLMM وFarm v6، وإن معرف Farm v3 هو أيضًا برنامج تخزين RAY الأحادي.

مقارنة الرسوم تفرّق بين طريقة كتابة النسبة على السلسلة: AMM v4 يخزن الرسم كـ `x/10,000`، بينما CPMM وCLMM يخزنانه كـ `x/1,000,000`. جدول النسب نفسه في الصفحة. معها رموز الأخطاء، ومصفوفة دعم Token-2022، والمسرد.

ملفات IDL المنشورة هنا لـ LaunchLab وCPMM وCLMM. سجل التغييرات يغطي ما نشرته الوثائق من 2026-04-26 حتى 2026-12-07: انتقال خزائن رسوم LaunchLab، وفتح رسوم المنشئ، ومجمعات CLMM القابلة للتخصيص، والانتقال إلى Anchor 1.0، وإزالة اعتماد OpenBook. الموارد بعده هوية بصرية وأدوات مجتمعية وترخيص.

متن الصفحات أدناه منقول من الوثائق الإنجليزية الرسمية كما نُشر في 2026-12-15. الأرقام والجداول تبقى في الصفحات الإنجليزية.

عدد الصفحات في هذا المجلد: 35.

## الصفحات

### Reference

- [Reference](index.md)
- [Program addresses](program-addresses.md)
- [Error codes](error-codes.md)
- [Fee comparison](fee-comparison.md)
- [Token-2022 support matrix](token-2022-support.md)
- [Glossary](glossary.md)

### Reference / IDL files

- [IDL files](idl.md)
- [LaunchLab IDL](idl/launchlab.md)
- [CPMM IDL](idl/cpmm.md)
- [CLMM IDL](idl/clmm.md)

### Reference / Changelog

- [Changelog](changelog.md)
- [2026-12-07 — LaunchLab: new fee-vault addresses in three steps, and a precise linear curve](changelog/2026-12-07-launchlab-fee-vault-migration.md)
- [2026-10-30 — CPMM: InitializeV2 opens the creator fee to every pool creator](changelog/2026-10-30-cpmm-initialize-v2.md)
- [2026-10-22 — CLMM: CreateCustomizablePoolV2 opens multi-pool creation to everyone](changelog/2026-10-22-clmm-customizable-pool-v2.md)
- [2026-09-30 — CLMM: Anchor 1.0, excess-lamports recovery, and fixed fee owners](changelog/2026-09-30-clmm-anchor-1-and-excess-lamports.md)
- [2026-09-19 — CPMM: the protocol takes a share of the creator fee](changelog/2026-09-19-cpmm-creator-fee-protocol-share.md)
- [2026-09-09 — LaunchLab: Anchor 1.0, excess-lamports recovery, and the end of the transition gates](changelog/2026-09-09-launchlab-anchor-1-and-excess-lamports.md)
- [2026-09-09 — CPMM: Anchor 1.0, excess-lamports recovery, and fixed fee owners](changelog/2026-09-09-cpmm-anchor-1-and-excess-lamports.md)
- [2026-09-09 — AMM v4: Solana 3.0 dependencies and excess-lamports recovery](changelog/2026-09-09-amm-v4-solana-3-and-excess-lamports.md)
- [2026-08-31 — LaunchLab: platform curve rules replace the curve-parameter whitelist](changelog/2026-08-31-launchlab-platform-curve-rules.md)
- [2026-08-27 — LaunchLab: platform holds the withdraw-withheld authority from mint creation](changelog/2026-08-27-launchlab-token2022-withheld-authority.md)
- [2026-08-26 — LaunchLab: platform fee rate cap raised to 500 bps](changelog/2026-08-26-launchlab-platform-fee-rate-cap.md)
- [2026-08-24 — LaunchLab: Token-2022 quote mints](changelog/2026-08-24-launchlab-token2022-quote-mint.md)
- [2026-08-17 — LaunchLab: CPMM-only launches and platform config controls](changelog/2026-08-17-launchlab-cpmm-only-platform-config.md)
- [2026-08-17 — CLMM: restricted-issuer position NFT freezing](changelog/2026-08-17-clmm-restricted-position-nft-freeze.md)
- [2026-08-17 — CPMM: permissionless creator-fee collection](changelog/2026-08-17-cpmm-permissionless-creator-fee-collection.md)
- [2026-07-30 — CLMM: permissioned multi-pools and limit-order frozen-account guard](changelog/2026-07-30-clmm-permissioned-pools.md)
- [2026-07-22 — AMM v4: remove OpenBook / Serum dependency](changelog/2026-07-22-amm-v4-openbook-removal.md)
- [2026-06-22 — Stable AMM: remove dead OpenBook (market) code](changelog/2026-06-22-stable-amm-openbook-cleanup.md)
- [2026-05-18 — CLMM: limit orders, single-sided fee, dynamic fee](changelog/2026-05-18-clmm-limit-orders.md)
- [2026-04-26 — Initial publication](changelog/2026-04-26-initial-publication.md)

### Resources

- [Resources](resources.md)
- [Brand kit](resources/brand-kit.md)
- [Community tools](resources/community-tools.md)
- [License](resources/license.md)
