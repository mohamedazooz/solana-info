# kamino klend borrow instructions

> Official source: https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions
> Retrieved: 2026-12-10
> Evidence: official Kamino documentation capture. Pin exact crate/npm release and program deployment before production use.

[Skip to main content](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#content-area)

Get instructions to borrow liquidity from a klend reserve

cURL

```
curl --request POST \
  --url https://api.kamino.finance/ktx/klend/borrow-instructions \
  --header 'Content-Type: application/json' \
  --data '
{
  "wallet": "KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9",
  "market": "7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF",
  "reserve": "D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59",
  "amount": "0.1234"
}
'
```

```
const options = {
  method: 'POST',
  headers: {'Content-Type': 'application/json'},
  body: JSON.stringify({
    wallet: 'KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9',
    market: '7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF',
    reserve: 'D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59',
    amount: '0.1234'
  })
};

fetch('https://api.kamino.finance/ktx/klend/borrow-instructions', options)
  .then(res => res.json())
  .then(res => console.log(res))
  .catch(err => console.error(err));
```

```
import requests

url = "https://api.kamino.finance/ktx/klend/borrow-instructions"

payload = {
    "wallet": "KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9",
    "market": "7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF",
    "reserve": "D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59",
    "amount": "0.1234"
}
headers = {"Content-Type": "application/json"}

response = requests.post(url, json=payload, headers=headers)

print(response.text)
```

```
false
```

200

400

409

503

```
{
  "instructions": [\
    {\
      "accounts": [\
        {\
          "address": "9y7uLMUMW6EiRwH1aJFSp9Zka7dVx2JdZKA3858u6YHT",\
          "role": "WRITABLE_SIGNER",\
          "signer": {\
            "address": "9y7uLMUMW6EiRwH1aJFSp9Zka7dVx2JdZKA3858u6YHT"\
          }\
        }\
      ],\
      "data": "8iPGiVLh8rYA4fUFAAAAAA==",\
      "programAddress": "KvauGMspG5k6rtzrqqn7WNn3oZdyKqLKwK2XWQ8FLjd"\
    }\
  ],
  "lutsByAddress": {
    "9p2oT9J6BojHigd3V5qXzrwsQf4dtgMgLxtrzLVR3rwu": [\
      "sadmBTQm5HJsyzWHEjV4YwG9CiahZKVDVqAyS4Wx1zH",\
      "HDsayqAsDWy3QvANGqh2yNraqcD8Fnjgh73Mhb3WRS5E",\
      "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"\
    ]
  }
}
```

```
{
  "statusCode": 400,
  "message": "<string>",
  "error": "Bad Request",
  "code": "ORACLE_CIRCUIT_BREAKER"
}
```

```
{
  "statusCode": 400,
  "message": "<string>",
  "error": "Bad Request",
  "code": "ORACLE_CIRCUIT_BREAKER"
}
```

```
{
  "statusCode": 400,
  "message": "<string>",
  "error": "Bad Request",
  "code": "ORACLE_CIRCUIT_BREAKER"
}
```

Borrow Txn

# Get instructions to borrow liquidity from a klend reserve

Copy pageCopy page

Instructions to borrow liquidity from the specified Kamino Lend market reserve. Additionally includes lookup tables to use to compress transaction size

Copy pageCopy page

POST

/

ktx

/

klend

/

borrow-instructions

Try it

Get instructions to borrow liquidity from a klend reserve

cURL

```
curl --request POST \
  --url https://api.kamino.finance/ktx/klend/borrow-instructions \
  --header 'Content-Type: application/json' \
  --data '
{
  "wallet": "KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9",
  "market": "7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF",
  "reserve": "D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59",
  "amount": "0.1234"
}
'
```

```
const options = {
  method: 'POST',
  headers: {'Content-Type': 'application/json'},
  body: JSON.stringify({
    wallet: 'KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9',
    market: '7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF',
    reserve: 'D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59',
    amount: '0.1234'
  })
};

fetch('https://api.kamino.finance/ktx/klend/borrow-instructions', options)
  .then(res => res.json())
  .then(res => console.log(res))
  .catch(err => console.error(err));
```

```
import requests

url = "https://api.kamino.finance/ktx/klend/borrow-instructions"

payload = {
    "wallet": "KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9",
    "market": "7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF",
    "reserve": "D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59",
    "amount": "0.1234"
}
headers = {"Content-Type": "application/json"}

response = requests.post(url, json=payload, headers=headers)

print(response.text)
```

```
false
```

200

400

409

503

```
{
  "instructions": [\
    {\
      "accounts": [\
        {\
          "address": "9y7uLMUMW6EiRwH1aJFSp9Zka7dVx2JdZKA3858u6YHT",\
          "role": "WRITABLE_SIGNER",\
          "signer": {\
            "address": "9y7uLMUMW6EiRwH1aJFSp9Zka7dVx2JdZKA3858u6YHT"\
          }\
        }\
      ],\
      "data": "8iPGiVLh8rYA4fUFAAAAAA==",\
      "programAddress": "KvauGMspG5k6rtzrqqn7WNn3oZdyKqLKwK2XWQ8FLjd"\
    }\
  ],
  "lutsByAddress": {
    "9p2oT9J6BojHigd3V5qXzrwsQf4dtgMgLxtrzLVR3rwu": [\
      "sadmBTQm5HJsyzWHEjV4YwG9CiahZKVDVqAyS4Wx1zH",\
      "HDsayqAsDWy3QvANGqh2yNraqcD8Fnjgh73Mhb3WRS5E",\
      "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"\
    ]
  }
}
```

```
{
  "statusCode": 400,
  "message": "<string>",
  "error": "Bad Request",
  "code": "ORACLE_CIRCUIT_BREAKER"
}
```

```
{
  "statusCode": 400,
  "message": "<string>",
  "error": "Bad Request",
  "code": "ORACLE_CIRCUIT_BREAKER"
}
```

```
{
  "statusCode": 400,
  "message": "<string>",
  "error": "Bad Request",
  "code": "ORACLE_CIRCUIT_BREAKER"
}
```

#### Body

application/json

[Navigate to header: wallet](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#body-wallet)

wallet

string<solana-base58-address>

required

User wallet address (base58) that will also sign the transaction

Required string length: `32 - 44`

Example:

`"KUMtRazMP7vwvc2kthnGZ9Cq6ZsGRiYC97snMYepNx9"`

[Navigate to header: market](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#body-market)

market

string<solana-base58-address>

required

Target Kamino Lend market address

Required string length: `32 - 44`

Example:

`"7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF"`

[Navigate to header: reserve](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#body-reserve)

reserve

string<solana-base58-address>

required

Target Kamino Lend Reserve address. The reserve must belong to the specified market

Required string length: `32 - 44`

Example:

`"D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59"`

[Navigate to header: amount](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#body-amount)

amount

string<decimal-positive-amount>

required

Amount of liquidity token to borrow (in decimal format, not lamports)

Example:

`"0.1234"`

#### Response

200

application/json

Default Response

[Navigate to header: instructions](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#response-instructions)

instructions

object\[\]

required

Showchild attributes

[Navigate to header: lutsByAddress](https://docs.kamino.com/build/api-reference/borrow/actions/borrow/klend-borrow-instructions#response-luts-by-address)

lutsByAddress

object

required

Showchild attributes

Example:

```
{
  "9p2oT9J6BojHigd3V5qXzrwsQf4dtgMgLxtrzLVR3rwu": [\
    "sadmBTQm5HJsyzWHEjV4YwG9CiahZKVDVqAyS4Wx1zH",\
    "HDsayqAsDWy3QvANGqh2yNraqcD8Fnjgh73Mhb3WRS5E",\
    "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v"\
  ]
}
```
