---
source: https://docs.raydium.io/api-reference/api-v1-endpoints/ray-token/get-ray-circulating-supply
markdown_source: https://docs.raydium.io/api-reference/api-v1-endpoints/ray-token/get-ray-circulating-supply.md
title: "Get RAY circulating supply"
section: api-reference
nav: "Api Reference / API v1 / Ray Token"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get RAY circulating supply». الوصف المنشور في أعلى الصفحة: تجلب RAY token circulating supply. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get RAY circulating supply

> Fetch RAY token circulating supply.



## OpenAPI

````yaml /api-reference/openapi/api-v1.yaml get /ray/circulating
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
  /ray/circulating:
    get:
      tags:
        - Ray Token
      summary: Get RAY circulating supply
      description: Fetch RAY token circulating supply.
      operationId: getRayCirculating
      responses:
        '200':
          description: Circulating supply as plain text number
          content:
            text/plain:
              schema:
                type: string

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
