---
source: https://docs.anza.xyz/proposals/simple-payment-and-state-verification
title: "Simple Payment and State Verification"
retrieved: 2026-12-15
content_status: ok
copyright: Copyright © 2026 Anza. Local research capture of the public page.
---

# Simple Payment and State Verification

It is often useful to allow low resourced clients to participate in a Solana cluster. Be this participation economic or contract execution, verification that a client's activity has been accepted by the network is typically expensive. This proposal lays out a mechanism for such clients to confirm that their actions have been committed to the ledger state with minimal resource expenditure and third-party trust.

## A Naive Approach

Validators store the signatures of recently confirmed transactions for a short period of time to ensure that they are not processed more than once. Validators provide a JSON RPC endpoint, which clients can use to query the cluster if a transaction has been recently processed. Validators also provide a PubSub notification, whereby a client registers to be notified when a given signature is observed by the validator. While these two mechanisms allow a client to verify a payment, they are not a proof and rely on completely trusting a validator.

We will describe a way to minimize this trust using Merkle Proofs to anchor the validator's response in the ledger, allowing the client to confirm on their own that a sufficient number of their preferred validators have confirmed a transaction. Requiring multiple validator attestations further reduces trust in the validator, as it increases both the technical and economic difficulty of compromising several other network participants.

## Light Clients

A 'light client' is a cluster participant that does not itself run a validator. This light client would provide a level of security greater than trusting a remote validator, without requiring the light client to spend a lot of resources verifying the ledger.

