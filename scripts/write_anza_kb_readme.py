"""Write the Arabic search README inside the Agave knowledge folder."""

from __future__ import annotations

import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
KB = ROOT / ".firecrawl" / "docs.anza.xyz"
START = {
    "home",
    "what-is-a-validator",
    "what-is-an-rpc-node",
    "faq",
    "backwards-compatibility",
    "architecture",
}

INTROS = {
    "start": """هذه صفحات الدخول. اقرأها قبل التشغيل أو قبل قراءة المعمارية.

Agave عميل فاليديتور تطوّره Anza، وهو تفرع من عميل سولانا الذي كانت تصونه Solana Labs. الفاليديتور عقدة تصويت تتبع كل الحسابات وتتحقق من المعاملات. عقدة RPC نفس البرنامج من غير تصويت، وترد على طلبات التطبيقات. Proof of Stake يربط حجم الستيك بفرص إنتاج البلوك. Proof of History ساعة تشفيرية تجعل النهائية أسرع، وهو ليس خوارزمية الإجماع نفسها. الأسئلة الشائعة تقول إن العنقود بلا إذن، وتكلفة التصويت قد تصل إلى 1.1 SOL في اليوم. سياسة التوافق تتبع semantic versioning: الإصدار الثانوي يبقى متوافقًا داخل نفس الإصدار الرئيسي.""",
    "cli": """أدوات الطرفية: تثبيت `solana` و `agave-validator`، إنشاء محفظة، اختيار العنقود، إرسال SOL، وتفويض ستيك. المحفظة قد تكون ملفًا على القرص، أو ورقة، أو Ledger، أو Trezor، أو Keystone. صفحة نشر البرامج ليست شرحًا هنا؛ هي تحويل إلى solana.com. `solana-test-validator` يشغّل عنقودًا محليًا للتجربة. التوقيع دون اتصال يفصل مفتاح التوقيع عن الجهاز الذي يبث المعاملة.""",
    "clusters": """العنقود مجموعة فاليديتور تحتفظ بدفتر واحد. Devnet للتجربة وتوكناته ليست حقيقية وقد يُصفَّر. Testnet لاختبار الأداء على ميزات حديثة وتوكناته ليست حقيقية. Mainnet Beta هو الشبكة الدائمة وتوكناته SOL حقيقية. صفحات القياس وإدارة شبكة الاختبار موجهة لمن يبني عنقودًا خاصًا من مستودع Agave، لا لمستخدم عادي.""",
    "consensus": """كيف تتفق العقد على الدفتر. Alpenglow هو الإجماع القادم: يستبدل تصويت Tower BFT ونهائيته بـ Votor، ومتوقع في دورة Agave v4.3، ويستهدف نهائية تقارب 150 مللي ثانية. في أي لحظة قائد واحد ينتج القيود، والستيك يحدد جدول القادة والمكافآت. Turbine ينشر القيود على طبقات من العقد. Proof of History في صفحة المزامنة هو سبب قدرة الشبكة على عدم انتظار اتفاق الجميع قبل إنتاج البلوق التالي، ولذلك الفوركات طبيعية إلى أن تُحسم.""",
    "validator": """ماذا يفعل برنامج الفاليديتور من الداخل. المسار خط أنابيب: TPU عندما تكون العقدة قائدة فتنتج البلوك (استقبال QUIC، فحص التوقيع، التنفيذ، التمرير، ثم البث). TVU عندما تتحقق من بلوكات الآخرين وتعيد إرسالها. Blockstore يحفظ الشريدز قبل أن تصبح السلسلة خطًا واحدًا. Gossip بوابة مستوى التحكم بين العقد. Geyser إضافة تخرج بيانات الحسابات والبلوكات حتى لا يغرق RPC العقدة. Runtime هنا هو منفّذ المعاملات داخل العملية.""",
    "runtime": """ما يراه البرنامج على السلسلة. صفحة البرامج الأصلية تحوّل إلى solana.com. Sysvars حسابات معروفة مثل Clock و Rent و EpochSchedule، تُقرأ للدلالة فقط. برنامج ZK ElGamal يتحقق من إثباتات Pedersen و twisted ElGamal على curve25519. ملفات PDF المرافقة داخل `runtime/zk-docs`.""",
    "operations": """تشغيل عقدة حقيقية. لا يوجد حد أدنى صارم من SOL، لكن حساب التصويت يحتاج احتياطي إيجار قدره 0.02685864 SOL، والتصويت قد يكلف حتى 1.1 SOL يوميًا. دليل العتاد يبدأ من 12 نواة و 256GB RAM للفاليديتور، و 16 نواة و 512GB إذا كانت عقدة RPC تفهرس كل الحسابات. المنافذ 8000–8030 لبروتوكولات P2P. لا تخزّن مفتاح السحب على آلة الفاليديتور ولا تشغّل العملية كـ root. إعداد testnet هو أطول دليل أوامر. Alpenglow يغيّر خطوات الـ failover وحساب التصويت.""",
    "proposals": """تصميمات قديمة سابقة لعملية SIMD الحالية، ومحفوظة كمرجع تاريخي. الصفحة نفسها تقول إنها ليست بالضرورة سلوك الشبكة اليوم. مقبول يعني المشرفون قبلوا الاتجاه ولم يكتمل التنفيذ بالضرورة. لا تبنِ تكاملًا على هذه الصفحات قبل مطابقتها مع كود `Anza-Docs/agave`.""",
    "implemented-proposals": """تصميمات وُسمت بأنها دخلت التنفيذ، ومنها Tower BFT و rent ورسوم المعاملات و durable nonces واقتصاد العميل. الوسم تاريخي. الأرقام والواجهات تحتاج مطابقة مع إصدار Agave الذي تشغّله، خصوصًا بعد Alpenglow.""",
}


