use anchor_lang::prelude::*;

use crate::errors::*;
use liquidity::state::TransferType;

// Struct untuk menyimpan parameter instruksi pre_operate ke liquidity program
pub struct PreOperateInstructionParams {
    // Alamat pubkey dari mint token yang akan di-operate
    pub mint: Pubkey,
}

// Struct untuk menyimpan parameter instruksi operate ke liquidity program
pub struct OperateInstructionParams {
    // Jumlah supply yang akan ditambahkan (positif) atau dikurangi (negatif)
    pub supply_amount: i128,
    // Jumlah borrow yang akan ditambahkan (positif) atau dikurangi (negatif)
    pub borrow_amount: i128,
    // Alamat pubkey penerima token saat melakukan borrow
    pub borrow_to: Pubkey,
    // Alamat pubkey penerima token saat melakukan withdraw
    pub withdraw_to: Pubkey,
    // Alamat pubkey dari mint token yang di-operate
    pub mint: Pubkey,
    // Tipe transfer (DIRECT atau CLAIM) untuk menentukan cara token dikirim
    pub transfer_type: Option<TransferType>,
}

// Struct untuk menyimpan semua account yang diperlukan untuk CPI ke liquidity program
pub struct OperateCpiAccounts<'info> {
    // Account info dari protocol yang mengelola liquidity
    pub protocol: AccountInfo<'info>,
    // Account info dari liquidity program yang akan di-invoke
    pub liquidity_program: AccountInfo<'info>,
    // Account info dari liquidity state yang menyimpan data global
    pub liquidity: AccountInfo<'info>,
    // Account info dari token reserve yang menyimpan token liquidity
    pub token_reserve: AccountInfo<'info>,
    // Account info dari vault yang melakukan operasi
    pub vault: AccountInfo<'info>,
    // Account info optional dari user supply position di liquidity
    pub user_supply_position: Option<AccountInfo<'info>>,
    // Account info optional dari user borrow position di liquidity
    pub user_borrow_position: Option<AccountInfo<'info>>,
    // Account info dari rate model yang menentukan interest rate
    pub rate_model: AccountInfo<'info>,
    // Account info optional dari akun penerima token saat withdraw
    pub withdraw_to_account: Option<AccountInfo<'info>>,
    // Account info optional dari akun penerima token saat borrow
    pub borrow_to_account: Option<AccountInfo<'info>>,
    // Account info dari SPL token program untuk transfer token
    pub token_program: AccountInfo<'info>,
    // Account info optional dari borrow claim account untuk menyimpan token borrow
    pub borrow_claim_account: Option<AccountInfo<'info>>,
    // Account info optional dari withdraw claim account untuk menyimpan token withdraw
    pub withdraw_claim_account: Option<AccountInfo<'info>>,
    // Account info dari mint token yang di-operate
    pub mint: AccountInfo<'info>,
    // Account info dari associated token program untuk membuat ATA
    pub associated_token_program: AccountInfo<'info>,
}

// Implementasi method untuk struct OperateCpiAccounts
impl<'info> OperateCpiAccounts<'info> {
    // Fungsi untuk melakukan pre_operate CPI ke liquidity program dengan signer seeds
    pub fn pre_operate_with_signer(
        // Referensi dari self (OperateCpiAccounts)
        &self,
        // Parameter instruksi pre_operate (mint token)
        params: PreOperateInstructionParams,
        // Signer seeds untuk derivasi PDA vault
        signer_seeds: &[&[&[u8]]],
        // Flag untuk menentukan apakah ini supply mint atau borrow mint
        is_supply_mint: bool,
    ) -> Result<()> {
        // Mengkonversi liquidity_program ke AccountInfo untuk CPI
        let cpi_program: AccountInfo<'info> = self.liquidity_program.to_account_info();
        // Membuat struct CPI accounts untuk pre_operate instruction
        let mut cpi_accounts = liquidity::cpi::accounts::PreOperate {
            // Meneruskan protocol account
            protocol: self.protocol.clone(),
            // Meneruskan user supply position account
            user_supply_position: self.user_supply_position.clone(),
            // Meneruskan user borrow position account
            user_borrow_position: self.user_borrow_position.clone(),
            // Meneruskan token reserve account
            token_reserve: self.token_reserve.clone(),
            // Meneruskan vault account
            vault: self.vault.clone(),
            // Meneruskan token program account
            token_program: self.token_program.clone(),
            // Meneruskan liquidity account
            liquidity: self.liquidity.clone(),
            // Meneruskan associated token program account
            associated_token_program: self.associated_token_program.clone(),
        };

        // Memeriksa apakah ini supply mint atau borrow mint
        if is_supply_mint {
            // Jika supply mint, set user_borrow_position menjadi None
            cpi_accounts.user_borrow_position = None;
        } else {
            // Jika borrow mint, set user_supply_position menjadi None
            cpi_accounts.user_supply_position = None;
        }

        // Membuat CPI context dengan signer seeds untuk PDA signing
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);

