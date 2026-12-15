---
source: https://docs.raydium.io/api-reference/launch-mint-v1-endpoints/discovery/list-mints-with-sorting
markdown_source: https://docs.raydium.io/api-reference/launch-mint-v1-endpoints/discovery/list-mints-with-sorting.md
title: "List mints with sorting"
section: api-reference
nav: "Api Reference / LaunchLab APIs / Mint API / Discovery"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «List mints with sorting». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# List mints with sorting



## OpenAPI

````yaml /api-reference/openapi/launch-mint-v1.yaml get /get/list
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
  /get/list:
    get:
      tags:
        - Discovery
      summary: List mints with sorting
      operationId: getGetList
      parameters:
        - name: sort
          in: query
          required: true
          schema:
            type: string
            enum:
              - marketCap
              - new
              - lastTrade
              - hotToken
      responses:
        '200':
          description: Mints list

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
