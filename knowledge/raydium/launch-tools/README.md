# أدوات الإطلاق (LaunchLab)

LaunchLab كما تصفه الوثائق: التداول على منحنى الترابط قبل التخرج، ثم الانتقال إلى مجمع، مع حسابات الإعداد العامة وإعداد المنصة والاستحقاق والتعليمات. تفاصيل الرسوم في صفحات القسم نفسه.

## متى تقرأ هذا القسم

عندما تبني أو تراجع إطلاقًا عبر LaunchLab أو منصة فوقه.

## مفاهيم تمر في هذه الصفحات

LaunchLab، ومنحنى الترابط، والتخرج، وPlatformConfig، واستحقاق الرموز.

## ملخص

قبل LaunchLab كان إطلاق رمز على Raydium يطلب من المنشئ أن يضع سيولة جانب الاقتباس (SOL أو USDC) من ماله. LaunchLab يستبدل هذه الخطوة بمنحنى ترابط: الرمز يُسعَّر بعملة اقتباس، والمشتري يدفع عملة الاقتباس فيرتفع السعر. المنحنى الافتراضي يتصرف كمجمع حاصل ثابت باحتياطيات افتراضية مخزنة على حالة المجمع، وهو الشكل الذي تستخدمه إطلاقات أسلوب Pump.

عند بلوغ حد التخرج تنتقل السيولة المتجمعة تلقائيًا إلى مجمع CPMM. الإطلاقات الجديدة تتخرج إلى CPMM، وتعليمات الهجرة القديمة إلى AMM v4 تبقى للحالة القائمة.

القسم يفصل الإعداد العام، وإعداد المنصة، وقواعد المنحنى، والاستحقاق، والتعليمات، ثم توزيع رسوم المنشئ ورسوم السيولة. نسب الرسوم في صفحاتها داخل هذا القسم، لا في هذا الملخص.

متن الصفحات أدناه منقول من الوثائق الإنجليزية الرسمية كما نُشر في 2026-12-15. الأرقام والجداول تبقى في الصفحات الإنجليزية.

عدد الصفحات في هذا المجلد: 17.

## الصفحات

### LaunchLab

- [LaunchLab](launchlab.md)
- [LaunchLab overview](launchlab/overview.md)
- [LaunchLab bonding curve](launchlab/bonding-curve.md)
- [LaunchLab accounts](launchlab/accounts.md)
- [LaunchLab GlobalConfig](launchlab/global-config.md)
- [LaunchLab PlatformConfig](launchlab/platform-config.md)
- [LaunchLab curve rules](launchlab/curve-rules.md)
- [LaunchLab vesting](launchlab/vesting.md)
- [LaunchLab instructions](launchlab/instructions.md)
- [LaunchLab code demos](launchlab/code-demos.md)
- [LaunchLab platforms](launchlab/platforms.md)
- [LaunchLab creator fees](launchlab/creator-fees.md)

### Token launch flow

- [Launch a token (LaunchLab)](user-flows/launch-token-launchlab.md)

### Tips & Gotchas

- [Tips & Gotchas](launchlab/tips-and-gotchas.md)
- [LaunchLab & CPMM fee reference](launchlab/tips-and-gotchas/launchlab-cpmm-fee-reference.md)
- [LP fee distribution](launchlab/tips-and-gotchas/lp-fee-distribution.md)
- [Redistribute creator fees](launchlab/tips-and-gotchas/redistribute-creator-fees.md)
