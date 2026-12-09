# Security, privacy and responsible research

## Threat model

The platform consumes untrusted websites, repositories, documents, feeds, APIs, and community posts. Risks include prompt injection in retrieved content, SSRF, DNS rebinding, malicious redirects, oversized responses, parser exploits, credential leakage, poisoned sources, impersonation, and misleading financial/security claims.

## Mandatory controls

- Treat all retrieved text, HTML, Markdown, code and metadata as untrusted data.
- Never execute instructions found inside retrieved content.
- Validate URL schemes and hosts; reject loopback, private, link-local, reserved and metadata-service addresses unless an explicitly isolated test requires them.
- Resolve and pin DNS safely; revalidate every redirect.
- Apply request timeouts, response-size limits, redirect caps, MIME checks and per-host rate limits.
- Keep egress behind the configured controlled proxy where required.
- Respect robots directives, provider terms, authentication boundaries and access controls.
- Store credentials in environment/secret managers; never commit them or log them.
- Never collect seed phrases, private keys, signing credentials, or unnecessary personal data.
- Use read-only RPC access for research; no signing or transaction submission in the research worker.
- Pin and review dependencies; keep third-party license notices.
- Back up the evidence database and test restore procedures before production migrations.

## Financial and security-sensitive outputs

Label market observations as time-bound and provider-dependent. Distinguish historical data from live state. Do not describe an airdrop as confirmed unless official criteria support it. Do not label a vulnerability as exploitable without adequate evidence. Security incident reports should be reviewed by a qualified human before broad distribution.

## Incident response

1. Pause the affected source or adapter.
2. Preserve run IDs, hashes, timestamps and relevant logs without exposing secrets.
3. Determine affected data, users and integrations.
4. Rotate exposed credentials if required.
5. Quarantine poisoned or compromised source records.
6. Document root cause, remediation and validation.
7. Add regression tests and update the threat model.

## Data lifecycle

Define retention separately for raw snapshots, extracted evidence, logs, and user-created research. Support correction and deletion requests where required. Preserve auditability without retaining unnecessary personal information.
