use anchor_lang::prelude::*;

use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};
use mpl_token_metadata::{
    instructions::{BurnV1CpiBuilder, CreateV1CpiBuilder},
    types::{PrintSupply, TokenStandard},
    ID as TOKEN_METADATA_PROGRAM_ID,
};

use crate::constants::PROTOCOL_INIT_AUTH;
use crate::errors::ErrorCodes;
use crate::{invokes::liquidity_layer::*, state::*};

use liquidity::state::{TokenReserve, UserBorrowPosition, UserSupplyPosition};
use oracle::state::Oracle;

// Konstanta URL untuk metadata token position vault
const JV_TOKEN_URI: &str = "https://cdn.instadapp.io/solana/vaults/metadata/";

/***********************************|
|           Admin Context           |
|__________________________________*/

// Struct context untuk inisialisasi vault admin
#[derive(Accounts)]
pub struct InitVaultAdmin<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // PDA vault admin yang akan dibuat dengan seed VAULT_ADMIN_SEED
    #[account(
        init,
        payer = signer,
        space = 8 + VaultAdmin::INIT_SPACE,
        seeds = [VAULT_ADMIN_SEED],
        bump
    )]
    pub vault_admin: Account<'info, VaultAdmin>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk inisialisasi konfigurasi vault
#[derive(Accounts)]
#[instruction(vault_id: u16)]
pub struct InitVaultConfig<'info> {
    // Authority yang harus ada dalam daftar auths atau merupakan PROTOCOL_INIT_AUTH
    #[account(mut, constraint = vault_admin.auths.contains(&authority.key()) || authority.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::VaultAdminOnlyAuths)]
    pub authority: Signer<'info>,

    // Akun vault admin yang sudah ada
    #[account(mut)]
    pub vault_admin: Account<'info, VaultAdmin>,

    // PDA vault config yang akan dibuat dengan seed vault_id
    #[account(
        init,
        payer = authority,
        space = 8 + VaultConfig::INIT_SPACE,
        seeds = [VAULT_CONFIG_SEED, vault_id.to_le_bytes().as_slice()],
        bump
    )]
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // PDA vault metadata yang akan dibuat dengan seed vault_id
    #[account(
        init,
        payer = authority,
        space = 8 + VaultMetadata::INIT_SPACE,
        seeds = [VAULT_METADATA_SEED, vault_id.to_le_bytes().as_slice()],
        bump
    )]
    pub vault_metadata: Account<'info, VaultMetadata>,

    // Akun oracle untuk mendapatkan harga token
    pub oracle: Account<'info, Oracle>,

    // Mint token supply yang akan digunakan di vault
    pub supply_token: Box<InterfaceAccount<'info, Mint>>,
    // Mint token borrow yang akan digunakan di vault
    pub borrow_token: Box<InterfaceAccount<'info, Mint>>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk inisialisasi state vault
#[derive(Accounts)]
#[instruction(vault_id: u16)]
pub struct InitVaultState<'info> {
    // Authority yang harus ada dalam daftar auths atau merupakan PROTOCOL_INIT_AUTH
    #[account(mut, constraint = vault_admin.auths.contains(&authority.key()) || authority.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::VaultAdminOnlyAuths)]
    pub authority: Signer<'info>,

    // Akun vault admin yang sudah ada
    #[account()]
    pub vault_admin: Account<'info, VaultAdmin>,

    // Akun vault config yang sudah ada (verifikasi dilakukan di instruction logic)
    #[account()]
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // PDA vault state yang akan dibuat dengan seed vault_id
    #[account(
        init,
        payer = authority,
        space = 8 + VaultState::INIT_SPACE,
        seeds = [VAULT_STATE_SEED, vault_id.to_le_bytes().as_slice()],
        bump
    )]
    pub vault_state: AccountLoader<'info, VaultState>,

    // Akun token reserve supply dari liquidity program (verifikasi dilakukan di instruction logic)
    #[account()]
    /// @dev Verification inside instruction logic
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Akun token reserve borrow dari liquidity program (verifikasi dilakukan di instruction logic)
    #[account()]
    /// @dev Verification inside instruction logic
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk inisialisasi branch
#[derive(Accounts)]
#[instruction(vault_id: u16, branch_id: u32)]
pub struct InitBranch<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun vault config untuk validasi (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // PDA branch yang akan dibuat dengan seed vault_id dan branch_id
    #[account(
        init,
        payer = signer,
        space = 8 + Branch::INIT_SPACE,
        seeds = [BRANCH_SEED, vault_id.to_le_bytes().as_slice(), branch_id.to_le_bytes().as_slice()],
        bump
    )]
    pub branch: AccountLoader<'info, Branch>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk inisialisasi array tick yang memiliki debt
#[derive(Accounts)]
#[instruction(vault_id: u16, index: u8)]
pub struct InitTickHasDebtArray<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun vault config untuk validasi (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // PDA tick has debt array yang akan dibuat dengan seed vault_id dan index
    #[account(
        init,
        payer = signer,
        space = 8 + TickHasDebtArray::INIT_SPACE,
        seeds = [TICK_HAS_DEBT_SEED, vault_id.to_le_bytes().as_slice(), index.to_le_bytes().as_slice()],
        bump
    )]
    pub tick_has_debt_array: AccountLoader<'info, TickHasDebtArray>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk inisialisasi tick
#[derive(Accounts)]
#[instruction(vault_id: u16, tick: i32)]
pub struct InitTick<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun vault config untuk validasi (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // PDA tick data yang akan dibuat dengan seed vault_id dan (tick - MIN_TICK)
    #[account(
        init,
        payer = signer,
        space = 8 + Tick::INIT_SPACE,
        seeds = [TICK_SEED, vault_id.to_le_bytes().as_slice(), (tick - MIN_TICK).to_le_bytes().as_slice()],
        // @dev MIN_TICK i.e., -16383 is the lowest tick value, so here we are subtracting -MIN_TICK to make it positive
        bump
    )]
    pub tick_data: AccountLoader<'info, Tick>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk inisialisasi tick ID liquidation
