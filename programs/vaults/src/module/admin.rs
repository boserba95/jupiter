use anchor_lang::prelude::*;
use std::collections::HashMap;

use crate::{
    constants::{
        EXCHANGE_PRICES_PRECISION, FOUR_DECIMALS, GOVERNANCE_MS, MAX_AUTH_COUNT,
        MAX_LIQUIDATION_PENALTY, THREE_DECIMALS, X10,
    },
    errors::ErrorCodes,
    events::*,
    state::*,
    utils::{
        verify_admin_context, verify_update_exchange_prices_context, verify_update_oracle_context,
    },
};

use library::math::{casting::*, safe_math::*};
use library::structs::AddressBool;
use liquidity::ID as LIQUIDITY_PROGRAM_ID;
use oracle::ID as ORACLE_PROGRAM_ID;

// Fungsi helper untuk memvalidasi bahwa liquidation max limit dan penalty tidak melebihi batas maksimal
fn check_liquidation_max_limit_and_penalty(
    // Batas maksimal liquidation dalam basis points (1e2 = 1%)
    liquidation_max_limit: u16,
    // Penalti liquidation dalam basis points (1e2 = 1%)
    liquidation_penalty: u16,
) -> Result<()> {
    // liquidation max limit with penalty should not go above 99.7%
    // Memeriksa apakah jumlah liquidation_max_limit dan liquidation_penalty melebihi MAX_LIQUIDATION_PENALTY (9970 = 99.7%)
    if (liquidation_max_limit.safe_add(liquidation_penalty)?) > MAX_LIQUIDATION_PENALTY {
        // Mengembalikan error jika melebihi batas maksimal
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengembalikan Ok jika validasi berhasil
    Ok(())
}

// Fungsi untuk menginisialisasi vault admin dengan liquidity program dan authority awal
pub fn init_vault_admin(
    // Context yang berisi account yang diperlukan untuk init vault admin
    ctx: Context<InitVaultAdmin>,
    // Alamat pubkey dari liquidity program yang akan digunakan
    liquidity: Pubkey,
    // Alamat pubkey dari authority awal yang mengelola vault admin
    authority: Pubkey,
) -> Result<()> {
    // Mengambil referensi mutable dari vault_admin account
    let vault_admin = &mut ctx.accounts.vault_admin;

    // Ensure that the liquidity program is the same as the one in the liquidity program at compile time
    // Memeriksa apakah liquidity program sesuai dengan LIQUIDITY_PROGRAM_ID yang dikompilasi
    if liquidity != LIQUIDITY_PROGRAM_ID {
        // Mengembalikan error jika liquidity program tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminLiquidityProgramMismatch));
    }

    // Memeriksa apakah authority adalah default pubkey (tidak diizinkan)
    if authority == Pubkey::default() {
        // Mengembalikan error jika authority adalah zero address
        return Err(error!(ErrorCodes::VaultAdminAddressZeroNotAllowed));
    }

    // Mengatur authority utama dari vault admin
    vault_admin.authority = authority;
    // Mengatur liquidity program yang akan digunakan
    vault_admin.liquidity_program = liquidity;

    // Menambahkan authority ke dalam daftar auths
    vault_admin.auths.push(authority);
    // Mengatur bump seed untuk PDA derivation
    vault_admin.bump = ctx.bumps.vault_admin;

    // @dev vault_id starts from 1
    // Menginisialisasi next_vault_id dengan 1 (vault ID dimulai dari 1)
    vault_admin.next_vault_id = 1;

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
}

// Macro untuk mengizinkan fungsi dengan banyak parameter
#[allow(clippy::too_many_arguments)]
// Fungsi untuk menginisialisasi konfigurasi vault dengan parameter-parameter awal
pub fn init_vault_config(
    // Context yang berisi account yang diperlukan untuk init vault config
    ctx: Context<InitVaultConfig>,
    // ID dari vault yang akan diinisialisasi
    vault_id: u16,
    // Parameter konfigurasi vault (rate magnifier, collateral factor, liquidation settings, dll)
    params: InitVaultConfigParams,
) -> Result<()> {
    // Mengambil referensi mutable dari vault_admin account
    let vault_admin = &mut ctx.accounts.vault_admin;

    // Memeriksa apakah vault_id sesuai dengan next_vault_id yang diharapkan
    if vault_id != vault_admin.next_vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memeriksa apakah liquidity program dalam parameter sesuai dengan yang tersimpan di vault_admin
    if vault_admin.liquidity_program != params.liquidity_program {
        // Mengembalikan error jika liquidity program tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminLiquidityProgramMismatch));
    }

    // Memeriksa apakah oracle program sesuai dengan ORACLE_PROGRAM_ID yang dikompilasi
    if params.oracle_program != ORACLE_PROGRAM_ID {
        // Mengembalikan error jika oracle program tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminOracleProgramMismatch));
    }

    // Verify non-zero addresses
    // Memeriksa apakah rebalancer adalah default pubkey (tidak diizinkan)
    if params.rebalancer == Pubkey::default() {
        // Mengembalikan error jika rebalancer adalah zero address
        return Err(error!(ErrorCodes::VaultAdminAddressZeroNotAllowed));
    }

    // Validate parameters
    // Memvalidasi bahwa liquidation max limit dan penalty tidak melebihi batas maksimal
    check_liquidation_max_limit_and_penalty(
        // Meneruskan liquidation_max_limit dari parameter
        params.liquidation_max_limit,
        // Meneruskan liquidation_penalty dari parameter
        params.liquidation_penalty,
    )?;

    // Convert from raw input format
    // Mengkonversi collateral_factor dari format input (dibagi 10) ke format internal
    let collateral_factor = params.collateral_factor.safe_div(10)?;
    // Mengkonversi liquidation_threshold dari format input (dibagi 10) ke format internal
    let liquidation_threshold = params.liquidation_threshold.safe_div(10)?;
    // Mengkonversi liquidation_max_limit dari format input (dibagi 10) ke format internal
    let liquidation_max_limit = params.liquidation_max_limit.safe_div(10)?;
    // Mengkonversi withdraw_gap dari format input (dibagi 10) ke format internal
    let withdraw_gap = params.withdraw_gap.safe_div(10)?;

    // Check all limits
    // Memvalidasi bahwa semua parameter berada dalam batas yang diizinkan
    if params.supply_rate_magnifier > FOUR_DECIMALS.cast()?
        // Memeriksa apakah supply_rate_magnifier tidak melebihi 4 desimal (10000)
        || params.supply_rate_magnifier < -FOUR_DECIMALS.cast()?
        // Memeriksa apakah supply_rate_magnifier tidak kurang dari -4 desimal (-10000)
        || params.borrow_rate_magnifier > FOUR_DECIMALS.cast()?
        // Memeriksa apakah borrow_rate_magnifier tidak melebihi 4 desimal (10000)
        || params.borrow_rate_magnifier < -FOUR_DECIMALS.cast()?
        // Memeriksa apakah borrow_rate_magnifier tidak kurang dari -4 desimal (-10000)
        || collateral_factor >= liquidation_threshold
        // Memeriksa apakah collateral_factor lebih kecil dari liquidation_threshold
        || liquidation_threshold >= liquidation_max_limit
        // Memeriksa apakah liquidation_threshold lebih kecil dari liquidation_max_limit
        || withdraw_gap > THREE_DECIMALS.cast()?
        // Memeriksa apakah withdraw_gap tidak melebihi 3 desimal (1000)
        || params.liquidation_penalty > X10.cast()?
        // Memeriksa apakah liquidation_penalty tidak melebihi 10 bit (1023)
        || params.borrow_fee > X10.cast()?
        // Memeriksa apakah borrow_fee tidak melebihi 10 bit (1023)
    {
        // Mengembalikan error jika ada parameter yang melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Initialize the vault config
    // Mengambil referensi mutable dari vault_config account dan menginisialisasinya
    let vault_config = &mut ctx.accounts.vault_config.load_init()?;

    // Mengatur supply_rate_magnifier dari parameter
    vault_config.supply_rate_magnifier = params.supply_rate_magnifier;
    // Mengatur borrow_rate_magnifier dari parameter
    vault_config.borrow_rate_magnifier = params.borrow_rate_magnifier;

    // Mengatur collateral_factor yang sudah dikonversi
    vault_config.collateral_factor = collateral_factor;
    // Mengatur liquidation_threshold yang sudah dikonversi
    vault_config.liquidation_threshold = liquidation_threshold;
    // Mengatur liquidation_max_limit yang sudah dikonversi
    vault_config.liquidation_max_limit = liquidation_max_limit;
    // Mengatur withdraw_gap yang sudah dikonversi
    vault_config.withdraw_gap = withdraw_gap;

    // Mengatur liquidation_penalty dari parameter
    vault_config.liquidation_penalty = params.liquidation_penalty;
    // Mengatur borrow_fee dari parameter
    vault_config.borrow_fee = params.borrow_fee;
    // Mengatur oracle pubkey dari account context
    vault_config.oracle = ctx.accounts.oracle.key();
    // Mengatur oracle_program dari parameter
    vault_config.oracle_program = params.oracle_program;
    // Mengatur rebalancer dari parameter
    vault_config.rebalancer = params.rebalancer;
    // Mengatur liquidity_program dari parameter
    vault_config.liquidity_program = params.liquidity_program;
    // Mengatur bump seed untuk PDA derivation
    vault_config.bump = ctx.bumps.vault_config;
    // Mengatur supply_token pubkey dari account context
    vault_config.supply_token = ctx.accounts.supply_token.key();
    // Mengatur borrow_token pubkey dari account context
    vault_config.borrow_token = ctx.accounts.borrow_token.key();
    // Mengatur vault_id dengan next_vault_id dari vault_admin
    vault_config.vault_id = vault_admin.next_vault_id;

    // increment the next vault id by 1
    // Menambahkan next_vault_id dengan 1 untuk vault berikutnya
    vault_admin.next_vault_id = vault_admin.next_vault_id.safe_add(1)?;

    // Initialize the vault metadata
    // Mengambil referensi mutable dari vault_metadata account
    let vault_metadata = &mut ctx.accounts.vault_metadata;
    // Mengatur vault_id di metadata
    vault_metadata.vault_id = vault_config.vault_id;
    // Mengatur supply_mint_decimals dari supply token
    vault_metadata.supply_mint_decimals = ctx.accounts.supply_token.decimals;
    // Mengatur borrow_mint_decimals dari borrow token
    vault_metadata.borrow_mint_decimals = ctx.accounts.borrow_token.decimals;

    // Emit event dan mengembalikan Ok jika inisialisasi berhasil
    Ok(emit!(LogInitVaultConfig {
        // Meneruskan vault_config pubkey ke event
        vault_config: ctx.accounts.vault_config.key(),
    }))
}

// Fungsi untuk menginisialisasi vault state yang melacak posisi dan debt
pub fn init_vault_state(ctx: Context<InitVaultState>, vault_id: u16) -> Result<()> {
    // Mengambil referensi dari vault_config account
    let vault_config = &ctx.accounts.vault_config.load()?;

    // Memeriksa apakah vault_id sesuai dengan vault_id dalam vault_config
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Mengambil referensi dari supply token reserves di liquidity program
    let supply_reserves = ctx.accounts.supply_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint dalam supply reserves sesuai dengan supply_token dalam vault_config
    if supply_reserves.mint != vault_config.supply_token {
        // Mengembalikan error jika supply mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Mengambil referensi dari borrow token reserves di liquidity program
    let borrow_reserves = ctx.accounts.borrow_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint dalam borrow reserves sesuai dengan borrow_token dalam vault_config
    if borrow_reserves.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Mengambil referensi mutable dari vault_state account dan menginisialisasinya
    let vault_state = &mut ctx.accounts.vault_state.load_init()?;

    // Mengatur current_branch_id dengan 1 (mulai dari branch 1)
    vault_state.current_branch_id = 1; // Start with branch 1
    // Mengatur total_branch_id dengan 1
    vault_state.total_branch_id = 1;
    // Mengatur topmost_tick dengan COLD_TICK (nilai awal untuk tick teratas)
    vault_state.topmost_tick = COLD_TICK;
    // Mengatur vault_id
    vault_state.vault_id = vault_id;

    // Mengambil harga exchange supply dari liquidity dan mengkonversinya ke u64
    vault_state.liquidity_supply_exchange_price =
        supply_reserves.calculate_exchange_prices()?.0.cast()?;
    // Mengambil harga exchange borrow dari liquidity dan mengkonversinya ke u64
    vault_state.liquidity_borrow_exchange_price =
        borrow_reserves.calculate_exchange_prices()?.1.cast()?;

    // Mengatur last_update_timestamp dengan timestamp Unix saat ini
    vault_state.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;

    // Membuat default exchange price dengan EXCHANGE_PRICES_PRECISION (1e12)
    let default_exchange_price: u64 = EXCHANGE_PRICES_PRECISION.cast()?;

    // Memeriksa apakah harga exchange dari liquidity lebih kecil dari default (tidak valid)
    if vault_state.liquidity_supply_exchange_price < default_exchange_price
        // Memeriksa apakah harga exchange borrow dari liquidity lebih kecil dari default (tidak valid)
        || vault_state.liquidity_borrow_exchange_price < default_exchange_price
    {
        // Mengembalikan error jika token belum diinisialisasi dengan benar
        return Err(error!(ErrorCodes::VaultTokenNotInitialized));
    }

    // Mengatur vault_supply_exchange_price dengan default exchange price
    vault_state.vault_supply_exchange_price = default_exchange_price;
    // Mengatur vault_borrow_exchange_price dengan default exchange price
    vault_state.vault_borrow_exchange_price = default_exchange_price;

    // position_id starts from 1
    // Mengatur next_position_id dengan 1 (position ID dimulai dari 1)
    vault_state.next_position_id = 1;

    // Emit event dan mengembalikan Ok jika inisialisasi berhasil
    Ok(emit!(LogInitVaultState {
        // Meneruskan vault_state pubkey ke event
        vault_state: ctx.accounts.vault_state.key(),
    }))
}

// Fungsi untuk menginisialisasi branch yang mengelola debt dalam tick tertentu
pub fn init_branch(ctx: Context<InitBranch>, vault_id: u16, branch_id: u32) -> Result<()> {
    // Mengambil referensi dari vault_config account
    let vault_config = &ctx.accounts.vault_config.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id dalam vault_config
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Mengambil referensi mutable dari branch account dan menginisialisasinya
    let mut branch = ctx.accounts.branch.load_init()?;

    // Mengatur vault_id di branch
    branch.vault_id = vault_id;
    // Mengatur branch_id di branch
    branch.branch_id = branch_id;
    // Mengatur minima_tick dengan COLD_TICK (nilai awal untuk tick minimum)
    branch.minima_tick = COLD_TICK;
    // Mengatur connected_minima_tick dengan COLD_TICK (nilai awal untuk connected minima tick)
    branch.connected_minima_tick = COLD_TICK;

    // Emit event dan mengembalikan Ok jika inisialisasi berhasil
    Ok(emit!(LogInitBranch {
        // Meneruskan branch pubkey ke event
        branch: ctx.accounts.branch.key(),
        // Meneruskan branch_id ke event
        branch_id: branch_id,
    }))
}

// Fungsi untuk menginisialisasi array yang melacak tick yang memiliki debt
pub fn init_tick_has_debt_array(
    // Context yang berisi account yang diperlukan untuk init tick has debt array
    ctx: Context<InitTickHasDebtArray>,
    // ID dari vault yang akan diinisialisasi
    vault_id: u16,
    // Index dari array tick has debt
    index: u8,
) -> Result<()> {
    // Mengambil referensi dari vault_config account
    let vault_config = &ctx.accounts.vault_config.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id dalam vault_config
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Mengambil referensi mutable dari tick_has_debt_array account dan menginisialisasinya
    let mut tick_has_debt_array = ctx.accounts.tick_has_debt_array.load_init()?;

    // Mengatur index di tick_has_debt_array
    tick_has_debt_array.index = index;
    // Mengatur vault_id di tick_has_debt_array
    tick_has_debt_array.vault_id = vault_id;

    // Emit event dan mengembalikan Ok jika inisialisasi berhasil
    Ok(emit!(LogInitTickHasDebtArray {
        // Meneruskan tick_has_debt_array pubkey ke event
        tick_has_debt_array: ctx.accounts.tick_has_debt_array.key(),
    }))
}

// Fungsi untuk menginisialisasi data tick yang menyimpan informasi debt di tick tertentu
pub fn init_tick(ctx: Context<InitTick>, vault_id: u16, tick: i32) -> Result<()> {
    // Mengambil referensi dari vault_config account
    let vault_config = &ctx.accounts.vault_config.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id dalam vault_config
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Mengambil referensi mutable dari tick_data account dan menginisialisasinya
    let tick_data = &mut ctx.accounts.tick_data.load_init()?;
    // Mengatur tick value di tick_data
    tick_data.tick = tick;
    // Mengatur vault_id di tick_data
    tick_data.vault_id = vault_id;

    // Emit event dan mengembalikan Ok jika inisialisasi berhasil
    Ok(emit!(LogInitTick {
        // Meneruskan tick_data pubkey ke event
        tick: ctx.accounts.tick_data.key(),
    }))
}

// Fungsi untuk menginisialisasi struktur liquidation ID untuk tick tertentu
pub fn init_tick_id_liquidation(
    // Context yang berisi account yang diperlukan untuk init tick ID liquidation
    ctx: Context<InitTickIdLiquidation>,
    // ID dari vault yang akan diinisialisasi
    vault_id: u16,
    // Nilai tick yang terkait dengan tick ID liquidation
    tick: i32,
    // Total IDs dalam tick
    total_ids: u32,
) -> Result<()> {
    // Mengambil referensi dari tick_data account
    let tick_data = &ctx.accounts.tick_data.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id dalam tick_data
    if vault_id != tick_data.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memeriksa apakah tick sesuai dengan tick dalam tick_data
    if tick_data.tick != tick {
        // Mengembalikan error jika tick tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminTickMismatch));
    }

    // Mengambil referensi mutable dari tick_id_liquidation account dan menginisialisasinya
    let mut tick_id_liquidation = ctx.accounts.tick_id_liquidation.load_init()?;

    // Mengatur tick value di tick_id_liquidation
    tick_id_liquidation.tick = tick;
    // Mengatur vault_id di tick_id_liquidation
    tick_id_liquidation.vault_id = vault_id;
    // Menghitung tick_map dengan formula (total_ids + 2) / 3
    tick_id_liquidation.tick_map = total_ids.safe_add(2)?.safe_div(3)?;

    // Emit event dan mengembalikan Ok jika inisialisasi berhasil
    Ok(emit!(LogInitTickIdLiquidation {
        // Meneruskan tick_id_liquidation pubkey ke event
        tick_id_liquidation: ctx.accounts.tick_id_liquidation.key(),
        // Meneruskan tick value ke event
        tick: tick,
    }))
}

// Fungsi untuk mengupdate daftar address yang memiliki akses admin
pub fn update_auths(context: Context<UpdateAuths>, auth_status: Vec<AddressBool>) -> Result<()> {
    // Mengambil referensi mutable dari vault_admin account
    let vault_admin = &mut context.accounts.vault_admin;

    // Membuat HashMap dari daftar auths yang ada dengan status true
    let mut auth_map: HashMap<Pubkey, bool> = vault_admin
        // Mengiterasi setiap auth dalam daftar
        .auths
        // Mengubah setiap auth menjadi tuple (addr, true)
        .iter()
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil ke dalam HashMap
        .collect();

    // Membuat default pubkey untuk validasi
    let default_pubkey: Pubkey = Pubkey::default();

    // Loop untuk memproses setiap auth status yang diberikan
    for auth in auth_status.iter() {
        // Memeriksa apakah auth adalah default pubkey atau authority yang akan dihapus
        if auth.addr == default_pubkey || (auth.addr == vault_admin.authority && !auth.value) {
            // Mengembalikan error jika validasi gagal
            return Err(ErrorCodes::VaultAdminInvalidParams.into());
        }

        // Mengupdate status auth dalam HashMap
        auth_map.insert(auth.addr, auth.value);
    }

    // Mengupdate daftar auths dengan hanya auth yang memiliki status true
    vault_admin.auths = auth_map
        // Mengkonversi HashMap ke iterator
        .into_iter()
        // Memfilter hanya auth dengan status true
        .filter(|(_, value)| *value)
        // Mengambil hanya alamat (key) dari tuple
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil ke dalam Vec
        .collect();

    // Memeriksa apakah jumlah auth melebihi batas maksimal
    if vault_admin.auths.len() > MAX_AUTH_COUNT {
        // Mengembalikan error jika melebihi batas
        return Err(ErrorCodes::VaultAdminMaxAuthCountReached.into());
    }

    // Emit event untuk mencatat update auths
    emit!(LogUpdateAuths {
        // Meneruskan auth_status yang diupdate
        auth_status: auth_status.clone(),
    });

    // Mengembalikan Ok jika update berhasil
    Ok(())
}

// Fungsi untuk mentransfer authority vault ke address baru (biasanya governance)
pub fn update_authority(context: Context<UpdateAuthority>, new_authority: Pubkey) -> Result<()> {
    // Memeriksa apakah signer adalah authority saat ini
    if context.accounts.signer.key() != context.accounts.vault_admin.authority {
        // second check on top of context.rs to be extra sure
        // Mengembalikan error jika signer bukan authority
        return Err(ErrorCodes::VaultAdminOnlyAuthority.into());
    }

    // Memeriksa apakah new_authority adalah governance multisig
    if new_authority != GOVERNANCE_MS {
        // Mengembalikan error jika new_authority bukan governance multisig
        return Err(ErrorCodes::VaultAdminInvalidParams.into());
    }

    // Menyimpan authority lama untuk dihapus dari daftar auths
    let old_authority = context.accounts.vault_admin.authority.clone();

    // Mengatur authority baru
    context.accounts.vault_admin.authority = new_authority;

    // Membuat HashMap dari daftar auths yang ada dengan status true
    let mut auth_map: HashMap<Pubkey, bool> = context
        // Mengambil referensi dari vault_admin
        .accounts
        .vault_admin
        // Mengambil daftar auths
        .auths
        // Mengiterasi setiap auth dalam daftar
        .iter()
        // Mengubah setiap auth menjadi tuple (addr, true)
        .map(|addr: &Pubkey| (*addr, true))
        // Mengumpulkan hasil ke dalam HashMap
        .collect();

    // Menghapus authority lama dari HashMap
    auth_map.remove(&old_authority);
    // Menambahkan authority baru ke dalam HashMap
    auth_map.insert(new_authority, true);

    // Mengupdate daftar auths dengan hanya auth yang memiliki status true
    context.accounts.vault_admin.auths = auth_map
        // Mengkonversi HashMap ke iterator
        .into_iter()
        // Memfilter hanya auth dengan status true
        .filter(|(_, value)| *value)
        // Mengambil hanya alamat (key) dari tuple
        .map(|(addr, _)| addr)
        // Mengumpulkan hasil ke dalam Vec
        .collect();

    // Emit event untuk mencatat update authority
    emit!(LogUpdateAuthority {
        // Meneruskan new_authority yang diupdate
        new_authority: new_authority,
    });

    // Mengembalikan Ok jika update berhasil
    Ok(())
}

// Fungsi untuk mengupdate lookup table yang digunakan untuk optimasi transaksi
pub fn update_lookup_table(
    // Context yang berisi account yang diperlukan untuk update lookup table
    ctx: Context<UpdateLookupTable>,
    // ID dari vault yang akan diupdate lookup table-nya
    vault_id: u16,
    // Alamat pubkey dari lookup table baru
    lookup_table: Pubkey,
) -> Result<()> {
    // Mengambil referensi mutable dari vault_metadata account
    let vault_metadata = &mut ctx.accounts.vault_metadata;

    // Memeriksa apakah vault_id sesuai dengan vault_id dalam vault_metadata
    if vault_id != vault_metadata.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memeriksa apakah lookup_table adalah default pubkey atau sama dengan lookup_table yang ada
    if lookup_table == Pubkey::default() || lookup_table == vault_metadata.lookup_table {
        // Mengembalikan error jika lookup_table tidak valid
        return Err(error!(ErrorCodes::VaultAdminInvalidParams));
    }

    // Mengatur lookup_table baru di vault_metadata
    vault_metadata.lookup_table = lookup_table;

    // Emit event untuk mencatat update lookup table
    emit!(LogUpdateLookupTable {
        // Meneruskan lookup_table yang diupdate
        lookup_table: lookup_table,
    });

    // Mengembalikan Ok jika update berhasil
    Ok(())
}

// @notice updates the supply rate magnifier to `supply_rate_magnifier`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate magnifier supply rate yang mempengaruhi APY supply
pub fn update_supply_rate_magnifier(
    // Context yang berisi account yang diperlukan untuk update supply rate magnifier
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate supply rate magnifier-nya
    vault_id: u16,
    // Nilai magnifier supply rate baru dalam format 1e2 (100 = 1%)
    supply_rate_magnifier: i16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Memeriksa apakah supply_rate_magnifier berada dalam batas yang diizinkan (-10000 hingga 10000)
    if supply_rate_magnifier > FOUR_DECIMALS.cast()?
        // Memeriksa apakah supply_rate_magnifier tidak melebihi 4 desimal (10000)
        || supply_rate_magnifier < -FOUR_DECIMALS.cast()?
        // Memeriksa apakah supply_rate_magnifier tidak kurang dari -4 desimal (-10000)
    {
        // Mengembalikan error jika melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Mengatur supply_rate_magnifier baru di vault_config
    vault_config.supply_rate_magnifier = supply_rate_magnifier;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateSupplyRateMagnifier {
        // Meneruskan supply_rate_magnifier yang diupdate
        supply_rate_magnifier: vault_config.supply_rate_magnifier
    }))
}

// @notice updates the borrow rate magnifier to `borrow_rate_magnifier`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate magnifier borrow rate yang mempengaruhi APY borrow
pub fn update_borrow_rate_magnifier(
    // Context yang berisi account yang diperlukan untuk update borrow rate magnifier
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate borrow rate magnifier-nya
    vault_id: u16,
    // Nilai magnifier borrow rate baru dalam format 1e2 (100 = 1%)
    borrow_rate_magnifier: i16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Memeriksa apakah borrow_rate_magnifier berada dalam batas yang diizinkan (-10000 hingga 10000)
    if borrow_rate_magnifier > FOUR_DECIMALS.cast()?
        // Memeriksa apakah borrow_rate_magnifier tidak melebihi 4 desimal (10000)
        || borrow_rate_magnifier < -FOUR_DECIMALS.cast()?
        // Memeriksa apakah borrow_rate_magnifier tidak kurang dari -4 desimal (-10000)
    {
        // Mengembalikan error jika melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Mengatur borrow_rate_magnifier baru di vault_config
    vault_config.borrow_rate_magnifier = borrow_rate_magnifier;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateBorrowRateMagnifier {
        // Meneruskan borrow_rate_magnifier yang diupdate
        borrow_rate_magnifier: vault_config.borrow_rate_magnifier
    }))
}

// @notice updates the collateral factor to `collateral_factor`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate collateral factor (rasio collateral minimum untuk borrow)
pub fn update_collateral_factor(
    // Context yang berisi account yang diperlukan untuk update collateral factor
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate collateral factor-nya
    vault_id: u16,
    // Nilai collateral factor baru dalam format 1e2 (100 = 1%)
    collateral_factor: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;
    // Convert to proper format (divide by 10)
    // Mengkonversi collateral_factor dari format input (dibagi 10) ke format internal
    let collateral_factor: u16 = collateral_factor.safe_div(10)?;

    // Check liquidation threshold
    // Memeriksa apakah collateral_factor lebih kecil dari liquidation_threshold
    if collateral_factor >= vault_config.liquidation_threshold {
        // Mengembalikan error jika collateral_factor tidak lebih kecil dari liquidation_threshold
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengatur collateral_factor baru di vault_config
    vault_config.collateral_factor = collateral_factor;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateCollateralFactor {
        // Mengkonversi kembali ke format input (dikali 10) untuk event
        collateral_factor: collateral_factor.safe_mul(10)? // Convert back for event
    }))
}

