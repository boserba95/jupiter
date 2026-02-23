use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod invokes;
pub mod module;
pub mod state;
pub mod utils;

use crate::state::*;
use library::structs::AddressBool;
use liquidity::state::TransferType;

// Konfigurasi ID program untuk environment staging
#[cfg(feature = "staging")]
declare_id!("Ho32sUQ4NzuAQgkPkHuNDG3G18rgHmYtXFA8EBmqQrAu");

// Konfigurasi ID program untuk environment production
#[cfg(not(feature = "staging"))]
declare_id!("jupr81YtYssSyPt8jbnGuiWon5f6x9TcDEFxYe3Bdzi");

// Deklarasi modul program vaults
#[program]
pub mod vaults {
    use super::*;

    /***********************************|
    |           Admin Module             |
    |__________________________________*/

    // Inisialisasi admin vault dengan liquidity program dan authority
    pub fn init_vault_admin(
        ctx: Context<InitVaultAdmin>,
        liquidity: Pubkey,
        authority: Pubkey,
    ) -> Result<()> {
        module::admin::init_vault_admin(ctx, liquidity, authority)
    }

    // Inisialisasi konfigurasi vault dengan parameter-parameter awal
    pub fn init_vault_config(
        ctx: Context<InitVaultConfig>,
        vault_id: u16,
        params: InitVaultConfigParams,
    ) -> Result<()> {
        module::admin::init_vault_config(ctx, vault_id, params)
    }

    // Inisialisasi state vault untuk melacak posisi dan debt
    pub fn init_vault_state(ctx: Context<InitVaultState>, vault_id: u16) -> Result<()> {
        module::admin::init_vault_state(ctx, vault_id)
    }

    // Inisialisasi branch untuk mengelola debt dalam tick tertentu
    pub fn init_branch(ctx: Context<InitBranch>, vault_id: u16, branch_id: u32) -> Result<()> {
        module::admin::init_branch(ctx, vault_id, branch_id)
    }

    // Inisialisasi array untuk melacak tick yang memiliki debt
    pub fn init_tick_has_debt_array(
        ctx: Context<InitTickHasDebtArray>,
        vault_id: u16,
        index: u8,
    ) -> Result<()> {
        module::admin::init_tick_has_debt_array(ctx, vault_id, index)
    }

    // Inisialisasi data tick untuk menyimpan informasi debt di tick tertentu
    pub fn init_tick(ctx: Context<InitTick>, vault_id: u16, tick: i32) -> Result<()> {
        module::admin::init_tick(ctx, vault_id, tick)
    }

    // Inisialisasi struktur liquidation ID untuk tick tertentu
    pub fn init_tick_id_liquidation(
        ctx: Context<InitTickIdLiquidation>,
        vault_id: u16,
        tick: i32,
        total_ids: u32,
    ) -> Result<()> {
        module::admin::init_tick_id_liquidation(ctx, vault_id, tick, total_ids)
    }

    // Update magnifier untuk supply rate (mempengaruhi APY supply)
    pub fn update_supply_rate_magnifier(
        ctx: Context<Admin>,
        vault_id: u16,
        supply_rate_magnifier: i16,
    ) -> Result<()> {
        module::admin::update_supply_rate_magnifier(ctx, vault_id, supply_rate_magnifier)
    }

    // Update magnifier untuk borrow rate (mempengaruhi APY borrow)
    pub fn update_borrow_rate_magnifier(
        ctx: Context<Admin>,
        vault_id: u16,
        borrow_rate_magnifier: i16,
    ) -> Result<()> {
        module::admin::update_borrow_rate_magnifier(ctx, vault_id, borrow_rate_magnifier)
    }

    // Update faktor collateral (rasio collateral minimum untuk borrow)
    pub fn update_collateral_factor(
        ctx: Context<Admin>,
        vault_id: u16,
        collateral_factor: u16,
    ) -> Result<()> {
        module::admin::update_collateral_factor(ctx, vault_id, collateral_factor)
    }

    // Update threshold liquidation (batas atas untuk collateral ratio)
    pub fn update_liquidation_threshold(
        ctx: Context<Admin>,
        vault_id: u16,
        liquidation_threshold: u16,
    ) -> Result<()> {
        module::admin::update_liquidation_threshold(ctx, vault_id, liquidation_threshold)
    }

    // Update batas maksimal liquidation (batas atas untuk liquidation)
    pub fn update_liquidation_max_limit(
        ctx: Context<Admin>,
        vault_id: u16,
        liquidation_max_limit: u16,
    ) -> Result<()> {
        module::admin::update_liquidation_max_limit(ctx, vault_id, liquidation_max_limit)
    }

    // Update gap withdrawal (buffer untuk memastikan likuiditas tersedia)
    pub fn update_withdraw_gap(
        ctx: Context<Admin>,
        vault_id: u16,
        withdraw_gap: u16,
    ) -> Result<()> {
        module::admin::update_withdraw_gap(ctx, vault_id, withdraw_gap)
    }

