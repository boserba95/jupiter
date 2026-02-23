use anchor_lang::prelude::*;
use std::collections::HashMap;

use crate::constant::*;
use crate::errors::ErrorCodes;
use crate::events::*;
use crate::state::*;
use crate::utils::{
    helpers::{get_liquidity_balance, get_liquidity_exchange_price, total_assets, update_rates},
    rebalance::execute_rebalance,
};

use library::math::{casting::*, safe_math::*};
use library::structs::AddressBool;
use liquidity::ID as LIQUIDITY_PROGRAM_ID;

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
    // Mendapatkan referensi mutable ke akun lending_admin
    let lending_admin = &mut ctx.accounts.lending_admin;

    // Memastikan bahwa program liquidity sesuai dengan yang dikompilasi pada saat compile time
    // Ensure that the liquidity program is the same as the one in the liquidity program at compile time
    // Memeriksa apakah liquidity_program sesuai dengan LIQUIDITY_PROGRAM_ID yang diizinkan
    if liquidity_program != LIQUIDITY_PROGRAM_ID {
        // Mengembalikan error jika program liquidity tidak sesuai
        return Err(error!(ErrorCodes::FTokenLiquidityProgramMismatch));
    }

    // Memeriksa apakah rebalancer atau authority adalah pubkey default (tidak valid)
    if rebalancer == Pubkey::default() || authority == Pubkey::default() {
        // Mengembalikan error jika parameter tidak valid
        return Err(error!(ErrorCodes::FTokenInvalidParams));
    }

    // Mengatur authority dengan nilai yang diberikan
    lending_admin.authority = authority;
    // Mengatur liquidity_program dengan nilai yang diberikan
    lending_admin.liquidity_program = liquidity_program;
    // Mengatur rebalancer dengan nilai yang diberikan
    lending_admin.rebalancer = rebalancer;
    // Mengatur bump seed dengan nilai dari context
    lending_admin.bump = ctx.bumps.lending_admin;
    // Menginisialisasi next_lending_id dengan nilai 1 untuk ID pertama
    lending_admin.next_lending_id = 1;

    // Menambahkan authority ke dalam daftar auths sebagai governance account
    // Whitelist governance account as auth_user for modified OnlyAuths check
    lending_admin.auths.push(authority);

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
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
    // Mendapatkan referensi mutable ke akun lending
    let lending = &mut ctx.accounts.lending;

    // Mengatur lending_id dengan next_lending_id dari lending_admin
    lending.lending_id = ctx.accounts.lending_admin.next_lending_id;
    // Menginkremen next_lending_id untuk lending berikutnya dengan pengecekan overflow
    ctx.accounts.lending_admin.next_lending_id = lending.lending_id.safe_add(1)?;

    // Mengatur mint dengan pubkey dari mint account
    lending.mint = ctx.accounts.mint.key();
    // Mengatur f_token_mint dengan pubkey dari f_token_mint account
    lending.f_token_mint = ctx.accounts.f_token_mint.key();
    // Mengatur decimals dengan jumlah desimal dari mint token
    lending.decimals = ctx.accounts.mint.decimals;
    // Mengatur bump seed dengan nilai dari context
    lending.bump = ctx.bumps.lending;

    // Mengambil harga exchange dari liquidity program untuk supply token
    // As this is lending, we only need to consider supply exchange price
    lending.liquidity_exchange_price =
        get_liquidity_exchange_price(&ctx.accounts.token_reserves_liquidity)?;

    // Menginisialisasi token_exchange_price dengan EXCHANGE_PRICES_PRECISION (1:1 ratio awal)
    lending.token_exchange_price = EXCHANGE_PRICES_PRECISION.cast()?;

    // Mengatur last_update_timestamp dengan timestamp Unix saat ini
    lending.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;
    // Mengatur token_reserves_liquidity dengan pubkey dari token_reserves_liquidity account
    lending.token_reserves_liquidity = ctx.accounts.token_reserves_liquidity.key();

    // Menghitung dan menyimpan PDA address untuk supply position di liquidity program
    // Deriving this f_token PDA address on liquidity program
    lending.supply_position_on_liquidity = Pubkey::find_program_address(
        // Menggunakan seeds untuk derivasi PDA
        &[
            // Menggunakan USER_SUPPLY_POSITION_SEED sebagai seed pertama
            USER_SUPPLY_POSITION_SEED,
            // Menggunakan mint key sebagai seed kedua
            ctx.accounts.mint.key().as_ref(),
            // Menggunakan lending key sebagai seed ketiga (lending adalah signer untuk CPI)
            lending.key().as_ref(), // lending is the signer for CPI
        ],
        // Menggunakan liquidity_program sebagai program untuk derivasi
        &liquidity_program,
    )
    // Mengambil address (bump seed diabaikan dengan .0)
    .0;

    // Menginisialisasi metadata token untuk fToken dengan simbol yang diberikan
    ctx.accounts.initialize_token_metadata(symbol)?;

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
}