#[derive(Accounts)]
#[instruction(vault_id: u16, tick: i32, total_ids: u32)]
pub struct InitTickIdLiquidation<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun tick data untuk validasi (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub tick_data: AccountLoader<'info, Tick>,

    // PDA tick ID liquidation yang akan dibuat dengan seed vault_id, (tick - MIN_TICK), dan ((total_ids + 2) / 3)
    #[account(
        init,
        payer = signer,
        space = 8 + TickIdLiquidation::INIT_SPACE,
        seeds = [TICK_ID_LIQUIDATION_SEED, vault_id.to_le_bytes().as_slice(), (tick - MIN_TICK).to_le_bytes().as_slice(), ((total_ids + 2) / 3).to_le_bytes().as_slice()],
        bump
    )]
    pub tick_id_liquidation: AccountLoader<'info, TickIdLiquidation>,

    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
}

// Struct context untuk operasi admin
#[derive(Accounts)]
pub struct Admin<'info> {
    // Authority yang harus ada dalam daftar auths vault admin
    #[account(constraint = vault_admin.auths.contains(&authority.key()) @ ErrorCodes::VaultAdminOnlyAuths)]
    pub authority: Signer<'info>,

    // Akun vault admin yang sudah ada
    #[account()]
    pub vault_admin: Account<'info, VaultAdmin>,

    // Akun vault state yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // Akun vault config yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // Akun token reserve supply dari liquidity program (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Akun token reserve borrow dari liquidity program (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
}

// Struct context untuk update daftar auths
#[derive(Accounts)]
pub struct UpdateAuths<'info> {
    // Signer harus merupakan authority dari vault admin
    // @dev Only the authority can update the auths
    #[account(address = vault_admin.authority @ ErrorCodes::VaultAdminOnlyAuthority)]
    pub signer: Signer<'info>,

    // Akun vault admin yang akan diupdate
    #[account(mut)]
    pub vault_admin: Account<'info, VaultAdmin>,
}

// Struct context untuk update authority
#[derive(Accounts)]
pub struct UpdateAuthority<'info> {
    // Signer harus merupakan authority dari vault admin
    // @dev Only the authority can update the authority
    #[account(address = vault_admin.authority @ ErrorCodes::VaultAdminOnlyAuthority)]
    pub signer: Signer<'info>,

    // Akun vault admin yang akan diupdate
    #[account(mut)]
    pub vault_admin: Account<'info, VaultAdmin>,
}

// Struct context untuk update lookup table
#[derive(Accounts)]
pub struct UpdateLookupTable<'info> {
    // Authority yang harus ada dalam daftar auths atau merupakan PROTOCOL_INIT_AUTH
    #[account(constraint = vault_admin.auths.contains(&authority.key()) || authority.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::VaultAdminOnlyAuths)]
    pub authority: Signer<'info>,

    // Akun vault admin yang sudah ada
    #[account()]
    pub vault_admin: Account<'info, VaultAdmin>,

    // Akun vault metadata yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_metadata: Account<'info, VaultMetadata>,
}

// Struct context untuk update oracle
#[derive(Accounts)]
pub struct UpdateOracle<'info> {
    // Authority yang harus ada dalam daftar auths vault admin
    #[account(constraint = vault_admin.auths.contains(&authority.key()) @ ErrorCodes::VaultAdminOnlyAuths)]
    pub authority: Signer<'info>,

    // Akun vault admin yang sudah ada
    #[account()]
    pub vault_admin: Account<'info, VaultAdmin>,

    // Akun vault state yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // Akun vault config yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // Akun oracle baru yang akan digunakan
    #[account()]
    pub new_oracle: Account<'info, Oracle>,

    // Akun token reserve supply dari liquidity program (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Akun token reserve borrow dari liquidity program (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
}

// Struct context untuk update harga exchange
#[derive(Accounts)]
pub struct UpdateExchangePrices<'info> {
    // Akun vault state yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // Akun vault config yang sudah ada (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // Akun token reserve supply dari liquidity program (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Akun token reserve borrow dari liquidity program (verifikasi dilakukan di instruction logic)
    /// @dev Verification inside instruction logic
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
}

/***********************************|
|           User Context            |
|__________________________________*/

// Struct context untuk inisialisasi position user
#[derive(Accounts)]
#[instruction(vault_id: u16, next_position_id: u32)]
pub struct InitPosition<'info> {
    // Signer yang akan membayar biaya inisialisasi dan menerima NFT position
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun vault admin yang sudah ada
    pub vault_admin: Box<Account<'info, VaultAdmin>>,

    // Akun vault state yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // PDA position yang akan dibuat dengan seed vault_id dan next_position_id
    #[account(
        init,
        payer = signer,
        space = 8 + Position::INIT_SPACE,
        seeds = [POSITION_SEED, vault_id.to_le_bytes().as_slice(), next_position_id.to_le_bytes().as_slice()],
        bump,
    )]
    pub position: AccountLoader<'info, Position>,

    // Mint token position NFT yang akan dibuat dengan authority vault admin
    #[account(
        init,
        payer = signer,
        mint::authority = vault_admin.key(),
        mint::decimals = 0,
        seeds = [POSITION_MINT_SEED, vault_id.to_le_bytes().as_slice(), next_position_id.to_le_bytes().as_slice()],
        bump,
    )]
    pub position_mint: Box<InterfaceAccount<'info, Mint>>,

    // Token account untuk menyimpan NFT position yang dimiliki signer
    #[account(
        init,
        payer = signer,
        associated_token::mint = position_mint,
        associated_token::authority = signer.to_account_info(),
    )]
    pub position_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Metadata account PDA untuk NFT position
    /// CHECK: Metadata account PDA
    #[account(
        mut,
        seeds = [METAPLEX_METADATA_SEED, TOKEN_METADATA_PROGRAM_ID.as_ref(), position_mint.key().as_ref()],
        bump,
        seeds::program = TOKEN_METADATA_PROGRAM_ID,
    )]
    pub metadata_account: UncheckedAccount<'info>,

    // Program token interface untuk operasi token
    pub token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,

    // Sysvar instructions account untuk verifikasi
    /// CHECK: Sysvar Instructions account
    #[account(address = anchor_lang::solana_program::sysvar::instructions::ID)]
    pub sysvar_instruction: UncheckedAccount<'info>,

    // Program metaplex token metadata untuk membuat metadata NFT
    /// CHECK: Metaplex Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub metadata_program: UncheckedAccount<'info>,

    // Sysvar rent untuk menghitung biaya penyimpanan
    pub rent: Sysvar<'info, Rent>,
}

