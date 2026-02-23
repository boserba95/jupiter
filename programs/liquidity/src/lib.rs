use anchor_lang::prelude::*;

pub mod constants;
pub mod errors;
pub mod events;
pub mod module;
pub mod state;
pub mod utils;

use crate::state::*;
use library::structs::AddressBool;

// Deklarasi ID program untuk environment staging
#[cfg(feature = "staging")]
declare_id!("5uDkCoM96pwGYhAUucvCzLfm5UcjVRuxz6gH81RnRBmL");

// Deklarasi ID program untuk environment production
#[cfg(not(feature = "staging"))]
declare_id!("jupeiUmn818Jg1ekPURTpr4mFo29p46vygyykFJ3wZC");

// Modul program liquidity yang berisi semua instruksi
#[program]
pub mod liquidity {
    use super::*;

    /***********************************|
    |         User Module               |
    |__________________________________*/

    // Instruksi pre-operate untuk menyiapkan state sebelum operasi supply/borrow
    pub fn pre_operate(ctx: Context<PreOperate>, mint: Pubkey) -> Result<()> {
        module::user::pre_operate(ctx, mint)
    }

    // Instruksi operate untuk melakukan supply, withdraw, borrow, atau payback
    pub fn operate(
        ctx: Context<Operate>,
        supply_amount: i128,      // Jumlah supply (positif) atau withdraw (negatif)
        borrow_amount: i128,      // Jumlah borrow (positif) atau payback (negatif)
        withdraw_to: Pubkey,      // Alamat tujuan untuk withdraw
        borrow_to: Pubkey,        // Alamat tujuan untuk borrow
        transfer_type: TransferType, // Tipe transfer (direct atau claim)
    ) -> Result<(u64, u64)> {
        module::user::operate(
            ctx,
            supply_amount,
            borrow_amount,
            withdraw_to,
            borrow_to,
            transfer_type,
        )
    }

    // Instruksi untuk menginisialisasi claim account bagi user
    pub fn init_claim_account(
        ctx: Context<InitClaimAccount>,
        mint: Pubkey,  // Token mint yang akan di-claim
        user: Pubkey,  // Alamat user yang akan menerima claim
    ) -> Result<()> {
        module::user::init_claim_account(ctx, mint, user)
    }

    // Instruksi untuk menutup claim account (hanya jika balance sudah 0)
    pub fn close_claim_account(_ctx: Context<CloseClaimAccount>, _mint: Pubkey) -> Result<()> {
        Ok(())
    }

    // Instruksi untuk claim token dari liquidity pool
    pub fn claim(ctx: Context<Claim>, recipient: Pubkey) -> Result<()> {
        module::user::claim(ctx, recipient)
    }

    /***********************************|
    |         Admin Module              |
    |__________________________________*/

    // Instruksi untuk menginisialisasi liquidity pool dengan authority dan revenue collector
    pub fn init_liquidity(
        context: Context<InitLiquidity>,
        authority: Pubkey,           // Alamat authority yang mengelola pool
        revenue_collector: Pubkey,   // Alamat penerima revenue
    ) -> Result<()> {
        module::admin::init_liquidity(context, authority, revenue_collector)
    }

    // Instruksi untuk menginisialisasi token reserve untuk token baru
    pub fn init_token_reserve(context: Context<InitTokenReserve>) -> Result<()> {
        module::admin::init_token_reserve(context)
    }

    // Instruksi untuk menginisialisasi protocol baru dengan supply dan borrow mint
    pub fn init_new_protocol(
        context: Context<InitNewProtocol>,
        supply_mint: Pubkey,  // Mint token untuk supply
        borrow_mint: Pubkey,  // Mint token untuk borrow
        protocol: Pubkey,     // Alamat protocol yang baru
    ) -> Result<()> {
        module::admin::init_new_protocol(context, supply_mint, borrow_mint, protocol)
    }

    // Instruksi untuk mengubah authority liquidity pool
    pub fn update_authority(
        context: Context<UpdateAuthority>,
        new_authority: Pubkey, // Authority baru yang akan diatur
    ) -> Result<()> {
        module::admin::update_authority(context, new_authority)
    }

    // Instruksi untuk menambah atau menghapus auth addresses
    pub fn update_auths(
        context: Context<UpdateAuths>,
        auth_status: Vec<AddressBool>, // Daftar alamat dan status auth (true=tambah, false=hapus)
    ) -> Result<()> {
        module::admin::update_auths(context, auth_status)
    }

    // Instruksi untuk menambah atau menghapus guardian addresses
    pub fn update_guardians(
        context: Context<UpdateAuths>,
        guardian_status: Vec<AddressBool>, // Daftar alamat dan status guardian (true=tambah, false=hapus)
    ) -> Result<()> {
        module::admin::update_guardians(context, guardian_status)
    }

    // Instruksi untuk mengubah alamat revenue collector
    pub fn update_revenue_collector(
        context: Context<UpdateRevenueCollector>,
        revenue_collector: Pubkey, // Alamat revenue collector baru
    ) -> Result<()> {
        module::admin::update_revenue_collector(context, revenue_collector)
    }