// Fungsi untuk memperbarui status authority yang diizinkan
pub fn update_auths(
    // Context yang berisi akun-akun yang diperlukan untuk update auths
    context: Context<UpdateAuths>,
    // Vector yang berisi pasangan alamat dan status boolean untuk setiap authority
    auth_status: Vec<AddressBool>,
) -> Result<()> {
    // Membuat HashMap dari daftar auths yang ada dengan status true
    let mut auth_map: HashMap<Pubkey, bool> = context
        // Mengakses lending_admin dari context
        .accounts
        // Mengakses auths dari lending_admin
        .lending_admin
        // Mengakses auths
        .auths
        // Melakukan iterasi untuk setiap address dalam auths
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
            || (auth.addr == context.accounts.lending_admin.authority && !auth.value)
        {
            // Mengembalikan error jika kondisi tidak valid
            return Err(ErrorCodes::FTokenInvalidParams.into());
        }

        // Memasukkan atau memperbarui status authority dalam auth_map
        auth_map.insert(auth.addr, auth.value);
    }

    // Memperbarui auths dengan hanya authority yang memiliki status true
    context.accounts.lending_admin.auths = auth_map
        // Mengkonversi HashMap menjadi iterator
        .into_iter()
        // Memfilter hanya entry dengan value true
        .filter(|(_, value)| *value)
        // Memetakan setiap entry menjadi address saja
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil menjadi Vec<Pubkey>
        .collect();

    // Memeriksa apakah jumlah auths tidak melebihi batas maksimal
    if context.accounts.lending_admin.auths.len() > MAX_AUTH_COUNT {
        // Mengembalikan error jika jumlah auths terlalu banyak
        return Err(ErrorCodes::FTokenMaxAuthCountReached.into());
    }

    // Emit event LogUpdateAuths dengan auth_status yang diperbarui
    emit!(LogUpdateAuths {
        // Meneruskan auth_status ke event
        auth_status: auth_status.clone(),
    });

    // Mengembalikan Ok jika update berhasil
    Ok(())
}

// Fungsi untuk mengatur reward rate model untuk lending
pub fn set_rewards_rate_model(
    // Context yang berisi akun-akun yang diperlukan untuk set rewards rate model
    ctx: Context<SetRewardsRateModel>,
    // Parameter mint yang tidak digunakan (underscore prefix)
    _mint: Pubkey,
) -> Result<()> {
    // Mendapatkan referensi mutable ke akun lending
    let lending = &mut ctx.accounts.lending;

    // Memeriksa apakah rewards_rate_model sudah diatur sebelumnya
    if lending.rewards_rate_model != Pubkey::default() {
        // Mengembalikan error jika rewards_rate_model sudah diatur
        return Err(ErrorCodes::FTokenRewardsRateModelAlreadySet.into());
    }

    // Mengatur rewards_rate_model dengan pubkey dari new_rewards_rate_model account
    lending.rewards_rate_model = ctx.accounts.new_rewards_rate_model.key();

    // Emit event LogUpdateRewards dan mengembalikan Ok
    Ok(emit!(LogUpdateRewards {
        // Meneruskan rewards_rate_model ke event
        rewards_rate_model: ctx.accounts.new_rewards_rate_model.key(),
    }))
}

// Fungsi untuk melakukan rebalancing pada lending
pub fn rebalance(
    // Context yang berisi akun-akun yang diperlukan untuk rebalancing
    ctx: Context<Rebalance>,
) -> Result<()> {
    // Mengambil harga exchange liquidity terbaru dari liquidity program
    let mut liquidity_exchange_price =
        get_liquidity_exchange_price(&ctx.accounts.supply_token_reserves_liquidity)?;

    // Menghitung total aset yang ada dalam lending dengan harga exchange terbaru
    let assets = total_assets(
        // Meneruskan f_token_mint untuk perhitungan
        &ctx.accounts.f_token_mint,
        // Meneruskan liquidity_exchange_price untuk perhitungan
        liquidity_exchange_price,
        // Meneruskan lending untuk perhitungan
        &ctx.accounts.lending,
        // Meneruskan rewards_rate_model untuk perhitungan
        &ctx.accounts.rewards_rate_model,
    )?;

    // Mengambil jumlah token yang sedang di-supply di liquidity program
    let user_supply_position_amount = ctx
        // Mengakses lending_supply_position_on_liquidity
        .accounts
        // Mengakses lending_supply_position_on_liquidity
        .lending_supply_position_on_liquidity
        // Memuat data dari AccountLoader
        .load()?
        // Mengakses field amount
        .amount;

    // Menghitung saldo liquidity dari jumlah supply position dengan harga exchange
    let liquidity_balance =
        get_liquidity_balance(user_supply_position_amount, liquidity_exchange_price)?;

    // Menghitung selisih antara total aset dan saldo liquidity
    // calculating difference in assets. if liquidity balance is bigger it'll throw which is an expected behaviour
    let assets_delta: u64 = assets.safe_sub(liquidity_balance)?;

    // Melakukan rebalancing dan mendapatkan harga exchange liquidity yang diperbarui
    liquidity_exchange_price = execute_rebalance(&ctx, assets_delta)?;

    // Memperbarui harga exchange token dan liquidity di lending account
    update_rates(
        // Meneruskan lending untuk diperbarui
        &mut ctx.accounts.lending,
        // Meneruskan f_token_mint untuk perhitungan
        &ctx.accounts.f_token_mint,
        // Meneruskan rewards_rate_model untuk perhitungan
        &ctx.accounts.rewards_rate_model,
        // Meneruskan liquidity_exchange_price yang diperbarui
        liquidity_exchange_price,
    )?;

    // Emit event LogRebalance dengan total aset dan mengembalikan Ok
    Ok(emit!(LogRebalance { assets }))
}

