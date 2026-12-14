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
        "raydium",
        "orca",
        "jupiter",
        "phoenix",
        "lifinity",
        "openbook",
        "drift",
        "zeta",
        "saros",
        "crema",
        "goosefx",
        "saber",
        "kamino",
        "marginfi",
        "solend",
        "mango",
        "port_finance",
        "flashloans",
    }
    actual = {topic["key"] for topic in SOLANA_TOPICS}

    assert expected <= actual
    assert len(actual) == len(SOLANA_TOPICS)
    assert all(topic["label"] and topic["query"] for topic in SOLANA_TOPICS)


def test_every_protocol_topic_has_focus_terms_and_primary_sources():
    protocols = {topic["key"]: topic for topic in SOLANA_TOPICS if topic.get("focus")}

    assert len(protocols) >= 18
    for key, topic in protocols.items():
        assert topic["focus"].strip(), key
        seeds = [item for item in topic.get("seeds", "").split(",") if item.strip()]
        assert seeds, key
        assert all(seed.startswith("https://") for seed in seeds), key