    // Instruksi untuk mengumpulkan revenue dari token reserve
    pub fn collect_revenue(context: Context<CollectRevenue>) -> Result<()> {
        module::admin::collect_revenue(context)
    }

    // Instruksi untuk mengubah status pool (pause/resume)
    pub fn change_status(context: Context<ChangeStatus>, status: bool) -> Result<()> {
        module::admin::change_status(context, status)
    }

    // Instruksi untuk mengupdate rate data versi 1 (single kink)
    pub fn update_rate_data_v1(
        context: Context<UpdateRateData>,
        rate_data: RateDataV1Params, // Parameter rate data v1
    ) -> Result<()> {
        module::admin::update_rate_data_v1(context, rate_data)
    }

    // Instruksi untuk mengupdate rate data versi 2 (dual kink)
    pub fn update_rate_data_v2(
        context: Context<UpdateRateData>,
        rate_data: RateDataV2Params, // Parameter rate data v2
    ) -> Result<()> {
        module::admin::update_rate_data_v2(context, rate_data)
    }

    // Instruksi untuk mengupdate konfigurasi token (fee dan max utilization)
    pub fn update_token_config(
        context: Context<UpdateTokenConfig>,
        token_config: TokenConfig, // Konfigurasi token baru
    ) -> Result<()> {
        module::admin::update_token_config(context, token_config)
    }

    // Instruksi untuk mengupdate user class (0=new protocol, 1=established protocol)
    pub fn update_user_class(
        context: Context<UpdateUserClass>,
        user_class: Vec<AddressU8>, // Daftar alamat dan class baru
    ) -> Result<()> {
        module::admin::update_user_class(context, user_class)
    }

    // Instruksi untuk mengupdate withdrawal limit user
    pub fn update_user_withdrawal_limit(
        context: Context<UpdateUserWithdrawalLimit>,
        new_limit: u128,  // Limit withdrawal baru (dalam raw amount)
        protocol: Pubkey, // Alamat protocol
        mint: Pubkey,     // Mint token
    ) -> Result<()> {
        module::admin::update_user_withdrawal_limit(context, new_limit, protocol, mint)
    }

    // Instruksi untuk mengupdate konfigurasi supply user (interest mode, expand %, dll)
    pub fn update_user_supply_config(
        context: Context<UpdateUserSupplyConfig>,
        user_supply_config: UserSupplyConfig, // Konfigurasi supply baru
    ) -> Result<()> {
        module::admin::update_user_supply_config(context, user_supply_config)
    }

    // Instruksi untuk mengupdate konfigurasi borrow user (interest mode, debt ceiling, dll)
    pub fn update_user_borrow_config(
        context: Context<UpdateUserBorrowConfig>,
        user_borrow_config: UserBorrowConfig, // Konfigurasi borrow baru
    ) -> Result<()> {
        module::admin::update_user_borrow_config(context, user_borrow_config)
    }

    // Instruksi untuk mem-pause operasi user tertentu (hanya untuk class 0)
    pub fn pause_user(
        context: Context<PauseUser>,
        protocol: Pubkey,           // Alamat protocol yang akan di-pause
        supply_mint: Pubkey,        // Mint untuk supply yang akan di-pause
        borrow_mint: Pubkey,        // Mint untuk borrow yang akan di-pause
        supply_status: Option<u8>,  // Status pause supply (1=pause)
        borrow_status: Option<u8>,  // Status pause borrow (1=pause)
    ) -> Result<()> {
        module::admin::pause_user(
            context,
            protocol,
            supply_mint,
            borrow_mint,
            supply_status,
            borrow_status,
        )
    }

    // Instruksi untuk mem-unpause operasi user tertentu
    pub fn unpause_user(
        context: Context<PauseUser>,
        protocol: Pubkey,           // Alamat protocol yang akan di-unpause
        supply_mint: Pubkey,        // Mint untuk supply yang akan di-unpause
        borrow_mint: Pubkey,        // Mint untuk borrow yang akan di-unpause
        supply_status: Option<u8>,  // Status unpause supply (0=unpause)
        borrow_status: Option<u8>,  // Status unpause borrow (0=unpause)
    ) -> Result<()> {
        module::admin::unpause_user(
            context,
            protocol,
            supply_mint,
            borrow_mint,
            supply_status,
            borrow_status,
        )
    }

    // Instruksi untuk mengupdate exchange price token berdasarkan rate model
    pub fn update_exchange_price(
        context: Context<UpdateExchangePrice>,
        _mint: Pubkey, // Mint token (tidak digunakan dalam instruksi ini)
    ) -> Result<(u128, u128)> {
        // Load token reserve dan rate model
        let mut token_reserve = context.accounts.token_reserve.load_mut()?;
        let rate_model = context.accounts.rate_model.load()?;
        // Update dan return exchange prices baru
        Ok(token_reserve.update_exchange_prices_and_rates(&rate_model)?)
    }
}
