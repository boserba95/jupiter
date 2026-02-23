use anchor_lang::prelude::*;

pub mod constant;
pub mod errors;
pub mod events;
pub mod invokes;
pub mod module;
pub mod state;
pub mod utils;

use crate::module::*;
use crate::state::context::*;
use library::structs::AddressBool;

// Mengkonfigurasi program ID untuk feature staging
#[cfg(feature = "staging")]
// Mendeklarasikan ID program untuk environment staging
declare_id!("7tjE28izRUjzmxC1QNXnNwcc4N82CNYCexf3k8mw67s3");

// Mengkonfigurasi program ID untuk feature non-staging (production)
#[cfg(not(feature = "staging"))]
// Mendeklarasikan ID program untuk environment production
declare_id!("jup3YeL8QhtSx1e253b2FDvsMNC87fDrgQZivbrndc9");

// Macro untuk mendefinisikan modul program Anchor
#[program]
// Mendefinisikan modul lending yang berisi semua instruksi program
pub mod lending {
    // Mengimpor semua item dari parent scope (use super::*)
    use super::*;

    // Bagian komentar untuk modul admin
    /***********************************|
    |           Admin Module             |
    |__________________________________*/

    // Fungsi untuk menginisialisasi admin lending dengan parameter konfigurasi
    pub fn init_lending_admin(
        // Context yang berisi akun-akun yang diperlukan untuk inisialisasi
        ctx: Context<InitLendingAdmin>,
        // Alamat pubkey program liquidity yang akan digunakan
        liquidity_program: Pubkey,
        // Alamat pubkey rebalancer yang akan mengelola rebalancing
        rebalancer: Pubkey,
        // Alamat pubkey authority yang akan mengelola lending
        authority: Pubkey,
    ) -> Result<()> {
        // Memanggil fungsi init_lending_admin dari modul admin dengan parameter
        admin::init_lending_admin(ctx, liquidity_program, rebalancer, authority)
    }

    // Fungsi untuk memperbarui authority (pemilik) protokol lending
    pub fn update_authority(
        // Context yang berisi akun-akun yang diperlukan untuk update authority
        ctx: Context<UpdateAuthority>,
        // Alamat pubkey authority baru yang akan diatur
        new_authority: Pubkey,
    ) -> Result<()> {
        // Memanggil fungsi update_authority dari modul admin dengan parameter
        admin::update_authority(ctx, new_authority)
    }

    // Fungsi untuk menginisialisasi lending untuk token tertentu
    pub fn init_lending(
        // Context yang berisi akun-akun yang diperlukan untuk inisialisasi lending
        ctx: Context<InitLending>,
        // String simbol token yang akan di-lending
        symbol: String,
        // Alamat pubkey program liquidity yang akan digunakan
        liquidity_program: Pubkey,
    ) -> Result<()> {
        // Memanggil fungsi init_lending dari modul admin dengan parameter
        admin::init_lending(ctx, symbol, liquidity_program)
    }

    // Fungsi untuk mengatur reward rate model untuk lending
    pub fn set_rewards_rate_model(
        // Context yang berisi akun-akun yang diperlukan untuk set rewards rate model
        ctx: Context<SetRewardsRateModel>,
        // Alamat pubkey mint token yang akan dikaitkan dengan rewards rate model
        mint: Pubkey,
    ) -> Result<()> {
        // Memanggil fungsi set_rewards_rate_model dari modul admin dengan parameter
        admin::set_rewards_rate_model(ctx, mint)
    }

    // Fungsi untuk memperbarui rebalancer yang mengelola rebalancing
    pub fn update_rebalancer(
        // Context yang berisi akun-akun yang diperlukan untuk update rebalancer
        ctx: Context<UpdateRebalancer>,
        // Alamat pubkey rebalancer baru yang akan diatur
        new_rebalancer: Pubkey,
    ) -> Result<()> {
        // Memanggil fungsi update_rebalancer dari modul admin dengan parameter
        admin::update_rebalancer(ctx, new_rebalancer)
    }

    // Fungsi untuk memperbarui harga exchange token dan liquidity
    pub fn update_rate(
        // Context yang berisi akun-akun yang diperlukan untuk update rate
        ctx: Context<UpdateRate>,
    ) -> Result<()> {
        // Memanggil fungsi update_rate dari modul admin tanpa parameter tambahan
        admin::update_rate(ctx)
    }

    // Fungsi untuk melakukan rebalancing pada lending
    pub fn rebalance(
        // Context yang berisi akun-akun yang diperlukan untuk rebalancing
        ctx: Context<Rebalance>,
    ) -> Result<()> {
        // Memanggil fungsi rebalance dari modul admin tanpa parameter tambahan
        admin::rebalance(ctx)
    }