def folder_of(rel: str) -> str:
    top = rel.split("/")[0]
    if top in START:
        return "start"
    return top


FOLDER_INTROS = {
    "cli": "أوامر الطرفية كلها: التثبيت، اختيار العنقود، إرسال SOL، الستيك، والمحافظ. ابدأ من `index.md` ثم مثال الأمر اللي محتاجه.",
    "cli/examples": "أمثلة جاهزة للنسخ. كل مجلد أمر واحد: عنقود، تحويل، ستيك، nonce، توقيع دون اتصال، أو فاليديتور تجريبي.",
    "cli/wallets": "أين يعيش المفتاح الخاص: ملف على القرص، ورقة، أو جهاز عتاد. المفتاح هو توقيع المعاملات، وتخزينه على الكمبيوتر أضعف من جهاز العتاد.",
    "cli/wallets/hardware": "Ledger و Trezor و Keystone. الجهاز يوقّع والمعاملة تتبني على الكمبيوتر.",
    "clusters": "ما هو العنقود، والفرق بين Devnet و Testnet و Mainnet Beta، ثم القياس وإدارة شبكة اختبار خاصة.",
    "consensus": "اتفاق العقد على الدفتر: Alpenglow، حالات التأكيد، القائد، الفوركات، Turbine، وتوقيع التصويت.",
    "validator": "داخل عملية الفاليديتور: خط إنتاج البلوك TPU، التحقق TVU، تخزين الشريدز، gossip، وإضافة Geyser.",
    "runtime": "ما يراه برنامج على السلسلة: sysvars، وبرنامج إثباتات ZK. صفحة البرامج الأصلية تحويل إلى solana.com. ملفات PDF في `zk-docs`.",
    "operations": "من قرار نوع العقدة إلى أول تشغيل، ثم العتاد والأمان والمراقبة. أدلة ما بعد التشغيل في `guides`.",
    "operations/best-practices": "عادات يومية: الترقية، المراقبة، وإبقاء مفتاح السحب بعيدًا عن آلة الفاليديتور.",
    "operations/guides": "خطوات بعد الإعداد الأول: الإقلاع، الستيك، حساب التصويت، المراقبة، التعافي من العطل، ونقل العقدة.",
    "proposals": "تصميمات تاريخية قبل SIMD. مقبولة لا تعني أنها سلوك الشبكة الحالي. طابق أي رقم مع كود Agave قبل استخدامه.",
    "implemented-proposals": "تصميمات وُسمت أنها دخلت التنفيذ. الوسم تاريخي، خصوصًا ما يخص Tower BFT بعد Alpenglow. اقتصاد العميل تحت `ed_overview`.",
    "implemented-proposals/ed_overview": "تصميم اقتصاد سولانا: الاستدامة، نسخة MVP، إيجار التخزين، ثم اقتصاد عميل التحقق.",
    "implemented-proposals/ed_overview/ed_validation_client_economics": "تفاصيل اقتصاد العميل الذي يتحقق: جدول التضخم، رسوم المعاملات، تفويض الستيك، ومكافآت البروتوكول.",
}


