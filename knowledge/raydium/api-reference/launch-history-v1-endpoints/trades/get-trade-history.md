---
source: https://docs.raydium.io/api-reference/launch-history-v1-endpoints/trades/get-trade-history
markdown_source: https://docs.raydium.io/api-reference/launch-history-v1-endpoints/trades/get-trade-history.md
title: "Get trade history"
section: api-reference
nav: "Api Reference / LaunchLab APIs / History API / Trades"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get trade history». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get trade history

> Retrieve individual trades. Limit range: 1-100 (default 50).



## OpenAPI

````yaml /api-reference/openapi/launch-history-v1.yaml get /trade
openapi: 3.0.3
info:
  title: Raydium Launch History API
  description: >-
    Provides historical trading data for LaunchLab pools. Includes kline
    (candle) data at 1-minute, 5-minute, and 15-minute intervals, plus
    individual trade history.
  version: 1.0.0
servers:
  - url: https://launch-history-v1.raydium.io
    description: Mainnet
  - url: https://launch-history-v1-devnet.raydium.io
    description: Devnet
security: []
tags:
  - name: Candle Data
    description: OHLC candlestick data
  - name: Trades
    description: Individual trade history
  - name: Utilities
    description: Health checks
paths:
  /trade:
    get:
      tags:
        - Trades
      summary: Get trade history
      description: 'Retrieve individual trades. Limit range: 1-100 (default 50).'
      operationId: getTrade
      parameters:
        - name: poolId
          in: query
          required: true
          schema:
            type: string
        - name: limit
          in: query
          schema:
            type: integer
            default: 50
            minimum: 1
            maximum: 100
        - name: nextPageKey
          in: query
          schema:
            type: string
        - name: owner
          in: query
          schema:
            type: string
          description: Filter by trader wallet
        - name: minAmount
          in: query
          schema:
            type: number
        - name: maxAmount
          in: query
          schema:
            type: number
      responses:
        '200':
          description: Trade history with pagination

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
