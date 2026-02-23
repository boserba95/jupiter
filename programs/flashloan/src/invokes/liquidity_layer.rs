use anchor_lang::prelude::*;

use crate::errors::*;
use liquidity::state::TransferType;

// Mengimpor prelude dari anchor_lang untuk macro dan trait yang diperlukan
use anchor_lang::prelude::*;

// Mengimpor error codes dari parent module
use crate::errors::*;
// Mengimpor TransferType dari liquidity module
use liquidity::state::TransferType;

// Struct untuk parameter instruksi pre-operate ke liquidity program
pub struct PreOperateInstructionParams {
    // Pubkey dari mint token yang akan dioperasikan
    pub mint: Pubkey,
}

// Struct untuk parameter instruksi operate ke liquidity program
pub struct OperateInstructionParams {
    // Jumlah token yang akan di-supply (positif untuk supply, 0 untuk tidak ada)
    pub supply_amount: i128,
    // Jumlah token yang akan di-borrow (positif untuk borrow, negatif untuk payback)
    pub borrow_amount: i128,
    // Alamat pubkey akun tujuan untuk token yang di-borrow
    pub borrow_to: Pubkey,
    // Alamat pubkey akun tujuan untuk token yang di-withdraw
    pub withdraw_to: Pubkey,
}

// Struct untuk menyimpan akun-akun yang diperlukan untuk CPI ke liquidity program
pub struct OperateCpiAccounts<'info> {
    // Akun protocol dari liquidity program
    pub protocol: AccountInfo<'info>,
    // Akun program liquidity yang akan di-invoke
    pub liquidity_program: AccountInfo<'info>,
    // Akun liquidity state dari liquidity program
    pub liquidity: AccountInfo<'info>,
    // Akun token reserve untuk token yang dioperasikan
    pub token_reserve: AccountInfo<'info>,
    // Akun vault untuk menyimpan token yang di-supply
    pub vault: AccountInfo<'info>,
    // Akun opsional untuk user supply position
    pub user_supply_position: Option<AccountInfo<'info>>,
    // Akun opsional untuk user borrow position
    pub user_borrow_position: Option<AccountInfo<'info>>,
    // Akun rate model untuk perhitungan bunga
    pub rate_model: AccountInfo<'info>,
    // Akun opsional tujuan untuk token yang di-withdraw
    pub withdraw_to_account: Option<AccountInfo<'info>>,
    // Akun opsional tujuan untuk token yang di-borrow
    pub borrow_to_account: Option<AccountInfo<'info>>,
    // Akun token program untuk transfer token
    pub token_program: AccountInfo<'info>,
    // Akun opsional untuk borrow claim
    pub borrow_claim_account: Option<AccountInfo<'info>>,
    // Akun opsional untuk withdraw claim
    pub withdraw_claim_account: Option<AccountInfo<'info>>,
    // Akun mint token yang dioperasikan
    pub mint: AccountInfo<'info>,
    // Akun associated token program untuk membuat ATA jika diperlukan
    pub associated_token_program: AccountInfo<'info>,
}

// Implementasi method untuk struct OperateCpiAccounts dengan lifetime 'info
impl<'info> OperateCpiAccounts<'info> {
    // Fungsi untuk melakukan pre-operate CPI dengan signer (PDA)
    pub fn pre_operate_with_signer(
        // Referensi ke self (OperateCpiAccounts)
        &self,
        // Parameter instruksi pre-operate yang berisi mint
        params: PreOperateInstructionParams,
        // Signer seeds untuk PDA signing dalam format &[&[&[u8]]]
        signer_seeds: &[&[&[u8]]],
    ) -> Result<()> {
        // Mengkonversi liquidity_program menjadi AccountInfo untuk CPI
        let cpi_program: AccountInfo<'info> = self.liquidity_program.to_account_info();
        // Membuat struktur akun untuk pre-operate CPI
        let cpi_accounts = liquidity::cpi::accounts::PreOperate {
            // Meneruskan protocol account ke CPI
            protocol: self.protocol.clone(),
            // Meneruskan user_supply_position ke CPI (opsional)
            user_supply_position: self.user_supply_position.clone(),
            // Meneruskan user_borrow_position ke CPI (opsional)
            user_borrow_position: self.user_borrow_position.clone(),
            // Meneruskan token_reserve ke CPI
            token_reserve: self.token_reserve.clone(),
            // Meneruskan vault ke CPI
            vault: self.vault.clone(),
            // Meneruskan token_program ke CPI
            token_program: self.token_program.clone(),
            // Meneruskan liquidity ke CPI
            liquidity: self.liquidity.clone(),
            // Meneruskan associated_token_program ke CPI
            associated_token_program: self.associated_token_program.clone(),
        };

        // Membuat CPI context dengan signer seeds untuk PDA signing
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);