// @notice updates the liquidation threshold to `liquidation_threshold`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate liquidation threshold (batas atas untuk collateral ratio)
pub fn update_liquidation_threshold(
    // Context yang berisi account yang diperlukan untuk update liquidation threshold
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate liquidation threshold-nya
    vault_id: u16,
    // Nilai liquidation threshold baru dalam format 1e2 (100 = 1%)
    liquidation_threshold: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;
    // Convert to proper format (divide by 10)
    // Mengkonversi liquidation_threshold dari format input (dibagi 10) ke format internal
    let liquidation_threshold = liquidation_threshold.safe_div(10)?;

    // Memeriksa apakah collateral_factor lebih kecil dari liquidation_threshold dan liquidation_threshold lebih kecil dari liquidation_max_limit
    if vault_config.collateral_factor >= liquidation_threshold
        // Memeriksa apakah collateral_factor lebih kecil dari liquidation_threshold
        || liquidation_threshold >= vault_config.liquidation_max_limit
        // Memeriksa apakah liquidation_threshold lebih kecil dari liquidation_max_limit
    {
        // Mengembalikan error jika validasi gagal
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengatur liquidation_threshold baru di vault_config
    vault_config.liquidation_threshold = liquidation_threshold;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateLiquidationThreshold {
        // Mengkonversi kembali ke format input (dikali 10) untuk event
        liquidation_threshold: liquidation_threshold.safe_mul(10)? // Convert back for event
    }))
}