// Implementasi method untuk InitPosition
impl<'info> InitPosition<'info> {
    // Fungsi untuk menginisialisasi metadata token position
    pub fn initialize_token_metadata(&self, vault_id: u16) -> Result<()> {
        // Membuat nama metadata dengan format "jupiter vault {vault_id}"
        let metadata_name = format!("jupiter vault {}", vault_id);
        // Membuat simbol metadata dengan format "jv{vault_id}"
        let metadata_symbol = format!("jv{}", vault_id);
        // Membuat URI metadata dengan menggabungkan base URL dan vault_id
        let metadata_uri = JV_TOKEN_URI.to_owned() + &format!("{}.json", vault_id);

        // Setup signer seeds untuk PDA vault admin
        let signer_seeds: &[&[&[u8]]] = &[&[VAULT_ADMIN_SEED, &[self.vault_admin.bump]]];

        // Membuat CPI call ke metaplex token metadata program untuk membuat metadata
        CreateV1CpiBuilder::new(&self.metadata_program)
            // Mengatur metadata account
            .metadata(&self.metadata_account)
            // Mengatur mint account dan flag untuk mutable
            .mint(&self.position_mint.to_account_info(), false)
            // Mengatur authority metadata
            .authority(&self.vault_admin.to_account_info())
            // Mengatur update authority dan flag untuk mutable
            .update_authority(&self.vault_admin.to_account_info(), true)
            // Mengatur payer untuk biaya transaksi
            .payer(&self.signer.to_account_info())
            // Mengatur system program
            .system_program(&self.system_program)
            // Mengatur sysvar instructions
            .sysvar_instructions(&self.sysvar_instruction.to_account_info())
            // Mengatur SPL token program
            .spl_token_program(Some(&self.token_program.to_account_info()))
            // Mengatur token standard sebagai Fungible
            .token_standard(TokenStandard::Fungible)
            // Mengatur seller fee basis points ke 0
            .seller_fee_basis_points(0)
            // Mengatur print supply ke Zero
            .print_supply(PrintSupply::Zero)
            // Mengatur nama metadata
            .name(metadata_name.clone())
            // Mengatur simbol metadata
            .symbol(metadata_symbol.clone())
            // Mengatur URI metadata
            .uri(metadata_uri)
            // Mengatur desimal ke 0 (NFT)
            .decimals(0)
            // Melakukan invoke dengan signer seeds
            .invoke_signed(signer_seeds)?;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }
}

// Struct context untuk menutup position user
#[derive(Accounts)]
#[instruction(vault_id: u16, position_id: u32)]
pub struct ClosePosition<'info> {
    // Signer yang menutup position dan menerima kembali biaya penyimpanan
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun vault admin yang sudah ada
    pub vault_admin: Box<Account<'info, VaultAdmin>>,

    // Akun vault state yang akan diupdate (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // Akun vault config yang sudah ada (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,

    // Akun position yang akan ditutup dan biayanya dikembalikan ke signer
    #[account(mut, close = signer)]
    /// @dev Verification inside instruction logic
    pub position: AccountLoader<'info, Position>,

    // Mint token position NFT yang akan diburn (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub position_mint: Box<InterfaceAccount<'info, Mint>>,

    // Token account yang menyimpan NFT position (verifikasi dilakukan di instruction logic)
    #[account(mut)]
    /// @dev Verification inside instruction logic
    pub position_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Metadata account PDA untuk NFT position
    /// CHECK: Metadata account PDA
    #[account(
        mut,
        seeds = [METAPLEX_METADATA_SEED, TOKEN_METADATA_PROGRAM_ID.as_ref(), position_mint.key().as_ref()],
        bump,
        seeds::program = TOKEN_METADATA_PROGRAM_ID,
    )]
    pub metadata_account: UncheckedAccount<'info>,

    // Program token interface untuk operasi token
    pub token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk operasi token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program sistem untuk operasi akun
    pub system_program: Program<'info, System>,

    // Sysvar instructions account untuk verifikasi
    /// CHECK: Sysvar Instructions account
    #[account(address = anchor_lang::solana_program::sysvar::instructions::ID)]
    pub sysvar_instruction: UncheckedAccount<'info>,

    // Program metaplex token metadata untuk burn metadata NFT
    /// CHECK: Metaplex Token Metadata program
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub metadata_program: UncheckedAccount<'info>,
}

// Implementasi method untuk ClosePosition
impl<'info> ClosePosition<'info> {
    // Fungsi untuk memburn token, menutup token account, dan menutup metadata account
    // @dev burns token, closes token account, and closes metadata account
    pub fn burn_token_metadata(&self) -> Result<()> {
        // Setup signer seeds untuk PDA vault admin
        let signer_seeds: &[&[&[u8]]] = &[&[VAULT_ADMIN_SEED, &[self.vault_admin.bump]]];

        // Membuat CPI call ke metaplex token metadata program untuk burn metadata
        BurnV1CpiBuilder::new(&self.metadata_program)
            // Mengatur authority untuk burn
            .authority(&self.signer.to_account_info())
            // Mengatur metadata account yang akan diburn
            .metadata(&self.metadata_account.to_account_info())
            // Mengatur mint account
            .mint(&self.position_mint.to_account_info())
            // Mengatur system program
            .system_program(&self.system_program.to_account_info())
            // Mengatur sysvar instructions
            .sysvar_instructions(&self.sysvar_instruction.to_account_info())
            // Mengatur SPL token program
            .spl_token_program(&self.token_program.to_account_info())
            // Mengatur token account yang menyimpan NFT
            .token(&self.position_token_account.to_account_info())
            // Mengatur jumlah token yang diburn (1 untuk NFT)
            .amount(1)
            // Melakukan invoke dengan signer seeds
            .invoke_signed(signer_seeds)?;

        // Mengembalikan Ok jika berhasil
        Ok(())
    }
}

