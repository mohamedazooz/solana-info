from urllib.robotparser import RobotFileParser

from intiligence_mcp.policy.robots import RobotsPolicy


def test_robots_policy_prefers_the_most_specific_matching_rule():
    parser = RobotFileParser()
    parser.parse(["User-agent: *", "Disallow: /private", "Allow: /private/public"])
    policy = RobotsPolicy()
    assert not policy._allowed("https://example.org/private/data", parser, False)
    assert policy._allowed("https://example.org/private/public/page", parser, False)


def test_robots_policy_supports_wildcards_and_end_anchors():
    parser = RobotFileParser()
    parser.parse(
        [
            "User-agent: *",
            "Disallow: /private/*",
            "Disallow: /account$",
        ]
    )
    policy = RobotsPolicy()

    assert not policy._allowed("https://example.org/private/secret", parser, False)
    assert policy._allowed("https://example.org/private", parser, False)
    assert not policy._allowed("https://example.org/account", parser, False)
    assert policy._allowed("https://example.org/account/settings", parser, False)


def test_robots_cache_returns_cached_allow_all(tmp_path):
    policy = RobotsPolicy()
    policy._cache["https://example.org"] = (10**20, None, True)
    import asyncio

    assert asyncio.run(policy.can_fetch("https://example.org/a"))
