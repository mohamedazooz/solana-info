<!-- Source: https://docs.kamino.com/build/tutorials/borrow/flash-loans
Retrieved: 2026-12-10T20:06:46.875Z
Classification: OFFICIAL_DOCUMENTATION; confirm version-sensitive details against current source code. -->

> ## Documentation Index
>
> Fetch the complete documentation index at: [/llms.txt](https://docs.kamino.com/llms.txt)
>
> Use this file to discover all available pages before exploring further.

[Skip to main content](https://docs.kamino.com/build/tutorials/borrow/flash-loans#content-area)

Assistant

Responses are generated using AI and may contain mistakes.

[Kamino Docs home page![light logo](https://mintcdn.com/kamino-3d73a151/EHpt5rRzyV5R3dXt/images/logo/light.svg?fit=max&auto=format&n=EHpt5rRzyV5R3dXt&q=85&s=41146f93128a10f923dfe0829b84ceeb)![dark logo](https://mintcdn.com/kamino-3d73a151/EHpt5rRzyV5R3dXt/images/logo/dark.svg?fit=max&auto=format&n=EHpt5rRzyV5R3dXt&q=85&s=b6e99efe3764aaa0562a24e1003f99dd)](https://docs.kamino.com/)

Buildkit

Search...

Ctrl KAsk AssistantCtrl+I

- [Support](https://docs.kamino.com/#support)
- [Open App](https://kamino.com/)
- [Open App](https://kamino.com/)

Search...

Navigation

Position Management

Flash Loans

[Get Started](https://docs.kamino.com/build) [Developers](https://docs.kamino.com/build/developers/overview) [Earn](https://docs.kamino.com/build/earn) [Borrow](https://docs.kamino.com/build/borrow) [Multiply](https://docs.kamino.com/build/developers/multiply/overview) [Liquidity](https://docs.kamino.com/build/developers/liquidity/overview) [Rewards](https://docs.kamino.com/build/developers/rewards/overview) [Oracle](https://docs.kamino.com/build/developers/oracle/overview) [Portfolio](https://docs.kamino.com/build/developers/portfolio) [AI](https://docs.kamino.com/build/agentic-finance/building-with-llms) [API Reference](https://docs.kamino.com/build/api-reference/introduction) [Tutorials](https://docs.kamino.com/build/tutorials/earn) [Recipes](https://docs.kamino.com/build/resources/building-with-llms) [Kamino CLI](https://docs.kamino.com/build/cli)

### Earn

- [Vaults](https://docs.kamino.com/build/tutorials/earn)
- [Earn and Withdraw](https://docs.kamino.com/build/tutorials/earn/earn-and-withdraw)
- [Create a Vault](https://docs.kamino.com/build/tutorials/earn/creating-a-vault)
- [Claim Rewards](https://docs.kamino.com/build/tutorials/earn/claim-rewards)

### Borrow

- [Markets](https://docs.kamino.com/build/tutorials/borrow)
- [Deposit and Borrow](https://docs.kamino.com/build/tutorials/borrow/deposit-and-borrow)
- [Repay and Withdraw](https://docs.kamino.com/build/tutorials/borrow/repay-and-withdraw)
- [Mint cTokens](https://docs.kamino.com/build/tutorials/borrow/mint-ctokens)
- [Redeem cTokens](https://docs.kamino.com/build/tutorials/borrow/redeem-ctokens)
- [Interest Rate Curve](https://docs.kamino.com/build/tutorials/borrow/calculate-interest-rate-curve)
- Rust Tutorials

- Rewards

- Position Management



  - [Flash Loans](https://docs.kamino.com/build/tutorials/borrow/flash-loans)
  - [Multiply Deposit with KSwap](https://docs.kamino.com/build/tutorials/borrow/multiply-deposit-kswap)
  - [Repay Collateral using KSwap](https://docs.kamino.com/build/tutorials/borrow/repay-with-collateral-kswap)
- Liquidations⁠

- Referrals


## On this page

Back to top

- [Flash Loans](https://docs.kamino.com/build/tutorials/borrow/flash-loans#flash-loans)
  - [Import Dependencies](https://docs.kamino.com/build/tutorials/borrow/flash-loans#import-dependencies)
  - [Setup Market and Signer](https://docs.kamino.com/build/tutorials/borrow/flash-loans#setup-market-and-signer)
  - [Configure Flash Loan Parameters](https://docs.kamino.com/build/tutorials/borrow/flash-loans#configure-flash-loan-parameters)
  - [Build Flash Loan Instructions](https://docs.kamino.com/build/tutorials/borrow/flash-loans#build-flash-loan-instructions)
  - [Add Your Custom Instructions](https://docs.kamino.com/build/tutorials/borrow/flash-loans#add-your-custom-instructions)
  - [Build and Send Transaction](https://docs.kamino.com/build/tutorials/borrow/flash-loans#build-and-send-transaction)

Position Management

# Flash Loans

Copy pageCopy page

Execute a flash loan to borrow assets and repay within a single atomic transaction

Copy pageCopy page

## [Navigate to header: Flash Loans](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#flash-loans) Flash Loans

- TypeScript

- Rust


1

### [Navigate to header: Import Dependencies](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#import-dependencies) Import Dependencies

Import the required packages for Solana RPC communication, Kamino SDK operations, and Kit transaction building.

```
import {
  createSolanaRpc,
  createSolanaRpcSubscriptions,
  address,
  pipe,
  createTransactionMessage,
  setTransactionMessageFeePayerSigner,
  setTransactionMessageLifetimeUsingBlockhash,
  appendTransactionMessageInstructions,
  signTransactionMessageWithSigners,
  sendAndConfirmTransactionFactory,
  getSignatureFromTransaction,
  none,
  assertIsTransactionWithinSizeLimit,
} from '@solana/kit';
import {
  KaminoMarket,
  PROGRAM_ID,
  getFlashLoanInstructions,
  getAssociatedTokenAddress,
  getMedianSlotDurationInMsFromLastEpochs,
} from '@kamino-finance/klend-sdk';
import { parseKeypairFile } from '@kamino-finance/klend-sdk/dist/utils/signer.js';
import { getAddMemoInstruction } from '@solana-program/memo';
import Decimal from 'decimal.js';
```

2

### [Navigate to header: Setup Market and Signer](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#setup-market-and-signer) Setup Market and Signer

Load your keypair, initialize RPC connections, and load the Kamino market.

```
const KEYPAIR_FILE = '/path/to/your/keypair.json';
const signer = await parseKeypairFile(KEYPAIR_FILE);

const rpc = createSolanaRpc('https://api.mainnet-beta.solana.com');
const rpcSubscriptions = createSolanaRpcSubscriptions('wss://api.mainnet-beta.solana.com');

const marketPubkey = address('7u3HeHxYDLhnCoErrtycNokbQYbWGzLs6JSDqGAv5PfF'); // SOL/BTC Market
const market = await KaminoMarket.load(rpc, marketPubkey, await getMedianSlotDurationInMsFromLastEpochs());
```

3

### [Navigate to header: Configure Flash Loan Parameters](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#configure-flash-loan-parameters) Configure Flash Loan Parameters

Set the token, the flash loan amount in lamports (1 USDC), and the wallet’s token account that receives it.

```
const usdcMint = address('EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v');
const usdcReserve = market!.getExistingFloatRateReserveByMint(usdcMint);

const flashLoanAmount = new Decimal(1_000_000);
const usdcAta = await getAssociatedTokenAddress(usdcMint, signer.address, usdcReserve.getLiquidityTokenProgram());
```

4

### [Navigate to header: Build Flash Loan Instructions](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#build-flash-loan-instructions) Build Flash Loan Instructions

Generate the flash borrow and flash repay instructions using the Kamino SDK.

```
const lendingMarketAuthority = await market!.getLendingMarketAuthority();

const { flashBorrowIx, flashRepayIx } = getFlashLoanInstructions({
  borrowIxIndex: 0,
  userTransferAuthority: signer,
  lendingMarketAuthority,
  lendingMarketAddress: market!.getAddress(),
  reserve: usdcReserve,
  amountLamports: flashLoanAmount,
  destinationAta: usdcAta,
  referrerAccount: none(),
  referrerTokenState: none(),
  programId: PROGRAM_ID,
});
```

`borrowIxIndex: 0` says that the flash borrow instruction is at index 0 in the transaction. The SDK uses this to validate that repayment occurs in the same transaction.

The flash repay takes the amount plus the reserve flash loan fee from the live field `reserve.state.config.fees.flashLoanFeeSf`, encoded as U68F60. `u64::MAX` means flash loans are disabled. The captured tutorial's 0.001% figure is a market example for USDC on the SOL/BTC Market, not a global constant. The wallet must already hold enough tokens to pay the live fee, or the repay fails with insufficient funds. Captured `04-REFERENCES/Kamino-Finance-klend-programs-klend-src-lending_market-flash_ixs.rs` checks constraints and forbids CPI; it does not compute the fee. The helper `04-REFERENCES/Kamino-Finance-klend-libs-klend-interface-src-helpers-flash.rs` builds the borrow/repay pair and does not compute the fee. Corrected 2026-12-20 from https://docs.kamino.com/build/borrow/multiply/flash-loans and the captured program source.


5

### [Navigate to header: Add Your Custom Instructions](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#add-your-custom-instructions) Add Your Custom Instructions

Create your custom instructions to execute with the borrowed funds. In this example, we use a simple memo instruction.

```
const memoIx = getAddMemoInstruction({ memo: 'Hello Kamino' });

const allInstructions = [flashBorrowIx, memoIx, flashRepayIx];
```

6

### [Navigate to header: Build and Send Transaction](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#build-and-send-transaction) Build and Send Transaction

Build the transaction with a fresh blockhash and send it to the network.

```
const { value: latestBlockhash } = await rpc.getLatestBlockhash({ commitment: 'finalized' }).send();

const transactionMessage = pipe(
  createTransactionMessage({ version: 0 }),
  (tx) => setTransactionMessageFeePayerSigner(signer, tx),
  (tx) => setTransactionMessageLifetimeUsingBlockhash(latestBlockhash, tx),
  (tx) => appendTransactionMessageInstructions(allInstructions, tx)
);

const signedTransaction = await signTransactionMessageWithSigners(transactionMessage);
assertIsTransactionWithinSizeLimit(signedTransaction);

await sendAndConfirmTransactionFactory({ rpc, rpcSubscriptions })(signedTransaction, {
  commitment: 'confirmed',
  skipPreflight: false,
});

console.log('Flash loan successful! Signature:', getSignatureFromTransaction(signedTransaction));
```

Your flash loan transaction is complete! The borrowed funds were used for your operations and automatically repaid within the same atomic transaction.

1

### [Navigate to header: Add Dependencies](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#add-dependencies) Add Dependencies

```
[dependencies]
klend-interface = "0.6.0"
solana-pubkey = "2.1"
solana-instruction = "2.1"
solana-sdk = "~2.3"
solana-client = "~2.3"
spl-token = "7"
spl-associated-token-account = "6"
```

`klend-interface` is a lightweight Rust instruction builder that creates `Vec<Instruction>` with required refresh instructions prepended automatically.

2

### [Navigate to header: Set Up RPC Client](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#set-up-rpc-client) Set Up RPC Client

```
use solana_client::rpc_client::RpcClient;
use solana_sdk::signer::keypair::read_keypair_file;
use solana_sdk::signer::Signer;

let rpc_client = RpcClient::new("https://api.mainnet-beta.solana.com");
let signer = read_keypair_file("/path/to/your/keypair.json")
    .expect("Failed to read keypair file");
let owner = signer.pubkey();
```

3

### [Navigate to header: Fetch Reserve Data](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#fetch-reserve-data) Fetch Reserve Data

```
use klend_interface::helpers;
use klend_interface::ReserveInfo;
use solana_pubkey::Pubkey;
use std::str::FromStr;

let reserve_pubkey = Pubkey::from_str("D6q6wuQSrifJKZYpR1M8R4YawnLDtDsMmWM1NbBmgJ59").unwrap();

let reserve_data = rpc_client.get_account(&reserve_pubkey)?;
let reserve = ReserveInfo::from_account_data(reserve_pubkey, &reserve_data.data)?;
```

Use `ReserveInfo::from_account_data(pubkey, &data)` to construct reserve info from raw RPC account bytes.

4

### [Navigate to header: Derive Token Accounts](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#derive-token-accounts) Derive Token Accounts

```
use spl_associated_token_account::get_associated_token_address;

let user_token_account = get_associated_token_address(&owner, &reserve.liquidity_mint);
```

5

### [Navigate to header: Build Flash Loan Instructions](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#build-flash-loan-instructions-2) Build Flash Loan Instructions

```
let (borrow_ix, repay_ix) = helpers::flash::flash_loan(
    owner,
    &reserve,
    user_token_account, // source for repayment
    user_token_account, // destination for borrowed funds
    1_000_000,          // 1 USDC (6 decimals)
    0,                  // borrow instruction index in the transaction
    None,               // no referrer
);
```

The `borrow_instruction_index` parameter specifies the position of the flash borrow instruction in the final transaction. Set to `0` if it is the first instruction.

6

### [Navigate to header: Compose and Send Transaction](https://docs.kamino.com/build/tutorials/borrow/flash-loans\#compose-and-send-transaction) Compose and Send Transaction

```
use solana_sdk::transaction::Transaction;
use solana_sdk::message::Message;

// Insert your custom instructions between borrow and repay
let your_custom_instructions = vec![/* your logic here */];

let mut all_instructions = vec![borrow_ix];
all_instructions.extend(your_custom_instructions);
all_instructions.push(repay_ix);

let message = Message::new(&all_instructions, Some(&owner));
let recent_blockhash = rpc_client.get_latest_blockhash()?;
let tx = Transaction::new(&[&signer], message, recent_blockhash);
let signature = rpc_client.send_and_confirm_transaction(&tx)?;
println!("Flash loan successful! Signature: {signature}");
```

The flash borrow and repay must be in the same transaction. You can insert any number of instructions between them.

[Claim User Rewards](https://docs.kamino.com/build/tutorials/borrow/claim-user-rewards) [Multiply Deposit with KSwap](https://docs.kamino.com/build/tutorials/borrow/multiply-deposit-kswap)

[x](https://x.com/kamino) [github](https://github.com/Kamino-Finance)

[Powered byThis documentation is built and hosted on Mintlify, a developer documentation platform](https://www.mintlify.com/?utm_campaign=poweredBy&utm_medium=referral&utm_source=kamino-3d73a151)