#[derive(Accounts)]
pub struct Operate<'info> {
    // Signer yang akan melakukan operasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Token account signer untuk supply token yang akan di-deposit ke vault
    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = supply_token,
        associated_token::authority = signer, // @dev supply happens at signer account
        associated_token::token_program = supply_token_program
    )]
    pub signer_supply_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Token account signer untuk borrow token yang akan dilunasi
    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = borrow_token,
        associated_token::authority = signer, // @dev payback happens at signer account
        associated_token::token_program = borrow_token_program
    )]
    pub signer_borrow_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Alamat penerima opsional untuk withdraw atau borrow
    #[account()]
    /// CHECK: This account is used as a destination for funds
    pub recipient: Option<AccountInfo<'info>>,

    // Token account penerima untuk borrow token yang akan diterima
    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = borrow_token,
        associated_token::authority = recipient, // @dev borrow happens at recipient account
        associated_token::token_program = borrow_token_program
    )]
    pub recipient_borrow_token_account: Option<Box<InterfaceAccount<'info, TokenAccount>>>,

    // Token account penerima untuk supply token yang akan di-withdraw
    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = supply_token,
        associated_token::authority = recipient, // @dev withdraw happens at recipient account
        associated_token::token_program = supply_token_program
    )]
    pub recipient_supply_token_account: Option<Box<InterfaceAccount<'info, TokenAccount>>>,

    // Konfigurasi vault yang akan menandatangani CPI ke liquidity program
    /// @dev mut because this PDA signs the CPI to liquidity program
    /// @dev verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,
    // State vault yang akan diupdate
    #[account(mut)]
    /// @dev verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // Mint account untuk supply token
    pub supply_token: Box<InterfaceAccount<'info, Mint>>,
    // Mint account untuk borrow token
    pub borrow_token: Box<InterfaceAccount<'info, Mint>>,

    // Oracle account untuk mendapatkan harga exchange
    /// CHECK: This account is used as a first oracle account and is verified in the instruction logic
    pub oracle: Box<Account<'info, Oracle>>,
    // @dev sources have been moved to remaining_accounts

    // Position account yang akan diupdate
    // @dev position init will be a separate instruction
    #[account(mut)]
    pub position: AccountLoader<'info, Position>,
    // Token account yang menyimpan NFT position
    /// @dev verification inside instruction logic
    pub position_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Tick account untuk tick saat ini dari posisi user
    #[account(mut)]
    // @dev The tick associated with current position of user.
    pub current_position_tick: AccountLoader<'info, Tick>,

    // Tick account untuk tick akhir setelah operasi
    #[account(mut)]
    pub final_position_tick: AccountLoader<'info, Tick>,

    // Tick ID liquidation account untuk tick saat ini
    // @dev This account should be associated with the existing position tick
    pub current_position_tick_id: AccountLoader<'info, TickIdLiquidation>,

    // Tick ID liquidation account untuk tick akhir
    #[account(mut)]
    // @dev This account should be associated with the new tick after operate
    pub final_position_tick_id: AccountLoader<'info, TickIdLiquidation>,

    // Branch account untuk tick baru yang akan dibuat jika belum ada
    // @dev this is the branch for the new tick, it should be created if it doesn't exits before operate call
    #[account(mut)]
    pub new_branch: AccountLoader<'info, Branch>,

    // Token reserve supply dari liquidity program
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev no verification of accounts here, as they are already handled in liquidity program,
    // Hence loading them as UncheckedAccount
    // No need to verify liquidity program key here, as it will be verified in liquidity program CPI call
    #[account(mut)]
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Token reserve borrow dari liquidity program
    #[account(mut)]
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Supply position vault di liquidity program
    // @dev This is current vault UserSupplyPosition and UserBorrowPosition PDA on liquidity program
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_supply_position_on_liquidity: AccountLoader<'info, UserSupplyPosition>,
    // Borrow position vault di liquidity program
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_borrow_position_on_liquidity: AccountLoader<'info, UserBorrowPosition>,

    // Rate model untuk supply token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub supply_rate_model: UncheckedAccount<'info>,
    // Rate model untuk borrow token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub borrow_rate_model: UncheckedAccount<'info>,

    // Token account vault untuk supply token
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_supply_token_account: UncheckedAccount<'info>,
    // Token account vault untuk borrow token
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_borrow_token_account: UncheckedAccount<'info>,

    // Claim account opsional untuk supply token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    #[account(mut)]
    pub supply_token_claim_account: Option<UncheckedAccount<'info>>,
    // Claim account opsional untuk borrow token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    #[account(mut)]
    pub borrow_token_claim_account: Option<UncheckedAccount<'info>>,

    // Liquidity PDA account yang memiliki otorisasi untuk transfer dana
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    // Program liquidity untuk melakukan CPI call
    /// CHECK: Safe as we are checking liquidity program key in instruction logic
    pub liquidity_program: UncheckedAccount<'info>,

    // Program oracle untuk melakukan CPI call
    /// CHECK: Safe as we are checking oracle program key in instruction logic
    pub oracle_program: AccountInfo<'info>,

    // Program token interface untuk supply token
    // These are system program and can not be mutated
    pub supply_token_program: Interface<'info, TokenInterface>,
    // Program token interface untuk borrow token
    pub borrow_token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
    // remaining_accounts[0..remaining_accounts_indices[0]] are oracle sources
    // remaining_accounts[remaining_accounts_indices[0]..remaining_accounts_indices[1]] are branch accounts
    // remaining_accounts[(remaining_accounts_indices[0] + remaining_accounts_indices[1])..remaining_accounts_indices[2]] are tick_has_debt_array accounts
}

