---
source: https://docs.raydium.io/api-reference/owner-api-v1-endpoints/position/get-stake-positions-for-a-wallet
markdown_source: https://docs.raydium.io/api-reference/owner-api-v1-endpoints/position/get-stake-positions-for-a-wallet.md
title: "Get stake positions for a wallet"
section: api-reference
nav: "Api Reference / Owner API / Position"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get stake positions for a wallet». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get stake positions for a wallet

> Retrieve all stake (standard AMM or CPMM) positions owned by this wallet.
Returns cached position data including amounts and rewards.




## OpenAPI

````yaml /api-reference/openapi/owner-api-v1.yaml get /position/stake/{owner}
openapi: 3.0.3
info:
  title: Owner API
  description: >
    Retrieve per-wallet balances, positions, and claimable rewards across
    Raydium liquidity pools.

    Designed for wallets and portfolio dashboards to fetch owner-scoped data in
    a single request.
  version: 1.0.0
  contact:
    name: Raydium
    url: https://raydium.io
servers:
  - url: https://owner-v1.raydium.io
    description: Mainnet
  - url: https://owner-v1-devnet.raydium.io
    description: Devnet
security: []
tags:
  - name: Position
    description: Retrieve position balances and state per wallet
  - name: Pool Creation
    description: Retrieve pools created by a wallet
  - name: IDO
    description: Retrieve IDO participation data
  - name: Admin
    description: Administrative endpoints (internal use)
paths:
  /position/stake/{owner}:
    get:
      tags:
        - Position
      summary: Get stake positions for a wallet
      description: >
        Retrieve all stake (standard AMM or CPMM) positions owned by this
        wallet.

        Returns cached position data including amounts and rewards.
      operationId: getOwnerStakePositions
      parameters:
        - name: owner
          in: path
          required: true
          description: Wallet public key (base58)
          schema:
            type: string
      responses:
        '200':
          description: Success
          content:
            application/json:
              schema:
                type: object
                description: Position data structure (see OwnerAPI responses)
        '404':
          description: Wallet has no stake positions
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/ErrorResponse'
components:
  schemas:
    ErrorResponse:
      type: object
      description: Standard error response
      properties:
        id:
          type: string
          description: Request ID (UUID)
        success:
          type: boolean
          example: false
      required:
        - id
        - success

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
