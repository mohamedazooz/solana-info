# أرشيف وثائق Agave — docs.anza.xyz

أرشيف محلي لوثائق عميل **Agave** المنشورة على [docs.anza.xyz](https://docs.anza.xyz/). الصفحة الرئيسية تصف Agave بأنه تفرع من عميل سولانا الأصلي الذي كانت تصونه Solana Labs، وتطوره الآن Anza. مصدر المستودع الرسمي للوثائق هو [anza-xyz/docs.anza.xyz](https://github.com/anza-xyz/docs.anza.xyz)، وترخيصه Apache-2.0 في [`source/LICENSE`](source/LICENSE).

هذا الأرشيف يحتفظ بأربع طبقات، كلها موجودة في المجلد:

1. **ملفات Markdown الأصلية والكود المكتوب داخلها** في [`source/src`](source/src).
2. **كود موقع الوثائق** (Docusaurus): الإعداد، السايدبار، المكوّنات، وسكربتات البناء في [`source`](source).
3. **نسخة حية من الصفحات المنشورة** في [`pages`](pages)، بما فيها الصفحات التي ليست ملفات Markdown في المستودع.
4. **كود عميل Agave** في [`agave`](agave): شجرة `master` الكاملة عند كوميت واحد، من [anza-xyz/agave](https://github.com/anza-xyz/agave).

التلخيص العربي لأهم العناوين: [SUMMARY.md](SUMMARY.md).

تصحيح تشغيلي مؤرخ 2026-12-20 لحقائق الأربيتراج الذري، دون إعادة كتابة مصدر agave: [RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md](RUNTIME-ERRATA-ATOMIC-ARBITRAGE.md). صفحات `pages/` نسخة متداخلة مع `SOLANA-HFT/main-knowledge/Anza-Docs/pages`.

لو بتدور على موضوع ومش عارف الملف: [دليل البحث](../.firecrawl/docs.anza.xyz/README.md).

## ماذا نُسخ

| الطبقة | المكان | ما بداخلها |
| --- | --- | --- |
| Markdown الأصلي | `source/src/**/*.md` و `source/src/index.mdx` | 125 ملف Markdown بالإضافة إلى `index.mdx`. أمثلة الأوامر وكود Rust/CLI موجودة داخل السياج ``` في نفس الملفات. [`source/README.md`](source/README.md) ملف إضافي خاص بالمستودع |
| كود الموقع | `source/sidebars.js`, `source/docusaurus.config.mjs`, `source/components/`, `source/src/theme/`, `source/build.sh` | تعريف التنقل والصفحة الرئيسية وسكربت البناء |
| أصول المحتوى | `source/static/img/` و `source/src/runtime/zk-docs/*.pdf` | صور المخططات و7 ملفات PDF لبرنامج ZK ElGamal |
| الصفحات المنشورة | `pages/` | 128 صفحة من sitemap، بدون صفحات ناقصة |
| صور النسخة المنشورة | `assets/images/` | 10 صور كانت روابطًا على الموقع الحي |
| كود العميل | `agave/` | 1816 ملفًا متتبعًا، منها 1229 ملف Rust. شجرة العمل 26.6 MB |

تاريخ سحب الموقع الحي: **2026-12-15**. خريطة الموقع أعادت HTTP 200 و128 عنوانًا، والحفظ انتهى بـ 128 صفحة و0 فشل.

نسخة المستودع المصدر: الكوميت `a76070548c25de791bf064c01cdeaee94c861301`، الرسالة `chore: update recommended Solana CLI version to v4.5.0-rc.1 (#47)`، بتاريخ 2026-11-28.

لم يُنسخ مجلد KaTeX الجاهز داخل `static/katex` لأنه مكتبة عرض معادلات وليست محتوى Anza.

كود العميل في `agave/` هو checkout بعمق 1 من `master` عند `72ca0d37f51b6064a0c090879f5d148943653c8e`، الرسالة `Vote: removes VoteStateTargetVersion (#17447)`، بتاريخ 2026-12-15. ملف [`agave/rust-toolchain.toml`](agave/rust-toolchain.toml) يثبت Rust `1.99.1`. الترخيص Apache-2.0 في [`agave/LICENSE`](agave/LICENSE). مجلد `.git` المحفوظ هو هذا الكوميت فقط، وحجمه 5.5 MB. رقم حجم المستودع على GitHub يقارب 550 MB لأنه يشمل التاريخ، وهذا الأرشيف لا يضم ذلك التاريخ. لم يُبنَ المشروع ولم تُشغَّل اختباراته.

## أين تقرأ النص والكود

الملفات الأصلية هي المصدر الأدق للأمثلة. النسخة في `pages/` نص الصفحة كما ظهر على الموقع، وقد تتسطح فيها بعض الجداول وصناديق التنبيه.

| القسم | الملفات الأصلية |
| --- | --- |
| البداية | [`source/src/index.mdx`](source/src/index.mdx) |
| ما هو الفاليديتور و RPC | [`what-is-a-validator.md`](source/src/what-is-a-validator.md), [`what-is-an-rpc-node.md`](source/src/what-is-an-rpc-node.md) |
| الأسئلة وسياسة التوافق | [`faq.md`](source/src/faq.md), [`backwards-compatibility.md`](source/src/backwards-compatibility.md) |
| سطر الأوامر والمحافظ | [`source/src/cli/`](source/src/cli) |
| العناقيد | [`source/src/clusters/`](source/src/clusters) |
| الإجماع، ومنها Alpenglow | [`source/src/consensus/`](source/src/consensus) |
| الرانتيم و ZK | [`source/src/runtime/`](source/src/runtime) |
| داخل الفاليديتور: TPU و TVU و Geyser | [`source/src/validator/`](source/src/validator) |
| تشغيل فاليديتور أو RPC | [`source/src/operations/`](source/src/operations) |
| مقترحات التصميم | [`source/src/proposals/`](source/src/proposals) و [`source/src/implemented-proposals/`](source/src/implemented-proposals) |
| ترتيب القائمة | [`source/sidebars.js`](source/sidebars.js) |
| كود العميل المقابل | انظر الجدول التالي |

صفحتان في الموقع الحي ليستا مقالًا: [`pages/blog.md`](pages/blog.md) فارغة، و [`pages/search.md`](pages/search.md) واجهة بحث. صفحتان تحوّلان القارئ إلى وثائق البروتوكول على solana.com: نشر البرامج، والبرامج الأصلية في الرانتيم.

## كود العميل وأين يقابل الوثائق

[`agave/docs/README.md`](agave/docs/README.md) يقول إن الوثائق انتقلت إلى مستودع docs.anza.xyz. الكود نفسه موزّع على crates داخل workspace في [`agave/Cargo.toml`](agave/Cargo.toml).

| موضوع الوثائق | الكود |
| --- | --- |
| تشغيل الفاليديتور | [`agave/validator`](agave/validator) |
| Alpenglow / Votor | [`agave/votor`](agave/votor), [`agave/votor-messages`](agave/votor-messages), [`agave/votor-transport`](agave/votor-transport) |
| Turbine | [`agave/turbine`](agave/turbine) |
| Proof of History | [`agave/poh`](agave/poh) |
| Gossip | [`agave/gossip`](agave/gossip) |
| TPU client | [`agave/tpu-client`](agave/tpu-client), [`agave/tpu-client-next`](agave/tpu-client-next) |
| RPC | [`agave/rpc`](agave/rpc), [`agave/rpc-client`](agave/rpc-client) |
| سطر الأوامر | [`agave/cli`](agave/cli) |
| Geyser | [`agave/geyser-plugin-host`](agave/geyser-plugin-host), [`agave/geyser-plugin-manager`](agave/geyser-plugin-manager) |
| الرانتيم واستدعاءات النظام | [`agave/runtime`](agave/runtime), [`agave/program-runtime`](agave/program-runtime), [`agave/syscalls`](agave/syscalls) |
| ZK ElGamal | [`agave/programs/zk-elgamal-proof`](agave/programs/zk-elgamal-proof) |
| AF_XDP | [`agave/xdp`](agave/xdp), [`agave/xdp-ebpf`](agave/xdp-ebpf) |
| السجل واللقطات | [`agave/ledger`](agave/ledger), [`agave/accounts-db`](agave/accounts-db), [`agave/snapshots`](agave/snapshots) |

المستودع فيه 28 ملف `.so` جاهزًا مجموعها حوالي 1.9 MB: 10 في `program-binaries`، و6 في كل من `cli` و `programs` و `svm`. هذه ملفات منشورة مع المستودع، وليست ناتج بناء محلي.

## إعادة السحب

```powershell
python scripts/scrape_anza_docs.py
```

هذا يعيد بناء `pages/` و `manifest.json` و `sitemap.xml` من الموقع الحي. ملفات `source/` نُسخت من المستودع عند الكوميت المذكور أعلاه، ولا يعيد السكربت استنساخ GitHub.

## حدود معروفة

- أمثلة الموقع الحي تنشر متغيرات metrics فيها كلمات مرور كاتب عامة أصلًا على docs.anza.xyz. الأرشيف يحتفظ بالنص كما نُشر. ليست مفاتيح توقيع ولا يجب استخدامها كسرّ خاص.
- جداول المتطلبات في النسخة المحوّلة من HTML قد تلصق عناصر القائمة داخل الخلية. الجدول الأصلي أوضح في [`source/src/operations/requirements.md`](source/src/operations/requirements.md).
- بعض مخططات TPU/TVU في النسخة المنشورة SVG مضمّن بـ base64. ملفات SVG الأصلية موجودة في `source/static/img/`.
