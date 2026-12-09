# Contributing

## Principles

Contribute to one shared research and evidence pipeline. Avoid domain-specific duplicate crawlers, hidden assumptions, untraceable claims, and provider lock-in.

## Before adding a source

Document its owner, purpose, domain coverage, access method, terms, robots policy, rate limits, freshness, quality checks, and attribution requirements. Add it as a candidate first; activation requires review.

## Before adding a playbook

Include the question it answers, prerequisites, required data, tools and why they fit, exact steps, expected outputs, validation checks, failure modes, safety considerations, and source links.

## Code expectations

- Python 3.12+ and type hints for public interfaces.
- Keep network access behind existing acquisition and policy layers.
- Use bounded timeouts and explicit error handling.
- Add offline unit tests; tests must not depend on live services.
- Preserve provenance and source identity.
- Do not add credentials, private keys, production databases, or user data.
- Run `ruff check .`, `ruff format --check .`, and `pytest -q` before submitting.

## Pull requests

Explain the user problem, architecture impact, security implications, tests, operational changes, and any migration or rollback steps. Update documentation and configuration examples with code changes.
