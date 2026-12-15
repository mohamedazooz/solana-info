---
source: https://docs.anza.xyz/cli/wallets/hardware/keystone
title: "Using Keystone Hardware Wallets with the Solana CLI"
retrieved: 2026-12-15
content_status: ok
copyright: Copyright © 2026 Anza. Local research capture of the public page.
---

# Using Keystone Hardware Wallets with the Solana CLI

This page explains how to use a Keystone device to interact with Solana via the command line.

## Prerequisites

- [Install the Solana CLI tools](https://docs.anza.xyz/cli/install)
- [Learn about BIP-32](https://trezor.io/learn/a/what-is-bip32)
- [Learn about BIP-44](https://trezor.io/learn/a/what-is-bip44)

## Using Keystone with the Solana CLI

1. Connect your Keystone device to your computer via USB
2. Unlock the device
3. Ensure the device is ready to interact

### View Wallet Address

Run the following command on your computer:

```bash
solana-keygen pubkey usb://keystone?key=0/0
```

This returns the first external (receive) Solana address on the Keystone device, corresponding to the BIP-44 path `m/44'/501'/0'/0'`.

You can derive different addresses by changing the `key=` path. For example:

```bash
solana-keygen pubkey usb://keystone?key=0/0
solana-keygen pubkey usb://keystone?key=0/1
solana-keygen pubkey usb://keystone?key=1/0
solana-keygen pubkey usb://keystone?key=1/1
```

All of these addresses can be used as receive addresses; the corresponding private keys always remain on the Keystone device and are used to sign transactions. Remember the keypair URL you use so you can sign transactions with it later.

### Wallet Operations

For checking balances, transferring funds, and other operations, see [View Your Balance](https://docs.anza.xyz/cli/wallets/hardware/ledger#view-your-balance) and [Send SOL](https://docs.anza.xyz/cli/wallets/hardware/ledger#send-sol-from-a-nano). Replace `ledger` with `keystone` in the examples and use your own keypair URL.

## Troubleshooting

### Linux USB permissions

On Linux, you may need development headers and a udev rule before the CLI can open the Keystone USB device.

Install the required system packages:

```bash
sudo apt-get install build-essential libudev-dev
```

Create a Keystone udev rule:

```bash
echo 'SUBSYSTEM=="usb", ATTR{idVendor}=="1209", ATTR{idProduct}=="3001", MODE="0660", GROUP="plugdev"' | sudo tee /etc/udev/rules.d/99-keystone.rules
```

Reload udev rules:

```bash
sudo udevadm control --reload-rules
sudo udevadm trigger
```

Disconnect and reconnect the Keystone device after reloading the rules.

### `?` is ignored in zsh

`?` is a special character in zsh. If you do not rely on this feature, you can add the following to your `~/.zshrc`:

```bash
unsetopt nomatch
```

Then run:

```bash
source ~/.zshrc
```

Or escape the `?` in the URL:

```bash
solana-keygen pubkey usb://keystone\?key=0/0
```

## Support

For more help, visit [Solana StackExchange](https://solana.stackexchange.com).

For more examples, see: [Transfer Tokens](https://docs.anza.xyz/cli/examples/transfer-tokens), [Delegate Stake](https://docs.anza.xyz/cli/examples/delegate-stake). You can use `usb://keystone` anywhere a `<KEYPAIR>` argument is accepted.