        // Melakukan CPI call ke liquidity::cpi::pre_operate dengan mint parameter
        let res: std::result::Result<(), Error> = liquidity::cpi::pre_operate(cpi_ctx, params.mint);

        // Melakukan pattern matching untuk menangani hasil CPI call
        match res {
            // Jika CPI berhasil, mengembalikan Ok
            Ok(_) => Ok(()),
            // Jika CPI gagal, mengembalikan error VaultCpiToLiquidityFailed
            Err(_) => err!(ErrorCodes::VaultCpiToLiquidityFailed),
        }
    }

    // Fungsi untuk melakukan operate CPI ke liquidity program dengan signer seeds
    pub fn operate_with_signer(
        // Referensi dari self (OperateCpiAccounts)
        &self,
        // Parameter instruksi operate (supply, borrow, addresses, transfer type)
        params: OperateInstructionParams,
        // Signer seeds untuk derivasi PDA vault
        signer_seeds: &[&[&[u8]]],
    ) -> Result<(u64, u64)> {
        // Mengkonversi liquidity_program ke AccountInfo untuk CPI
        let cpi_program: AccountInfo<'info> = self.liquidity_program.to_account_info();
        // Membuat struct CPI accounts untuk operate instruction
        let cpi_accounts = liquidity::cpi::accounts::Operate {
            // Meneruskan protocol account
            protocol: self.protocol.clone(),
            // Meneruskan liquidity account
            liquidity: self.liquidity.clone(),
            // Meneruskan token reserve account
            token_reserve: self.token_reserve.clone(),
            // Meneruskan vault account
            vault: self.vault.clone(),
            // Meneruskan user supply position account
            user_supply_position: self.user_supply_position.clone(),
            // Meneruskan user borrow position account
            user_borrow_position: self.user_borrow_position.clone(),
            // Meneruskan rate model account
            rate_model: self.rate_model.clone(),
            // Meneruskan withdraw to account (penerima token withdraw)
            withdraw_to_account: self.withdraw_to_account.clone(),
            // Meneruskan borrow to account (penerima token borrow)
            borrow_to_account: self.borrow_to_account.clone(),
            // Meneruskan borrow claim account (untuk claim borrow)
            borrow_claim_account: self.borrow_claim_account.clone(),
            // Meneruskan withdraw claim account (untuk claim withdraw)
            withdraw_claim_account: self.withdraw_claim_account.clone(),
            // Meneruskan token program account
            token_program: self.token_program.clone(),
            // Meneruskan associated token program account
            associated_token_program: self.associated_token_program.clone(),
            // Meneruskan mint account
            mint: self.mint.clone(),
        };

        // Membuat CPI context dengan signer seeds untuk PDA signing
        // Create the CPI context with signer seeds
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);

        // Melakukan CPI call ke liquidity::cpi::operate dengan parameter operasi
        let res: std::result::Result<liquidity::cpi::Return<(u64, u64)>, Error> =
            liquidity::cpi::operate(
                // Meneruskan CPI context
                cpi_ctx,
                // Meneruskan jumlah supply yang akan di-operate
                params.supply_amount,
                // Meneruskan jumlah borrow yang akan di-operate
                params.borrow_amount,
                // Meneruskan alamat penerima token withdraw
                params.withdraw_to,
                // Meneruskan alamat penerima token borrow
                params.borrow_to,
                // Meneruskan tipe transfer atau default ke DIRECT jika None
                params.transfer_type.unwrap_or(TransferType::DIRECT),
            );

        // Melakukan pattern matching untuk menangani hasil CPI call
        match res {
            // Jika CPI berhasil, mengekstrak dan mengembalikan hasil (u64, u64)
            Ok(result) => Ok(result.get()),
            // Jika CPI gagal, log error dan mengembalikan error VaultCpiToLiquidityFailed
            Err(e) => {
                // Menampilkan pesan error ke log program
                msg!("VaultCpiToLiquidityFailed with error: {:?}", e);
                // Mengembalikan error code VaultCpiToLiquidityFailed
                err!(ErrorCodes::VaultCpiToLiquidityFailed)
            }
        }
    }
}
