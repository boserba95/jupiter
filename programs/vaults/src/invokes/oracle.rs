use anchor_lang::prelude::*;

use crate::errors::ErrorCodes;

// Konstanta untuk jumlah desimal presisi output rate dari oracle (10^15)
pub const RATE_OUTPUT_DECIMALS: u32 = oracle::constants::RATE_OUTPUT_DECIMALS;

// Struct untuk menyimpan semua account yang diperlukan untuk CPI ke oracle program
pub struct OracleCpiAccounts<'info> {
    // Account info dari oracle program yang akan di-invoke
    pub oracle_program: AccountInfo<'info>,
    // Account info dari oracle yang berisi konfigurasi sumber harga
    pub oracle: AccountInfo<'info>,
    // Vector yang berisi account info sumber harga yang diperlukan untuk perhitungan exchange rate
    pub remaining_accounts: Vec<AccountInfo<'info>>,
}

/// Enum untuk menentukan tipe CPI call ke oracle yang akan digunakan
pub enum OracleCpiTarget {
    // Mengambil kedua exchange rate (liquidate dan operate)
    Both,
    // Mengambil exchange rate untuk operasi normal (operate)
    Operate,
    // Mengambil exchange rate untuk operasi liquidate
    Liquidate,
}

// Implementasi method untuk struct OracleCpiAccounts
impl<'info> OracleCpiAccounts<'info> {
    // Fungsi private untuk mendapatkan exchange rate dari oracle dengan tipe call yang ditentukan
    fn get_exchange_rate(&self, nonce: u16, call: OracleCpiTarget) -> Result<(u128, u128)> {
        // Mengkonversi oracle_program ke AccountInfo untuk CPI
        let cpi_program: AccountInfo<'info> = self.oracle_program.to_account_info();
        // Membuat struct CPI accounts untuk GetExchangeRate instruction
        let cpi_accounts = oracle::cpi::accounts::GetExchangeRate {
            // Meneruskan oracle account yang berisi konfigurasi sumber harga
            oracle: self.oracle.clone(),
        };
        // Mengkloning remaining_accounts untuk digunakan dalam CPI context
        let remaining_accounts = self.remaining_accounts.clone();

        // Membuat CPI context dengan remaining accounts untuk sumber harga
        // Create the CPI context with signer seeds
        let cpi_ctx: CpiContext<'_, '_, '_, '_, oracle::cpi::accounts::GetExchangeRate<'_>> =
            // Membuat CPI context baru dengan oracle program dan accounts
            CpiContext::new(cpi_program, cpi_accounts)
                // Menambahkan remaining accounts untuk sumber harga
                .with_remaining_accounts(remaining_accounts);

        // Melakukan pattern matching berdasarkan tipe CPI call yang diminta
        // https://github.com/solana-foundation/anchor/blob/master/tests/cpi-returns/programs/caller/src/lib.rs#L25
        match call {
            // Jika tipe call adalah Liquidate, ambil exchange rate untuk liquidate
            OracleCpiTarget::Liquidate => {
                // Melakukan CPI call ke oracle::cpi::get_exchange_rate_liquidate
                match oracle::cpi::get_exchange_rate_liquidate(cpi_ctx, nonce) {
                    // Jika berhasil, mengembalikan (liquidate_rate, 0)
                    Ok(result) => Ok((result.get(), 0)),
                    // Jika gagal, mengembalikan error VaultCpiToOracleFailed
                    Err(_) => err!(ErrorCodes::VaultCpiToOracleFailed),
                }
            }
            // Jika tipe call adalah Operate, ambil exchange rate untuk operasi normal
            OracleCpiTarget::Operate => {
                // Melakukan CPI call ke oracle::cpi::get_exchange_rate_operate
                match oracle::cpi::get_exchange_rate_operate(cpi_ctx, nonce) {
                    // Jika berhasil, mengembalikan (0, operate_rate)
                    Ok(result) =>  Ok((0, result.get())),
                    // Jika gagal, mengembalikan error VaultCpiToOracleFailed
                    Err(_) => err!(ErrorCodes::VaultCpiToOracleFailed),
                }
            }
            // Jika tipe call adalah Both, ambil kedua exchange rate sekaligus
            OracleCpiTarget::Both => {
                // Melakukan CPI call ke oracle::cpi::get_both_exchange_rate
                match oracle::cpi::get_both_exchange_rate(cpi_ctx, nonce) {
                    // Jika berhasil, mengembalikan (liquidate_rate, operate_rate)
                    Ok(result) => Ok(result.get()),
                    // Jika gagal, mengembalikan error VaultCpiToOracleFailed
                    Err(_) => err!(ErrorCodes::VaultCpiToOracleFailed),
                }
            }
        }
    }

    // Fungsi publik untuk mendapatkan exchange rate untuk operasi normal (operate)
    pub fn get_exchange_rate_operate(&self, nonce: u16) -> Result<u128> {
        // Memanggil get_exchange_rate dengan tipe Operate dan mengambil nilai kedua (operate_rate)
        Ok(self.get_exchange_rate(nonce, OracleCpiTarget::Operate)?.1)
    }

    // Fungsi publik untuk mendapatkan exchange rate untuk operasi liquidate
    pub fn get_exchange_rate_liquidate(&self, nonce: u16) -> Result<u128> {
        // Memanggil get_exchange_rate dengan tipe Liquidate dan mengambil nilai pertama (liquidate_rate)
        Ok(self.get_exchange_rate(nonce, OracleCpiTarget::Liquidate)?.0)
    }

    // Fungsi publik untuk mendapatkan kedua exchange rate (liquidate dan operate) sekaligus
    pub fn get_both_exchange_rate(&self, nonce: u16) -> Result<(u128, u128)> {
        // Memanggil get_exchange_rate dengan tipe Both dan mengembalikan tuple (liquidate_rate, operate_rate)
        self.get_exchange_rate(nonce, OracleCpiTarget::Both)
    }
}
