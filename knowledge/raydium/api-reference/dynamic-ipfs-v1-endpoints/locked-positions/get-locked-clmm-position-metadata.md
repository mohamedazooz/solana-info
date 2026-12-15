---
source: https://docs.raydium.io/api-reference/dynamic-ipfs-v1-endpoints/locked-positions/get-locked-clmm-position-metadata
markdown_source: https://docs.raydium.io/api-reference/dynamic-ipfs-v1-endpoints/locked-positions/get-locked-clmm-position-metadata.md
title: "Get locked CLMM position metadata"
section: api-reference
nav: "Api Reference / Dynamic IPFS API / Locked Positions"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get locked CLMM position metadata». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get locked CLMM position metadata

> Fetch metadata for a locked CLMM position. Returns position data including lock duration,
accumulated fees, and current valuation.




## OpenAPI

````yaml /api-reference/openapi/dynamic-ipfs-v1.yaml get /lock/clmm/position
openapi: 3.0.3
info:
  title: Dynamic IPFS API
  description: >
    Regenerates dynamic NFT metadata and images for CLMM positions. Used by
    dApps to fetch real-time

    position visuals and valuation data, including pool details, amounts, fees,
    and rewards.


    This service caches position metadata in IPFS and serves computed position
    state (USD value,

    TVL percentage, unclaimed fees) by position ID. Supports both unlocked and
    locked positions

    across CLMM and CPMM pool types.
  version: 1.0.0
  contact:
    name: Raydium
    url: https://raydium.io
servers:
  - url: https://dynamic-ipfs.raydium.io
    description: Mainnet
  - url: https://dynamic-ipfs-devnet.raydium.io
    description: Devnet
security: []
tags:
  - name: CLMM Position
    description: >-
      Retrieve dynamic metadata for Concentrated Liquidity Market Maker
      positions
  - name: Locked Positions
    description: Retrieve locked position data (CLMM and CPMM)
paths:
  /lock/clmm/position:
    get:
      tags:
        - Locked Positions
      summary: Get locked CLMM position metadata
      description: >
        Fetch metadata for a locked CLMM position. Returns position data
        including lock duration,

        accumulated fees, and current valuation.
      operationId: getLockedClmmPosition
      parameters:
        - name: id
          in: query
          required: true
          description: Locked position PDA public key (base58)
          schema:
            type: string
      responses:
        '200':
          description: Success
          content:
            application/json:
              schema:
                $ref: '#/components/schemas/CLNFTInterface'
        '400':
          description: Invalid position ID or owner mismatch
          content:
            text/plain:
              schema:
                type: string
        '404':
          description: Position not found
          content:
            text/plain:
              schema:
                type: string
        '500':
          description: Server error
          content:
            text/plain:
              schema:
                type: string
components:
  schemas:
    CLNFTInterface:
      type: object
      description: Complete CLMM position with pool details and valuation
      properties:
        poolInfo:
          $ref: '#/components/schemas/PoolInfoConcentrated'
        positionInfo:
          $ref: '#/components/schemas/CLPositionInfo'
      required:
        - poolInfo
        - positionInfo
    PoolInfoConcentrated:
      type: object
      description: Concentrated Liquidity Market Maker pool information
      properties:
        id:
          type: string
          description: Pool ID
        programId:
          type: string
          description: Program ID owning the pool
        mintA:
          $ref: '#/components/schemas/MintInfo'
        mintB:
          $ref: '#/components/schemas/MintInfo'
        tvl:
          type: number
          description: Total Value Locked in USD
        rewardDefaultInfos:
          type: array
          description: Reward tokens for this pool
          items:
            $ref: '#/components/schemas/RewardInfo'
    CLPositionInfo:
      type: object
      description: CLMM position state
      properties:
        tvlPercentage:
          type: number
          description: Position TVL as percentage of pool (0-100)
        usdValue:
          type: number
          description: Position value in USD
        amountA:
          type: number
          description: Token A amount in position
        amountB:
          type: number
          description: Token B amount in position
        unclaimedFee:
          $ref: '#/components/schemas/UnclaimedFeeInfo'
      required:
        - tvlPercentage
        - usdValue
        - amountA
        - amountB
        - unclaimedFee
    MintInfo:
      type: object
      properties:
        address:
          type: string
          description: Token mint address
        decimals:
          type: integer
          description: Token decimals
        symbol:
          type: string
          description: Token symbol
    RewardInfo:
      type: object
      properties:
        mint:
          $ref: '#/components/schemas/MintInfo'
    UnclaimedFeeInfo:
      type: object
      description: Accumulated but unclaimed fees in CLMM position
      properties:
        amountA:
          type: number
          description: Unclaimed Token A fees
        amountB:
          type: number
          description: Unclaimed Token B fees
        usdFeeValue:
          type: number
          description: Trading fee USD value
        reward:
          type: array
          items:
            type: number
          description: Unclaimed reward amounts per reward token
        usdRewardValue:
          type: number
          description: Reward USD value
        usdValue:
          type: number
          description: Total unclaimed value in USD

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