impl<'info> Operate<'info> {
    // Fungsi untuk mendapatkan base accounts yang digunakan untuk operasi deposit
    // default base accounts are for deposit operations
    fn get_base_accounts(&self) -> OperateCpiAccounts<'info> {
        // Membuat struct OperateCpiAccounts dengan akun-akun untuk deposit
        OperateCpiAccounts {
            // Program liquidity untuk CPI call
            liquidity_program: self.liquidity_program.to_account_info(),
            // Vault config sebagai PDA yang menandatangani CPI
            protocol: self.vault_config.to_account_info(),
            // Liquidity PDA account
            liquidity: self.liquidity.to_account_info(),
            // Token reserve supply dari liquidity
            token_reserve: self.supply_token_reserves_liquidity.to_account_info(),

            // Vault supply token account
            vault: self.vault_supply_token_account.to_account_info(),

            // Supply position vault di liquidity
            user_supply_position: Some(self.vault_supply_position_on_liquidity.to_account_info()),
            // Borrow position vault di liquidity
            user_borrow_position: Some(self.vault_borrow_position_on_liquidity.to_account_info()),

            // Supply rate model
            rate_model: self.supply_rate_model.to_account_info(),

            // Tidak ada withdraw untuk deposit
            // @dev As this is deposit instruction, we are not withdrawing or borrowing or doing any claim
            // passing these as None
            withdraw_to_account: None,
            // Tidak ada borrow untuk deposit
            borrow_to_account: None,

            // Tidak ada borrow claim untuk deposit
            borrow_claim_account: None,
            // Tidak ada withdraw claim untuk deposit
            withdraw_claim_account: None,
            // Mint supply token
            mint: self.supply_token.to_account_info(),

            // Program token untuk supply token
            token_program: self.supply_token_program.to_account_info(),
            // Program associated token
            associated_token_program: self.associated_token_program.to_account_info(),
        }
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi deposit
    // @dev In deposit, the token in context is supply token, so we need to pass supply token accounts
    // Since in deposit there is no withdraw or borrow, we pass default withdraw and borrow to accounts
    pub fn get_deposit_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan base accounts yang sudah dikonfigurasi untuk deposit
        self.get_base_accounts()
    }

    // Fungsi untuk memeriksa apakah recipient memiliki withdraw account
    fn is_recipient_withdraw_account(&self) -> bool {
        // Mengembalikan true jika recipient ada dan recipient_supply_token_account ada
        self.recipient.is_some() && self.recipient_supply_token_account.is_some()
    }

    // Fungsi untuk memeriksa apakah recipient memiliki borrow account
    fn is_recipient_borrow_account(&self) -> bool {
        // Mengembalikan true jika recipient ada dan recipient_borrow_token_account ada
        self.recipient.is_some() && self.recipient_borrow_token_account.is_some()
    }

    // Fungsi untuk mendapatkan alamat penerima atau signer jika tidak ada penerima
    pub fn get_recipient(&self) -> Result<AccountInfo<'info>> {
        // Memeriksa apakah recipient ada
        if self.recipient.is_some() {
            // Mengembalikan recipient account info
            Ok(self.recipient.as_ref().unwrap().to_account_info())
        } else {
            // Mengembalikan signer account info jika tidak ada recipient
            Ok(self.signer.to_account_info())
        }
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi withdraw
    // @dev In withdraw, the token in context is supply token, so we need to pass supply token accounts
    // Since in withdraw there is no borrow, we pass default borrow to account
    // and respective withdraw at recipient account
    pub fn get_withdraw_accounts(&self, is_claim_type: bool) -> Result<OperateCpiAccounts<'info>> {
        // Mengambil base accounts sebagai starting point
        let mut base_accounts = self.get_base_accounts();

        // Mengatur withdraw_to_account berdasarkan apakah recipient memiliki withdraw account
        base_accounts.withdraw_to_account = if self.is_recipient_withdraw_account() {
            // Destination account untuk supply token ke recipient account
            Some(
                self.recipient_supply_token_account
                    .as_ref()
                    .ok_or(ErrorCodes::VaultRecipientWithdrawAccountRequired)?
                    .to_account_info(),
            )
        } else {
            // Jika recipient tidak ada, gunakan signer account sebagai penerima
            Some(self.signer_supply_token_account.to_account_info())
        };

        // Jika tipe transfer adalah CLAIM, tambahkan claim account
        if is_claim_type {
            // Mengambil supply token claim account
            let claim_account = self
                .supply_token_claim_account
                .as_ref()
                .ok_or(ErrorCodes::VaultClaimAccountRequired)?;

            // Mengatur withdraw_claim_account
            base_accounts.withdraw_claim_account = Some(claim_account.to_account_info());
        }

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk withdraw
        Ok(base_accounts)
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi payback
    // @dev In payback, the token in context is borrow token, so we need to pass borrow token accounts
    // Since in payback there is no withdraw or borrow, we pass default withdraw and borrow to accounts
    pub fn get_payback_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengambil base accounts sebagai starting point
        let mut base_accounts = self.get_base_accounts();

        // Mengubah vault ke borrow token account
        base_accounts.vault = self.vault_borrow_token_account.to_account_info();
        // Mengubah token_reserve ke borrow token reserves
        base_accounts.token_reserve = self.borrow_token_reserves_liquidity.to_account_info();
        // Mengubah rate_model ke borrow rate model
        base_accounts.rate_model = self.borrow_rate_model.to_account_info();
        // Mengubah mint ke borrow token
        base_accounts.mint = self.borrow_token.to_account_info();
        // Mengubah token_program ke borrow token program
        base_accounts.token_program = self.borrow_token_program.to_account_info();

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk payback
        base_accounts
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi borrow
    // @dev In borrow, the token in context is borrow token, so we need to pass borrow token accounts
    // Since in borrow there is no withdraw, we pass default withdraw to account
    // and respective borrow at vault account
    pub fn get_borrow_accounts(&self, is_claim_type: bool) -> Result<OperateCpiAccounts<'info>> {
        // Mengambil payback accounts sebagai starting point (sudah dikonfigurasi untuk borrow token)
        let mut base_accounts = self.get_payback_accounts();

        // Destination account untuk borrow token ke recipient account
        base_accounts.borrow_to_account = if self.is_recipient_borrow_account() {
            // Mengambil recipient borrow token account
            Some(
                self.recipient_borrow_token_account
                    .as_ref()
                    .ok_or(ErrorCodes::VaultRecipientBorrowAccountRequired)?
                    .to_account_info(),
            )
        } else {
            // Jika recipient tidak ada, gunakan signer account sebagai penerima
            Some(self.signer_borrow_token_account.to_account_info())
        };

        // Jika tipe transfer adalah CLAIM, tambahkan claim account
        if is_claim_type {
            // Mengambil borrow token claim account
            let claim_account = self
                .borrow_token_claim_account
                .as_ref()
                .ok_or(ErrorCodes::VaultClaimAccountRequired)?;

            // Mengatur borrow_claim_account
            base_accounts.borrow_claim_account = Some(claim_account.to_account_info());
        }

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk borrow
        Ok(base_accounts)
    }
}

