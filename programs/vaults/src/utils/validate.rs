use anchor_lang::prelude::*;
use anchor_lang::solana_program::program_option::COption;
use anchor_spl::token_interface::TokenAccount;

use library::math::tick::TickMath;

use crate::{
    errors::ErrorCodes,
    state::{
        Admin, ClosePosition, InitPosition, Liquidate, Operate, Rebalance, UpdateExchangePrices,
        UpdateOracle, COLD_TICK,
    },
};

// Fungsi untuk memverifikasi context admin dan vault ID
pub fn verify_admin_context(ctx: &Context<Admin>, vault_id: u16) -> Result<()> {
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di konfigurasi
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memuat state vault dari account
    let vault_state = &ctx.accounts.vault_state.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memuat token reserve supply dari liquidity program
    let supply_reserves = ctx.accounts.supply_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint supply token sesuai dengan konfigurasi
    if supply_reserves.mint != vault_config.supply_token {
        // Mengembalikan error jika supply token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memuat token reserve borrow dari liquidity program
    let borrow_reserves = ctx.accounts.borrow_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint borrow token sesuai dengan konfigurasi
    if borrow_reserves.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context update exchange prices
pub fn verify_update_exchange_prices_context(
    // Referensi ke context yang berisi accounts
    ctx: &Context<UpdateExchangePrices>,
    // ID vault yang akan diverifikasi
    vault_id: u16,
) -> Result<()> {
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di konfigurasi
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memuat state vault dari account
    let vault_state = &ctx.accounts.vault_state.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memuat token reserve supply dari liquidity program
    let supply_reserves = ctx.accounts.supply_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint supply token sesuai dengan konfigurasi
    if supply_reserves.mint != vault_config.supply_token {
        // Mengembalikan error jika supply token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memuat token reserve borrow dari liquidity program
    let borrow_reserves = ctx.accounts.borrow_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint borrow token sesuai dengan konfigurasi
    if borrow_reserves.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context update oracle
pub fn verify_update_oracle_context(ctx: &Context<UpdateOracle>, vault_id: u16) -> Result<()> {
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di konfigurasi
    if vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memuat state vault dari account
    let vault_state = &ctx.accounts.vault_state.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultAdminVaultIdMismatch));
    }

    // Memuat token reserve supply dari liquidity program
    let supply_reserves = ctx.accounts.supply_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint supply token sesuai dengan konfigurasi
    if supply_reserves.mint != vault_config.supply_token {
        // Mengembalikan error jika supply token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memuat token reserve borrow dari liquidity program
    let borrow_reserves = ctx.accounts.borrow_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint borrow token sesuai dengan konfigurasi
    if borrow_reserves.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Mengambil referensi ke oracle baru dari context
    let new_oracle = &ctx.accounts.new_oracle;
    // Memeriksa apakah oracle baru sama dengan oracle yang sudah ada di konfigurasi
    // if new oracle is the same as the current oracle, return error
    if new_oracle.key() == vault_config.oracle {
        // Mengembalikan error jika oracle baru sama dengan oracle lama
        return Err(error!(ErrorCodes::VaultInvalidOracle));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memvalidasi pemilik account
pub fn validate_owner(expected_owner: &Pubkey, owner_account_info: &AccountInfo) -> Result<()> {
    // Memeriksa apakah pemilik yang diharapkan sesuai dengan pemilik account dan account adalah signer
    if expected_owner != owner_account_info.key || !owner_account_info.is_signer {
        // Mengembalikan error jika pemilik tidak sesuai atau bukan signer
        return Err(ErrorCodes::VaultInvalidPositionAuthority.into());
    }

    // Mengembalikan Ok jika validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi otorisasi posisi menggunakan interface token account
pub fn verify_position_authority_interface(
    // Token account posisi yang dimiliki oleh TokenProgram atau Token2022Program
    // position_token_account is owned by either TokenProgram or Token2022Program
    position_token_account: &InterfaceAccount<'_, TokenAccount>,
    // Signer yang merupakan otorisasi posisi
    position_authority: &Signer<'_>,
) -> Result<()> {
    // Memeriksa apakah ada delegate yang diatur untuk token account
    // Check token authority using validate_owner method...
    match position_token_account.delegate {
        // Jika ada delegate dan sesuai dengan position_authority
        COption::Some(ref delegate) if position_authority.key == delegate => {
            // Memvalidasi bahwa delegate adalah signer yang valid
            validate_owner(delegate, &position_authority.to_account_info())?;
            // Memeriksa apakah jumlah token yang didelegasikan adalah 1
            if position_token_account.delegated_amount != 1 {
                // Mengembalikan error jika jumlah token tidak tepat
                return Err(error!(ErrorCodes::VaultInvalidPositionTokenAmount));
            }
        }
        // Jika tidak ada delegate, validasi pemilik token account
        _ => validate_owner(
            // Memvalidasi bahwa pemilik token account adalah position_authority
            &position_token_account.owner,
            // Menggunakan position_authority sebagai account info
            &position_authority.to_account_info(),
        )?,
    };
    // Mengembalikan Ok jika validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context inisialisasi posisi
pub fn verify_init_position<'info>(
    // Referensi ke context yang berisi accounts
    ctx: &Context<InitPosition>,
    // ID vault yang akan diverifikasi
    vault_id: u16,
    // ID posisi berikutnya yang diharapkan
    next_position_id: u32,
) -> Result<()> {
    // Memuat state vault dari account
    let vault_state = ctx.accounts.vault_state.load()?;

    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if vault_state.vault_id != vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memeriksa apakah next_position_id sesuai dengan next_position_id di state
    if vault_state.next_position_id != next_position_id {
        // Mengembalikan error jika next_position_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidNextPositionId));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context penutupan posisi
pub fn verify_close_position<'info>(
    // Referensi ke context yang berisi accounts
    ctx: &Context<ClosePosition>,
    // ID vault yang akan diverifikasi
    vault_id: u16,
    // ID posisi yang akan ditutup
    position_id: u32,
) -> Result<()> {
    // Memuat state vault dari account
    let vault_state = ctx.accounts.vault_state.load()?;
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;

    // Memeriksa apakah vault_id di state sesuai dengan vault_id yang diharapkan
    if vault_state.vault_id != vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memeriksa apakah vault_id di konfigurasi sesuai dengan vault_id yang diharapkan
    if vault_config.vault_id != vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat data posisi dari account
    let position = ctx.accounts.position.load()?;

    // Memverifikasi bahwa posisi milik vault yang benar
    // Verify position belongs to the correct vault
    if position.vault_id != vault_id {
        // Mengembalikan error jika posisi tidak milik vault yang benar
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memverifikasi bahwa ID posisi sesuai
    // Verify position ID matches
    if position.nft_id != position_id {
        // Mengembalikan error jika ID posisi tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidPositionId));
    }

    // Memverifikasi bahwa mint posisi sesuai
    // Verify position mint matches
    if position.position_mint != ctx.accounts.position_mint.key() {
        // Mengembalikan error jika mint posisi tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidPositionMint));
    }

    // Memverifikasi bahwa token account posisi memiliki tepat 1 token
    // Verify position token account has exactly 1 token
    let position_token_account = &ctx.accounts.position_token_account;
    // Memeriksa apakah mint dan jumlah token sesuai
    if position_token_account.mint != position.position_mint || position_token_account.amount != 1 {
        // Mengembalikan error jika mint atau jumlah token tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidPositionMint));
    }

    // Memverifikasi bahwa signer memiliki token account posisi (atau adalah authorized delegate)
    // Verify the signer owns the position token account (or is authorized delegate)
    verify_position_authority_interface(
        // Menggunakan position_token_account untuk verifikasi
        &ctx.accounts.position_token_account,
        // Menggunakan signer sebagai position_authority
        &ctx.accounts.signer,
    )?;

    // Memverifikasi bahwa posisi tidak memiliki debt atau collateral aktif (harus posisi kosong untuk ditutup)
    // Verify position has no active debt or collateral (should be empty position to close)
    if !position.is_supply_only_position() || position.get_supply_amount()? > 0 {
        // Mengembalikan error jika posisi tidak kosong
        return Err(error!(ErrorCodes::VaultPositionNotEmpty));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context operasi vault
pub fn verify_operate<'info>(ctx: &Context<'_, '_, 'info, 'info, Operate<'info>>) -> Result<()> {
    // Memuat state vault dari account
    let vault_state = ctx.accounts.vault_state.load()?;
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;

    // Memeriksa apakah vault_id di state sesuai dengan vault_id di konfigurasi
    if vault_state.vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memeriksa apakah supply token sesuai dengan konfigurasi
    if vault_config.supply_token != ctx.accounts.supply_token.key() {
        // Mengembalikan error jika supply token tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memeriksa apakah borrow token sesuai dengan konfigurasi
    if vault_config.borrow_token != ctx.accounts.borrow_token.key() {
        // Mengembalikan error jika borrow token tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Memeriksa apakah liquidity program sesuai dengan konfigurasi
    if ctx.accounts.liquidity_program.key() != vault_config.liquidity_program {
        // Mengembalikan error jika liquidity program tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidLiquidityProgram));
    }

    // Mengambil referensi ke oracle dari context
    let oracle = &ctx.accounts.oracle;
    // Memeriksa apakah oracle sesuai dengan konfigurasi
    if oracle.key() != vault_config.oracle {
        // Mengembalikan error jika oracle tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidOracle));
    }

    // Memeriksa apakah oracle program sesuai dengan konfigurasi
    if ctx.accounts.oracle_program.key() != vault_config.oracle_program {
        // Mengembalikan error jika oracle program tidak sesuai
        return Err(error!(ErrorCodes::VaultOracleNotValid));
    }

    // Memuat data posisi dari account
    let position = &ctx.accounts.position.load()?;
    // Memeriksa apakah vault_id posisi sesuai dengan vault_id di state
    if position.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Mengambil referensi ke position_token_account dari context
    let position_token_account = &ctx.accounts.position_token_account;
    // Memeriksa apakah mint dan jumlah token sesuai
    if position_token_account.mint != position.position_mint || position_token_account.amount != 1 {
        // Mengembalikan error jika mint atau jumlah token tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidPositionMint));
    }

    // Memuat data tick posisi saat ini dari account
    let current_position_tick = &ctx.accounts.current_position_tick.load()?;
    // Memeriksa apakah vault_id tick sesuai dengan vault_id di state
    if current_position_tick.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Mengambil tick dari posisi untuk diverifikasi
    let mut tick_to_verify = position.tick;

    // Kasus untuk inisialisasi posisi pertama kali
    // case for first init position
    if tick_to_verify == COLD_TICK {
        // Mengatur tick_to_verify ke MIN_TICK jika posisi baru
        tick_to_verify = TickMath::MIN_TICK;
    }

    // Memeriksa apakah tick yang diverifikasi sesuai dengan tick saat ini
    if tick_to_verify != current_position_tick.tick {
        // Mengembalikan error jika tick tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidTick));
    }

    // Memuat data tick posisi akhir dari account
    let new_position_tick = &ctx.accounts.final_position_tick.load()?;
    // Memeriksa apakah vault_id tick sesuai dengan vault_id di state
    if new_position_tick.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat data tick ID liquidation posisi saat ini dari account
    let current_position_tick_id = &ctx.accounts.current_position_tick_id.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if current_position_tick_id.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat data tick ID liquidation posisi akhir dari account
    let final_position_tick_id = &ctx.accounts.final_position_tick_id.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if final_position_tick_id.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat data branch baru dari account
    let new_branch = &ctx.accounts.new_branch.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if new_branch.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat token reserve supply dari liquidity program
    let supply_token_reserves_liquidity = ctx.accounts.supply_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint supply token sesuai dengan konfigurasi
    if supply_token_reserves_liquidity.mint != vault_config.supply_token {
        // Mengembalikan error jika supply token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memuat token reserve borrow dari liquidity program
    let borrow_token_reserves_liquidity = ctx.accounts.borrow_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint borrow token sesuai dengan konfigurasi
    if borrow_token_reserves_liquidity.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context liquidation
pub fn verify_liquidate<'info>(
    // Referensi ke context yang berisi accounts dan remaining_accounts
    ctx: &Context<'_, '_, 'info, 'info, Liquidate<'info>>,
) -> Result<()> {
    // Memuat state vault dari account
    let vault_state = ctx.accounts.vault_state.load()?;
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;

    // Memeriksa apakah vault_id di state sesuai dengan vault_id di konfigurasi
    if vault_state.vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memeriksa apakah supply token sesuai dengan konfigurasi
    if vault_config.supply_token != ctx.accounts.supply_token.key() {
        // Mengembalikan error jika supply token tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memeriksa apakah borrow token sesuai dengan konfigurasi
    if vault_config.borrow_token != ctx.accounts.borrow_token.key() {
        // Mengembalikan error jika borrow token tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Memeriksa apakah liquidity program sesuai dengan konfigurasi
    if ctx.accounts.liquidity_program.key() != vault_config.liquidity_program {
        // Mengembalikan error jika liquidity program tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidLiquidityProgram));
    }

    // Mengambil referensi ke oracle dari context
    let oracle = &ctx.accounts.oracle;
    // Memeriksa apakah oracle sesuai dengan konfigurasi
    if oracle.key() != vault_config.oracle {
        // Mengembalikan error jika oracle tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidOracle));
    }

    // Memeriksa apakah oracle program sesuai dengan konfigurasi
    if ctx.accounts.oracle_program.key() != vault_config.oracle_program {
        // Mengembalikan error jika oracle program tidak sesuai
        return Err(error!(ErrorCodes::VaultOracleNotValid));
    }

    // Memuat data branch baru dari account
    let new_branch = &ctx.accounts.new_branch.load()?;
    // Memeriksa apakah vault_id sesuai dengan vault_id di state
    if new_branch.vault_id != vault_state.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memuat token reserve supply dari liquidity program
    let supply_token_reserves_liquidity = ctx.accounts.supply_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint supply token sesuai dengan konfigurasi
    if supply_token_reserves_liquidity.mint != vault_config.supply_token {
        // Mengembalikan error jika supply token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidSupplyMint));
    }

    // Memuat token reserve borrow dari liquidity program
    let borrow_token_reserves_liquidity = ctx.accounts.borrow_token_reserves_liquidity.load()?;
    // Memeriksa apakah mint borrow token sesuai dengan konfigurasi
    if borrow_token_reserves_liquidity.mint != vault_config.borrow_token {
        // Mengembalikan error jika borrow token mint tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidBorrowMint));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memverifikasi context rebalance
pub fn verify_rebalance<'info>(
    // Referensi ke context yang berisi accounts dan remaining_accounts
    ctx: &Context<'_, '_, 'info, 'info, Rebalance<'info>>,
) -> Result<()> {
    // Memuat state vault dari account
    let vault_state = ctx.accounts.vault_state.load()?;
    // Memuat konfigurasi vault dari account
    let vault_config = ctx.accounts.vault_config.load()?;

    // Memeriksa apakah vault_id di state sesuai dengan vault_id di konfigurasi
    if vault_state.vault_id != vault_config.vault_id {
        // Mengembalikan error jika vault_id tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidVaultId));
    }

    // Memeriksa apakah liquidity program sesuai dengan konfigurasi
    if ctx.accounts.liquidity_program.key() != vault_config.liquidity_program {
        // Mengembalikan error jika liquidity program tidak sesuai
        return Err(error!(ErrorCodes::VaultInvalidLiquidityProgram));
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}
