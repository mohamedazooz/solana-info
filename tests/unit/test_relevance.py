from intiligence_mcp.config import settings
from intiligence_mcp.research.relevance import is_relevant


def test_relevance_accepts_solana_ecosystem_results():
    assert is_relevant("Solana DEX liquidity update", "Raydium pools", "https://example.org")
    assert is_relevant("Meteora DLMM SDK", "", "https://docs.meteora.ag/")
    assert is_relevant("Jito bundle tips", "", "https://www.jito.wtf/")
    assert is_relevant("Anchor documentation", "", "https://www.anchor-lang.com/")
    assert is_relevant("Anchor GitHub", "", "https://github.com/coral-xyz/anchor")


def test_relevance_accepts_dex_and_flashloan_protocols():
    assert is_relevant("Kamino flash loan SDK", "", "https://kamino.finance/")
    assert is_relevant("Solend lending markets", "", "https://solend.fi/")
    assert is_relevant("OpenBook CLOB", "", "https://github.com/openbook-dex")
    assert is_relevant("Lifinity pools", "", "https://lifinity.io/")
    assert is_relevant("Saros DLMM", "", "https://saros.xyz/")


def test_relevance_normalizes_hyphenated_urls():
    assert is_relevant("v1.2.0", "", "https://github.com/Ellipsis-Labs/phoenix-v1")
    assert is_relevant("v0.9", "", "https://github.com/jup-ag/jupiter-swap-api")
    assert is_relevant("release notes", "", "https://github.com/mrgnlabs/marginfi-v2")


def test_relevance_rejects_unrelated_junk():
    assert not is_relevant("Banque Misr - personal banking", "", "https://www.el-ahly.com/")
    assert not is_relevant(
        "Microsoft 365 Excel", "Download Office", "https://www.microsoft.com/microsoft-365/excel"
    )
    assert not is_relevant("WhatsApp", "", "https://www.whatsapp.com/download")
    assert not is_relevant("Orca - Wikipedia", "", "https://en.wikipedia.org/wiki/Orca")
    assert not is_relevant(
        "Saber plug-in", "", "https://www.videocopilot.net/blog/2016/03/new-plug-in-saber"
    )
    assert not is_relevant("SABER insurance", "", "https://saber.ae/")


def test_relevance_uses_token_boundaries():
    assert not is_relevant("programmer humour", terms=("amm",))
    assert is_relevant("Solana AMM pools", terms=("amm",))


def test_relevance_filter_can_be_disabled(monkeypatch):
    monkeypatch.setattr(settings, "solana_relevance_filter_enabled", False)
    assert is_relevant("Microsoft 365 Excel", "", "https://www.microsoft.com/")
