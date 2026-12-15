---
source: https://docs.raydium.io/api-reference/launch-forum-v1-endpoints/comments/get-comments-for-a-pool
markdown_source: https://docs.raydium.io/api-reference/launch-forum-v1-endpoints/comments/get-comments-for-a-pool.md
title: "Get comments for a pool"
section: api-reference
nav: "Api Reference / LaunchLab APIs / Forum API / Comments"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Get comments for a pool». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Get comments for a pool



## OpenAPI

````yaml /api-reference/openapi/launch-forum-v1.yaml get /comment/pool
openapi: 3.0.3
info:
  title: Raydium Launch Forum API
  description: >-
    Discussion API for LaunchLab pools. Post and retrieve comments on mint
    tokens. Requires `ray-token` header (JWT from Auth API) for write
    operations.
  version: 1.0.0
servers:
  - url: https://launch-forum-v1.raydium.io
    description: Mainnet
  - url: https://launch-forum-v1-devnet.raydium.io
    description: Devnet
security: []
tags:
  - name: Comments
    description: Post and retrieve pool comments
  - name: Utilities
    description: Health checks
paths:
  /comment/pool:
    get:
      tags:
        - Comments
      summary: Get comments for a pool
      operationId: getCommentPool
      parameters:
        - name: poolId
          in: query
          required: true
          schema:
            type: string
          description: Pool/Mint ID
        - name: limit
          in: query
          schema:
            type: integer
            default: 100
            maximum: 100
        - name: lastId
          in: query
          schema:
            type: integer
          description: Pagination token
        - name: fetchType
          in: query
          schema:
            type: string
            enum:
              - old
              - new
            default: old
        - name: includeNsfw
          in: query
          schema:
            type: boolean
          description: Include NSFW content
      responses:
        '200':
          description: Pool comments

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