    // Update penalty liquidation (biaya tambahan saat liquidation)
    pub fn update_liquidation_penalty(
        ctx: Context<Admin>,
        vault_id: u16,
        liquidation_penalty: u16,
    ) -> Result<()> {
        module::admin::update_liquidation_penalty(ctx, vault_id, liquidation_penalty)
    }

    // Update biaya borrow (fee yang dikenakan saat borrow)
    pub fn update_borrow_fee(ctx: Context<Admin>, vault_id: u16, borrow_fee: u16) -> Result<()> {
        module::admin::update_borrow_fee(ctx, vault_id, borrow_fee)
    }

    // Update semua core settings vault sekaligus dalam satu transaksi
    pub fn update_core_settings(
        ctx: Context<Admin>,
        vault_id: u16,
        params: UpdateCoreSettingsParams,
    ) -> Result<()> {
        module::admin::update_core_settings(ctx, vault_id, params)
    }

    // Update oracle yang digunakan untuk mendapatkan harga token
    pub fn update_oracle(ctx: Context<UpdateOracle>, vault_id: u16) -> Result<()> {
        module::admin::update_oracle(ctx, vault_id)
    }

    // Update lookup table untuk optimasi transaksi
    pub fn update_lookup_table(
        ctx: Context<UpdateLookupTable>,
        vault_id: u16,
        lookup_table: Pubkey,
    ) -> Result<()> {
        module::admin::update_lookup_table(ctx, vault_id, lookup_table)
    }

    // Update address rebalancer yang diizinkan melakukan rebalance
    pub fn update_rebalancer(
        ctx: Context<Admin>,
        vault_id: u16,
        new_rebalancer: Pubkey,
    ) -> Result<()> {
        module::admin::update_rebalancer(ctx, vault_id, new_rebalancer)
    }

    // Update daftar address yang memiliki akses admin
    pub fn update_auths(ctx: Context<UpdateAuths>, auth_status: Vec<AddressBool>) -> Result<()> {
        module::admin::update_auths(ctx, auth_status)
    }

    // Transfer authority vault ke address baru (biasanya governance)
    pub fn update_authority(
        context: Context<UpdateAuthority>,
        new_authority: Pubkey,
    ) -> Result<()> {
        module::admin::update_authority(context, new_authority)
    }

    // Update harga exchange dari liquidity program ke vault
    pub fn update_exchange_prices(ctx: Context<UpdateExchangePrices>, vault_id: u16) -> Result<()> {
        module::admin::update_exchange_prices(ctx, vault_id)
    }

    /***********************************|
    |           User Module             |
    |__________________________________*/

    // Inisialisasi position baru untuk user (membuat NFT position)
    pub fn init_position(
        ctx: Context<InitPosition>,
        vault_id: u16,
        next_position_id: u32,
    ) -> Result<()> {
        module::user::init_position(ctx, vault_id, next_position_id)
    }

    // Operasi supply/borrow/withdraw/payback pada position user
    pub fn operate<'info>(
        ctx: Context<'_, '_, 'info, 'info, Operate<'info>>,
        new_col: i128,
        new_debt: i128,
        transfer_type: Option<TransferType>,
        remaining_accounts_indices: Vec<u8>, // first index is sources, second is branches, third is ticks has debt
    ) -> Result<(u32, i128, i128)> {
        module::user::operate(
            ctx,
            new_col,
            new_debt,
            transfer_type,
            remaining_accounts_indices,
        )
    }

    // Liquidate position user yang tidak aman (collateral ratio terlalu rendah)
    pub fn liquidate<'info>(
        ctx: Context<'_, '_, 'info, 'info, Liquidate<'info>>,
        debt_amt: u64,
        col_per_unit_debt: u128,
        absorb: bool,
        transfer_type: Option<TransferType>,
        remaining_accounts_indices: Vec<u8>, // first index is sources, second is branches, third is ticks, fourth is tick has debt
    ) -> Result<(u128, u128)> {
        module::user::liquidate(
            ctx,
            debt_amt,
            col_per_unit_debt,
            absorb,
            transfer_type,
            remaining_accounts_indices,
        )
    }

    // Rebalance supply dan borrow vault antara vault dan liquidity program
    pub fn rebalance<'info>(
        ctx: Context<'_, '_, 'info, 'info, Rebalance<'info>>,
    ) -> Result<(i128, i128)> {
        module::user::rebalance(ctx)
    }

    /***********************************|
    |           View Module             |
    |__________________________________*/

    // Ambil harga exchange terkini untuk supply dan borrow dari vault dan liquidity
    pub fn get_exchange_prices(
        ctx: Context<GetExchangePrices>,
    ) -> Result<(u128, u128, u128, u128)> {
        module::view::get_exchange_prices(ctx)
    }
}
