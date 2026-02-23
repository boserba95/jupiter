use anchor_lang::prelude::*;
use anchor_lang::solana_program::{
    account_info::AccountInfo,
    instruction::{AccountMeta, Instruction},
    program::invoke,
};

use crate::errors::*;

// Fungsi untuk mendapatkan discriminator instruksi update_rate dari lending program
fn get_update_rate_discriminator() -> Vec<u8> {
    // discriminator = sha256("global:update_rate")[0..8]
    // Mengembalikan 8 byte pertama dari hash SHA256 dari string "global:update_rate"
    vec![24, 225, 53, 189, 72, 212, 225, 178]
}

// Struct untuk menyimpan akun-akun yang diperlukan untuk CPI ke lending program
pub struct UpdateRateAccounts<'info> {
    // Akun lending yang akan diperbarui harga exchange-nya (mutable)
    pub lending_account: AccountInfo<'info>,
    // Akun mint token yang akan diperbarui (readonly)
    pub mint: AccountInfo<'info>,
    // Akun mint fToken yang akan diperbarui (readonly)
    pub f_token_mint: AccountInfo<'info>,
    // Akun token reserve dari liquidity program untuk supply token (readonly)
    pub supply_token_reserves_liquidity: AccountInfo<'info>,
    // Akun rewards rate model untuk perhitungan rewards (readonly)
    pub rewards_rate_model: AccountInfo<'info>,
    // Akun program lending yang akan di-invoke melalui CPI
    pub lending_program: UncheckedAccount<'info>,
}

// Implementasi method untuk struct UpdateRateAccounts dengan lifetime 'info
impl<'info> UpdateRateAccounts<'info> {
    // Fungsi untuk melakukan CPI call ke lending program untuk update rate
    pub fn update_rate(&self) -> Result<()> {
        // Mengambil discriminator instruksi update_rate dari lending program
        let instruction_data = get_update_rate_discriminator();

        // Membuat vector yang berisi metadata akun-akun yang akan digunakan dalam CPI
        let account_metas = vec![
            // Akun lending yang mutable dan bukan signer
            // lending account (mutable)
            AccountMeta::new(*self.lending_account.key, false),
            // Akun mint yang readonly dan bukan signer
            // mint account (readonly)
            AccountMeta::new_readonly(*self.mint.key, false),
            // Akun f_token_mint yang readonly dan bukan signer
            // f_token_mint account (readonly)
            AccountMeta::new_readonly(*self.f_token_mint.key, false),
            // Akun supply_token_reserves_liquidity yang readonly dan bukan signer
            // supply_token_reserves_liquidity account (readonly)
            AccountMeta::new_readonly(*self.supply_token_reserves_liquidity.key, false),
            // Akun rewards_rate_model yang readonly dan bukan signer
            // rewards_rate_model account (readonly)
            AccountMeta::new_readonly(*self.rewards_rate_model.key, false),
        ];

        // Membuat struktur instruksi untuk CPI call ke lending program
        let instruction = Instruction {
            // Mengatur program_id dengan pubkey dari lending_program
            program_id: *self.lending_program.key,
            // Mengatur accounts dengan account_metas yang sudah dibuat
            accounts: account_metas,
            // Mengatur data dengan instruction_data (discriminator)
            data: instruction_data,
        };

        // Melakukan CPI call ke lending program dengan invoke
        invoke(
            // Meneruskan instruction yang sudah dibuat
            &instruction,
            // Meneruskan slice dari AccountInfo yang akan digunakan dalam CPI
            &[
                // Meneruskan lending_account untuk CPI
                self.lending_account.clone(),
                // Meneruskan mint untuk CPI
                self.mint.clone(),
                // Meneruskan f_token_mint untuk CPI
                self.f_token_mint.clone(),
                // Meneruskan supply_token_reserves_liquidity untuk CPI
                self.supply_token_reserves_liquidity.clone(),
                // Meneruskan rewards_rate_model untuk CPI
                self.rewards_rate_model.clone(),
            ],
        )
        // Melakukan mapping error jika CPI gagal menjadi ErrorCodes::CpiToLendingProgramFailed
        .map_err(|_| ErrorCodes::CpiToLendingProgramFailed.into())
    }
}