Rather than providing transaction signatures directly to a light client, the validator instead generates a Merkle Proof from the transaction of interest to the root of a Merkle Tree of all transactions in the including block. This Merkle Root is stored in a ledger entry which is voted on by validators, providing it consensus legitimacy. The additional level of security for a light client depends on an initial canonical set of validators the light client considers to be the stakeholders of the cluster. As that set is changed, the client can update its internal set of known validators with [receipts](https://docs.anza.xyz/proposals/simple-payment-and-state-verification#receipts). This may become challenging with a large number of delegated stakes.

Validators themselves may want to use light client APIs for performance reasons. For example, during the initial launch of a validator, the validator may use a cluster provided checkpoint of the state and verify it with a receipt.

## Receipts

A receipt is a minimal proof that; a transaction has been included in a block, that the block has been voted on by the client's preferred set of validators and that the votes have reached the desired confirmation depth.

### Transaction Inclusion Proof

A transaction inclusion proof is a data structure that contains a Merkle Path from a transaction, through an Entry-Merkle to a Block-Merkle, which is included in a Bank-Hash with the required set of validator votes. A chain of PoH Entries containing subsequent validator votes, deriving from the Bank-Hash, is the proof of confirmation.

#### Transaction Merkle

An Entry-Merkle is a Merkle Root including all transactions in a given entry, sorted by signature. Each transaction in an entry is already merkled here: [https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/ledger/src/entry.rs#L205](https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/ledger/src/entry.rs#L205). This means we can show a transaction `T` was included in an entry `E`.

A Block-Merkle is the Merkle Root of all the Entry-Merkles sequenced in the block.

![Block Merkle Diagram](data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI1ODQiIGhlaWdodD0iMzA0IiBjbGFzcz0ic3ZnYm9iIj4KICA8c3R5bGU+LnN2Z2JvYiBsaW5lLCAuc3ZnYm9iIHBhdGgsIC5zdmdib2IgY2lyY2xlLCAuc3ZnYm9iIHJlY3QsIC5zdmdib2IgcG9seWdvbiB7CiAgc3Ryb2tlOiBibGFjazsKICBzdHJva2Utd2lkdGg6IDI7CiAgc3Ryb2tlLW9wYWNpdHk6IDE7CiAgZmlsbC1vcGFjaXR5OiAxOwogIHN0cm9rZS1saW5lY2FwOiByb3VuZDsKICBzdHJva2UtbGluZWpvaW46IG1pdGVyOwp9Cgouc3ZnYm9iIHRleHQgewogIHdoaXRlLXNwYWNlOiBwcmU7CiAgZmlsbDogYmxhY2s7CiAgZm9udC1mYW1pbHk6IElvc2V2a2EgRml4ZWQsIG1vbm9zcGFjZTsKICBmb250LXNpemU6IDE0cHg7Cn0KCi5zdmdib2IgcmVjdC5iYWNrZHJvcCB7CiAgc3Ryb2tlOiBub25lOwogIGZpbGw6IHdoaXRlOwp9Cgouc3ZnYm9iIC5icm9rZW4gewogIHN0cm9rZS1kYXNoYXJyYXk6IDg7Cn0KCi5zdmdib2IgLmZpbGxlZCB7CiAgZmlsbDogYmxhY2s7Cn0KCi5zdmdib2IgLmJnX2ZpbGxlZCB7CiAgZmlsbDogd2hpdGU7CiAgc3Ryb2tlLXdpZHRoOiAxOwp9Cgouc3ZnYm9iIC5ub2ZpbGwgewogIGZpbGw6IHdoaXRlOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX2Fycm93IHsKICBtYXJrZXItZW5kOiB1cmwoI2Fycm93KTsKfQoKLnN2Z2JvYiAuc3RhcnRfbWFya2VkX2Fycm93IHsKICBtYXJrZXItc3RhcnQ6IHVybCgjYXJyb3cpOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX2RpYW1vbmQgewogIG1hcmtlci1lbmQ6IHVybCgjZGlhbW9uZCk7Cn0KCi5zdmdib2IgLnN0YXJ0X21hcmtlZF9kaWFtb25kIHsKICBtYXJrZXItc3RhcnQ6IHVybCgjZGlhbW9uZCk7Cn0KCi5zdmdib2IgLmVuZF9tYXJrZWRfY2lyY2xlIHsKICBtYXJrZXItZW5kOiB1cmwoI2NpcmNsZSk7Cn0KCi5zdmdib2IgLnN0YXJ0X21hcmtlZF9jaXJjbGUgewogIG1hcmtlci1zdGFydDogdXJsKCNjaXJjbGUpOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX29wZW5fY2lyY2xlIHsKICBtYXJrZXItZW5kOiB1cmwoI29wZW5fY2lyY2xlKTsKfQoKLnN2Z2JvYiAuc3RhcnRfbWFya2VkX29wZW5fY2lyY2xlIHsKICBtYXJrZXItc3RhcnQ6IHVybCgjb3Blbl9jaXJjbGUpOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX2JpZ19vcGVuX2NpcmNsZSB7CiAgbWFya2VyLWVuZDogdXJsKCNiaWdfb3Blbl9jaXJjbGUpOwp9Cgouc3ZnYm9iIC5zdGFydF9tYXJrZWRfYmlnX29wZW5fY2lyY2xlIHsKICBtYXJrZXItc3RhcnQ6IHVybCgjYmlnX29wZW5fY2lyY2xlKTsKfQoKPC9zdHlsZT4KICA8ZGVmcz4KICAgIDxtYXJrZXIgaWQ9ImFycm93IiB2aWV3Qm94PSItMiAtMiA4IDgiIHJlZlg9IjQiIHJlZlk9IjIiIG1hcmtlcldpZHRoPSI3IiBtYXJrZXJIZWlnaHQ9IjciIG9yaWVudD0iYXV0by1zdGFydC1yZXZlcnNlIj4KICAgICAgPHBvbHlnb24gcG9pbnRzPSIwLDAgMCw0IDQsMiAwLDAiPjwvcG9seWdvbj4KICAgIDwvbWFya2VyPgogICAgPG1hcmtlciBpZD0iZGlhbW9uZCIgdmlld0JveD0iLTIgLTIgOCA4IiByZWZYPSI0IiByZWZZPSIyIiBtYXJrZXJXaWR0aD0iNyIgbWFya2VySGVpZ2h0PSI3IiBvcmllbnQ9ImF1dG8tc3RhcnQtcmV2ZXJzZSI+CiAgICAgIDxwb2x5Z29uIHBvaW50cz0iMCwyIDIsMCA0LDIgMiw0IDAsMiI+PC9wb2x5Z29uPgogICAgPC9tYXJrZXI+CiAgICA8bWFya2VyIGlkPSJjaXJjbGUiIHZpZXdCb3g9IjAgMCA4IDgiIHJlZlg9IjQiIHJlZlk9IjQiIG1hcmtlcldpZHRoPSI3IiBtYXJrZXJIZWlnaHQ9IjciIG9yaWVudD0iYXV0by1zdGFydC1yZXZlcnNlIj4KICAgICAgPGNpcmNsZSBjeD0iNCIgY3k9IjQiIHI9IjIiIGNsYXNzPSJmaWxsZWQiPjwvY2lyY2xlPgogICAgPC9tYXJrZXI+CiAgICA8bWFya2VyIGlkPSJvcGVuX2NpcmNsZSIgdmlld0JveD0iMCAwIDggOCIgcmVmWD0iNCIgcmVmWT0iNCIgbWFya2VyV2lkdGg9IjciIG1hcmtlckhlaWdodD0iNyIgb3JpZW50PSJhdXRvLXN0YXJ0LXJldmVyc2UiPgogICAgICA8Y2lyY2xlIGN4PSI0IiBjeT0iNCIgcj0iMiIgY2xhc3M9ImJnX2ZpbGxlZCI+PC9jaXJjbGU+CiAgICA8L21hcmtlcj4KICAgIDxtYXJrZXIgaWQ9ImJpZ19vcGVuX2NpcmNsZSIgdmlld0JveD0iMCAwIDggOCIgcmVmWD0iNCIgcmVmWT0iNCIgbWFya2VyV2lkdGg9IjciIG1hcmtlckhlaWdodD0iNyIgb3JpZW50PSJhdXRvLXN0YXJ0LXJldmVyc2UiPgogICAgICA8Y2lyY2xlIGN4PSI0IiBjeT0iNCIgcj0iMyIgY2xhc3M9ImJnX2ZpbGxlZCI+PC9jaXJjbGU+CiAgICA8L21hcmtlcj4KICA8L2RlZnM+CiAgPHJlY3QgY2xhc3M9ImJhY2tkcm9wIiB4PSIwIiB5PSIwIiB3aWR0aD0iNTg0IiBoZWlnaHQ9IjMwNCI+PC9yZWN0PgogIDxyZWN0IHg9IjI4NCIgeT0iOCIgd2lkdGg9IjEyOCIgaGVpZ2h0PSIzMiIgY2xhc3M9InNvbGlkIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8dGV4dCB4PSIzMDYiIHk9IjI4IiA+QmxvY2s8L3RleHQ+CiAgPGxpbmUgeDE9IjM0NCIgeTE9IjI0IiB4Mj0iMzUyIiB5Mj0iMjQiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDx0ZXh0IHg9IjM1NCIgeT0iMjgiID5NZXJrbGU8L3RleHQ+CiAgPHJlY3QgeD0iMTgwIiB5PSI4OCIgd2lkdGg9IjExMiIgaGVpZ2h0PSIzMiIgY2xhc3M9InNvbGlkIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8dGV4dCB4PSIxOTQiIHk9IjEwOCIgPkVudHJ5PC90ZXh0PgogIDxsaW5lIHgxPSIyMzIiIHkxPSIxMDQiIHgyPSIyNDAiIHkyPSIxMDQiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDx0ZXh0IHg9IjI0MiIgeT0iMTA4IiA+TWVya2xlPC90ZXh0PgogIDxyZWN0IHg9IjM5NiIgeT0iODgiIHdpZHRoPSIxMTIiIGhlaWdodD0iMzIiIGNsYXNzPSJzb2xpZCBub2ZpbGwiIHJ4PSIwIj48L3JlY3Q+CiAgPHRleHQgeD0iNDEwIiB5PSIxMDgiID5FbnRyeTwvdGV4dD4KICA8bGluZSB4MT0iNDQ4IiB5MT0iMTA0IiB4Mj0iNDU2IiB5Mj0iMTA0IiBjbGFzcz0ic29saWQiPjwvbGluZT4KICA8dGV4dCB4PSI0NTgiIHk9IjEwOCIgPk1lcmtsZTwvdGV4dD4KICA8cmVjdCB4PSIxNDgiIHk9IjE2OCIgd2lkdGg9IjY0IiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjE3MCIgeT0iMTg4IiA+SGFzaDwvdGV4dD4KICA8cmVjdCB4PSI0NjgiIHk9IjE2OCIgd2lkdGg9IjY0IiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjQ5MCIgeT0iMTg4IiA+SGFzaDwvdGV4dD4KICA8cmVjdCB4PSIxMiIgeT0iMjQ4IiB3aWR0aD0iMTQ0IiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjI2IiB5PSIyNjgiID5IYXNoPC90ZXh0PgogIDxwYXRoIGQ9Ik0gNjQsMjU2IEEgMTYsMTYgMCwwLDAgNjQsMjcyIiBjbGFzcz0ibm9maWxsIj48L3BhdGg+CiAgPHRleHQgeD0iNjYiIHk9IjI2OCIgPlQxLDwvdGV4dD4KICA8dGV4dCB4PSI5OCIgeT0iMjY4IiA+c3RhdHVzPC90ZXh0PgogIDxwYXRoIGQ9Ik0gMTQ0LDI1NiBBIDE2LDE2IDAsMCwxIDE0NCwyNzIiIGNsYXNzPSJub2ZpbGwiPjwvcGF0aD4KICA8cmVjdCB4PSIxODgiIHk9IjI0OCIgd2lkdGg9IjE0NCIgaGVpZ2h0PSIzMiIgY2xhc3M9InNvbGlkIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8dGV4dCB4PSIyMDIiIHk9IjI2OCIgPkhhc2g8L3RleHQ+CiAgPHBhdGggZD0iTSAyNDAsMjU2IEEgMTYsMTYgMCwwLDAgMjQwLDI3MiIgY2xhc3M9Im5vZmlsbCI+PC9wYXRoPgogIDx0ZXh0IHg9IjI0MiIgeT0iMjY4IiA+VDIsPC90ZXh0PgogIDx0ZXh0IHg9IjI3NCIgeT0iMjY4IiA+c3RhdHVzPC90ZXh0PgogIDxwYXRoIGQ9Ik0gMzIwLDI1NiBBIDE2LDE2IDAsMCwxIDMyMCwyNzIiIGNsYXNzPSJub2ZpbGwiPjwvcGF0aD4KICA8cmVjdCB4PSIzNjQiIHk9IjI0OCIgd2lkdGg9IjE0NCIgaGVpZ2h0PSIzMiIgY2xhc3M9InNvbGlkIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8dGV4dCB4PSIzNzgiIHk9IjI2OCIgPkhhc2g8L3RleHQ+CiAgPHBhdGggZD0iTSA0MTYsMjU2IEEgMTYsMTYgMCwwLDAgNDE2LDI3MiIgY2xhc3M9Im5vZmlsbCI+PC9wYXRoPgogIDx0ZXh0IHg9IjQxOCIgeT0iMjY4IiA+VDMsPC90ZXh0PgogIDx0ZXh0IHg9IjQ1MCIgeT0iMjY4IiA+c3RhdHVzPC90ZXh0PgogIDxwYXRoIGQ9Ik0gNDk2LDI1NiBBIDE2LDE2IDAsMCwxIDQ5NiwyNzIiIGNsYXNzPSJub2ZpbGwiPjwvcGF0aD4KICA8cmVjdCB4PSI1NDAiIHk9IjI0OCIgd2lkdGg9IjMyIiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjU1NCIgeT0iMjY4IiA+MDwvdGV4dD4KICA8cG9seWdvbiBwb2ludHM9IjI3MSw2MCAyNzgsNTIgMjc4LDYzIiBjbGFzcz0iZmlsbGVkIj48L3BvbHlnb24+CiAgPGxpbmUgeDE9IjI3NCIgeTE9IjYwIiB4Mj0iMjY0IiB5Mj0iODAiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDxwb2x5Z29uIHBvaW50cz0iNDE3LDYwIDQxMCw1MiA0MTAsNjMiIGNsYXNzPSJmaWxsZWQiPjwvcG9seWdvbj4KICA8bGluZSB4MT0iNDE0IiB5MT0iNjAiIHgyPSI0MjQiIHkyPSI4MCIgY2xhc3M9InNvbGlkIj48L2xpbmU+CiAgPHBvbHlnb24gcG9pbnRzPSIxOTksMTQwIDIwNiwxMzIgMjA2LDE0MyIgY2xhc3M9ImZpbGxlZCI+PC9wb2x5Z29uPgogIDxsaW5lIHgxPSIyMDIiIHkxPSIxNDAiIHgyPSIxOTIiIHkyPSIxNjAiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDxwb2x5Z29uIHBvaW50cz0iNDgxLDE0MCA0NzQsMTMyIDQ3NCwxNDMiIGNsYXNzPSJmaWxsZWQiPjwvcG9seWdvbj4KICA8bGluZSB4MT0iNDc4IiB5MT0iMTQwIiB4Mj0iNDg4IiB5Mj0iMTYwIiBjbGFzcz0ic29saWQiPjwvbGluZT4KICA8cG9seWdvbiBwb2ludHM9IjEzNSwyMjAgMTQyLDIxMiAxNDIsMjIzIiBjbGFzcz0iZmlsbGVkIj48L3BvbHlnb24+CiAgPGxpbmUgeDE9IjEzOCIgeTE9IjIyMCIgeDI9IjEyOCIgeTI9IjI0MCIgY2xhc3M9InNvbGlkIj48L2xpbmU+CiAgPHBvbHlnb24gcG9pbnRzPSIyMDgsMjIwIDIxMiwyMDggMjE2LDIyMCIgY2xhc3M9ImZpbGxlZCI+PC9wb2x5Z29uPgogIDxsaW5lIHgxPSIyMTIiIHkxPSIyMjAiIHgyPSIyMTIiIHkyPSIyNDAiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDxwb2x5Z29uIHBvaW50cz0iNDcyLDIyMCA0NzYsMjA4IDQ4MCwyMjAiIGNsYXNzPSJmaWxsZWQiPjwvcG9seWdvbj4KICA8bGluZSB4MT0iNDc2IiB5MT0iMjIwIiB4Mj0iNDc2IiB5Mj0iMjQwIiBjbGFzcz0ic29saWQiPjwvbGluZT4KICA8cG9seWdvbiBwb2ludHM9IjUzNywyMjAgNTMwLDIxMiA1MzAsMjIzIiBjbGFzcz0iZmlsbGVkIj48L3BvbHlnb24+CiAgPGxpbmUgeDE9IjUzNCIgeTE9IjIyMCIgeDI9IjU0NCIgeTI9IjI0MCIgY2xhc3M9InNvbGlkIj48L2xpbmU+Cjwvc3ZnPg==)

Together the two merkle proofs show a transaction `T` was included in a block with bank hash `B`.

An Accounts-Hash is the hash of the concatenation of the state hashes of each account modified during the current slot.

Transaction status is necessary for the receipt because the state receipt is constructed for the block. Two transactions over the same state can appear in the block, and therefore, there is no way to infer from just the state whether a transaction that is committed to the ledger has succeeded or failed in modifying the intended state. It may not be necessary to encode the full status code, but a single status bit to indicate the transaction's success.

Currently, the Block-Merkle is not implemented, so to verify `E` was an entry in the block with bank hash `B`, we would need to provide all the entry hashes in the block. Ideally this Block-Merkle would be implemented, as the alternative is very inefficient.

#### Block Headers

In order to verify transaction inclusion proofs, light clients need to be able to infer the topology of the forks in the network

More specifically, the light client will need to track incoming block headers such that given two bank hashes for blocks `A` and `B`, they can determine whether `A` is an ancestor of `B` (Below section on `Optimistic Confirmation Proof` explains why!). Contents of header are the fields necessary to compute the bank hash.

A Bank-Hash is the hash of the concatenation of the Block-Merkle and Accounts-Hash described in the `Transaction Merkle` section above.

![Bank Hash Diagram](data:image/svg+xml;base64,PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSI2MjQiIGhlaWdodD0iMzA0IiBjbGFzcz0ic3ZnYm9iIj4KICA8c3R5bGU+LnN2Z2JvYiBsaW5lLCAuc3ZnYm9iIHBhdGgsIC5zdmdib2IgY2lyY2xlLCAuc3ZnYm9iIHJlY3QsIC5zdmdib2IgcG9seWdvbiB7CiAgc3Ryb2tlOiBibGFjazsKICBzdHJva2Utd2lkdGg6IDI7CiAgc3Ryb2tlLW9wYWNpdHk6IDE7CiAgZmlsbC1vcGFjaXR5OiAxOwogIHN0cm9rZS1saW5lY2FwOiByb3VuZDsKICBzdHJva2UtbGluZWpvaW46IG1pdGVyOwp9Cgouc3ZnYm9iIHRleHQgewogIHdoaXRlLXNwYWNlOiBwcmU7CiAgZmlsbDogYmxhY2s7CiAgZm9udC1mYW1pbHk6IElvc2V2a2EgRml4ZWQsIG1vbm9zcGFjZTsKICBmb250LXNpemU6IDE0cHg7Cn0KCi5zdmdib2IgcmVjdC5iYWNrZHJvcCB7CiAgc3Ryb2tlOiBub25lOwogIGZpbGw6IHdoaXRlOwp9Cgouc3ZnYm9iIC5icm9rZW4gewogIHN0cm9rZS1kYXNoYXJyYXk6IDg7Cn0KCi5zdmdib2IgLmZpbGxlZCB7CiAgZmlsbDogYmxhY2s7Cn0KCi5zdmdib2IgLmJnX2ZpbGxlZCB7CiAgZmlsbDogd2hpdGU7CiAgc3Ryb2tlLXdpZHRoOiAxOwp9Cgouc3ZnYm9iIC5ub2ZpbGwgewogIGZpbGw6IHdoaXRlOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX2Fycm93IHsKICBtYXJrZXItZW5kOiB1cmwoI2Fycm93KTsKfQoKLnN2Z2JvYiAuc3RhcnRfbWFya2VkX2Fycm93IHsKICBtYXJrZXItc3RhcnQ6IHVybCgjYXJyb3cpOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX2RpYW1vbmQgewogIG1hcmtlci1lbmQ6IHVybCgjZGlhbW9uZCk7Cn0KCi5zdmdib2IgLnN0YXJ0X21hcmtlZF9kaWFtb25kIHsKICBtYXJrZXItc3RhcnQ6IHVybCgjZGlhbW9uZCk7Cn0KCi5zdmdib2IgLmVuZF9tYXJrZWRfY2lyY2xlIHsKICBtYXJrZXItZW5kOiB1cmwoI2NpcmNsZSk7Cn0KCi5zdmdib2IgLnN0YXJ0X21hcmtlZF9jaXJjbGUgewogIG1hcmtlci1zdGFydDogdXJsKCNjaXJjbGUpOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX29wZW5fY2lyY2xlIHsKICBtYXJrZXItZW5kOiB1cmwoI29wZW5fY2lyY2xlKTsKfQoKLnN2Z2JvYiAuc3RhcnRfbWFya2VkX29wZW5fY2lyY2xlIHsKICBtYXJrZXItc3RhcnQ6IHVybCgjb3Blbl9jaXJjbGUpOwp9Cgouc3ZnYm9iIC5lbmRfbWFya2VkX2JpZ19vcGVuX2NpcmNsZSB7CiAgbWFya2VyLWVuZDogdXJsKCNiaWdfb3Blbl9jaXJjbGUpOwp9Cgouc3ZnYm9iIC5zdGFydF9tYXJrZWRfYmlnX29wZW5fY2lyY2xlIHsKICBtYXJrZXItc3RhcnQ6IHVybCgjYmlnX29wZW5fY2lyY2xlKTsKfQoKPC9zdHlsZT4KICA8ZGVmcz4KICAgIDxtYXJrZXIgaWQ9ImFycm93IiB2aWV3Qm94PSItMiAtMiA4IDgiIHJlZlg9IjQiIHJlZlk9IjIiIG1hcmtlcldpZHRoPSI3IiBtYXJrZXJIZWlnaHQ9IjciIG9yaWVudD0iYXV0by1zdGFydC1yZXZlcnNlIj4KICAgICAgPHBvbHlnb24gcG9pbnRzPSIwLDAgMCw0IDQsMiAwLDAiPjwvcG9seWdvbj4KICAgIDwvbWFya2VyPgogICAgPG1hcmtlciBpZD0iZGlhbW9uZCIgdmlld0JveD0iLTIgLTIgOCA4IiByZWZYPSI0IiByZWZZPSIyIiBtYXJrZXJXaWR0aD0iNyIgbWFya2VySGVpZ2h0PSI3IiBvcmllbnQ9ImF1dG8tc3RhcnQtcmV2ZXJzZSI+CiAgICAgIDxwb2x5Z29uIHBvaW50cz0iMCwyIDIsMCA0LDIgMiw0IDAsMiI+PC9wb2x5Z29uPgogICAgPC9tYXJrZXI+CiAgICA8bWFya2VyIGlkPSJjaXJjbGUiIHZpZXdCb3g9IjAgMCA4IDgiIHJlZlg9IjQiIHJlZlk9IjQiIG1hcmtlcldpZHRoPSI3IiBtYXJrZXJIZWlnaHQ9IjciIG9yaWVudD0iYXV0by1zdGFydC1yZXZlcnNlIj4KICAgICAgPGNpcmNsZSBjeD0iNCIgY3k9IjQiIHI9IjIiIGNsYXNzPSJmaWxsZWQiPjwvY2lyY2xlPgogICAgPC9tYXJrZXI+CiAgICA8bWFya2VyIGlkPSJvcGVuX2NpcmNsZSIgdmlld0JveD0iMCAwIDggOCIgcmVmWD0iNCIgcmVmWT0iNCIgbWFya2VyV2lkdGg9IjciIG1hcmtlckhlaWdodD0iNyIgb3JpZW50PSJhdXRvLXN0YXJ0LXJldmVyc2UiPgogICAgICA8Y2lyY2xlIGN4PSI0IiBjeT0iNCIgcj0iMiIgY2xhc3M9ImJnX2ZpbGxlZCI+PC9jaXJjbGU+CiAgICA8L21hcmtlcj4KICAgIDxtYXJrZXIgaWQ9ImJpZ19vcGVuX2NpcmNsZSIgdmlld0JveD0iMCAwIDggOCIgcmVmWD0iNCIgcmVmWT0iNCIgbWFya2VyV2lkdGg9IjciIG1hcmtlckhlaWdodD0iNyIgb3JpZW50PSJhdXRvLXN0YXJ0LXJldmVyc2UiPgogICAgICA8Y2lyY2xlIGN4PSI0IiBjeT0iNCIgcj0iMyIgY2xhc3M9ImJnX2ZpbGxlZCI+PC9jaXJjbGU+CiAgICA8L21hcmtlcj4KICA8L2RlZnM+CiAgPHJlY3QgY2xhc3M9ImJhY2tkcm9wIiB4PSIwIiB5PSIwIiB3aWR0aD0iNjI0IiBoZWlnaHQ9IjMwNCI+PC9yZWN0PgogIDxyZWN0IHg9IjI4NCIgeT0iOCIgd2lkdGg9Ijg4IiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjI5OCIgeT0iMjgiID5CYW5rPC90ZXh0PgogIDxsaW5lIHgxPSIzMjgiIHkxPSIyNCIgeDI9IjMzNiIgeTI9IjI0IiBjbGFzcz0ic29saWQiPjwvbGluZT4KICA8dGV4dCB4PSIzMzgiIHk9IjI4IiA+SGFzaDwvdGV4dD4KICA8cmVjdCB4PSIyMTIiIHk9IjEyMCIgd2lkdGg9IjEyMCIgaGVpZ2h0PSIzMiIgY2xhc3M9InNvbGlkIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8dGV4dCB4PSIyMjYiIHk9IjE0MCIgPkFjY291bnRzPC90ZXh0PgogIDxsaW5lIHgxPSIyODgiIHkxPSIxMzYiIHgyPSIyOTYiIHkyPSIxMzYiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDx0ZXh0IHg9IjI5OCIgeT0iMTQwIiA+SGFzaDwvdGV4dD4KICA8cmVjdCB4PSIxMiIgeT0iMjE2IiB3aWR0aD0iNjAwIiBoZWlnaHQ9IjY0IiBjbGFzcz0iYnJva2VuIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8cmVjdCB4PSI3NiIgeT0iMjMyIiB3aWR0aD0iMTI4IiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjkwIiB5PSIyNTIiID5IYXNoPC90ZXh0PgogIDxwYXRoIGQ9Ik0gMTI4LDI0MCBBIDE2LDE2IDAsMCwwIDEyOCwyNTYiIGNsYXNzPSJub2ZpbGwiPjwvcGF0aD4KICA8dGV4dCB4PSIxMzAiIHk9IjI1MiIgPkFjY291bnQxPC90ZXh0PgogIDxwYXRoIGQ9Ik0gMTkyLDI0MCBBIDE2LDE2IDAsMCwxIDE5MiwyNTYiIGNsYXNzPSJub2ZpbGwiPjwvcGF0aD4KICA8cmVjdCB4PSIyMzYiIHk9IjIzMiIgd2lkdGg9IjEyOCIgaGVpZ2h0PSIzMiIgY2xhc3M9InNvbGlkIG5vZmlsbCIgcng9IjAiPjwvcmVjdD4KICA8dGV4dCB4PSIyNTAiIHk9IjI1MiIgPkhhc2g8L3RleHQ+CiAgPHBhdGggZD0iTSAyODgsMjQwIEEgMTYsMTYgMCwwLDAgMjg4LDI1NiIgY2xhc3M9Im5vZmlsbCI+PC9wYXRoPgogIDx0ZXh0IHg9IjI5MCIgeT0iMjUyIiA+QWNjb3VudDI8L3RleHQ+CiAgPHBhdGggZD0iTSAzNTIsMjQwIEEgMTYsMTYgMCwwLDEgMzUyLDI1NiIgY2xhc3M9Im5vZmlsbCI+PC9wYXRoPgogIDxyZWN0IHg9IjQ1MiIgeT0iMjMyIiB3aWR0aD0iMTI4IiBoZWlnaHQ9IjMyIiBjbGFzcz0ic29saWQgbm9maWxsIiByeD0iMCI+PC9yZWN0PgogIDx0ZXh0IHg9IjQ2NiIgeT0iMjUyIiA+SGFzaDwvdGV4dD4KICA8cGF0aCBkPSJNIDUwNCwyNDAgQSAxNiwxNiAwLDAsMCA1MDQsMjU2IiBjbGFzcz0ibm9maWxsIj48L3BhdGg+CiAgPHRleHQgeD0iNTA2IiB5PSIyNTIiID5BY2NvdW50TjwvdGV4dD4KICA8cGF0aCBkPSJNIDU2OCwyNDAgQSAxNiwxNiAwLDAsMSA1NjgsMjU2IiBjbGFzcz0ibm9maWxsIj48L3BhdGg+CiAgPHRleHQgeD0iMjYiIHk9IjI1MiIgPkhhc2g8L3RleHQ+CiAgPHBhdGggZD0iTSA2NCwyNDAgQSAxNiwxNiAwLDAsMCA2NCwyNTYiIGNsYXNzPSJub2ZpbGwiPjwvcGF0aD4KICA8dGV4dCB4PSIyMTgiIHk9IjI1MiIgPis8L3RleHQ+CiAgPHRleHQgeD0iMzc4IiB5PSIyNTIiID4rPC90ZXh0PgogIDx0ZXh0IHg9IjQwMiIgeT0iMjUyIiA+Li4uPC90ZXh0PgogIDx0ZXh0IHg9IjQzNCIgeT0iMjUyIiA+KzwvdGV4dD4KICA8cGF0aCBkPSJNIDU5MiwyNDAgQSAxNiwxNiAwLDAsMSA1OTIsMjU2IiBjbGFzcz0ibm9maWxsIj48L3BhdGg+CiAgPHJlY3QgeD0iMzgwIiB5PSIxMjAiIHdpZHRoPSIxMTIiIGhlaWdodD0iMzIiIGNsYXNzPSJzb2xpZCBub2ZpbGwiIHJ4PSIwIj48L3JlY3Q+CiAgPHRleHQgeD0iMzk0IiB5PSIxNDAiID5CbG9jazwvdGV4dD4KICA8bGluZSB4MT0iNDMyIiB5MT0iMTM2IiB4Mj0iNDQwIiB5Mj0iMTM2IiBjbGFzcz0ic29saWQiPjwvbGluZT4KICA8dGV4dCB4PSI0NDIiIHk9IjE0MCIgPk1lcmtsZTwvdGV4dD4KICA8cG9seWdvbiBwb2ludHM9IjMyMCw2MCAzMjQsNDggMzI4LDYwIiBjbGFzcz0iZmlsbGVkIj48L3BvbHlnb24+CiAgPGxpbmUgeDE9IjMyNCIgeTE9IjYwIiB4Mj0iMzI0IiB5Mj0iODAiIGNsYXNzPSJzb2xpZCI+PC9saW5lPgogIDxwb2x5Z29uIHBvaW50cz0iMjY0LDE3MiAyNjgsMTYwIDI3MiwxNzIiIGNsYXNzPSJmaWxsZWQiPjwvcG9seWdvbj4KICA8bGluZSB4MT0iMjY4IiB5MT0iMTcyIiB4Mj0iMjY4IiB5Mj0iMjA4IiBjbGFzcz0ic29saWQiPjwvbGluZT4KICA8dGV4dCB4PSIxNjIiIHk9IjE0MCIgPkhhc2g8L3RleHQ+CiAgPHBhdGggZD0iTSAyMDAsMTI4IEEgMTYsMTYgMCwwLDAgMjAwLDE0NCIgY2xhc3M9Im5vZmlsbCI+PC9wYXRoPgogIDx0ZXh0IHg9IjM1NCIgeT0iMTQwIiA+KzwvdGV4dD4KICA8cGF0aCBkPSJNIDUwNCwxMjggQSAxNiwxNiAwLDAsMSA1MDQsMTQ0IiBjbGFzcz0ibm9maWxsIj48L3BhdGg+CiAgPGc+CiAgICA8bGluZSB4MT0iMTQ4IiB5MT0iODgiIHgyPSI1MjQiIHkyPSI4OCIgY2xhc3M9ImJyb2tlbiI+PC9saW5lPgogICAgPGxpbmUgeDE9IjE0OCIgeTE9Ijg4IiB4Mj0iMTQ4IiB5Mj0iMTg0IiBjbGFzcz0iYnJva2VuIj48L2xpbmU+CiAgICA8bGluZSB4MT0iNTI0IiB5MT0iODgiIHgyPSI1MjQiIHkyPSIxODQiIGNsYXNzPSJicm9rZW4iPjwvbGluZT4KICAgIDxsaW5lIHgxPSIxNDgiIHkxPSIxODQiIHgyPSIyNTYiIHkyPSIxODQiIGNsYXNzPSJicm9rZW4iPjwvbGluZT4KICAgIDxsaW5lIHgxPSIyODAiIHkxPSIxODQiIHgyPSI1MjQiIHkyPSIxODQiIGNsYXNzPSJicm9rZW4iPjwvbGluZT4KICA8L2c+Cjwvc3ZnPg==)

In the code:

[https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/runtime/src/bank.rs#L3468-L3473](https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/runtime/src/bank.rs#L3468-L3473)

```
        let mut hash = hashv(&[
            // bank hash of the parent block
            self.parent_hash.as_ref(),
            // hash of all the modified accounts
            accounts_delta_hash.hash.as_ref(),
            // Number of signatures processed in this block
            &signature_count_buf,
            // Last PoH hash in this block
            self.latest_blockhash().as_ref(),
        ]);
```

A good place to implement this logic along existing streaming logic in the validator's replay logic: [https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/core/src/replay_stage.rs#L1092-L1096](https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/core/src/replay_stage.rs#L1092-L1096)

#### Optimistic Confirmation Proof

Currently optimistic confirmation is detected via a listener that monitors gossip and the replay pipeline for votes: [https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/core/src/cluster_info_vote_listener.rs#L604-L614](https://github.com/solana-labs/solana/blob/b6bfed64cb159ee67bb6bdbaefc7f833bbed3563/core/src/cluster_info_vote_listener.rs#L604-L614).

Each vote is a signed transaction that includes the bank hash of the block the validator voted for, i.e. the `B` from the `Transaction Merkle` section above. Once a certain threshold `T` of the network has voted on a block, the block is considered optimistically confirmed. The votes made by this group of `T` validators is needed to show the block with bank hash `B` was optimistically confirmed.

However other than some metadata, the signed votes themselves are not currently stored anywhere, so they can't be retrieved on demand. These votes probably need to be persisted in Rocksdb database, indexed by a key `(Slot, Hash, Pubkey)` which represents the slot of the vote, bank hash of the vote, and vote account pubkey responsible for the vote.

Together, the transaction merkle and optimistic confirmation proofs can be provided over RPC to subscribers by extending the existing signature subscription logic. Clients who subscribe to the "Confirmed" confirmation level are already notified when optimistic confirmation is detected, a flag can be provided to signal the two proofs above should also be returned.

It is important to note that optimistically confirming `B` also implies that all ancestor blocks of `B` are also optimistically confirmed, and also that not all blocks will be optimistically confirmed.

```

B -> B'
```

So in the example above if a block `B'` is optimistically confirmed, then so is `B`. Thus if a transaction was in block `B`, the transaction merkle in the proof will be for block `B`, but the votes presented in the proof will be for block `B'`. This is why the headers in the `Block headers` section above are important, the client will need to verify that `B` is indeed an ancestor of `B'`.

#### Proof of Stake Distribution

Once presented with the transaction merkle and optimistic confirmation proofs above, a client can verify a transaction `T` was optimistically confirmed in a block with bank hash `B`. The last missing piece is how to verify that the votes in the optimistic proofs above actually constitute the valid `T` percentage of the stake necessary to uphold the safety guarantees of "optimistic confirmation".

One way to approach this might be for every epoch, when the stake set changes, to write all the stakes to a system account, and then have validators subscribe to that system account. Full nodes can then provide a merkle proving that the system account state was updated in some block `B`, and then show that the block `B` was optimistically confirmed/rooted.

### Account State Verification

An account's state (balance or other data) can be verified by submitting a transaction with a ***TBD*** Instruction to the cluster. The client can then use a [Transaction Inclusion Proof](#transaction-inclusion-proof) to verify whether the cluster agrees that the account has reached the expected state.

### Validator Votes

Leaders should coalesce the validator votes by stake weight into a single entry. This will reduce the number of entries necessary to create a receipt.

### Chain of Entries

A receipt has a PoH link from the payment or state Merkle Path root to a list of consecutive validation votes.

It contains the following:

- Transaction -> Entry-Merkle -> Block-Merkle -> Bank-Hash

And a vector of PoH entries:

- Validator vote entries
- Ticks
- Light entries

```
/// This Entry definition skips over the transactions and only contains the
/// hash of the transactions used to modify PoH.
LightEntry {
    /// The number of hashes since the previous Entry ID.
    pub num_hashes: u64,
    /// The SHA-256 hash `num_hashes` after the previous Entry ID.
    hash: Hash,
    /// The Merkle Root of the transactions encoded into the Entry.
    entry_hash: Hash,
}
```

The light entries are reconstructed from Entries and simply show the entry Merkle Root that was mixed in to the PoH hash, instead of the full transaction set.

Clients do not need the starting vote state. The [fork selection](https://docs.anza.xyz/implemented-proposals/tower-bft) algorithm is defined such that only votes that appear after the transaction provide finality for the transaction, and finality is independent of the starting state.

### Verification

A light client that is aware of the supermajority set validators can verify a receipt by following the Merkle Path to the PoH chain. The Block-Merkle is the Merkle Root and will appear in votes included in an Entry. The light client can simulate [fork selection](https://docs.anza.xyz/implemented-proposals/tower-bft) for the consecutive votes and verify that the receipt is confirmed at the desired lockout threshold.

### Synthetic State

Synthetic state should be computed into the Bank-Hash along with the bank generated state.

For example:

- Epoch validator accounts and their stakes and weights.
- Computed fee rates

These values should have an entry in the Bank-Hash. They should live under known accounts, and therefore have an index into the hash concatenation.
