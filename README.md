## Publicly known issues

_Anything included in this section is considered a publicly known issue and is therefore ineligible for awards._

### Known DoS Risk

If a transaction loads more than 64 accounts, per current architecture of protocol, the `Liquidation` program and its operation may be DoS'd. (See Zenith Audit Exhibit H1)

### Token Extension Incompatibility

Token extensions support can break protocol. (See Zenith Audit Exhibit M5)

### Rent Claim Issue

There is currently no way to close a position PDA to claim the rent back. (see [Certora FV](https://static-r2.jup.ag/lend/audits/centora_audit.pdf), exhibit L03)

### First / Last Vault User Issues

Issues related to the first and last user of the `Vault` are out-of-scope as we are aware of concerns around that and we intend to create a forever-locked dust position on each market.

### Phantom Debt Creation

It is possible for user to create a dust phantom debt position where the debt is not counted in the tick, but exists on position. But as tick acknowledges this debt during position interaction, so there is no effect on the working on the protocol.

# Overview

A two layer modular architecture that enhances capital efficiency, scalability, and risk management.

## Architecture

Jupiter Lend implements a **two-layer modular architecture** that separates liquidity management from user-facing operations, enabling unified liquidity across multiple protocols.

### Architecture Diagram

```
┌─────────────────────────────────────────────────────────────────┐
│                          User Layer                             │
│  ┌─────────────┐  ┌─────────────┐  ┌─────────────┐              │
│  │   Wallets   │  │    dApps    │  │ Liquidators │              │
│  └──────┬──────┘  └──────┬──────┘  └──────┬──────┘              │
└─────────┼─────────────────┼─────────────────┼───────────────────┘
          │                 │                 │
          ▼                 ▼                 ▼
┌──────────────────────────────────────────────────────────────────┐
│                      Protocol Layer                              │
│  ┌──────────────────┐         ┌──────────────────┐               │
│  │  Lending Protocol│         │  Vaults Protocol │               │
│  │                  │         │                  │               │
│  │  • Deposit       │         │  • Operate       │               │
│  │  • Withdraw      │         │  • Liquidate     │               │
│  │  • Rebalance     │         │  • Rebalance     │               │
│  └────────┬─────────┘         └────────┬─────────┘               │
│           │         ┌──────────────────┘                         │
│           │         │     CPI Calls (Cross-Program Invocations)  │
└───────────┼─────────┼────────────────────────────────────────────┘
            │         │
            ▼         ▼
┌──────────────────────────────────────────────────────────────────────────┐
│                      Liquidity Layer                                     │
│  ┌────────────────────────────────────────────────────────────────────┐  │
│  │          Unified Liquidity Pool (Single Orderbook)                 │  │
│  │                                                                    │  │
│  │  • Operate (Supply, Withdraw, Borrow, Payback)                     │  │
│  │  • Unified liquidity management, token limits and rates management.│  │
│  │  • Atomic transaction execution                                    │  │
│  └────────────────────────────────────────────────────────────────────┘  │
└──────────────────────────────────────────────────────────────────────────┘
            ▲                              ▲
            │                              │
     ┌──────┴──────┐              ┌────────┴────────┐
     │   Oracle    │              │   Flash Loan    │
     │   Program   │              │    Program      │
     └─────────────┘              └─────────────────┘
```

### Key Benefits

- **Unified Liquidity**: All protocols share the same liquidity pool, maximizing capital efficiency and reducing fragmentation
- **Discrete Risk Framework**: Each protocol (Lending, Vaults) maintains a distinct set of risk parameters (CF, LT, etc) while leveraging shared liquidity within set limits
- **Modular Design**: New protocols can be added without modifying the core liquidity layer

## Repository Structure

```
2026-02-jupiter-lend/
├── programs/                       # Solana programs
│   ├── liquidity/                  # Core liquidity layer
│   ├── lending/                    # Lending protocol
│   ├── vaults/                     # Collateralized borrow protocol
│   ├── oracle/                     # Oracle that utilizes multiple oracles
│   ├── flashloan/                  # Flash loan functionality
│   └── lending_reward_rate_model/  # Reward distribution
├── __tests__/                      # Test suite
├── temp/                           # Build artifacts
└── Anchor.toml                     # Anchor configuration
```

## Program Overview

### Liquidity

The Liquidity program serves as the foundational single-pool architecture that manages all liquidity within the system. It tracks the deposit and borrow positions of integrated programs and enforces program-specific borrowing and withdrawal controls, including rate-limited mechanisms such as debt ceilings and withdrawal limits. Access to this program is permission-based, and end users never interact with it directly. Only whitelisted programs, such as Vaults and Lending, can interact with it through CPIs. All other programs in the ecosystem are built on top of this liquidity infrastructure.

**Key Method**

- **Operate:** The core interaction method that handles all liquidity operations (supply, withdraw, borrow, payback) in a single atomic transaction.

### Lending

The Lending program provides a straightforward lending protocol that offers users direct exposure to yield generation. Users can supply assets to earn interest, making it the core yield-bearing mechanism within the protocol suite.

**Key Methods:**

- **Deposit:** Allows users to supply assets into the protocol
- **Withdraw:** Enables users to withdraw their supplied assets
- **Rebalance:** Synchronizes the protocol's accounting with its actual position on the Liquidity layer, ensuring accurate asset tracking and exchange rates. When rewards are active, rebalance syncs the orderbook to incorporate accrued rewards

### Vaults

The Vaults program implements a collateralized debt position (CDP) system. Users deposit collateral assets to borrow debt tokens against them, enabling leverage and capital efficiency. This program handles collateral management, debt issuance, and liquidation mechanisms through a tick-based architecture for efficient risk management.

**Key Methods:**

- **Operate:** Manages collateral and debt positions by interacting with the Liquidity layer, handling deposits, withdrawals, borrows, and paybacks
- **Liquidate:** Allows liquidators to repay debt on behalf of risky positions in exchange for collateral at a discount (liquidation penalty). Positions become liquidatable when they exceed the liquidation threshold (e.g., 90% LT). The liquidation mechanism operates on a tick-based system, where positions are liquidated based on their risk level. Positions with ratio above the liquidation max limit (e.g., 95% LML) is automatically absorbed by the protocol
- **Rebalance:** Reconciles vault positions with the underlying Liquidity layer to maintain accurate collateral and debt accounting. When rewards are active on the protocol, rebalance syncs the orderbook to account for accrued rewards

### Oracle

The Oracle program provides reliable price feeds for the protocol. It supports data sources from multiple providers including Pyth, Chainlink, and Solana-native pools to ensure accurate asset pricing.

### Flash Loan

The Flash Loan program provides atomic loans that must be borrowed and repaid within a same transaction. This enables arbitrage, liquidations, and other advanced DeFi operations without requiring upfront capital.

### Lending Reward Rate Model

The Lending Reward Rate Model program manages the calculation and distribution of rewards for the Lending protocol, determining reward rates based on protocol parameters and market conditions.

# Additional context

## Areas of concern (where to focus for bugs)

`Vault` Protocol: 
- After liquidation the final position of a user should be loaded correctly.
- Absorption and liquidation should work as intended. 
- Branch state should be maintained at all places required, like closed and merged. 

## Main invariants

- Only the owner of an NFT should be able to withdraw or borrow from the protocol. 
- Only whitelisted users on the Liquidity Layer (LL) should be able to interact with it.
- Amounts assigned to claim accounts on the LL should always be available for claiming at any time (reserved)
- Exchange prices should only ever increase.
- No interactions on the extreme sides should be possible, where e.g. 1 is given as the supply amount and leads to unexpected outcomes because of rounding, increasing on a property in storage but not on another data point.
- The protocol must always round in its direction i.e. supply rounds down, borrow rounds up and so on.
- Withdraw and borrow limits must be enforced properly.

## All trusted roles in the protocol

All the child protocols of the LL are permissionless. 

- Vaults
- Lending
- Flashloan 

The LL is a whitelist-based protocol.