def clean_blurb(text: str) -> str:
    text = re.sub(r"!\[[^\]]*\]\([^)]+\)", "", text)
    text = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", text)
    return text.replace("|", "\\|").strip() or "صفحة قصيرة أو فهرس روابط."


def write_folder_readmes(pages: list[dict[str, str]]) -> int:
    by_folder: dict[str, list[dict[str, str]]] = {}
    for page in pages:
        rel = page["file"].split("docs.anza.xyz/", 1)[1]
        parent = str(Path(rel).parent).replace("\\", "/")
        by_folder.setdefault(parent, []).append({**page, "rel": rel})

    written = 0
    for folder in sorted(path for path in KB.rglob("*") if path.is_dir()):
        if folder == KB or folder.name in {"blog", "search", "zk-docs"}:
            continue
        relative = folder.relative_to(KB).as_posix()
        owned = [
            page
            for parent, items in by_folder.items()
            if parent == relative or parent.startswith(relative + "/")
            for page in items
        ]
        if len(owned) < 2:
            continue
        intro = FOLDER_INTROS.get(
            relative, "صفحات هذا المجلد جزء من وثائق Agave. افتح الملف للنص الكامل."
        )
        lines = [
            f"# {relative}",
            "",
            intro,
            "",
            "النص الكامل في كل ملف `index.md`، مش في هذا الجدول. للرجوع للدليل العام: [README الجذر]("
            + "../" * len(relative.split("/"))
            + "README.md).",
            "",
            "| الصفحة | عن إيه |",
            "| --- | --- |",
        ]
        for page in sorted(owned, key=lambda item: item["rel"]):
            link = Path(page["rel"]).relative_to(relative).as_posix()
            lines.append(f"| [{page['title']}]({link}) | {clean_blurb(page.get('blurb') or '')} |")
        lines.append("")
        (folder / "README.md").write_text("\n".join(lines), encoding="utf-8")
        written += 1
    return written