// Fungsi untuk memperbarui rebalancer yang mengelola rebalancing
pub fn update_rebalancer(
    // Context yang berisi akun-akun yang diperlukan untuk update rebalancer
    ctx: Context<UpdateRebalancer>,
    // Alamat pubkey rebalancer baru yang akan diatur
    new_rebalancer: Pubkey,
) -> Result<()> {
    // Memeriksa apakah new_rebalancer adalah pubkey default (tidak valid)
    if new_rebalancer == Pubkey::default() {
        // Mengembalikan error jika rebalancer tidak valid
        return Err(ErrorCodes::FTokenInvalidParams.into());
    }

    // Mendapatkan referensi mutable ke akun lending_admin
    let lending_admin = &mut ctx.accounts.lending_admin;
    // Mengatur rebalancer dengan nilai yang diberikan
    lending_admin.rebalancer = new_rebalancer;
    // Emit event LogUpdateRebalancer dan mengembalikan Ok
    Ok(emit!(LogUpdateRebalancer { new_rebalancer }))
}

// Fungsi untuk memperbarui authority (pemilik) protokol lending
pub fn update_authority(
    // Context yang berisi akun-akun yang diperlukan untuk update authority
    context: Context<UpdateAuthority>,
    // Alamat pubkey authority baru yang akan diatur
    new_authority: Pubkey,
) -> Result<()> {
    // Memeriksa apakah signer adalah authority yang sah
    if context.accounts.signer.key() != context.accounts.lending_admin.authority {
        // Pengecekan tambahan keamanan di atas context.rs untuk memastikan
        // second check on top of context.rs to be extra sure
        // Mengembalikan error jika authority tidak valid
        return Err(ErrorCodes::FTokenOnlyAuthority.into());
    }

    // Memeriksa apakah new_authority adalah GOVERNANCE_MS yang diizinkan
    if new_authority != GOVERNANCE_MS {
        // Mengembalikan error jika new_authority bukan GOVERNANCE_MS
        return Err(ErrorCodes::FTokenInvalidParams.into());
    }

    // Menyimpan authority lama untuk dihapus dari auths
    let old_authority = context.accounts.lending_admin.authority.clone();

    // Mengatur authority dengan new_authority
    context.accounts.lending_admin.authority = new_authority;

    // Membuat HashMap dari daftar auths yang ada dengan status true
    let mut auth_map: HashMap<Pubkey, bool> = context
        // Mengakses lending_admin dari context
        .accounts
        // Mengakses lending_admin
        .lending_admin
        // Mengakses auths dari lending_admin
        .auths
        // Melakukan iterasi untuk setiap address dalam auths
        .iter()
        // Memetakan setiap address menjadi tuple (address, true)
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil menjadi HashMap
        .collect();

    // Menghapus old_authority dari auth_map
    auth_map.remove(&old_authority);
    // Menambahkan new_authority ke auth_map dengan status true
    auth_map.insert(new_authority, true);

    // Memperbarui auths dengan hanya authority yang memiliki status true
    context.accounts.lending_admin.auths = auth_map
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
        // Meneruskan new_authority ke event
        new_authority: new_authority,
    });

    // Mengembalikan Ok jika update authority berhasil
    Ok(())
}

// Fungsi untuk memperbarui harga exchange token dan liquidity
pub fn update_rate(
    // Context yang berisi akun-akun yang diperlukan untuk update rate
    ctx: Context<UpdateRate>,
) -> Result<()> {
    // Mengambil harga exchange liquidity terbaru dari liquidity program
    let liquidity_exchange_price =
        get_liquidity_exchange_price(&ctx.accounts.supply_token_reserves_liquidity)?;

    // Memperbarui harga exchange token dan liquidity di lending account
    update_rates(
        // Meneruskan lending untuk diperbarui
        &mut ctx.accounts.lending,
        // Meneruskan f_token_mint untuk perhitungan
        &ctx.accounts.f_token_mint,
        // Meneruskan rewards_rate_model untuk perhitungan
        &ctx.accounts.rewards_rate_model,
        // Meneruskan liquidity_exchange_price untuk perhitungan
        liquidity_exchange_price,
    )?;

    // Mengembalikan Ok jika update rate berhasil
    Ok(())
}
