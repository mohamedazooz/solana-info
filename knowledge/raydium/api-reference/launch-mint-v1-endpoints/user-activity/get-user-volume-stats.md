---
source: https://docs.raydium.io/api-reference/launch-mint-v1-endpoints/user-activity/get-user-volume-stats
markdown_source: https://docs.raydium.io/api-reference/launch-mint-v1-endpoints/user-activity/get-user-volume-stats.md
title: "Get user volume stats"
section: api-reference
nav: "Api Reference / LaunchLab APIs / Mint API / User Activity"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get user volume stats». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get user volume stats



## OpenAPI

````yaml /api-reference/openapi/launch-mint-v1.yaml get /get-by-user/stats/volume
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
  /get-by-user/stats/volume:
    get:
      tags:
        - User Activity
      summary: Get user volume stats
      operationId: getGetByUserStatsVolume
      parameters:
        - name: wallet
          in: query
          required: true
          schema:
            type: string
      responses:
        '200':
          description: Volume stats

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