def main() -> None:
    data = json.loads((KB / "sources.json").read_text(encoding="utf-8"))
    total_lines = 0
    for page in data["pages"]:
        rel = page["file"].split("docs.anza.xyz/", 1)[1]
        total_lines += (KB / rel).read_text(encoding="utf-8").count("\n") + 1
    groups: dict[str, list[dict[str, str]]] = {key: [] for key in INTROS}
    for page in data["pages"]:
        rel = page["file"].split("docs.anza.xyz/", 1)[1]
        groups.setdefault(folder_of(rel), []).append(
            {"title": page["title"], "rel": rel, "blurb": page.get("blurb") or ""}
        )

    lines = [
        "# وثائق Agave المحلية",
        "",
        "نعم: كل صفحة متخزنة هنا بالنص الكامل، زي تحديد الكل ثم نسخ ولصق. الجدول تحت سطر واحد بس عشان تعرف تفتح أنهي ملف. علامة `...` في الجدول معناها إن المؤشر قصير، مش إن الملف قصير. افتح الرابط وهتلاقي الأوامر والكود لآخر الصفحة.",
        "",
        "هذا المجلد فيه كل صفحات [docs.anza.xyz](https://docs.anza.xyz/) بصيغة Markdown. كل ملف يبدأ بـ `source_url` وهو رابط الصفحة الأصلية.",
        "",
        f"عدد الصفحات: **{data['page_count']}**، ومجموعها **{total_lines}** سطرًا. تاريخ الجمع: {data['collected']}. كوميت وثائق المصدر: `{data['docs_commit']}`.",
        "",
        "Firecrawl رسم خريطة 128 صفحة ثم حفظ 10 فقط، وتوقف لأن الخطة تسمح بحوالي 10 طلبات في الدقيقة. باقي الصفحات نُسخت من Markdown الرسمي المحفوظ في `Anza-Docs/source` حتى يبقى الكود سليمًا ويكتمل المجلد. صفحتا المدونة والبحث على الموقع ليستا مقالات.",
        "",
        "كود برنامج العميل، وليس شرحه، في `Anza-Docs/agave` عند `72ca0d37f51b6064a0c090879f5d148943653c8e`.",
        "",
        "## أين تذهب",
        "",
        "| لو سؤالك | ابدأ من |",
        "| --- | --- |",
        "| إيه الفاليديتور و RPC | [المقدمة](#المقدمة) |",
        "| أوامر التثبيت والمحفظة والستيك | [سطر الأوامر](#سطر-الأوامر) |",
        "| Devnet أو Testnet أو Mainnet | [العناقيد](#العناقيد) |",
        "| Alpenglow والتصويت والفوركات | [الإجماع](#الإجماع) |",
        "| TPU و TVU و Geyser | [داخل الفاليديتور](#داخل-الفاليديتور) |",
        "| Sysvars و ZK | [الرانتيم](#الرانتيم) |",
        "| عتاد وتشغيل وأمان | [التشغيل](#التشغيل) |",
        "| تصميم لم يُعتمد كسلوك حالي | [مقترحات التصميم](#مقترحات-التصميم) |",
        "| تصميم مكتوب أنه نُفِّذ | [مقترحات منفَّذة](#مقترحات-منفذة) |",
        "| كود Rust نفسه | `Anza-Docs/agave` |",
        "",
    ]

    order = [
        ("start", "المقدمة"),
        ("cli", "سطر الأوامر"),
        ("clusters", "العناقيد"),
        ("consensus", "الإجماع"),
        ("validator", "داخل الفاليديتور"),
        ("runtime", "الرانتيم"),
        ("operations", "التشغيل"),
        ("proposals", "مقترحات التصميم"),
        ("implemented-proposals", "مقترحات منفَّذة"),
    ]
    for key, heading in order:
        lines.append(f"## {heading}")
        lines.append("")
        lines.append(INTROS[key])
        if key != "start":
            lines.append("")
            lines.append(f"شرح المجلد نفسه: [{key}/README.md]({key}/README.md).")
        lines.append("")
        lines.append("| الصفحة | عن إيه |")
        lines.append("| --- | --- |")
        for item in groups.get(key, []):
            blurb = re.sub(r"!\[[^\]]*\]\([^)]+\)", "", item["blurb"])
            blurb = re.sub(r"\[([^\]]+)\]\([^)]+\)", r"\1", blurb)
            blurb = blurb.replace("|", "\\|").strip() or "صفحة قصيرة أو فهرس روابط."
            lines.append(f"| [{item['title']}]({item['rel']}) | {blurb} |")
        lines.append("")

    lines.extend(
        [
            "## ملفات إضافية",
            "",
            "- `runtime/zk-docs/`: سبعة ملفات PDF لبرنامج ZK ElGamal، منسوخة مع الصفحات.",
            "- `sources.json`: عنوان كل صفحة ومسارها ورابطها.",
            "- `index.md`: قائمة الروابط من غير الشرح.",
            "",
            "## ما لا يُستنتج من هذا المجلد",
            "",
            "المقترحات ليست دليل التشغيل. أمثلة العناقيد قد تحتوي كلمات مرور كاتب لمقاييس منشورة أصلًا على الموقع؛ ليست مفاتيح توقيع. لم يُبنَ عميل Agave من هذا المجلد.",
            "",
        ]
    )
    (KB / "README.md").write_text("\n".join(lines), encoding="utf-8")

    index = ["# كل الصفحات", "", "الشرح والملخص في [README.md](README.md).", ""]
    for key, heading in order:
        index.append(f"## {heading}")
        index.append("")
        for item in groups.get(key, []):
            index.append(f"- [{item['title']}]({item['rel']})")
        index.append("")
    (KB / "index.md").write_text("\n".join(index), encoding="utf-8")
    folder_count = write_folder_readmes(data["pages"])
    print(
        f"readme_sections={len(order)} pages={sum(len(v) for v in groups.values())} folder_readmes={folder_count}"
    )
    unknown = set(groups) - set(INTROS)
    if unknown:
        print("unknown", unknown)


if __name__ == "__main__":
    main()