// @notice updates the liquidation max limit to `liquidation_max_limit`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate batas maksimal liquidation
pub fn update_liquidation_max_limit(
    // Context yang berisi account yang diperlukan untuk update liquidation max limit
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate liquidation max limit-nya
    vault_id: u16,
    // Nilai liquidation max limit baru dalam format 1e2 (100 = 1%)
    liquidation_max_limit: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Check that liquidation max limit and penalty combined do not exceed 99.7%
    // both are in 1e2 decimals (1e2 = 1%)
    // Memvalidasi bahwa liquidation max limit dan penalty tidak melebihi 99.7%
    check_liquidation_max_limit_and_penalty(
        // Meneruskan liquidation_max_limit
        liquidation_max_limit,
        // Meneruskan liquidation_penalty dari vault_config
        vault_config.liquidation_penalty,
    )?;

    // Convert to proper format (divide by 10)
    // Mengkonversi liquidation_max_limit dari format input (dibagi 10) ke format internal
    let liquidation_max_limit = liquidation_max_limit.safe_div(10)?;

    // Check limits
    // Memeriksa apakah liquidation_threshold lebih kecil dari liquidation_max_limit
    if vault_config.liquidation_threshold >= liquidation_max_limit {
        // Mengembalikan error jika validasi gagal
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengatur liquidation_max_limit baru di vault_config
    vault_config.liquidation_max_limit = liquidation_max_limit;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateLiquidationMaxLimit {
        // Mengkonversi kembali ke format input (dikali 10) untuk event
        liquidation_max_limit: liquidation_max_limit.safe_mul(10)? // Convert back for event
    }))
}

