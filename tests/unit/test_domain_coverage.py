from intiligence_mcp.research.solana_intelligence import SOLANA_TOPICS


def test_daily_research_covers_the_core_solana_domains():
    expected = {
        "protocol_governance",
        "defi_markets",
        "trading_market_structure",
        "mev_arbitrage",
        "tokens_onchain",
        "nft_gaming",
        "airdrops_rewards",
        "developer_ecosystem",
        "validators_infrastructure",
        "security_incidents",
        "ecosystem_projects",
        "research_analytics",
    }
    actual = {topic["key"] for topic in SOLANA_TOPICS}

    assert expected <= actual
    assert len(actual) == len(SOLANA_TOPICS)
    assert all(topic["label"] and topic["query"] for topic in SOLANA_TOPICS)