#[derive(Accounts)]
pub struct Liquidate<'info> {
    // Signer yang akan melakukan liquidation
    #[account(mut)]
    pub signer: Signer<'info>,

    // Token account signer untuk borrow token yang akan dilunasi
    #[account(
        mut,
        associated_token::mint = borrow_token, // payback of borrow token
        associated_token::authority = signer, // Since payback of token is happening from signer account
        associated_token::token_program = borrow_token_program
    )]
    pub signer_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Alamat penerima yang akan menerima supply token dari liquidation
    #[account()]
    /// CHECK: This account is used as a destination for funds and is verified in the instruction logic
    pub to: AccountInfo<'info>,

    // Token account penerima untuk supply token yang akan di-withdraw
    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = supply_token, // withdraw of supply token
        associated_token::authority = to, // Since withdraw of token is happening at to account
        associated_token::token_program = supply_token_program
    )]
    pub to_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Konfigurasi vault yang akan menandatangani CPI ke liquidity program
    /// @dev mut because this PDA signs the CPI to liquidity program
    /// @dev verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,
    // State vault yang akan diupdate
    #[account(mut)]
    pub vault_state: AccountLoader<'info, VaultState>,

    // Mint account untuk supply token
    pub supply_token: Box<InterfaceAccount<'info, Mint>>,
    // Mint account untuk borrow token
    pub borrow_token: Box<InterfaceAccount<'info, Mint>>,

    // Oracle account untuk mendapatkan harga exchange
    // This is oracle PDA account for Fluid Oracle, for hop 0 like WETH/USD
    #[account()]
    /// CHECK: This account is used as a first oracle account and is verified in the instruction logic
    pub oracle: Box<Account<'info, Oracle>>,

    // Branch account untuk tick baru yang akan dibuat jika belum ada
    // @dev loading other branches in the remaining_accounts to save the stack usage
    // @notice this is the branch for the new tick, it should be created if it doesn't exits before liquidate call
    #[account(mut)]
    pub new_branch: AccountLoader<'info, Branch>,

    // Token reserve supply dari liquidity program
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev no verification of accounts here, as they are already handled in liquidity program,
    // Hence loading them as UncheckedAccount
    // No need to verify liquidity program key here, as it will be verified in liquidity program CPI call
    #[account(mut)]
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Token reserve borrow dari liquidity program
    #[account(mut)]
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Supply position vault di liquidity program
    // @dev This is current vault UserSupplyPosition and UserBorrowPosition PDA on liquidity program
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_supply_position_on_liquidity: AccountLoader<'info, UserSupplyPosition>,
    // Borrow position vault di liquidity program
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_borrow_position_on_liquidity: AccountLoader<'info, UserBorrowPosition>,

    // Rate model untuk supply token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub supply_rate_model: UncheckedAccount<'info>,
    // Rate model untuk borrow token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub borrow_rate_model: UncheckedAccount<'info>,

    // Claim account opsional untuk supply token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    #[account(mut)]
    pub supply_token_claim_account: Option<UncheckedAccount<'info>>,

    // Liquidity PDA account yang memiliki otorisasi untuk transfer dana
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    // Program liquidity untuk melakukan CPI call
    /// CHECK: Safe as we are checking liquidity program key in instruction logic
    pub liquidity_program: UncheckedAccount<'info>,

    // Token account vault untuk supply token
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_supply_token_account: UncheckedAccount<'info>,
    // Token account vault untuk borrow token
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_borrow_token_account: UncheckedAccount<'info>,

    // Program token interface untuk supply token
    // These are system program and can not be mutated
    pub supply_token_program: Interface<'info, TokenInterface>,
    // Program token interface untuk borrow token
    pub borrow_token_program: Interface<'info, TokenInterface>,
    // Program sistem untuk membuat akun
    pub system_program: Program<'info, System>,
    // Program associated token untuk membuat token account
    pub associated_token_program: Program<'info, AssociatedToken>,

    // Program oracle untuk melakukan CPI call
    /// CHECK: Safe as we are checking oracle program key in instruction logic
    pub oracle_program: AccountInfo<'info>,
    // remaining_accounts[0..remaining_accounts_indices[0]] are oracle sources
    // remaining_accounts[remaining_accounts_indices[0]..remaining_accounts_indices[1]] are branch accounts
    // remaining_accounts[(remaining_accounts_indices[0] + remaining_accounts_indices[1])..remaining_accounts_indices[2]] are tick data accounts
    // remaining_accounts[(remaining_accounts_indices[0] + remaining_accounts_indices[1] + remaining_accounts_indices[2])..remaining_accounts_indices[3]] are tick_has_debt_array accounts
}

