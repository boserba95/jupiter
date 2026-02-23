use anchor_lang::prelude::*;
use anchor_spl::token_interface::Mint;
use std::collections::HashMap;

use crate::{constants::*, errors::ErrorCodes, events::*, state::*};
use library::{
    math::{casting::*, safe_math::*},
    structs::{AddressBool, TokenTransferParams},
    token::*,
};

// Fungsi untuk memeriksa apakah jumlah desimal token berada dalam rentang yang diizinkan
fn check_token_decimals_range(token_: &InterfaceAccount<'_, Mint>) -> Result<()> {
    // Mengambil jumlah desimal dari token mint
    let decimals_: u8 = decimals(&token_)?;

    // Memeriksa apakah desimal lebih kecil dari MIN_TOKEN_DECIMALS atau lebih besar dari MAX_TOKEN_DECIMALS
    if decimals_ < MIN_TOKEN_DECIMALS || decimals_ > MAX_TOKEN_DECIMALS {
        // Mengembalikan error jika desimal di luar rentang yang diizinkan
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Mengembalikan Ok jika desimal dalam rentang yang diizinkan
    Ok(())
}

// Fungsi untuk menginisialisasi liquidity pool dengan authority dan revenue collector
pub fn init_liquidity(
    context: Context<InitLiquidity>,
    // Alamat pubkey authority yang mengelola pool
    authority: Pubkey,
    // Alamat pubkey penerima revenue
    revenue_collector: Pubkey,
) -> Result<()> {
    // Memeriksa apakah authority atau revenue_collector adalah pubkey default (tidak valid)
    if authority == Pubkey::default() || revenue_collector == Pubkey::default() {
        // Mengembalikan error jika parameter tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Menginisialisasi liquidity account dengan authority, revenue_collector, dan bump
    context
        .accounts
        .liquidity
        .init(authority, revenue_collector, context.bumps.liquidity)?;

    // Menginisialisasi auth_list dengan authority sebagai auth pertama
    context.accounts.auth_list.init(authority)?;

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
}

// Fungsi untuk menginisialisasi token reserve untuk token baru
pub fn init_token_reserve(context: Context<InitTokenReserve>) -> Result<()> {
    // Memeriksa apakah jumlah desimal token berada dalam rentang yang diizinkan
    check_token_decimals_range(&context.accounts.mint)?;
    // Memeriksa apakah token memiliki extension yang tidak didukung
    check_for_token_extensions(&context.accounts.mint, &context.accounts.vault)?;

    // Memeriksa apakah total supply token tidak melebihi batas maksimal (kecuali untuk WSOL)
    if context.accounts.mint.key() != WSOL
        && total_supply(&context.accounts.mint)?.cast::<u128>()? > MAX_TOKEN_AMOUNT_CAP / 2
    {
        // in case any token ever needs to get listed with an unexpected big total supply, must double check deeper first
        // and possibly raise MAX_TOKEN_AMOUNT_CAP.
        // Mengembalikan error jika total supply terlalu besar
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memuat dan menginisialisasi token_reserve account
    let mut token_reserve = context.accounts.token_reserve.load_init()?;
    // Mengatur mint dan vault dalam token_reserve
    token_reserve.init(context.accounts.mint.key(), context.accounts.vault.key())?;

    // Memuat dan menginisialisasi rate_model account
    let mut rate_model = context.accounts.rate_model.load_init()?;
    // Mengatur mint dalam rate_model
    rate_model.init(context.accounts.mint.key())?;

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
}

// Fungsi untuk menginisialisasi protocol baru dengan supply dan borrow position
pub fn init_new_protocol(
    context: Context<InitNewProtocol>,
    // Mint token untuk supply position
    supply_mint: Pubkey,
    // Mint token untuk borrow position
    borrow_mint: Pubkey,
    // Alamat protocol yang baru
    protocol: Pubkey,
) -> Result<()> {
    // Memuat dan menginisialisasi user_supply_position account
    let mut user_supply_position = context.accounts.user_supply_position.load_init()?;
    // Mengatur protocol dan supply_mint dalam user_supply_position
    user_supply_position.init(protocol, supply_mint)?;

    // Memuat dan menginisialisasi user_borrow_position account
    let mut user_borrow_position = context.accounts.user_borrow_position.load_init()?;
    // Mengatur protocol dan borrow_mint dalam user_borrow_position
    user_borrow_position.init(protocol, borrow_mint)?;

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
}

/// @notice adds/removes auths. Auths generally could be contracts which can have restricted actions defined on contract.
///         auths can be helpful in reducing governance overhead where it's not needed.
/// @param auth_status array of structs setting allowed status for an address.
///                    status true => add auth, false => remove auth
// Fungsi untuk menambah atau menghapus auth addresses
pub fn update_auths(context: Context<UpdateAuths>, auth_status: Vec<AddressBool>) -> Result<()> {
    // Membuat HashMap dari daftar auth yang ada dengan status true
    let mut auth_map: HashMap<Pubkey, bool> = context
        .accounts
        .auth_list
        .auth_users
        .iter()
        // Memetakan setiap address menjadi tuple (address, true)
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil menjadi HashMap
        .collect();

    // Membuat pubkey default untuk perbandingan
    let default_pubkey: Pubkey = Pubkey::default();

    // Melakukan iterasi untuk setiap auth_status yang diberikan
    for auth in auth_status.iter() {
        // Memeriksa apakah address adalah default pubkey atau authority dengan status false
        if auth.addr == default_pubkey
            || (auth.addr == context.accounts.liquidity.authority && !auth.value)
        {
            // Mengembalikan error jika kondisi tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memasukkan atau memperbarui status auth dalam auth_map
        auth_map.insert(auth.addr, auth.value);
    }

    // Memperbarui auth_users dengan hanya auth yang memiliki status true
    context.accounts.auth_list.auth_users = auth_map
        // Mengkonversi HashMap menjadi iterator
        .into_iter()
        // Memfilter hanya entry dengan value true
        .filter(|(_, value)| *value)
        // Memetakan setiap entry menjadi address saja
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil menjadi Vec<Pubkey>
        .collect();

    // Memeriksa apakah jumlah auth tidak melebihi batas maksimal
    if context.accounts.auth_list.auth_users.len() > MAX_AUTH_COUNT {
        // Mengembalikan error jika jumlah auth terlalu banyak
        return Err(ErrorCodes::MaxAuthCountReached.into());
    }

    // Emit event LogUpdateAuths dengan auth_status yang diperbarui
    emit!(LogUpdateAuths {
        auth_status: auth_status.clone()
    });

    // Mengembalikan Ok jika update berhasil
    Ok(())
}

// Fungsi untuk mengubah authority (pemilik) liquidity pool
pub fn update_authority(context: Context<UpdateAuthority>, new_authority: Pubkey) -> Result<()> {
    // Memeriksa apakah signer adalah authority yang sah
    if context.accounts.authority.key() != context.accounts.liquidity.authority {
        // second check on top of context.rs to be extra sure
        // Mengembalikan error jika authority tidak valid
        return Err(ErrorCodes::OnlyLiquidityAuthority.into());
    }

    // Memeriksa apakah new_authority adalah GOVERNANCE_MS yang diizinkan
    if new_authority != GOVERNANCE_MS {
        // Mengembalikan error jika new_authority bukan GOVERNANCE_MS
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Menyimpan authority lama untuk dihapus dari auths
    let old_authority = context.accounts.liquidity.authority.clone();

    // Mengatur authority dengan new_authority
    context.accounts.liquidity.authority = new_authority;

    // Membuat HashMap dari daftar auth yang ada dengan status true
    let mut auth_map: HashMap<Pubkey, bool> = context
        .accounts
        .auth_list
        .auth_users
        .iter()
        // Memetakan setiap address menjadi tuple (address, true)
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil menjadi HashMap
        .collect();

    // Menghapus old_authority dari auth_map
    auth_map.remove(&old_authority);
    // Menambahkan new_authority ke auth_map dengan status true
    auth_map.insert(new_authority, true);

    // Memperbarui auth_users dengan hanya auth yang memiliki status true
    context.accounts.auth_list.auth_users = auth_map
        // Mengkonversi HashMap menjadi iterator
        .into_iter()
        // Memfilter hanya entry dengan value true
        .filter(|(_, value)| *value)
        // Memetakan setiap entry menjadi address saja
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil menjadi Vec<Pubkey>
        .collect();

    // Membuat HashMap dari daftar guardians yang ada dengan status true
    let mut guadians_map: HashMap<Pubkey, bool> = context
        .accounts
        .auth_list
        .guardians
        .iter()
        // Memetakan setiap address menjadi tuple (address, true)
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil menjadi HashMap
        .collect();

    // Menghapus old_authority dari guardians_map
    guadians_map.remove(&old_authority);
    // Menambahkan new_authority ke guardians_map dengan status true
    guadians_map.insert(new_authority, true);

    // Memperbarui guardians dengan hanya guardians yang memiliki status true
    context.accounts.auth_list.guardians = guadians_map
        // Mengkonversi HashMap menjadi iterator
        .into_iter()
        // Memfilter hanya entry dengan value true
        .filter(|(_, value)| *value)
        // Memetakan setiap entry menjadi address saja
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil menjadi Vec<Pubkey>
        .collect();

    // Emit event LogUpdateAuthority dengan new_authority
    emit!(LogUpdateAuthority {
        new_authority: new_authority,
    });

    // Mengembalikan Ok jika update authority berhasil
    Ok(())
}

/// @notice adds/removes guardians. Only callable by Governance.
/// @param guardian_status array of structs setting allowed status for an address.
///                         status true => add guardian, false => remove guardian
// Fungsi untuk menambah atau menghapus guardian addresses
pub fn update_guardians(
    context: Context<UpdateAuths>,
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap guardian
    guardian_status: Vec<AddressBool>,
) -> Result<()> {
    // Membuat HashMap dari daftar guardians yang ada dengan status true
    let mut guardian_map: HashMap<Pubkey, bool> = context
        .accounts
        .auth_list
        .guardians
        .iter()
        // Memetakan setiap address menjadi tuple (address, true)
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil menjadi HashMap
        .collect();

    // Membuat pubkey default untuk perbandingan
    let default_pubkey: Pubkey = Pubkey::default();

    // Melakukan iterasi untuk setiap guardian_status yang diberikan
    for guardian in guardian_status.iter() {
        // Memeriksa apakah address adalah default pubkey atau authority dengan status false
        if guardian.addr == default_pubkey
            || (guardian.addr == context.accounts.liquidity.authority && !guardian.value)
        {
            // Mengembalikan error jika kondisi tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memasukkan atau memperbarui status guardian dalam guardian_map
        guardian_map.insert(guardian.addr, guardian.value);
    }

    // Memperbarui guardians dengan hanya guardians yang memiliki status true
    context.accounts.auth_list.guardians = guardian_map
        // Mengkonversi HashMap menjadi iterator
        .into_iter()
        // Memfilter hanya entry dengan value true
        .filter(|(_, value)| *value)
        // Memetakan setiap entry menjadi address saja
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil menjadi Vec<Pubkey>
        .collect();

    // Memeriksa apakah jumlah guardians tidak melebihi batas maksimal
    if context.accounts.auth_list.guardians.len() > MAX_AUTH_COUNT {
        // Mengembalikan error jika jumlah guardians terlalu banyak
        return Err(ErrorCodes::MaxAuthCountReached.into());
    }

    // Emit event LogUpdateGuardians dengan guardian_status yang diperbarui
    emit!(LogUpdateGuardians {
        guardian_status: guardian_status.clone()
    });

    // Mengembalikan Ok jika update guardians berhasil
    Ok(())
}

/// @notice changes the revenue collector address (contract that is sent revenue). Only callable by Governance.
/// @param revenue_collector new revenue collector address
// Fungsi untuk mengubah alamat revenue collector
pub fn update_revenue_collector(
    context: Context<UpdateRevenueCollector>,
    // Alamat pubkey revenue collector baru
    revenue_collector: Pubkey,
) -> Result<()> {
    // Memeriksa apakah revenue_collector adalah pubkey default (tidak valid)
    if revenue_collector == Pubkey::default() {
        // Mengembalikan error jika revenue_collector tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Mengatur revenue_collector dengan nilai yang baru
    context.accounts.liquidity.revenue_collector = revenue_collector;

    // Emit event LogUpdateRevenueCollector dengan revenue_collector yang baru
    emit!(LogUpdateRevenueCollector {
        revenue_collector: revenue_collector
    });

    // Mengembalikan Ok jika update berhasil
    Ok(())
}

/// @notice         collects revenue for tokens to configured revenueCollector address.
// Fungsi untuk mengumpulkan revenue dari token reserve
pub fn collect_revenue(context: Context<CollectRevenue>) -> Result<()> {
    // Mengambil balance token dari vault
    let liquidity_token_balance: u128 =
        balance_of(&context.accounts.vault.to_account_info())?.cast()?;

    // Memuat token_reserve untuk menghitung revenue
    let token_reserve = context.accounts.token_reserve.load()?;
    // Menghitung jumlah revenue berdasarkan balance dan konfigurasi token_reserve
    let revenue_amount: u128 = token_reserve.calc_revenue(liquidity_token_balance)?;

    // Membuat signer seeds untuk PDA signing dengan LIQUIDITY_SEED dan bump
    let liquidity_seeds: &[&[u8]] = &[LIQUIDITY_SEED, &[context.accounts.liquidity.bump]];

    // Memeriksa apakah revenue_amount lebih besar dari 0
    if revenue_amount > 0 {
        // Mentransfer revenue dari vault ke revenue_collector_account
        transfer_spl_tokens(TokenTransferParams {
            // Mengatur akun sumber dari vault
            source: context.accounts.vault.to_account_info(),
            // Mengatur akun tujuan ke revenue_collector_account
            destination: context.accounts.revenue_collector_account.to_account_info(),
            // Mengatur authority adalah liquidity PDA
            authority: context.accounts.liquidity.to_account_info(),
            // Mengatur jumlah revenue yang akan ditransfer
            amount: revenue_amount.cast()?,
            // Mengatur token_program untuk transfer
            token_program: context.accounts.token_program.to_account_info(),
            // Meneruskan signer_seeds untuk PDA signing
            signer_seeds: Some(&[&liquidity_seeds]),
            // Mengatur mint untuk verifikasi transfer
            mint: context.accounts.mint.clone(),
        })?;

        // Emit event LogCollectRevenue untuk mencatat transaksi collect revenue
        emit!(LogCollectRevenue {
            token: token_reserve.mint,
            revenue_amount: revenue_amount
        });
    }

    // Mengembalikan Ok jika collect revenue berhasil
    Ok(())
}

/// @notice changes current status, e.g. for pausing or unpausing all user operations. Only callable by Auths.
/// @param new_status new status
///        status = true -> pause, status = false -> resume.
// Fungsi untuk mengubah status protocol (pause/resume)
pub fn change_status(context: Context<ChangeStatus>, status: bool) -> Result<()> {
    // Memeriksa apakah status sudah sama dengan status yang baru
    if context.accounts.liquidity.status == status {
        // Mengembalikan error jika status sudah diatur sebelumnya
        return Err(ErrorCodes::StatusAlreadySet.into());
    }

    // Mengatur status dengan nilai yang baru
    context.accounts.liquidity.status = status;
    // Emit event LogChangeStatus dan mengembalikan Ok
    Ok(emit!(LogChangeStatus { new_status: status }))
}

/// @notice                  update tokens rate data version 1. Only callable by Auths.
/// @param rate_data          RateDataV1Params with rate data for specific token
// Fungsi untuk mengupdate rate data versi 1 (single kink)
pub fn update_rate_data_v1(
    context: Context<UpdateRateData>,
    // Parameter rate data V1 yang baru
    rate_data: RateDataV1Params,
) -> Result<()> {
    // Memuat token_reserve untuk diperbarui
    let mut token_reserve = context.accounts.token_reserve.load_mut()?;
    // Memperbarui harga exchange berdasarkan waktu yang telah berlalu
    token_reserve.update_exchange_price()?;

    // Menyimpan clone dari rate_data untuk emit event
    let rate_data_clone: RateDataV1Params = rate_data.clone();

    // Memuat rate_model untuk diperbarui
    let mut rate_model = context.accounts.rate_model.load_mut()?;
    // Mengatur rate data V1 dalam rate_model
    rate_model.set_rate_v1(rate_data)?;

    // Memperbarui harga exchange dan borrow rate berdasarkan rate_model yang baru
    token_reserve.update_exchange_prices_and_rates(&rate_model)?;

    // Emit event LogUpdateRateDataV1 dan mengembalikan Ok
    Ok(emit!(LogUpdateRateDataV1 {
        token: context.accounts.mint.key(),
        rate_data: rate_data_clone,
    }))
}

/// @notice                  update tokens rate data version 2. Only callable by Auths.
/// @param rate_data          RateDataV2Params with rate data for specific token
// Fungsi untuk mengupdate rate data versi 2 (dual kink)
pub fn update_rate_data_v2(
    context: Context<UpdateRateData>,
    // Parameter rate data V2 yang baru
    rate_data: RateDataV2Params,
) -> Result<()> {
    // Memuat token_reserve untuk diperbarui
    let mut token_reserve = context.accounts.token_reserve.load_mut()?;
    // Memperbarui harga exchange berdasarkan waktu yang telah berlalu
    token_reserve.update_exchange_price()?;

    // Menyimpan clone dari rate_data untuk emit event
    let rate_data_clone: RateDataV2Params = rate_data.clone();

    // Memuat rate_model untuk diperbarui
    let mut rate_model = context.accounts.rate_model.load_mut()?;
    // Mengatur rate data V2 dalam rate_model
    rate_model.set_rate_v2(rate_data)?;

    // Memperbarui harga exchange dan borrow rate berdasarkan rate_model yang baru
    token_reserve.update_exchange_prices_and_rates(&rate_model)?;

    // Emit event LogUpdateRateDataV2 dan mengembalikan Ok
    Ok(emit!(LogUpdateRateDataV2 {
        token: context.accounts.mint.key(),
        rate_data: rate_data_clone,
    }))
}

/// @notice updates token configs: fee charge on borrowers interest & storage update utilization threshold.
///         Only callable by Auths.
/// @param token_config contains token address, fee & utilization threshold
// Fungsi untuk mengupdate konfigurasi token (fee dan max utilization)
pub fn update_token_config(
    context: Context<UpdateTokenConfig>,
    // Konfigurasi token yang baru
    token_config: TokenConfig,
) -> Result<()> {
    // Memeriksa apakah token dalam token_config sesuai dengan mint account
    if token_config.token != context.accounts.mint.key() {
        // Mengembalikan error jika token tidak sesuai
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memuat rate_model untuk verifikasi
    let rate_model = context.accounts.rate_model.load()?;

    // rate config should be set before token config
    // Memeriksa apakah rate_model sudah dikonfigurasi sebelumnya
    if rate_model.version == 0 {
        // Mengembalikan error jika rate config belum diatur
        return Err(ErrorCodes::InvalidConfigOrder.into());
    }

    // Memeriksa apakah fee tidak melebihi 100%
    if token_config.fee > FOUR_DECIMALS {
        // fee can not be > 100%
        // Mengembalikan error jika fee terlalu besar
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah max_utilization valid (tidak 0 dan tidak melebihi 100%)
    if token_config.max_utilization > FOUR_DECIMALS || token_config.max_utilization == 0 {
        // borrows above 100% should never be possible
        // Mengembalikan error jika max_utilization tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memuat token_reserve untuk diperbarui
    let mut token_reserve = context.accounts.token_reserve.load_mut()?;
    // Memperbarui harga exchange berdasarkan waktu yang telah berlalu
    token_reserve.update_exchange_price()?;

    // Mengatur fee_on_interest dengan nilai dari token_config
    token_reserve.fee_on_interest = token_config.fee.cast()?;
    // Mengatur max_utilization dengan nilai dari token_config
    token_reserve.max_utilization = token_config.max_utilization.cast()?;

    // Memperbarui harga exchange dan borrow rate berdasarkan rate_model
    token_reserve.update_exchange_prices_and_rates(&rate_model)?;

    // Emit event LogUpdateTokenConfigs dan mengembalikan Ok
    Ok(emit!(LogUpdateTokenConfigs {
        token_config: token_config.clone()
    }))
}

/// @notice updates user classes: 0 is for new protocols, 1 is for established protocols.
///         Only callable by Auths.
/// @param user_class array of structs of AddressU8 for each user address
// Fungsi untuk mengupdate user class (0=new protocol, 1=established protocol)
pub fn update_user_class(
    context: Context<UpdateUserClass>,
    // Vector yang berisi pasangan alamat dan user class baru
    user_class: Vec<AddressU8>,
) -> Result<()> {
    // Membuat HashMap dari daftar user_classes yang ada
    let mut user_class_map: HashMap<Pubkey, u8> = context
        .accounts
        .auth_list
        .user_classes
        .iter()
        // Memetakan setiap user_class menjadi tuple (address, class)
        .map(|user_class: &UserClass| (user_class.addr, user_class.class))
        // Mengumpulkan hasil menjadi HashMap
        .collect();

    // Membuat pubkey default untuk perbandingan
    let default_pubkey: Pubkey = Pubkey::default();

    // Melakukan iterasi untuk setiap user_class yang diberikan
    for user_class in user_class.iter() {
        // Memeriksa apakah class lebih besar dari 1 (hanya 0 dan 1 yang valid)
        if user_class.value > 1 {
            // Mengembalikan error jika class tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memeriksa apakah address adalah default pubkey
        if user_class.addr == default_pubkey {
            // Mengembalikan error jika address tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memasukkan atau memperbarui class dalam user_class_map
        user_class_map.insert(user_class.addr, user_class.value);
    }

    // Memperbarui user_classes dengan hasil dari user_class_map
    context.accounts.auth_list.user_classes = user_class_map
        // Mengkonversi HashMap menjadi iterator
        .into_iter()
        // Memetakan setiap entry menjadi UserClass struct
        .map(|(addr, class)| UserClass { addr, class })
        // Mengumpulkan hasil menjadi Vec<UserClass>
        .collect();

    // Memeriksa apakah jumlah user_classes tidak melebihi batas maksimal
    if context.accounts.auth_list.user_classes.len() > MAX_USER_CLASSES {
        // Mengembalikan error jika jumlah user_classes terlalu banyak
        return Err(ErrorCodes::MaxUserClassesReached.into());
    }

    // Emit event LogUpdateUserClass dan mengembalikan Ok
    Ok(emit!(LogUpdateUserClass {
        user_class: user_class.clone()
    }))
}

/// @notice sets a new withdrawal limit as the current limit for a certain user
/// @param new_limit new limit until which user supply can decrease to.
///                  Important: input in raw. Must account for exchange price in input param calculation.
///                  Note any limit that is < max expansion or > current user supply will set max expansion limit or
///                  current user supply as limit respectively.
///                  - set 0 to make maximum possible withdrawable: instant full expansion, and if that goes
///                  below base limit then fully down to 0.
///                  - set u128::MAX to make current withdrawable 0 (sets current user supply as limit).
// Fungsi untuk mengupdate withdrawal limit user
pub fn update_user_withdrawal_limit(
    context: Context<UpdateUserWithdrawalLimit>,
    // Withdrawal limit baru (dalam raw amount)
    new_limit: u128,
    // Alamat protocol (tidak digunakan dalam instruksi ini)
    _protocol: Pubkey,
    // Mint token (tidak digunakan dalam instruksi ini)
    _mint: Pubkey,
) -> Result<()> {
    // @dev no need to check if protocol is contract, because we are using protocol as a signer for operate instruction
    // and using PDA to sign the instruction

    // Memuat user_supply_position untuk diperbarui
    let mut user_supply_position = context.accounts.user_supply_position.load_mut()?;

    // Mengambil jumlah supply user saat ini
    let user_supply_amount: u128 = user_supply_position.get_amount()?;
    // Mengambil expand percentage dari user_supply_position
    let user_supply_expand_pct: u128 = user_supply_position.expand_pct.cast()?;
    // Menghitung max withdrawal limit berdasarkan expand percentage
    let max_withdrawal_limit: u128 = user_supply_amount.safe_sub(
        user_supply_amount
            // Mengalikan dengan expand_pct
            .safe_mul(user_supply_expand_pct)?
            // Membagi dengan FOUR_DECIMALS untuk mendapatkan nilai sebenarnya
            .safe_div(FOUR_DECIMALS)?,
    )?;

    // Menginisialisasi limit dengan new_limit
    let mut limit: u128 = new_limit;

    // Memeriksa apakah limit adalah 0 atau lebih kecil dari max_withdrawal_limit
    if limit == 0 || limit < max_withdrawal_limit {
        // instant full expansion, and if that goes below base limit then fully down to 0.
        // if we were to set a limit that goes below max expansion limit, then after 1 deposit or 1 withdrawal it would
        // become based on the max expansion limit again (unless it goes below base limit), which can be confusing.
        // Also updating base limit here to avoid the change after 1 interaction might have undesired effects.
        // So limiting update to max. full expansion. If more is desired, this must be called again after some withdraws.
        // Mengatur limit ke max_withdrawal_limit
        limit = max_withdrawal_limit;
    } else if new_limit == u128::MAX || new_limit > user_supply_amount {
        // current withdrawable 0 (sets current user supply as limit).
        // Mengatur limit ke user_supply_amount
        limit = user_supply_amount;
    }

    // Mengambil base withdrawal limit dari user_supply_position
    let base_limit: u128 = user_supply_position.get_base_withdrawal_limit()?;

    // Memeriksa apakah user_supply_amount lebih kecil dari base_limit
    if user_supply_amount < base_limit {
        // Mengatur limit ke 0
        limit = 0;
        // Note if new limit goes below base limit, it follows default behavior: first there must be a withdrawal
        // that brings user supply below base limit, then the limit will be set to 0.
        // otherwise we would have the same problem as described above after 1 interaction.
    }

    // Mengatur withdrawal limit dengan nilai limit yang sudah dihitung
    user_supply_position.set_withdrawal_limit(limit)?;
    // Mengatur last_update dengan timestamp Unix saat ini
    user_supply_position.last_update = Clock::get()?.unix_timestamp.cast()?;

    // Emit event LogUpdateUserWithdrawalLimit dan mengembalikan Ok
    Ok(emit!(LogUpdateUserWithdrawalLimit {
        user: user_supply_position.protocol,
        token: user_supply_position.mint,
        new_limit: limit.clone()
    }))
}

/// @notice sets user supply configs per token basis. Eg: with interest or interest-free and automated limits.
///         Only callable by Auths.
/// @param user_supply_config struct array containing user supply config, see `UserSupplyConfig` struct for more info
// Fungsi untuk mengupdate konfigurasi supply user per token
pub fn update_user_supply_config(
    context: Context<UpdateUserSupplyConfig>,
    user_supply_config: UserSupplyConfig,
) -> Result<()> {
    // Memuat token_reserve untuk diverifikasi dan diupdate
    let mut token_reserve = context.accounts.token_reserve.load_mut()?;
    // Memeriksa apakah token config sudah diatur sebelumnya
    if token_reserve.max_utilization == 0 {
        // must set token config first
        // Mengembalikan error jika token config belum diatur
        return Err(ErrorCodes::InvalidConfigOrder.into());
    }

    // Memeriksa apakah mode valid (hanya 0 atau 1)
    if user_supply_config.mode > 1 {
        // Mengembalikan error jika mode tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah expand_percent tidak melebihi 100%
    if user_supply_config.expand_percent > FOUR_DECIMALS {
        // Mengembalikan error jika expand_percent terlalu besar
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah expand_duration valid (tidak 0 dan tidak melebihi 24 bit)
    if user_supply_config.expand_duration > X24 || user_supply_config.expand_duration == 0 {
        // Mengembalikan error jika expand_duration tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah base_withdrawal_limit tidak nol
    if user_supply_config.base_withdrawal_limit == 0 {
        // base withdrawal limit can not be 0. As a side effect, this ensures that there is no supply config
        // where all values would be 0, so configured users can be differentiated in the mapping.
        // Mengembalikan error jika base_withdrawal_limit adalah nol
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memuat user_supply_position untuk diupdate
    let mut user_supply_position = context.accounts.user_supply_position.load_mut()?;

    // If configs are not set, and this is first time setting configs
    // Memeriksa apakah ini adalah konfigurasi pertama kali
    if user_supply_position.configs_not_set() {
        // Mengatur status menjadi aktif
        user_supply_position.set_status_as_active()?;
        // Mengatur mode interest
        user_supply_position.set_interest_mode(user_supply_config.mode)?;
        // Mengatur expand percentage
        user_supply_position.set_expand_pct(user_supply_config.expand_percent)?;
        // Mengatur expand duration
        user_supply_position.set_expand_duration(user_supply_config.expand_duration)?;
        // Mengatur base withdrawal limit
        user_supply_position.set_base_withdrawal_limit(user_supply_config.base_withdrawal_limit)?;
    } else {
        // Memeriksa apakah mode tidak berubah (sama dengan mode sebelumnya)
        if !user_supply_position.with_interest() && user_supply_config.mode == 0
            || user_supply_position.with_interest() && user_supply_config.mode == 1
        {
            // Mode tidak berubah, hanya update parameter lainnya
            user_supply_position.set_interest_mode(user_supply_config.mode)?;
            user_supply_position.set_expand_pct(user_supply_config.expand_percent)?;
            user_supply_position.set_expand_duration(user_supply_config.expand_duration)?;
            user_supply_position
                .set_base_withdrawal_limit(user_supply_config.base_withdrawal_limit)?;
        } else {
            // mode changes -> values have to be converted from raw <> normal etc.
            // update exchange prices for the token in storage up to now
            // Mode berubah, perlu konversi nilai dari raw ke normal atau sebaliknya
            let (supply_exchange_price, _) = token_reserve.update_exchange_price()?;

            // Mengambil total supply dengan interest
            let mut total_supply_raw_interest: u128 =
                token_reserve.get_total_supply_with_interest()?;
            // Mengambil total supply tanpa interest
            let mut total_supply_interest_free: u128 =
                token_reserve.get_total_supply_interest_free()?;

            // read current user supply & withdraw limit values
            // here supplyConversion_ = user supply amount
            // Mengambil jumlah supply user saat ini
            let mut supply_conversion: u128 = user_supply_position.get_amount()?;
            // Mengambil withdrawal limit user saat ini
            let mut withdraw_limit_conversion: u128 =
                user_supply_position.get_withdrawal_limit()?;

            // conversion of balance and limit according to the mode change
            // Melakukan konversi berdasarkan perubahan mode

            // Memeriksa apakah mode berubah dari tanpa interest ke dengan interest
            if !user_supply_position.with_interest() && user_supply_config.mode == 1 {
                // Changing balance from interest free to with interest -> normal amounts to raw amounts
                // -> must divide by exchange price.

                // Mengurangi total supply tanpa interest
                total_supply_interest_free =
                    total_supply_interest_free.saturating_sub(supply_conversion);

                // Mengkonversi supply dari normal ke raw (bagi dengan exchange price)
                supply_conversion = supply_conversion
                    .safe_mul(EXCHANGE_PRICES_PRECISION)?
                    .safe_div(supply_exchange_price)?;

                // Mengkonversi withdrawal limit dari normal ke raw
                withdraw_limit_conversion = withdraw_limit_conversion
                    .safe_mul(EXCHANGE_PRICES_PRECISION)?
                    .safe_div(supply_exchange_price)?;

                // increasing raw (with interest) total supply
                // Menambah total supply dengan interest
                total_supply_raw_interest =
                    total_supply_raw_interest.safe_add(supply_conversion)?;
            } else if user_supply_position.with_interest() && user_supply_config.mode == 0 {
                // Changing balance from with interest to interest free-> raw amounts to normal amounts
                // -> must multiply by exchange price.

                // Mengurangi total supply dengan interest
                total_supply_raw_interest =
                    total_supply_raw_interest.saturating_sub(supply_conversion);

                // Mengkonversi supply dari raw ke normal (kalikan dengan exchange price)
                supply_conversion = supply_conversion
                    .safe_mul(supply_exchange_price)?
                    .safe_div(EXCHANGE_PRICES_PRECISION)?;

                // Mengkonversi withdrawal limit dari raw ke normal
                withdraw_limit_conversion = withdraw_limit_conversion
                    .safe_mul(supply_exchange_price)?
                    .safe_div(EXCHANGE_PRICES_PRECISION)?;

                // increasing interest free total supply
                // Menambah total supply tanpa interest
                total_supply_interest_free =
                    total_supply_interest_free.safe_add(supply_conversion)?;
            }

            // Mengatur mode interest baru
            user_supply_position.set_interest_mode(user_supply_config.mode)?;
            // Mengatur expand percentage baru
            user_supply_position.set_expand_pct(user_supply_config.expand_percent)?;
            // Mengatur expand duration baru
            user_supply_position.set_expand_duration(user_supply_config.expand_duration)?;

            // Mengatur jumlah supply yang sudah dikonversi
            user_supply_position.set_amount(supply_conversion)?;
            // Mengatur withdrawal limit yang sudah dikonversi
            user_supply_position.set_withdrawal_limit(withdraw_limit_conversion)?;
            // Mengatur base withdrawal limit baru
            user_supply_position
                .set_base_withdrawal_limit(user_supply_config.base_withdrawal_limit)?;

            // Mengupdate total supply dengan interest di token reserve
            token_reserve.set_total_supply_with_interest(total_supply_raw_interest)?;
            // Mengupdate total supply tanpa interest di token reserve
            token_reserve.set_total_supply_interest_free(total_supply_interest_free)?;

            // Memuat rate model untuk update borrow rate
            let rate_model = context.accounts.rate_model.load()?;
            // trigger update borrow rate, utilization, ratios etc.
            // Mengupdate exchange prices dan borrow rate berdasarkan rate model baru
            token_reserve.update_exchange_prices_and_rates(&rate_model)?;
        }
    }

    // Emit event untuk mencatat update user supply config
    Ok(emit!(LogUpdateUserSupplyConfigs {
        user: context.accounts.protocol.key(),
        token: context.accounts.mint.key(),
        user_supply_config: user_supply_config.clone()
    }))
}

/// @notice setting user borrow configs per token basis. Eg: with interest or interest-free and automated limits.
///         Only callable by Auths.
/// @param user_borrow_config struct array containing user borrow config, see `UserBorrowConfig` struct for more info
// Fungsi untuk mengupdate konfigurasi borrow user per token
pub fn update_user_borrow_config(
    context: Context<UpdateUserBorrowConfig>,
    user_borrow_config: UserBorrowConfig,
) -> Result<()> {
    // Memuat token_reserve untuk diverifikasi dan diupdate
    let mut token_reserve = context.accounts.token_reserve.load_mut()?;
    // Memeriksa apakah token config sudah diatur sebelumnya
    if token_reserve.max_utilization == 0 {
        // must set token config first
        // Mengembalikan error jika token config belum diatur
        return Err(ErrorCodes::InvalidConfigOrder.into());
    }

    // Memeriksa apakah mode valid (hanya 0 atau 1)
    if user_borrow_config.mode > 1 {
        // Mengembalikan error jika mode tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah base_debt_ceiling tidak melebihi max_debt_ceiling
    if user_borrow_config.base_debt_ceiling > user_borrow_config.max_debt_ceiling {
        // Mengembalikan error jika base ceiling lebih besar dari max ceiling
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Skip this check for WSOL, as totalSupply for wSOL is 0
    // Memeriksa apakah max_debt_ceiling tidak melebihi 10x total supply token (kecuali WSOL)
    if context.accounts.mint.key() != WSOL
        && user_borrow_config.max_debt_ceiling
            > 10u128.safe_mul(total_supply(&context.accounts.mint)?.cast()?)?
    {
        // cap at 10x of total token supply
        // Mengembalikan error jika max_debt_ceiling terlalu besar
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah expand_percent valid (maksimal 14 bit)
    if user_borrow_config.expand_percent > X14 {
        // expandPercent is max 14 bits
        // Mengembalikan error jika expand_percent terlalu besar
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah expand_duration valid (tidak 0 dan tidak melebihi 24 bit)
    if user_borrow_config.expand_duration > X24 || user_borrow_config.expand_duration == 0 {
        // duration is max 24 bits
        // Mengembalikan error jika expand_duration tidak valid
        return Err(ErrorCodes::InvalidParams.into());
    }

    // Memeriksa apakah base_debt_ceiling dan max_debt_ceiling tidak nol
    if user_borrow_config.base_debt_ceiling == 0 || user_borrow_config.max_debt_ceiling == 0 {
        // limits can not be 0. As a side effect, this ensures that there is no borrow config
        // where all values would be 0, so configured users can be differentiated in the mapping.
        // Mengembalikan error jika salah satu limit adalah nol
        return Err(ErrorCodes::LimitsCannotBeZero.into());
    }

    // Memuat user_borrow_position untuk diupdate
    let mut user_borrow_position = context.accounts.user_borrow_position.load_mut()?;

    // If configs are not set, and this is first time setting configs
    // Memeriksa apakah ini adalah konfigurasi pertama kali
    if user_borrow_position.configs_not_set() {
        // Mengatur status menjadi aktif
        user_borrow_position.set_status_as_active()?;
        // Mengatur mode interest
        user_borrow_position.set_interest_mode(user_borrow_config.mode)?;
        // Mengatur expand percentage
        user_borrow_position.set_expand_pct(user_borrow_config.expand_percent)?;
        // Mengatur expand duration
        user_borrow_position.set_expand_duration(user_borrow_config.expand_duration)?;
        // Mengatur base debt ceiling
        user_borrow_position.set_base_debt_ceiling(user_borrow_config.base_debt_ceiling)?;
        // Mengatur max debt ceiling
        user_borrow_position.set_max_debt_ceiling(user_borrow_config.max_debt_ceiling)?;
    } else {
        // Memeriksa apakah mode tidak berubah (sama dengan mode sebelumnya)
        if !user_borrow_position.with_interest() && user_borrow_config.mode == 0
            || user_borrow_position.with_interest() && user_borrow_config.mode == 1
        {
            // Mode tidak berubah, hanya update parameter lainnya
            user_borrow_position.set_interest_mode(user_borrow_config.mode)?;
            user_borrow_position.set_expand_pct(user_borrow_config.expand_percent)?;
            user_borrow_position.set_expand_duration(user_borrow_config.expand_duration)?;
            user_borrow_position.set_base_debt_ceiling(user_borrow_config.base_debt_ceiling)?;
            user_borrow_position.set_max_debt_ceiling(user_borrow_config.max_debt_ceiling)?;
        } else {
            // mode changes -> values have to be converted from raw <> normal etc.
            // update exchange prices for the token in storage up to now
            // Mode berubah, perlu konversi nilai dari raw ke normal atau sebaliknya
            let (_, borrow_exchange_price) = token_reserve.update_exchange_price()?;

            // Mengambil total borrow dengan interest
            let mut total_borrow_raw_interest: u128 =
                token_reserve.get_total_borrow_with_interest()?;
            // Mengambil total borrow tanpa interest
            let mut total_borrow_interest_free: u128 =
                token_reserve.get_total_borrow_interest_free()?;

            // read current user borrow & debt ceiling values
            // Mengambil jumlah borrow user saat ini
            let mut borrow_conversion: u128 = user_borrow_position.get_amount()?;
            // Mengambil debt ceiling user saat ini
            let mut debt_ceiling_conversion: u128 = user_borrow_position.get_debt_ceiling()?;

            // conversion of balance and limit according to the mode change
            // Melakukan konversi berdasarkan perubahan mode
            // Memeriksa apakah mode berubah dari tanpa interest ke dengan interest
            if !user_borrow_position.with_interest() && user_borrow_config.mode == 1 {
                // Changing balance from interest free to with interest -> normal amounts to raw amounts
                // -> must divide by exchange price.

                // Mengurangi total borrow tanpa interest
                total_borrow_interest_free =
                    total_borrow_interest_free.saturating_sub(borrow_conversion);

                // Mengkonversi borrow dari normal ke raw (bagi dengan exchange price, round up)
                borrow_conversion = borrow_conversion
                    .safe_mul(EXCHANGE_PRICES_PRECISION)?
                    .safe_div_ceil(borrow_exchange_price)?; // ROUND UP

                // Mengkonversi debt ceiling dari normal ke raw
                debt_ceiling_conversion = debt_ceiling_conversion
                    .safe_mul(EXCHANGE_PRICES_PRECISION)?
                    .safe_div(borrow_exchange_price)?;

                // increasing raw (with interest) total borrow
                // Menambah total borrow dengan interest
                total_borrow_raw_interest =
                    total_borrow_raw_interest.safe_add(borrow_conversion)?;
            } else if user_borrow_position.with_interest() && user_borrow_config.mode == 0 {
                // Changing balance from with interest to interest free -> raw amounts to normal amounts
                // -> must multiply by exchange price.

                // Mengurangi total borrow dengan interest
                total_borrow_raw_interest =
                    total_borrow_raw_interest.saturating_sub(borrow_conversion);

                // Mengkonversi borrow dari raw ke normal (kalikan dengan exchange price, round up)
                borrow_conversion = borrow_conversion
                    .safe_mul(borrow_exchange_price)?
                    .safe_div_ceil(EXCHANGE_PRICES_PRECISION)?; // ROUND UP

                // Mengkonversi debt ceiling dari raw ke normal
                debt_ceiling_conversion = debt_ceiling_conversion
                    .safe_mul(borrow_exchange_price)?
                    .safe_div(EXCHANGE_PRICES_PRECISION)?;

                // increasing interest free total borrow
                // Menambah total borrow tanpa interest
                total_borrow_interest_free =
                    total_borrow_interest_free.safe_add(borrow_conversion)?;
            }

            // Update user borrow position with new values
            // Mengatur mode interest baru
            user_borrow_position.set_interest_mode(user_borrow_config.mode)?;
            // Mengatur jumlah borrow yang sudah dikonversi
            user_borrow_position.set_amount(borrow_conversion)?;

            // Mengatur expand percentage baru
            user_borrow_position.set_expand_pct(user_borrow_config.expand_percent)?;
            // Mengatur expand duration baru
            user_borrow_position.set_expand_duration(user_borrow_config.expand_duration)?;

            // Mengatur debt ceiling yang sudah dikonversi
            user_borrow_position.set_debt_ceiling(debt_ceiling_conversion)?;
            // Mengatur base debt ceiling baru
            user_borrow_position.set_base_debt_ceiling(user_borrow_config.base_debt_ceiling)?;
            // Mengatur max debt ceiling baru
            user_borrow_position.set_max_debt_ceiling(user_borrow_config.max_debt_ceiling)?;

            // Update token reserve total borrowings
            // Mengupdate total borrow dengan interest di token reserve
            token_reserve.set_total_borrow_with_interest(total_borrow_raw_interest)?;
            // Mengupdate total borrow tanpa interest di token reserve
            token_reserve.set_total_borrow_interest_free(total_borrow_interest_free)?;

            // Memuat rate model untuk update borrow rate
            let rate_model = context.accounts.rate_model.load()?;
            // Mengupdate exchange prices dan borrow rate berdasarkan rate model baru
            token_reserve.update_exchange_prices_and_rates(&rate_model)?;
        }
    }

    // Emit event untuk mencatat update user borrow config
    Ok(emit!(LogUpdateUserBorrowConfigs {
        user: context.accounts.protocol.key(),
        token: context.accounts.mint.key(),
        user_borrow_config: user_borrow_config.clone()
    }))
}

/// @notice pause operations for a particular user in class 0 (class 1 users can't be paused by guardians).
/// Only callable by Guardians.
#[instruction(protocol: Pubkey, mint: Pubkey)]
// Fungsi untuk mem-pause operasi user kelas 0
pub fn pause_user(
    context: Context<PauseUser>,
    protocol: Pubkey,
    supply_mint: Pubkey,
    borrow_mint: Pubkey,
    supply_status: Option<u8>,
    borrow_status: Option<u8>,
) -> Result<()> {
    // Mencari user class dari protocol address
    let user_class_value = match context
        .accounts
        .auth_list
        .user_classes
        .iter()
        .find(|user_class| user_class.addr == protocol)
    {
        Some(user_class) => user_class.class,
        None => 0, // Default to class 0
    };

    // Memeriksa apakah user adalah kelas 1 (tidak dapat di-pause)
    if user_class_value == 1 {
        // Mengembalikan error jika user adalah kelas 1
        return Err(ErrorCodes::UserClassNotPausable.into());
    }

    // Only pause supply if status is 1
    // @dev In future we can add more status values like 3 to pause withdrawals
    // Memeriksa apakah supply_status diberikan
    if supply_status.is_some() {
        // Memeriksa apakah supply_status adalah 1 (pause)
        if supply_status.unwrap() != 1 {
            // Mengembalikan error jika status tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }
        // Memuat user_supply_position untuk di-pause
        let mut user_supply_position = context.accounts.user_supply_position.load_mut()?;
        // @dev do not allow to pause if configs are not set
        // Memeriksa apakah mint sesuai dan config sudah diatur
        if user_supply_position.mint != supply_mint || user_supply_position.configs_not_set() {
            // Mengembalikan error jika mint tidak sesuai atau config belum diatur
            return Err(ErrorCodes::InvalidParams.into());
        }
        // Memeriksa apakah user sudah dalam status pause
        if !user_supply_position.is_active() {
            // Mengembalikan error jika user sudah di-pause
            return Err(ErrorCodes::UserAlreadyPaused.into());
        }
        // Mengatur status menjadi pause (1)
        user_supply_position.status = 1;

        // Emit event untuk mencatat pause supply
        emit!(LogPauseUser {
            user: protocol,
            mint: supply_mint,
            status: 1
        })
    }

    // Only pause borrow if status is 1
    // @dev In future we can add more status values like 4 to pause paybacks
    // Memeriksa apakah borrow_status diberikan
    if borrow_status.is_some() {
        // Memeriksa apakah borrow_status adalah 1 (pause)
        if borrow_status.unwrap() != 1 {
            // Mengembalikan error jika status tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }
        // Memuat user_borrow_position untuk di-pause
        let mut user_borrow_position = context.accounts.user_borrow_position.load_mut()?;
        // @dev do not allow to pause if configs are not set
        // Memeriksa apakah mint sesuai dan config sudah diatur
        if user_borrow_position.mint != borrow_mint || user_borrow_position.configs_not_set() {
            // Mengembalikan error jika mint tidak sesuai atau config belum diatur
            return Err(ErrorCodes::InvalidParams.into());
        }
        // Memeriksa apakah user sudah dalam status pause
        if !user_borrow_position.is_active() {
            // Mengembalikan error jika user sudah di-pause
            return Err(ErrorCodes::UserAlreadyPaused.into());
        }
        // Mengatur status menjadi pause (1)
        user_borrow_position.status = 1;

        // Emit event untuk mencatat pause borrow
        emit!(LogPauseUser {
            user: protocol,
            mint: borrow_mint,
            status: 1,
        })
    }

    // Mengembalikan Ok jika pause berhasil
    Ok(())
}

/// @notice unpause operations for a particular user in class 0 (class 1 users can't be paused by guardians).
/// Only callable by Guardians.
// Fungsi untuk mem-unpause operasi user kelas 0
pub fn unpause_user(
    context: Context<PauseUser>,
    protocol: Pubkey,
    supply_mint: Pubkey,
    borrow_mint: Pubkey,
    supply_status: Option<u8>,
    borrow_status: Option<u8>,
) -> Result<()> {
    // Only unpause supply if status is 0
    // Memeriksa apakah supply_status diberikan
    if supply_status.is_some() {
        // Memeriksa apakah supply_status adalah 0 (unpause)
        if supply_status.unwrap() != 0 {
            // Mengembalikan error jika status tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }
        // Memuat user_supply_position untuk di-unpause
        let mut user_supply_position = context.accounts.user_supply_position.load_mut()?;
        // Memeriksa apakah user sudah dalam status aktif (tidak di-pause)
        if user_supply_position.is_active() {
            // Mengembalikan error jika user sudah aktif
            return Err(ErrorCodes::UserAlreadyUnpaused.into());
        }
        // Memeriksa apakah mint sesuai
        if user_supply_position.mint != supply_mint {
            // Mengembalikan error jika mint tidak sesuai
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Mengatur status menjadi aktif (0)
        user_supply_position.status = 0;
        // Emit event untuk mencatat unpause supply
        emit!(LogUnpauseUser {
            user: protocol,
            mint: supply_mint,
            status: 0,
        })
    }

    // Only unpause borrow if status is 0
    // Memeriksa apakah borrow_status diberikan
    if borrow_status.is_some() {
        // Memeriksa apakah borrow_status adalah 0 (unpause)
        if borrow_status.unwrap() != 0 {
            // Mengembalikan error jika status tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }
        // Memuat user_borrow_position untuk di-unpause
        let mut user_borrow_position = context.accounts.user_borrow_position.load_mut()?;
        // Memeriksa apakah user sudah dalam status aktif (tidak di-pause)
        if user_borrow_position.is_active() {
            // Mengembalikan error jika user sudah aktif
            return Err(ErrorCodes::UserAlreadyUnpaused.into());
        }
        // Memeriksa apakah mint sesuai
        if user_borrow_position.mint != borrow_mint {
            // Mengembalikan error jika mint tidak sesuai
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Mengatur status menjadi aktif (0)
        user_borrow_position.status = 0;
        // Emit event untuk mencatat unpause borrow
        emit!(LogUnpauseUser {
            user: protocol,
            mint: borrow_mint,
            status: 0,
        })
    }

    // Mengembalikan Ok jika unpause berhasil
    Ok(())
}
