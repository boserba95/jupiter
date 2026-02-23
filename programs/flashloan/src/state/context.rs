use anchor_lang::prelude::*;
use anchor_lang::solana_program::sysvar::instructions::ID as SYSVAR_INSTRUCTIONS_ID;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};

use crate::errors::ErrorCodes;
use crate::invokes::liquidity_layer::OperateCpiAccounts;
use crate::state::*;

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context inisialisasi admin flashloan
pub struct InitFlashloanAdmin<'info> {
    // Akun signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun PDA untuk menyimpan data admin flashloan yang diinisialisasi
    #[account(
        init,
        payer = signer,
        space = 8 + FlashloanAdmin::INIT_SPACE,
        seeds = [FLASHLOAN_ADMIN_SEED],
        bump,
    )]
    pub flashloan_admin: Account<'info, FlashloanAdmin>,

    // Program system untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update authority flashloan
pub struct UpdateAuthority<'info> {
    // Akun signer yang harus merupakan authority saat ini dari flashloan_admin
    #[account(address = flashloan_admin.authority @ ErrorCodes::FlashloanInvalidAuthority)]
    pub authority: Signer<'info>,

    // Akun PDA admin flashloan yang akan diperbarui authority-nya
    #[account(mut)]
    pub flashloan_admin: Account<'info, FlashloanAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context operasi protokol flashloan (pause/activate/set fee)
pub struct FlashloanProtocol<'info> {
    // Akun signer yang harus merupakan authority dari flashloan_admin
    #[account(address = flashloan_admin.authority @ ErrorCodes::FlashloanInvalidAuthority)]
    pub authority: Signer<'info>,

    // Akun PDA admin flashloan yang akan dioperasikan
    #[account(mut)]
    pub flashloan_admin: Account<'info, FlashloanAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context operasi flashloan (borrow dan payback)
pub struct Flashloan<'info> {
    // Akun signer yang melakukan operasi flashloan dan akan menerima/mengirim token
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun PDA admin flashloan dengan constraint has_one untuk memverifikasi liquidity_program
    #[account(mut, has_one = liquidity_program)]
    pub flashloan_admin: Account<'info, FlashloanAdmin>,

    // Akun token associated dengan signer untuk menerima token yang dipinjam
    #[account(
        init_if_needed,
        payer = signer,
        associated_token::mint = mint,
        associated_token::authority = signer, // @dev borrow happens at signer account
        associated_token::token_program = token_program
    )]
    pub signer_borrow_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Akun mint token yang akan dipinjam melalui flashloan
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun reserve token dari liquidity program untuk token yang dipinjam
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev no verification of accounts here, as they are already handled in liquidity program,
    // Hence loading them as UncheckedAccount
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub flashloan_token_reserves_liquidity: UncheckedAccount<'info>,

    // Akun posisi borrow dari liquidity program untuk melacak flashloan
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub flashloan_borrow_position_on_liquidity: UncheckedAccount<'info>,

    // Akun rate model dari liquidity program untuk perhitungan bunga
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub rate_model: UncheckedAccount<'info>,

    // Akun vault dari liquidity program untuk menyimpan token yang dipinjam
    #[account(mut)]
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub vault: UncheckedAccount<'info>,

    // Akun liquidity PDA dari liquidity program untuk operasi liquidity
    // Liquidity PDA, which will be used for all the liquidity operations
    /// CHECK: Safe as this will be verified in liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    // Akun program liquidity yang akan di-invoke melalui CPI
    /// CHECK: Safe, we check the address in the lending_admin PDA
    pub liquidity_program: UncheckedAccount<'info>,

    // Program token interface untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat/mengelola associated token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program system untuk operasi akun umum
    pub system_program: Program<'info, System>,

    // Akun sysvar instruction untuk memverifikasi instruksi dalam transaksi
    #[account(address = SYSVAR_INSTRUCTIONS_ID)]
    /// CHECK: Safe
    pub instruction_sysvar: AccountInfo<'info>,
}

// Implementasi method untuk struct Flashloan dengan lifetime 'info
impl<'info> Flashloan<'info> {
    // Fungsi untuk membuat akun-akun dasar yang digunakan untuk operasi borrow
    // default base accounts are for borrow operations
    fn get_base_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan struct OperateCpiAccounts dengan akun-akun yang dikonfigurasi
        OperateCpiAccounts {
            // Meneruskan liquidity_program ke OperateCpiAccounts
            liquidity_program: self.liquidity_program.to_account_info(),
            // Meneruskan flashloan_admin sebagai protocol ke OperateCpiAccounts
            protocol: self.flashloan_admin.to_account_info(),
            // Meneruskan liquidity ke OperateCpiAccounts
            liquidity: self.liquidity.to_account_info(),
            // Meneruskan flashloan_token_reserves_liquidity sebagai token_reserve ke OperateCpiAccounts
            token_reserve: self.flashloan_token_reserves_liquidity.to_account_info(),

            // Meneruskan vault ke OperateCpiAccounts
            vault: self.vault.to_account_info(),

            // Tidak ada user_supply_position karena ini operasi borrow
            user_supply_position: None,
            // Meneruskan flashloan_borrow_position_on_liquidity sebagai user_borrow_position
            user_borrow_position: Some(
                self.flashloan_borrow_position_on_liquidity
                    .to_account_info(),
            ),

            // Meneruskan rate_model ke OperateCpiAccounts
            rate_model: self.rate_model.to_account_info(),

            // Tidak ada withdraw_to_account karena ini operasi borrow
            withdraw_to_account: None, // None as we are borrowing and paying back to LL
            // Meneruskan signer_borrow_token_account sebagai borrow_to_account
            borrow_to_account: Some(self.signer_borrow_token_account.to_account_info()),

            // Tidak ada borrow_claim_account untuk operasi ini
            borrow_claim_account: None,
            // Tidak ada withdraw_claim_account untuk operasi ini
            withdraw_claim_account: None,

            // Meneruskan mint ke OperateCpiAccounts
            mint: self.mint.to_account_info(),
            // Meneruskan token_program ke OperateCpiAccounts
            token_program: self.token_program.to_account_info(),
            // Meneruskan associated_token_program ke OperateCpiAccounts
            associated_token_program: self.associated_token_program.to_account_info(),
        }
    }

    // Fungsi publik untuk mendapatkan akun-akun yang digunakan untuk operasi borrow
    pub fn get_borrow_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan base_accounts yang sudah dikonfigurasi untuk borrow
        self.get_base_accounts()
    }

    // Fungsi publik untuk mendapatkan akun-akun yang digunakan untuk operasi payback
    pub fn get_payback_accounts(&self) -> OperateCpiAccounts<'info> {
        // Membuat copy dari base_accounts untuk dimodifikasi
        let mut base_accounts = self.get_base_accounts();

        // Mengatur borrow_to_account menjadi None karena payback tidak perlu tujuan borrow
        base_accounts.borrow_to_account = None;

        // Mengembalikan base_accounts yang sudah dimodifikasi untuk payback
        base_accounts
    }
}