/// @notice updates the withdrawal gap to `withdraw_gap`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate withdrawal gap (buffer untuk memastikan likuiditas tersedia)
pub fn update_withdraw_gap(
    // Context yang berisi account yang diperlukan untuk update withdraw gap
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate withdraw gap-nya
    vault_id: u16,
    // Nilai withdraw gap baru dalam format 1e2 (100 = 1%)
    withdraw_gap: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Convert to proper format (divide by 10)
    // Mengkonversi withdraw_gap dari format input (dibagi 10) ke format internal
    let withdraw_gap = withdraw_gap.safe_div(10)?;

    // Memeriksa apakah withdraw_gap tidak melebihi 3 desimal (1000)
    if withdraw_gap > THREE_DECIMALS.cast()? {
        // Mengembalikan error jika melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengatur withdraw_gap baru di vault_config
    vault_config.withdraw_gap = withdraw_gap;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateWithdrawGap {
        // Mengkonversi kembali ke format input (dikali 10) untuk event
        withdraw_gap: withdraw_gap.safe_mul(10)? // Convert back for event
    }))
}

// @notice updates the liquidation penalty to `liquidationPenalty_`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate penalty liquidation (biaya tambahan saat liquidation)
pub fn update_liquidation_penalty(
    // Context yang berisi account yang diperlukan untuk update liquidation penalty
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate liquidation penalty-nya
    vault_id: u16,
    // Nilai liquidation penalty baru dalam format 1e2 (100 = 1%)
    liquidation_penalty: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Check that liquidation max limit and penalty combined do not exceed 99.7%
    // Memvalidasi bahwa liquidation max limit dan penalty tidak melebihi 99.7%
    check_liquidation_max_limit_and_penalty(
        // Mengkonversi liquidation_max_limit dari format internal (dikali 10) ke format input
        vault_config.liquidation_max_limit.safe_mul(10)?,
        // Meneruskan liquidation_penalty
        liquidation_penalty,
    )?;

    // Memeriksa apakah liquidation_penalty tidak melebihi 10 bit (1023)
    if liquidation_penalty > X10.cast()? {
        // Mengembalikan error jika melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Mengatur liquidation_penalty baru di vault_config
    vault_config.liquidation_penalty = liquidation_penalty;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateLiquidationPenalty {
        // Meneruskan liquidation_penalty yang diupdate
        liquidation_penalty
    }))
}

