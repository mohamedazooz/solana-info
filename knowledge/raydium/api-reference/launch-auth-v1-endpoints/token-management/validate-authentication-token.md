---
source: https://docs.raydium.io/api-reference/launch-auth-v1-endpoints/token-management/validate-authentication-token
markdown_source: https://docs.raydium.io/api-reference/launch-auth-v1-endpoints/token-management/validate-authentication-token.md
title: "Validate authentication token"
section: api-reference
nav: "Api Reference / LaunchLab APIs / Auth API / Token Management"
collected: 2026-12-15
---

> **ملخص:** هذه صفحة مسار HTTP بعنوان «Validate authentication token». الوصف القصير في أعلى الصفحة هو وظيفة المسار. المعاملات وشكل الاستجابة في كتلة OpenAPI داخل الصفحة، ولم تُختصر هنا. من عناوينها: OpenAPI.

# Validate authentication token

> Verify that a token is still valid. Also extends token lifetime if near expiry.



## OpenAPI

````yaml /api-reference/openapi/launch-auth-v1.yaml get /check-token
openapi: 3.0.3
info:
  title: Raydium Launch Auth API
  description: >-
    Manages wallet authentication for LaunchLab and Forum APIs. Issues JWT
    tokens after verifying ed25519 wallet signatures. Tokens are required to
    post comments and manage content on the Forum API.
  version: 1.0.0
servers:
  - url: https://launch-auth-v1.raydium.io
    description: Mainnet
  - url: https://launch-auth-v1-devnet.raydium.io
    description: Devnet
security: []
tags:
  - name: Token Management
    description: Request and validate authentication tokens
  - name: Utilities
    description: Health check endpoints
paths:
  /check-token:
    get:
      tags:
        - Token Management
      summary: Validate authentication token
      description: >-
        Verify that a token is still valid. Also extends token lifetime if near
        expiry.
      operationId: getCheckToken
      parameters:
        - name: token
          in: query
          required: true
          schema:
            type: string
        - name: wallet
          in: query
          required: true
          schema:
            type: string
      responses:
        '200':
          description: Token is valid
          content:
            application/json:
              schema:
                type: object
                properties:
                  success:
                    type: boolean
                    example: true
                  data:
                    type: string
                    example: OK
        '400':
          description: Token invalid or expired

````

This documentation is built and hosted on [Mintlify](https://mintlify.com), a developer documentation platform.