impl<'info> Liquidate<'info> {
    // Fungsi untuk mendapatkan base accounts yang digunakan untuk operasi withdraw
    // Default base accounts are for withdraw operations
    fn get_base_accounts(&self) -> OperateCpiAccounts<'info> {
        // Membuat struct OperateCpiAccounts dengan akun-akun untuk withdraw
        OperateCpiAccounts {
            // Program liquidity untuk CPI call
            liquidity_program: self.liquidity_program.to_account_info(), // Liquidity program is calling contract in CPI
            // Vault config sebagai PDA yang menandatangani CPI
            protocol: self.vault_config.to_account_info(), // Since vault config is the PDA that signs the CPI
            // Liquidity PDA account
            liquidity: self.liquidity.to_account_info(), // Liquidity PDA account, which has auth to transfer funds from liquidity
            // Token reserve supply dari liquidity
            token_reserve: self.supply_token_reserves_liquidity.to_account_info(), // Supply token reserve account

            // Vault supply token account
            vault: self.vault_supply_token_account.to_account_info(), // Vault supply token account

            // Supply rate model
            rate_model: self.supply_rate_model.to_account_info(), // Supply rate model

            // Supply position vault di liquidity
            user_supply_position: Some(self.vault_supply_position_on_liquidity.to_account_info()), // Vault supply position on liquidity
            // Borrow position vault di liquidity
            user_borrow_position: Some(self.vault_borrow_position_on_liquidity.to_account_info()), // Vault borrow position on liquidity

            // Destination account untuk supply token ke penerima
            withdraw_to_account: Some(self.to_token_account.to_account_info()), // Destination account for supply token, here recipient account
            // Tidak ada borrow untuk liquidation
            borrow_to_account: None, // No borrow, so no borrow to account

            // Tidak ada borrow claim untuk liquidation
            borrow_claim_account: None,
            // Tidak ada withdraw claim untuk base accounts
            withdraw_claim_account: None,
            // Mint supply token
            mint: self.supply_token.to_account_info(),

            // Program token untuk supply token
            token_program: self.supply_token_program.to_account_info(), // Token program
            // Program associated token
            associated_token_program: self.associated_token_program.to_account_info(), // Associated token program
        }
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi withdraw dalam liquidation
    // @dev In withdraw, the token in context is supply token, so we need to pass supply token accounts
    // Since in withdraw there is no borrow, we pass default borrow to account
    // and respective withdraw at recipient account
    pub fn get_withdraw_accounts(&self, is_claim_type: bool) -> Result<OperateCpiAccounts<'info>> {
        // Mengambil base accounts sebagai starting point
        let mut base_accounts = self.get_base_accounts();

        // Jika tipe transfer adalah CLAIM, tambahkan claim account
        if is_claim_type {
            // Mengambil supply token claim account
            let claim_account = self
                .supply_token_claim_account
                .as_ref()
                .ok_or(ErrorCodes::VaultClaimAccountRequired)?;

            // Mengatur withdraw_claim_account
            base_accounts.withdraw_claim_account = Some(claim_account.to_account_info());
        }

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk withdraw
        Ok(base_accounts)
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi payback dalam liquidation
    // @dev In payback, the token in context is borrow token, so we need to pass borrow token accounts
    // Since in payback there is no withdraw or borrow, we pass default withdraw and borrow to accounts
    pub fn get_payback_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengambil base accounts sebagai starting point
        let mut base_accounts = self.get_base_accounts();

        // Mengubah vault ke borrow token account
        base_accounts.vault = self.vault_borrow_token_account.to_account_info();

        // Tidak ada withdraw untuk payback
        // @dev As this is payback instruction, we are not withdrawing or borrowing or doing any claim
        // passing these as None
        base_accounts.withdraw_to_account = None;

        // Mengubah token_reserve ke borrow token reserves
        base_accounts.token_reserve = self.borrow_token_reserves_liquidity.to_account_info();
        // Mengubah rate_model ke borrow rate model
        base_accounts.rate_model = self.borrow_rate_model.to_account_info();
        // Mengubah mint ke borrow token
        base_accounts.mint = self.borrow_token.to_account_info();
        // Mengubah token_program ke borrow token program
        base_accounts.token_program = self.borrow_token_program.to_account_info();

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk payback
        base_accounts
    }
}

// Struct context untuk operasi rebalance vault
#[derive(Accounts)]
pub struct Rebalance<'info> {
    // Signer yang akan melakukan rebalance dan membayar biaya transaksi
    #[account(mut)]
    pub rebalancer: Signer<'info>,

    // Token account rebalancer untuk supply token yang akan di-deposit atau di-withdraw
    #[account(
        init_if_needed,
        payer = rebalancer,
        associated_token::mint = supply_token,
        associated_token::authority = rebalancer,
        associated_token::token_program = supply_token_program
    )]
    pub rebalancer_supply_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Token account rebalancer untuk borrow token yang akan dilunasi atau dipinjam
    #[account(
        init_if_needed,
        payer = rebalancer,
        associated_token::mint = borrow_token,
        associated_token::authority = rebalancer,
        associated_token::token_program = borrow_token_program
    )]
    pub rebalancer_borrow_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Konfigurasi vault yang akan menandatangani CPI ke liquidity program
    #[account(
        mut,
        // Memastikan supply_token di vault_config sesuai dengan supply_token di context
        has_one = supply_token @ ErrorCodes::VaultInvalidSupplyMint,
        // Memastikan borrow_token di vault_config sesuai dengan borrow_token di context
        has_one = borrow_token @ ErrorCodes::VaultInvalidBorrowMint,
        // Memastikan rebalancer di vault_config sesuai dengan signer
        has_one = rebalancer @ ErrorCodes::VaultNotRebalancer
    )]
    /// @dev mut because this PDA signs the CPI to liquidity program
    /// @dev verification inside instruction logic
    pub vault_config: AccountLoader<'info, VaultConfig>,
    // State vault yang akan diupdate
    #[account(mut)]
    /// @dev verification inside instruction logic
    pub vault_state: AccountLoader<'info, VaultState>,

    // Mint account untuk supply token
    pub supply_token: Box<InterfaceAccount<'info, Mint>>,
    // Mint account untuk borrow token
    pub borrow_token: Box<InterfaceAccount<'info, Mint>>,

    // Token reserve supply dari liquidity program
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev no verification of accounts here, as they are already handled in liquidity program,
    // Hence loading them as UncheckedAccount
    // No need to verify liquidity program key here, as it will be verified in liquidity program CPI call
    #[account(mut)]
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
    // Token reserve borrow dari liquidity program
    #[account(mut)]
    pub borrow_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Supply position vault di liquidity program
    // @dev This is current vault UserSupplyPosition and UserBorrowPosition PDA on liquidity program
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_supply_position_on_liquidity: AccountLoader<'info, UserSupplyPosition>,
    // Borrow position vault di liquidity program
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_borrow_position_on_liquidity: AccountLoader<'info, UserBorrowPosition>,

    // Rate model untuk supply token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub supply_rate_model: UncheckedAccount<'info>,
    // Rate model untuk borrow token
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub borrow_rate_model: UncheckedAccount<'info>,

    // Liquidity PDA account yang memiliki otorisasi untuk transfer dana
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    // Program liquidity untuk melakukan CPI call
    /// CHECK: Safe as we are checking liquidity program key in instruction logic
    pub liquidity_program: UncheckedAccount<'info>,

    // Token account vault untuk supply token
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_supply_token_account: UncheckedAccount<'info>,
    // Token account vault untuk borrow token
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault_borrow_token_account: UncheckedAccount<'info>,

    // Program sistem untuk membuat akun
    // These are system program and can not be mutated
    pub system_program: Program<'info, System>,
    // Program token interface untuk supply token
    pub supply_token_program: Interface<'info, TokenInterface>,
    // Program token interface untuk borrow token
    pub borrow_token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat token account
    pub associated_token_program: Program<'info, AssociatedToken>,
}

