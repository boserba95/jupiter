use anchor_lang::prelude::*;

// Macro untuk mendeklarasikan struct sebagai Anchor account dengan zero_copy serialization
#[account(zero_copy)]
// Macro untuk menghitung ukuran space yang diperlukan untuk struct ini
#[derive(InitSpace)]
// Macro untuk layout memory yang packed dan C-compatible
#[repr(C, packed)]
// Struct untuk menyimpan konfigurasi vault
pub struct VaultConfig {
    // ID unik dari vault ini
    pub vault_id: u16, // Vault ID

    // Pengali untuk supply rate; 10000 = 100%, -10000 = -100%
    pub supply_rate_magnifier: i16, // Supply rate magnifier; 10000 = 100%, -10000 = -100%
    // Pengali untuk borrow rate; 10000 = 100%, -10000 = -100%
    pub borrow_rate_magnifier: i16, // Borrow rate magnifier; 10000 = 100%, -10000 = -100%
    // Faktor collateral minimum untuk borrow; 800 = 0.8 = 80%
    pub collateral_factor: u16,     // Collateral factor. 800 = 0.8 = 80%
    // Threshold untuk liquidation; 900 = 0.9 = 90%
    pub liquidation_threshold: u16, // Liquidation Threshold. 900 = 0.9 = 90%
    // Batas maksimal liquidation; 950 = 0.95 = 95%
    pub liquidation_max_limit: u16, // Liquidation Max Limit. 950 = 0.95 = 95%
    // Gap untuk withdraw buffer; 100 = 0.1 = 10%
    pub withdraw_gap: u16,          // Withdraw gap. 100 = 0.1 = 10%
    // Penalti saat liquidation; 100 = 0.01 = 1%
    pub liquidation_penalty: u16,   // Liquidation penalty. 100 = 0.01 = 1%
    // Biaya saat borrow; 100 = 0.01 = 1%
    pub borrow_fee: u16,            // Borrow fee. 100 = 0.01 = 1%
    // Alamat pubkey dari oracle PDA dari oracle program
    pub oracle: Pubkey,             // Oracle PDA address from oracle program
    // Alamat pubkey dari rebalancer yang diizinkan melakukan rebalance
    pub rebalancer: Pubkey,         // Address of rebalancer
    // Alamat pubkey dari liquidity program untuk CPI call
    pub liquidity_program: Pubkey,  // Address of liquidity
    // Alamat pubkey dari oracle program untuk CPI call
    pub oracle_program: Pubkey,     // Address of oracle

    // Alamat pubkey dari mint token supply yang digunakan di vault
    pub supply_token: Pubkey, // Address of supply token mint
    // Alamat pubkey dari mint token borrow yang digunakan di vault
    pub borrow_token: Pubkey, // Address of borrow token mint

    // Bump seed untuk derivasi PDA vault config account
    pub bump: u8, // Account bump
}