// @notice updates the borrow fee to `borrowFee_`. Input in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate borrow fee (fee yang dikenakan saat borrow)
pub fn update_borrow_fee(
    // Context yang berisi account yang diperlukan untuk update borrow fee
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate borrow fee-nya
    vault_id: u16,
    // Nilai borrow fee baru dalam format 1e2 (100 = 1%)
    borrow_fee: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Check limits
    // Memeriksa apakah borrow_fee tidak melebihi 10 bit (1023)
    if borrow_fee > X10.cast()? {
        // Mengembalikan error jika melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Update vault config
    // Mengatur borrow_fee baru di vault_config
    vault_config.borrow_fee = borrow_fee;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateBorrowFee { borrow_fee }))
}

/// @notice updates the all Vault core settings according to input params.
/// All input values are expected in 1e2 (1% = 100, 100% = 10_000).
// Fungsi untuk mengupdate semua core settings vault sekaligus dalam satu transaksi
pub fn update_core_settings(
    // Context yang berisi account yang diperlukan untuk update core settings
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate core settings-nya
    vault_id: u16,
    // Parameter yang berisi semua core settings yang akan diupdate
    params: UpdateCoreSettingsParams,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Check that liquidation max limit and penalty combined do not exceed 99.7%
    // Memvalidasi bahwa liquidation max limit dan penalty tidak melebihi 99.7%
    check_liquidation_max_limit_and_penalty(
        // Meneruskan liquidation_max_limit dari parameter
        params.liquidation_max_limit,
        // Meneruskan liquidation_penalty dari parameter
        params.liquidation_penalty,
    )?;

    // Convert to proper format (divide by 10)
    // Mengkonversi collateral_factor dari format input (dibagi 10) ke format internal
    let collateral_factor = params.collateral_factor.safe_div(10)?;
    // Mengkonversi liquidation_threshold dari format input (dibagi 10) ke format internal
    let liquidation_threshold = params.liquidation_threshold.safe_div(10)?;
    // Mengkonversi liquidation_max_limit dari format input (dibagi 10) ke format internal
    let liquidation_max_limit = params.liquidation_max_limit.safe_div(10)?;
    // Mengkonversi withdraw_gap dari format input (dibagi 10) ke format internal
    let withdraw_gap = params.withdraw_gap.safe_div(10)?;

    // Check all limits
    // Memvalidasi bahwa semua parameter berada dalam batas yang diizinkan
    if params.supply_rate_magnifier > FOUR_DECIMALS.cast()?
        // Memeriksa apakah supply_rate_magnifier tidak melebihi 4 desimal (10000)
        || params.supply_rate_magnifier < -FOUR_DECIMALS.cast()?
        // Memeriksa apakah supply_rate_magnifier tidak kurang dari -4 desimal (-10000)
        || params.borrow_rate_magnifier > FOUR_DECIMALS.cast()?
        // Memeriksa apakah borrow_rate_magnifier tidak melebihi 4 desimal (10000)
        || params.borrow_rate_magnifier < -FOUR_DECIMALS.cast()?
        // Memeriksa apakah borrow_rate_magnifier tidak kurang dari -4 desimal (-10000)
        || collateral_factor >= liquidation_threshold
        // Memeriksa apakah collateral_factor lebih kecil dari liquidation_threshold
        || liquidation_threshold >= liquidation_max_limit
        // Memeriksa apakah liquidation_threshold lebih kecil dari liquidation_max_limit
        || withdraw_gap > THREE_DECIMALS.cast()?
        // Memeriksa apakah withdraw_gap tidak melebihi 3 desimal (1000)
        || params.liquidation_penalty > X10.cast()?
        // Memeriksa apakah liquidation_penalty tidak melebihi 10 bit (1023)
        || params.borrow_fee > X10.cast()?
        // Memeriksa apakah borrow_fee tidak melebihi 10 bit (1023)
    {
        // Mengembalikan error jika ada parameter yang melebihi batas
        return Err(error!(ErrorCodes::VaultAdminValueAboveLimit));
    }

    // Update vault config
    // Mengatur supply_rate_magnifier baru di vault_config
    vault_config.supply_rate_magnifier = params.supply_rate_magnifier;
    // Mengatur borrow_rate_magnifier baru di vault_config
    vault_config.borrow_rate_magnifier = params.borrow_rate_magnifier;
    // Mengatur collateral_factor baru di vault_config
    vault_config.collateral_factor = collateral_factor;
    // Mengatur liquidation_threshold baru di vault_config
    vault_config.liquidation_threshold = liquidation_threshold;
    // Mengatur liquidation_max_limit baru di vault_config
    vault_config.liquidation_max_limit = liquidation_max_limit;
    // Mengatur withdraw_gap baru di vault_config
    vault_config.withdraw_gap = withdraw_gap;
    // Mengatur liquidation_penalty baru di vault_config
    vault_config.liquidation_penalty = params.liquidation_penalty;
    // Mengatur borrow_fee baru di vault_config
    vault_config.borrow_fee = params.borrow_fee;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateCoreSettings {
        // Meneruskan supply_rate_magnifier yang diupdate
        supply_rate_magnifier: params.supply_rate_magnifier,
        // Meneruskan borrow_rate_magnifier yang diupdate
        borrow_rate_magnifier: params.borrow_rate_magnifier,
        // Meneruskan collateral_factor yang diupdate (dalam format input)
        collateral_factor: params.collateral_factor,
        // Meneruskan liquidation_threshold yang diupdate (dalam format input)
        liquidation_threshold: params.liquidation_threshold,
        // Meneruskan liquidation_max_limit yang diupdate (dalam format input)
        liquidation_max_limit: params.liquidation_max_limit,
        // Meneruskan withdraw_gap yang diupdate (dalam format input)
        withdraw_gap: params.withdraw_gap,
        // Meneruskan liquidation_penalty yang diupdate
        liquidation_penalty: params.liquidation_penalty,
        // Meneruskan borrow_fee yang diupdate
        borrow_fee: params.borrow_fee,
    }))
}

