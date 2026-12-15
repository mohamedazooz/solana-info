---
source: https://docs.raydium.io/api-reference/api-v1-endpoints/ray-token/get-ray-total-supply
markdown_source: https://docs.raydium.io/api-reference/api-v1-endpoints/ray-token/get-ray-total-supply.md
title: "Get RAY total supply"
section: api-reference
nav: "Api Reference / API v1 / Ray Token"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get RAY total supply». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get RAY total supply

> Fetch RAY token total coin supply.



## OpenAPI

````yaml /api-reference/openapi/api-v1.yaml get /ray/totalcoins
openapi: 3.0.3
info:
  title: Api V1 V2 (Legacy)
  description: >
    Legacy Raydium API serving pool info, prices, SDKs data, and farm details.

    Primarily used for backwards compatibility and SDK clients.


    **Migrate to API v3:** Most endpoints here have newer equivalents in [API
    v3](/en/api-reference/api-v3).

    For new integrations, prefer the v3 endpoints which offer better performance
    and stability.
  version: 1.0.0
  contact:
    name: Raydium
    url: https://raydium.io
servers:
  - url: https://api.raydium.io
    description: Mainnet only
security: []
tags:
  - name: Ray Token
    description: RAY token supply endpoints
paths:
  /ray/totalcoins:
    get:
      tags:
        - Ray Token
      summary: Get RAY total supply
      description: Fetch RAY token total coin supply.
      operationId: getRayTotalCoins
      responses:
        '200':
          description: Total supply as plain text number
          content:
            text/plain:
              schema:
                type: string

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
