---
source: https://docs.raydium.io/api-reference/launch-mint-v1-endpoints/vesting/get-vesting-by-ids
markdown_source: https://docs.raydium.io/api-reference/launch-mint-v1-endpoints/vesting/get-vesting-by-ids.md
title: "Get vesting by IDs"
section: api-reference
nav: "Api Reference / LaunchLab APIs / Mint API / Vesting"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get vesting by IDs». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get vesting by IDs



## OpenAPI

````yaml /api-reference/openapi/launch-mint-v1.yaml get /vesting/by/ids
openapi: 3.0.3
info:
  title: Raydium Launch Mint API
  description: >-
    Provides access to mint creation, leaderboards, search, and historical data
    for LaunchLab tokens. Supports searching by name, symbol, wallet creator,
    and various filtering options.
  version: 1.0.0
servers:
  - url: https://launch-mint-v1.raydium.io
    description: Mainnet
  - url: https://launch-mint-v1-devnet.raydium.io
    description: Devnet
security: []
tags:
  - name: Discovery
    description: Search and browse mints
  - name: Details
    description: Retrieve mint information
  - name: User Activity
    description: Get user creation and trading statistics
  - name: Vesting
    description: Query vesting schedule data
  - name: Configuration
    description: Platform configuration and metadata
  - name: Creation
    description: Create new mints and submit transactions
  - name: Utilities
    description: Health checks and status
paths:
  /vesting/by/ids:
    get:
      tags:
        - Vesting
      summary: Get vesting by IDs
      operationId: getVestingByIds
      parameters:
        - name: ids
          in: query
          required: true
          schema:
            type: string
      responses:
        '200':
          description: Vesting schedules

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