// Implementasi method untuk struct Rebalance
impl<'info> Rebalance<'info> {
    // Fungsi untuk mendapatkan base accounts yang digunakan untuk operasi deposit
    pub fn get_base_accounts(&self) -> OperateCpiAccounts<'info> {
        // Membuat struct OperateCpiAccounts dengan akun-akun untuk deposit
        OperateCpiAccounts {
            // Program liquidity untuk CPI call
            liquidity_program: self.liquidity_program.to_account_info(), // Liquidity program is calling contract in CPI
            // Vault config sebagai PDA yang menandatangani CPI
            protocol: self.vault_config.to_account_info(), // Since vault config is the PDA that signs the CPI
            // Liquidity PDA account
            liquidity: self.liquidity.to_account_info(), // Liquidity PDA account, which has auth to transfer funds from liquidity
            // Token reserve supply dari liquidity
            token_reserve: self.supply_token_reserves_liquidity.to_account_info(), // Supply token reserve account

            // Vault supply token account
            vault: self.vault_supply_token_account.to_account_info(), // Vault supply token account

            // Supply rate model
            rate_model: self.supply_rate_model.to_account_info(), // Supply rate model

            // Supply position vault di liquidity
            user_supply_position: Some(self.vault_supply_position_on_liquidity.to_account_info()), // Vault supply position on liquidity
            // Borrow position vault di liquidity
            user_borrow_position: Some(self.vault_borrow_position_on_liquidity.to_account_info()), // Vault borrow position on liquidity

            // Tidak ada withdraw untuk deposit
            // @dev As this is rebalance deposit instruction, we are not withdrawing or borrowing or doing any claim
            // passing these as None
            withdraw_to_account: None, // No withdraw, so no withdraw to account
            // Tidak ada borrow untuk deposit
            borrow_to_account: None,   // No borrow, so no borrow to account

            // Tidak ada borrow claim untuk deposit
            borrow_claim_account: None,
            // Tidak ada withdraw claim untuk deposit
            withdraw_claim_account: None,
            // Mint supply token
            mint: self.supply_token.to_account_info(),

            // Program token untuk supply token
            token_program: self.supply_token_program.to_account_info(), // Token program
            // Program associated token
            associated_token_program: self.associated_token_program.to_account_info(), // Associated token program
        }
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi deposit
    // @dev In deposit, the token in context is supply token, so we need to pass supply token accounts
    // Since in deposit there is no withdraw or borrow, we pass default withdraw and borrow to accounts
    pub fn get_deposit_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan base accounts yang sudah dikonfigurasi untuk deposit
        self.get_base_accounts()
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi payback
    // @dev In payback, the token in context is borrow token, so we need to pass borrow token accounts
    // Since in payback there is no withdraw or borrow, we pass default withdraw and borrow to accounts
    pub fn get_payback_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengambil base accounts sebagai starting point
        let mut base_accounts = self.get_base_accounts();

        // Mengubah token_reserve ke borrow token reserves
        base_accounts.token_reserve = self.borrow_token_reserves_liquidity.to_account_info();
        // Mengubah vault ke borrow token account
        base_accounts.vault = self.vault_borrow_token_account.to_account_info();
        // Mengubah rate_model ke borrow rate model
        base_accounts.rate_model = self.borrow_rate_model.to_account_info();
        // Mengubah mint ke borrow token
        base_accounts.mint = self.borrow_token.to_account_info();
        // Mengubah token_program ke borrow token program
        base_accounts.token_program = self.borrow_token_program.to_account_info();

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk payback
        base_accounts
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi withdraw
    // @dev In withdraw, the token in context is supply token, so we need to pass supply token accounts
    // Since in withdraw there is no borrow, we pass default borrow to account
    // and respective withdraw at recipient account
    pub fn get_withdraw_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengambil base accounts sebagai starting point
        let mut base_accounts = self.get_base_accounts();

        // Mengatur withdraw_to_account ke rebalancer supply token account
        base_accounts.withdraw_to_account =
            Some(self.rebalancer_supply_token_account.to_account_info());

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk withdraw
        base_accounts
    }

    // Fungsi untuk mendapatkan akun-akun untuk operasi borrow
    // @dev In borrow, the token in context is borrow token, so we need to pass borrow token accounts
    // Since in borrow there is no withdraw, we pass default withdraw to account
    // and respective borrow at vault account
    pub fn get_borrow_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengambil payback accounts sebagai starting point (sudah dikonfigurasi untuk borrow token)
        let mut base_accounts = self.get_payback_accounts();

        // Mengatur borrow_to_account ke rebalancer borrow token account
        base_accounts.borrow_to_account =
            Some(self.rebalancer_borrow_token_account.to_account_info());

        // Mengembalikan base accounts yang sudah dikonfigurasi untuk borrow
        base_accounts
    }
}

/***********************************|
|      View Function Contexts     |
|__________________________________*/

// @dev All account should be loaded as readyOnly

// Struct context untuk view function mendapatkan harga exchange
#[derive(Accounts)]
pub struct GetExchangePrices<'info> {
    // State vault yang akan diambil harga exchange-nya
    pub vault_state: AccountLoader<'info, VaultState>,
    // Config vault yang berisi konfigurasi untuk perhitungan harga exchange
    pub vault_config: AccountLoader<'info, VaultConfig>,
    // Token reserve supply dari liquidity program untuk mendapatkan harga exchange supply
    pub supply_token_reserves: AccountLoader<'info, TokenReserve>,
    // Token reserve borrow dari liquidity program untuk mendapatkan harga exchange borrow
    pub borrow_token_reserves: AccountLoader<'info, TokenReserve>,
}
