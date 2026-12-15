---
source: https://docs.raydium.io/api-reference/api-v3-endpoints/ido/get-ido-pool-keys
markdown_source: https://docs.raydium.io/api-reference/api-v3-endpoints/ido/get-ido-pool-keys.md
title: "Get IDO pool keys"
section: api-reference
nav: "Api Reference / API v3 / IDO"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get IDO pool keys». الوصف المنشور في أعلى الصفحة: تجلب on-chain structure for IDO pools. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. التخزين المؤقت المكتوب في الصفحة: 20 ثانية.

# Get IDO pool keys

> Retrieve on-chain structure for IDO pools. Cached 20 seconds.



## OpenAPI

````yaml /api-reference/openapi/api-v3.yaml get /ido/key/ids
openapi: 3.0.3
info:
  title: Raydium API v3
  version: 3.0.0
  description: >-
    The Raydium API v3 provides REST endpoints for querying liquidity pools,
    mint information, farm details, IDO pools, and chain metadata for the Solana
    blockchain. Used by wallets, aggregators, and traders to source price feeds,
    pool data, and routing information.
servers:
  - url: https://api-v3.raydium.io
    description: Production (Mainnet)
  - url: https://api-v3-devnet.raydium.io
    description: Development (Devnet)
security: []
tags:
  - name: Main
    description: Core API endpoints for chain info, TVL, and configuration
  - name: Mint
    description: Token mint information and pricing
  - name: Pools
    description: Liquidity pool info, keys, and historical data
  - name: Farms
    description: Farm pool information and keys
  - name: IDO
    description: IDO pool information and keys
paths:
  /ido/key/ids:
    get:
      tags:
        - IDO
      summary: Get IDO pool keys
      description: Retrieve on-chain structure for IDO pools. Cached 20 seconds.
      operationId: getIdoKeyIds
      parameters:
        - name: ids
          in: query
          required: true
          schema:
            type: string
      responses:
        '200':
          description: Success
          content:
            application/json:
              schema:
                allOf:
                  - $ref: '#/components/schemas/ApiResponse'
                  - type: object
                    properties:
                      data:
                        type: array
                        items:
                          type: object
components:
  schemas:
    ApiResponse:
      type: object
      description: >-
        Common response envelope. The `data` field is supplied by each
        endpoint's response schema via `allOf` and is therefore not declared on
        the base envelope.
      required:
        - id
        - success
      properties:
        id:
          type: string
          description: Request ID (UUID)
        success:
          type: boolean
          description: Whether the request was successful
        msg:
          type: string
          description: Error message if success is false

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