/// @notice updates the Vault oracle to `newOracle_`. Must implement the FluidOracle interface.
// Fungsi untuk mengupdate oracle yang digunakan untuk mendapatkan harga token
pub fn update_oracle(
    // Context yang berisi account yang diperlukan untuk update oracle
    ctx: Context<UpdateOracle>,
    // ID dari vault yang akan diupdate oracle-nya
    vault_id: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid untuk update oracle
    verify_update_oracle_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Memeriksa apakah new_oracle adalah default pubkey (tidak diizinkan)
    if ctx.accounts.new_oracle.key() == Pubkey::default() {
        // Mengembalikan error jika new_oracle adalah zero address
        return Err(error!(ErrorCodes::VaultAdminAddressZeroNotAllowed));
    }

    // Mengatur oracle baru di vault_config
    vault_config.oracle = ctx.accounts.new_oracle.key();

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateOracle {
        // Meneruskan new_oracle yang diupdate
        new_oracle: ctx.accounts.new_oracle.key(),
    }))
}

/// @notice updates the allowed rebalancer to `new_rebalancer`.
// Fungsi untuk mengupdate address rebalancer yang diizinkan melakukan rebalance
pub fn update_rebalancer(
    // Context yang berisi account yang diperlukan untuk update rebalancer
    ctx: Context<Admin>,
    // ID dari vault yang akan diupdate rebalancer-nya
    vault_id: u16,
    // Alamat pubkey dari rebalancer baru
    new_rebalancer: Pubkey,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid
    verify_admin_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi mutable dari vault_config account
    let mut vault_config = ctx.accounts.vault_config.load_mut()?;

    // Update exchange price first
    // Mengupdate harga exchange dari liquidity program sebelum mengubah konfigurasi
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Memeriksa apakah new_rebalancer adalah default pubkey (tidak diizinkan)
    if new_rebalancer == Pubkey::default() {
        // Mengembalikan error jika new_rebalancer adalah zero address
        return Err(error!(ErrorCodes::VaultAdminAddressZeroNotAllowed));
    }

    // Update vault config
    // Mengatur rebalancer baru di vault_config
    vault_config.rebalancer = new_rebalancer;

    // Emit event dan mengembalikan Ok jika update berhasil
    Ok(emit!(LogUpdateRebalancer { new_rebalancer }))
}

// Fungsi untuk mengupdate harga exchange dari liquidity program ke vault
pub fn update_exchange_prices(
    // Context yang berisi account yang diperlukan untuk update exchange prices
    ctx: Context<UpdateExchangePrices>,
    // ID dari vault yang akan diupdate exchange prices-nya
    vault_id: u16,
) -> Result<()> {
    // Memverifikasi bahwa context dan vault_id valid untuk update exchange prices
    verify_update_exchange_prices_context(&ctx, vault_id)?;

    // Mengambil referensi mutable dari vault_state account
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengambil referensi dari vault_config account
    let vault_config = ctx.accounts.vault_config.load()?;

    // Mengupdate harga exchange dari liquidity program
    vault_state.update_exchange_prices(
        // Meneruskan referensi vault_config
        &vault_config,
        // Meneruskan supply token reserves dari liquidity
        &ctx.accounts.supply_token_reserves_liquidity,
        // Meneruskan borrow token reserves dari liquidity
        &ctx.accounts.borrow_token_reserves_liquidity,
    )?;

    // Mengembalikan Ok jika update berhasil
    Ok(())
}
