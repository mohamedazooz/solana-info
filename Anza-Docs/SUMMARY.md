# تلخيص أهم عناوين وثائق Agave

المصدر: [docs.anza.xyz](https://docs.anza.xyz/) والنسخة الأصلية في [`source/src`](source/src). هذا تلخيص للعناوين والحقائق التي تظهر في تلك الصفحات، وليس بديلًا عن الملفات. الأوامر والكود الكامل بقيا داخل ملفات Markdown نفسها.

## ما هذا الموقع

[الصفحة الرئيسية](source/src/index.mdx) تقدّم وثائق عميل الفاليديتور Agave: تفرع من عميل سولانا الذي كانت تصونه Solana Labs، وتطوره Anza. [الأسئلة الشائعة](source/src/faq.md) تقول إن Anza تكوّنت سنة 2024 من مهندسي النواة السابقين في Solana Labs، وإن Agave هو اسم التفرع. وثائق البروتوكول المشتركة بين كل العملاء موجودة على solana.com/docs، كما يوضح [README المستودع](source/README.md).

القائمة الرسمية في [`sidebars.js`](source/sidebars.js) تقسم الموقع إلى: مقدمة، أدوات سطر الأوامر، المعمارية، وتشغيل فاليديتور. المقترحات في شريط ثانٍ: مقترحات مقبولة ومقترحات منفَّذة.

## المقدمة

- **[What is a Validator?](source/src/what-is-a-validator.md)** يفرّق بين عقدة تصويت/إجماع وعقدة RPC. الإجماع Proof of Stake: الستيك يحدّد نصيب التصويت وفرص إنتاج البلوك. Proof of History ساعة تشفيرية قابلة للتكرار، وليست خوارزمية إجماع.
- **[What is an RPC Node?](source/src/what-is-an-rpc-node.md)** نفس البرنامج، لكن العقدة لا تصوّت. وظيفتها الرد على الطلبات وإدخال المعاملات. الجمع بين التصويت و RPC غير مستحسن لأن الأداء لا يكفي للمهمتين.
- **[FAQ](source/src/faq.md)** العناقيد بدون إذن ولا سقف لعدد الفاليديتور. التصويت يكلف حتى 1.1 SOL يوميًا. التشغيل من المنزل ممكن إذا لحق الجهاز بالعنقود، ومعظم المشغّلين يستخدمون مركز بيانات.
- **[Backward Compatibility Policy](source/src/backwards-compatibility.md)** إصدارات Agave تتبع semantic versioning. إصدار MINOR يبقى متوافقًا داخل نفس MAJOR. الإهمال يبدأ في PATCH أو MINOR، والحذف غير المتوافق يكون في MAJOR لاحق.

## سطر الأوامر والمحافظ

قسم [`cli`](source/src/cli) هو دليل الأدوات، والكود فيه أوامر shell:

- التثبيت، اصطلاحات المفاتيح، واختيار العنقود.
- محافظ الملفات، المحفظة الورقية، و Ledger و Trezor و Keystone.
- تحويل التوكنات، تفويض الستيك، durable nonce، التوقيع دون اتصال، وتوقيع رسالة خارج السلسلة.
- `solana-test-validator` للتجربة المحلية.

صفحة نشر البرنامج تحوّل إلى وثائق solana.com، لأن نشر البرامج لم يعد مقالًا مستقلًا هنا.

## المعمارية

### العناقيد

[Clusters](source/src/clusters/index.md) و [Available Clusters](source/src/clusters/available.md):

- **Devnet** للتجربة. التوكنات ليست حقيقية، وفيها faucet، وقد يُصفَّر السجل.
- **Testnet** لاختبار الأداء والاستقرار على ميزات حديثة. التوكنات ليست حقيقية.
- **Mainnet Beta** عنقود دائم بدون إذن، وتوكناته SOL حقيقية.

صفحات القياس والمقاييس وإدارة شبكة الاختبار تكمل القسم.

### الإجماع

أهم عنوان حالي هو **[Alpenglow](source/src/consensus/alpenglow.md)**. الصفحة تقول إنه بروتوكول الإجماع القادم، يستبدل منطق التصويت والنهائية في Tower BFT بـ Votor، ومتوقع تفعيله في دورة Agave v4.3. يستهدف نهائية تقارب 150 مللي ثانية في الظروف العادية. مجموعة المقبولين تُختار كل epoch ويُخصم منها validator admission ticket من حساب التصويت. العقد غير الستيكد ترى النهائية بثلاث طبقات: تذييل البلوك، أو شريك مقبول عبر `--votor-peer-overrides`، أو أن تصبح العقدة نفسها مقبولة.

عناوين الإجماع الأخرى:

- [Commitment Status](source/src/consensus/commitments.md) لحالي Tower BFT و Alpenglow.
- [Fork Generation](source/src/consensus/fork-generation.md) و [Managing Forks](source/src/consensus/managing-forks.md).
- [Leader Rotation](source/src/consensus/leader-rotation.md).
- [Stake Delegation and Rewards](source/src/consensus/stake-delegation-and-rewards.md).
- [Synchronization](source/src/consensus/synchronization.md) وعلاقته بـ Proof of History.
- [Turbine Block Propagation](source/src/consensus/turbine-block-propagation.md).
- [Secure Vote Signing](source/src/consensus/vote-signing.md).

### الرانتيم

- [Native Programs](source/src/runtime/programs.md) تحوّل إلى solana.com/docs/core/accounts.
- [Sysvars](source/src/runtime/sysvars.md) بيانات العنقود التي يراها البرنامج: Clock و EpochSchedule و Fees و Rent وغيرها، إما بـ `get()` أو بتمرير الحساب للقراءة فقط.
- [ZK ElGamal Proof](source/src/runtime/zk-elgamal-proof.md) برنامج إثباتات صفرية المعرفة على Pedersen و twisted ElGamal فوق curve25519. ملفات PDF المرافقة في [`zk-docs`](source/src/runtime/zk-docs).

### داخل عملية الفاليديتور

[Anatomy of a Validator](source/src/validator/anatomy.md) يشرح pipelining. مساران على نفس العتاد:

- **TPU** في وضع القائد، وينتج قيود السجل. [صفحة TPU](source/src/validator/tpu.md) ترتّب المراحل: fetch عبر QUIC، ثم sigverify، ثم banking، ثم forwarding، ثم broadcast الذي يحوّل القيود إلى shreds عبر Turbine.
- **TVU** في وضع التحقق. [صفحة TVU](source/src/validator/tvu.md) تغطي إعادة الإرسال والمقابس.

ويكمل القسم: [Blockstore](source/src/validator/blockstore.md)، [Gossip](source/src/validator/gossip.md)، [Geyser plugins](source/src/validator/geyser.md)، و [Runtime](source/src/validator/runtime.md). صفحة Geyser هي أكبر تجميع لواجهات الإضافة والكود في هذا القسم.

## تشغيل فاليديتور أو عقدة RPC

[Consensus Validator or RPC Node?](source/src/operations/validator-or-rpc-node.md) يفصل الحافز. الفاليديتور المصوّت يجمع مكافآت التضخم من vote credits، وعندما يكون قائدًا يأخذ رسوم المعاملات و rent. الصفحة تقول إن رسوم التصويت حوالي 1.0 SOL يوميًا، وفي فقرة الاقتصاد «حتى 1.1 SOL يوميًا». عقدة RPC لا تأخذ هذه المكافآت لأنها لا تصوّت.

[المتطلبات](source/src/operations/requirements.md):

- لا يوجد حد أدنى صارم من SOL للتشغيل.
- حساب التصويت يحتاج احتياطي rent-exempt قدره 0.02685864 SOL.
- إرسال تصويت لكل بلوك قد يكلف حتى 1.1 SOL يوميًا.
- العتاد دليل لا قاعدة: للفاليديتور 12 نواة / 24 خيط و 256GB RAM على الأقل، وأقراص NVMe منفصلة للحسابات والسجل واللقطات. عقدة RPC تحتاج 16 نواة / 32 خيط و 512GB إذا فُهرست كل الحسابات.
- البناء والتشغيل على Ubuntu 24.04.
- عقدة بلا ستيك: 1 Gbit/s متناظر يكفي. عقدة بستيك: 2 Gbit/s على الأقل، و 10 Gbit/s موصى بها.
- المنافذ المطلوبة TCP و UDP من 8000 إلى 8030 لبروتوكولات P2P، ويمكن تغيير المدى بـ `--dynamic-port-range`.
- Docker والتشغيل السحابي غير موصى بهما لعناقيد حية.

[الأمان](source/src/operations/best-practices/security.md): لا تُخزَّن مفتاح السحب على آلة الفاليديتور، ولا يُشغَّل البرنامج كـ root.

أدلة التشغيل في [`operations/guides`](source/src/operations/guides): الإقلاع، الستيك، حساب التصويت، المراقبة، معلومات الفاليديتور، failover، إعادة تشغيل العنقود، واستكشاف الأعطال. [الإعداد الأول](source/src/operations/setup-a-validator.md) هو أطول دليل أوامر في الموقع. [AF_XDP](source/src/operations/running-with-af-xdp.md) مسار شبكة منخفض المستوى اختياري.

## المقترحات

[System Design Proposals](source/src/proposals.md) يفرّق بين مقترحات مقبولة ومقترحات نُفِّذت. الأرشيف يحتفظ بالنصين كاملين:

- [`proposals/`](source/src/proposals): تصميمات مثل versioned transactions، slashing، optimistic confirmation، RiP Curl، و simple payment and state verification.
- [`implemented-proposals/`](source/src/implemented-proposals): ما اعتُبر منفَّذًا، ومنها Tower BFT، rent، رسوم المعاملات، durable nonces، اقتصاد العميل، و Epoch Accounts Hash.

هذه الصفحات وثائق تصميم تاريخية. الأرقام والواجهات فيها تحتاج مطابقة مع إصدار Agave الحالي قبل استخدامها في كود تشغيلي.

## الكود المقابل

نسخة العميل محفوظة في [`agave`](agave) عند `72ca0d37f51b6064a0c090879f5d148943653c8e` على `master`، بتاريخ 2026-12-15، وRust مثبت على 1.99.1. المسارات المباشرة: `agave/validator` للتشغيل، `agave/votor` لـ Alpenglow، `agave/turbine` و `agave/poh` و `agave/gossip` للمعمارية، `agave/rpc` و `agave/cli` للتشغيل اليومي، و `agave/programs/zk-elgamal-proof` لبرنامج الإثباتات. هذه النسخة لم تُبنَ هنا.

## ما يبقى خارج هذا التلخيص

كل الصفحات الـ 128 محفوظة. هذا الملف يبرز عناوين التشغيل والإجماع والمعمارية فقط. للأمثلة الحرفية افتح ملف Markdown الخاص بالموضوع تحت `source/src/`، لا تعتمد على إعادة صياغة هذا التلخيص.