        // Melakukan CPI call ke liquidity::cpi::pre_operate dengan mint parameter
        let res: std::result::Result<(), Error> = liquidity::cpi::pre_operate(cpi_ctx, params.mint);

        // Melakukan pattern matching pada hasil CPI call
        match res {
            // Jika CPI berhasil, kembalikan Ok(())
            Ok(_) => Ok(()),
            // Jika CPI gagal, kembalikan error FlashloanCpiToLiquidityFailed
            Err(_) => err!(ErrorCodes::FlashloanCpiToLiquidityFailed),
        }
    }

    // Fungsi untuk melakukan operate CPI dengan signer (PDA)
    pub fn operate_with_signer(
        // Referensi ke self (OperateCpiAccounts)
        &self,
        // Parameter instruksi operate yang berisi supply/borrow amounts dan tujuan
        params: OperateInstructionParams,
        // Signer seeds untuk PDA signing dalam format &[&[&[u8]]]
        signer_seeds: &[&[&[u8]]],
    ) -> Result<(u64, u64)> {
        // Mengkonversi liquidity_program menjadi AccountInfo untuk CPI
        let cpi_program: AccountInfo<'info> = self.liquidity_program.to_account_info();
        // Membuat struktur akun untuk operate CPI
        let cpi_accounts = liquidity::cpi::accounts::Operate {
            // Meneruskan protocol account ke CPI
            protocol: self.protocol.clone(),
            // Meneruskan liquidity ke CPI
            liquidity: self.liquidity.clone(),
            // Meneruskan token_reserve ke CPI
            token_reserve: self.token_reserve.clone(),
            // Meneruskan vault ke CPI
            vault: self.vault.clone(),
            // Meneruskan user_supply_position ke CPI (opsional)
            user_supply_position: self.user_supply_position.clone(),
            // Meneruskan user_borrow_position ke CPI (opsional)
            user_borrow_position: self.user_borrow_position.clone(),
            // Meneruskan rate_model ke CPI
            rate_model: self.rate_model.clone(),
            // Meneruskan withdraw_to_account ke CPI (opsional)
            withdraw_to_account: self.withdraw_to_account.clone(),
            // Meneruskan borrow_to_account ke CPI (opsional)
            borrow_to_account: self.borrow_to_account.clone(),
            // Meneruskan borrow_claim_account ke CPI (opsional)
            borrow_claim_account: self.borrow_claim_account.clone(),
            // Meneruskan withdraw_claim_account ke CPI (opsional)
            withdraw_claim_account: self.withdraw_claim_account.clone(),
            // Meneruskan token_program ke CPI
            token_program: self.token_program.clone(),
            // Meneruskan mint ke CPI
            mint: self.mint.clone(),
            // Meneruskan associated_token_program ke CPI
            associated_token_program: self.associated_token_program.clone(),
        };

        // Membuat CPI context dengan signer seeds untuk PDA signing
        // Create the CPI context with signer seeds
        let cpi_ctx = CpiContext::new_with_signer(cpi_program, cpi_accounts, signer_seeds);

        // Melakukan CPI call ke liquidity::cpi::operate dengan parameter operasi
        let res: std::result::Result<liquidity::cpi::Return<(u64, u64)>, Error> =
            liquidity::cpi::operate(
                // Meneruskan CPI context
                cpi_ctx,
                // Meneruskan supply_amount (positif untuk supply, 0 untuk tidak ada)
                params.supply_amount,
                // Meneruskan borrow_amount (positif untuk borrow, negatif untuk payback)
                params.borrow_amount,
                // Meneruskan withdraw_to address
                params.withdraw_to,
                // Meneruskan borrow_to address
                params.borrow_to,
                // Meneruskan transfer type sebagai DIRECT
                TransferType::DIRECT,
            );

        // Melakukan pattern matching pada hasil CPI call
        match res {
            // Jika CPI berhasil, ekstrak dan kembalikan tuple (u64, u64)
            Ok(result) => Ok(result.get()),
            // Jika CPI gagal, kembalikan error FlashloanCpiToLiquidityFailed
            Err(_) => err!(ErrorCodes::FlashloanCpiToLiquidityFailed),
        }
    }
}