    // Fungsi untuk memperbarui status authority yang diizinkan
    pub fn update_auths(
        // Context yang berisi akun-akun yang diperlukan untuk update auths
        ctx: Context<UpdateAuths>,
        // Vector yang berisi pasangan alamat dan status boolean untuk setiap authority
        auth_status: Vec<AddressBool>,
    ) -> Result<()> {
        // Memanggil fungsi update_auths dari modul admin dengan parameter
        admin::update_auths(ctx, auth_status)
    }

    // Bagian komentar untuk modul user
    /***********************************|
    |           User Module             |
    |__________________________________*/

    // Fungsi untuk melakukan deposit token ke lending dan menerima fToken shares
    pub fn deposit(
        // Context yang berisi akun-akun yang diperlukan untuk deposit
        ctx: Context<Deposit>,
        // Jumlah aset (underlying token) yang akan di-deposit
        assets: u64,
    ) -> Result<u64> {
        // Memanggil fungsi deposit dari modul user dan mengembalikan jumlah shares yang di-mint
        user::deposit(ctx, assets)
    }

    // Fungsi untuk melakukan deposit dengan validasi jumlah minimum shares yang diterima
    pub fn deposit_with_min_amount_out(
        // Context yang berisi akun-akun yang diperlukan untuk deposit
        ctx: Context<Deposit>,
        // Jumlah aset (underlying token) yang akan di-deposit
        assets: u64,
        // Jumlah minimum shares yang harus diterima (slippage protection)
        min_amount_out: u64,
    ) -> Result<()> {
        // Memanggil fungsi deposit_with_min_amount_out dari modul user dengan parameter
        user::deposit_with_min_amount_out(ctx, assets, min_amount_out)
    }

    // Fungsi untuk melakukan withdraw aset dari lending dengan membakar fToken shares
    pub fn withdraw(
        // Context yang berisi akun-akun yang diperlukan untuk withdraw
        ctx: Context<Withdraw>,
        // Jumlah aset (underlying token) yang akan di-withdraw
        amount: u64,
    ) -> Result<u64> {
        // Memanggil fungsi withdraw dari modul user dan mengembalikan jumlah shares yang di-burn
        user::withdraw(ctx, amount)
    }

    // Fungsi untuk melakukan withdraw dengan validasi jumlah maksimum shares yang di-burn
    pub fn withdraw_with_max_shares_burn(
        // Context yang berisi akun-akun yang diperlukan untuk withdraw
        ctx: Context<Withdraw>,
        // Jumlah aset (underlying token) yang akan di-withdraw
        amount: u64,
        // Jumlah maksimum shares yang boleh di-burn (slippage protection)
        max_shares_burn: u64,
    ) -> Result<u64> {
        // Memanggil fungsi withdraw_with_max_shares_burn dari modul user dengan parameter
        user::withdraw_with_max_shares_burn(ctx, amount, max_shares_burn)
    }

    // Fungsi untuk melakukan redeem fToken shares dan menerima aset
    pub fn redeem(
        // Context yang berisi akun-akun yang diperlukan untuk redeem
        ctx: Context<Withdraw>,
        // Jumlah fToken shares yang akan di-redeem
        shares: u64,
    ) -> Result<u64> {
        // Memanggil fungsi redeem dari modul user dan mengembalikan jumlah aset yang diterima
        user::redeem(ctx, shares)
    }

    // Fungsi untuk melakukan redeem dengan validasi jumlah minimum aset yang diterima
    pub fn redeem_with_min_amount_out(
        // Context yang berisi akun-akun yang diperlukan untuk redeem
        ctx: Context<Withdraw>,
        // Jumlah fToken shares yang akan di-redeem
        shares: u64,
        // Jumlah minimum aset yang harus diterima (slippage protection)
        min_amount_out: u64,
    ) -> Result<()> {
        // Memanggil fungsi redeem_with_min_amount_out dari modul user dengan parameter
        user::redeem_with_min_amount_out(ctx, shares, min_amount_out)
    }

    // Fungsi untuk melakukan mint fToken shares dengan mendeposit aset
    pub fn mint(
        // Context yang berisi akun-akun yang diperlukan untuk mint
        ctx: Context<Deposit>,
        // Jumlah fToken shares yang akan di-mint
        shares: u64,
    ) -> Result<u64> {
        // Memanggil fungsi mint dari modul user dan mengembalikan jumlah aset yang di-deposit
        user::mint(ctx, shares)
    }

    // Fungsi untuk melakukan mint dengan validasi jumlah maksimum aset yang di-deposit
    pub fn mint_with_max_assets(
        // Context yang berisi akun-akun yang diperlukan untuk mint
        ctx: Context<Deposit>,
        // Jumlah fToken shares yang akan di-mint
        shares: u64,
        // Jumlah maksimum aset yang boleh di-deposit (slippage protection)
        max_assets: u64,
    ) -> Result<u64> {
        // Memanggil fungsi mint_with_max_assets dari modul user dengan parameter
        user::mint_with_max_assets(ctx, shares, max_assets)
    }
}
