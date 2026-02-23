use anchor_lang::prelude::*;

use library::structs::AddressBool;

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika harga exchange token dan liquidity diperbarui
pub struct LogUpdateRates {
    // Harga exchange token yang baru (dalam format fixed-point)
    pub token_exchange_price: u64,
    // Harga exchange liquidity yang baru (dalam format fixed-point)
    pub liquidity_exchange_price: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user melakukan deposit ke fToken
pub struct LogDeposit {
    // Alamat pubkey pengirim yang melakukan deposit
    pub sender: Pubkey,
    // Alamat pubkey penerima yang akan menerima fToken shares
    pub receiver: Pubkey,
    // Jumlah aset (underlying token) yang di-deposit
    pub assets: u64,
    // Jumlah fToken shares yang di-mint sebagai hasil deposit
    pub shares_minted: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika user melakukan withdraw dari fToken
pub struct LogWithdraw {
    // Alamat pubkey pengirim yang melakukan withdraw
    pub sender: Pubkey,
    // Alamat pubkey penerima yang akan menerima underlying token
    pub receiver: Pubkey,
    // Alamat pubkey pemilik fToken shares yang di-burn
    pub owner: Pubkey,
    // Jumlah aset (underlying token) yang di-withdraw
    pub assets: u64,
    // Jumlah fToken shares yang di-burn sebagai hasil withdraw
    pub shares_burned: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika reward rate model diperbarui
pub struct LogUpdateRewards {
    // Alamat pubkey dari reward rate model yang baru
    pub rewards_rate_model: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rebalancing dilakukan pada fToken
pub struct LogRebalance {
    // Jumlah aset yang di-rebalance
    pub assets: u64,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika rebalancer (pengelola rebalancing) diperbarui
pub struct LogUpdateRebalancer {
    // Alamat pubkey dari rebalancer yang baru
    pub new_rebalancer: Pubkey,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika status authority diperbarui
pub struct LogUpdateAuths {
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap authority
    pub auth_status: Vec<AddressBool>,
}

// Macro untuk mendefinisikan struct sebagai event yang dapat di-emit dalam program
#[event]
// Struct untuk event ketika authority utama (pemilik) fToken diperbarui
pub struct LogUpdateAuthority {
    // Alamat pubkey dari authority yang baru
    pub new_authority: Pubkey,
}
