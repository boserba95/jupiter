use anchor_lang::prelude::*;
use std::collections::HashMap;

pub mod constants;
pub mod errors;
pub mod events;
pub mod helper;
pub mod modules;
pub mod state;

use crate::constants::GOVERNANCE_MS;
use crate::constants::{
    JUP_LEND_ACCOUNTS_COUNT, MAX_AUTH_COUNT, MAX_SOURCES, SINGLE_POOL_ACCOUNTS_COUNT,
};
use crate::errors::ErrorCodes;
use crate::events::*;
use crate::helper::get_hops_exchange_rate;
use crate::modules::jup_lend::validate_jup_lend_sources;
use crate::modules::single_pool::validate_single_pool_sources;
use crate::state::*;

use library::structs::AddressBool;

// Conditional compilation untuk staging environment
#[cfg(feature = "staging")]
// Mendeklarasikan program ID untuk staging environment
declare_id!("C59ahnV7xHuW1Q9E87yrYbCHMHaYnkqRdix8BfLp3vnk");

// Conditional compilation untuk production environment
#[cfg(not(feature = "staging"))]
// Mendeklarasikan program ID untuk production environment
declare_id!("jupnw4B6Eqs7ft6rxpzYLJZYSnrpRgPcr589n5Kv4oc");

// Macro untuk mendefinisikan modul program Anchor
#[program]
// Modul oracle yang berisi semua instruksi program
pub mod oracle {
    // Mengimpor semua item dari parent scope
    use super::*;

    // Fungsi untuk menginisialisasi oracle admin dengan authority awal
    pub fn init_admin(ctx: Context<InitAdmin>, authority: Pubkey) -> Result<()> {
        // Mengambil referensi mutable dari oracle_admin account
        let oracle_admin = &mut ctx.accounts.oracle_admin;

        // Memeriksa apakah authority adalah default pubkey (tidak valid)
        if authority == Pubkey::default() {
            // Mengembalikan error jika authority tidak valid
            return err!(ErrorCodes::InvalidParams);
        }

        // Mengatur authority utama dari oracle admin
        oracle_admin.authority = authority;
        // Menambahkan authority ke dalam daftar auths
        oracle_admin.auths.push(authority);

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk mengupdate daftar auth dengan status baru
    pub fn update_auths(
        // Context yang berisi account yang diperlukan untuk update auths
        context: Context<UpdateAuths>,
        // Vector yang berisi pasangan alamat dan status boolean untuk setiap auth
        auth_status: Vec<AddressBool>,
    ) -> Result<()> {
        // Mengambil referensi mutable dari oracle_admin account
        let oracle_admin = &mut context.accounts.oracle_admin;

        // Membuat HashMap dari daftar auths yang ada dengan status true
        let mut auth_map: HashMap<Pubkey, bool> = oracle_admin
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
            if auth.addr == default_pubkey || (auth.addr == oracle_admin.authority && !auth.value) {
                // Mengembalikan error jika validasi gagal
                return Err(ErrorCodes::OracleAdminInvalidParams.into());
            }

            // Mengupdate status auth dalam HashMap
            auth_map.insert(auth.addr, auth.value);
        }

        // Mengupdate daftar auths dengan hanya auth yang memiliki status true
        oracle_admin.auths = auth_map
            // Mengkonversi HashMap ke iterator
            .into_iter()
            // Memfilter hanya auth dengan status true
            .filter(|(_, value)| *value)
            // Mengambil hanya alamat (key) dari tuple
            .map(|(addr, _)| addr)
            // Mengumpulkan hasil ke dalam Vec
            .collect();

        // Memeriksa apakah jumlah auth melebihi batas maksimal
        if oracle_admin.auths.len() > MAX_AUTH_COUNT {
            // Mengembalikan error jika melebihi batas
            return Err(ErrorCodes::OracleAdminMaxAuthCountReached.into());
        }

        // Emit event untuk mencatat update auths
        emit!(LogUpdateAuths {
            // Meneruskan auth_status yang diupdate
            auth_status: auth_status.clone(),
        });

        // Mengembalikan Ok jika update berhasil
        Ok(())
    }

    // Fungsi untuk mengupdate authority utama oracle admin ke governance multisig
    pub fn update_authority(
        // Context yang berisi account yang diperlukan untuk update authority
        context: Context<UpdateAuthority>,
        // Alamat pubkey dari authority yang baru
        new_authority: Pubkey,
    ) -> Result<()> {
        // Memeriksa apakah signer adalah authority saat ini
        if context.accounts.authority.key() != context.accounts.oracle_admin.authority {
            // second check on top of context.rs to be extra sure
            // Mengembalikan error jika signer bukan authority
            return Err(ErrorCodes::OracleAdminOnlyAuthority.into());
        }

        // Memeriksa apakah new_authority adalah governance multisig
        if new_authority != GOVERNANCE_MS {
            // Mengembalikan error jika new_authority bukan governance multisig
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Menyimpan authority lama untuk dihapus dari daftar auths
        let old_authority = context.accounts.oracle_admin.authority.clone();

        // Mengatur authority baru
        context.accounts.oracle_admin.authority = new_authority;

        // Membuat HashMap dari daftar auths yang ada dengan status true
        let mut auth_map: HashMap<Pubkey, bool> = context
            // Mengambil referensi dari oracle_admin
            .accounts
            .oracle_admin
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
        context.accounts.oracle_admin.auths = auth_map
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

    // Fungsi untuk menginisialisasi konfigurasi oracle dengan daftar sumber harga
    pub fn init_oracle_config(
        // Context yang berisi account yang diperlukan untuk init oracle config
        ctx: Context<InitOracleConfig>,
        // Vector yang berisi daftar sumber harga yang akan dikonfigurasi
        sources: Vec<Sources>,
        // Nonce untuk derivasi PDA oracle account
        nonce: u16,
    ) -> Result<()> {
        // Memeriksa apakah jumlah sumber melebihi batas maksimal
        if sources.len() > MAX_SOURCES {
            // Mengembalikan error jika melebihi batas
            return err!(ErrorCodes::InvalidSourcesLength);
        }

        // Menginisialisasi index untuk iterasi
        let mut i = 0;

        // Loop untuk memvalidasi setiap sumber
        while i < sources.len() {
            // Mengambil referensi dari sumber pada index i
            let source = &sources[i];

            // Memeriksa apakah sumber valid
            if !source.is_valid() {
                // Mengembalikan error jika sumber tidak valid
                return err!(ErrorCodes::InvalidParams);
            }

            // restrict pyth, stake pool, msol pool, and jup lend source to have 1 divisor and 1 multiplier
            // Memeriksa apakah sumber adalah Pyth, StakePool, MsolPool, atau JupLend
            if source.source_type == SourceType::Pyth
                || source.source_type == SourceType::StakePool
                || source.source_type == SourceType::MsolPool
                || source.source_type == SourceType::JupLend
            {
                // Memeriksa apakah divisor dan multiplier adalah 1
                if source.divisor != 1 || source.multiplier != 1 {
                    // Mengembalikan error jika divisor atau multiplier tidak 1
                    return err!(ErrorCodes::InvalidPythSourceMultiplierAndDivisor);
                }
            }

            // single pool source must have three consecutive accounts with single pool source type
            // Memeriksa apakah sumber adalah single pool
            if source.is_single_pool_source() {
                // Memvalidasi 3 account berturut-turut untuk single pool
                validate_single_pool_sources(&sources[i..i + SINGLE_POOL_ACCOUNTS_COUNT])?;
                // Menambahkan index dengan SINGLE_POOL_ACCOUNTS_COUNT (3)
                i += SINGLE_POOL_ACCOUNTS_COUNT;
            } else if source.is_jup_lend_source() {
                // JupLend source must have four consecutive accounts
                // Memvalidasi 4 account berturut-turut untuk JupLend
                validate_jup_lend_sources(&sources[i..i + JUP_LEND_ACCOUNTS_COUNT])?;
                // Menambahkan index dengan JUP_LEND_ACCOUNTS_COUNT (4)
                i += JUP_LEND_ACCOUNTS_COUNT;
            } else {
                // Untuk sumber lainnya, hanya menambahkan index dengan 1
                i += 1;
            }
        }

        // Mengambil referensi mutable dari oracle account
        let oracle = &mut ctx.accounts.oracle;

        // Mengatur nonce untuk oracle
        oracle.nonce = nonce;
        // Mengatur daftar sumber untuk oracle
        oracle.sources = sources;
        // Mengatur bump seed untuk PDA derivation
        oracle.bump = ctx.bumps.oracle;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk mendapatkan exchange rate dengan flag operate (false)
    pub fn get_exchange_rate<'info>(ctx: Context<GetExchangeRate>, _nonce: u16) -> Result<u128> {
        // Menghitung dan mengembalikan exchange rate untuk operasi normal
        Ok(get_hops_exchange_rate(
            // Meneruskan daftar sumber dari oracle
            &ctx.accounts.oracle.sources,
            // Meneruskan remaining accounts untuk sumber harga
            ctx.remaining_accounts,
            // Flag false untuk operasi normal (bukan liquidate)
            Some(false),
        )?)
    }

    // Returns both exchange rates for 1. result param liquidate and 2. result param operate
    // Fungsi untuk mendapatkan kedua exchange rate (liquidate dan operate)
    pub fn get_both_exchange_rate<'info>(
        // Context yang berisi account oracle
        ctx: Context<GetExchangeRate>,
        // Nonce untuk validasi (tidak digunakan)
        _nonce: u16,
    ) -> Result<(u128, u128)> {
        // Mengembalikan tuple berisi exchange rate untuk liquidate dan operate
        Ok((
            // Menghitung exchange rate untuk liquidate (flag true)
            get_hops_exchange_rate(
                // Meneruskan daftar sumber dari oracle
                &ctx.accounts.oracle.sources,
                // Meneruskan remaining accounts untuk sumber harga
                ctx.remaining_accounts,
                // Flag true untuk operasi liquidate
                Some(true),
            )?,
            // Menghitung exchange rate untuk operate (flag false)
            get_hops_exchange_rate(
                // Meneruskan daftar sumber dari oracle
                &ctx.accounts.oracle.sources,
                // Meneruskan remaining accounts untuk sumber harga
                ctx.remaining_accounts,
                // Flag false untuk operasi normal
                Some(false),
            )?,
        ))
    }

    // @dev currently liquidate and operate uses same internal function, subject to change in future
    // Fungsi untuk mendapatkan exchange rate dengan flag liquidate (true)
    pub fn get_exchange_rate_liquidate<'info>(
        // Context yang berisi account oracle
        ctx: Context<GetExchangeRate>,
        // Nonce untuk validasi (tidak digunakan)
        _nonce: u16,
    ) -> Result<u128> {
        // Menghitung dan mengembalikan exchange rate untuk operasi liquidate
        Ok(get_hops_exchange_rate(
            // Meneruskan daftar sumber dari oracle
            &ctx.accounts.oracle.sources,
            // Meneruskan remaining accounts untuk sumber harga
            ctx.remaining_accounts,
            // Flag true untuk operasi liquidate
            Some(true),
        )?)
    }

    // Fungsi untuk mendapatkan exchange rate dengan flag operate (false)
    pub fn get_exchange_rate_operate<'info>(
        // Context yang berisi account oracle
        ctx: Context<GetExchangeRate>,
        // Nonce untuk validasi (tidak digunakan)
        _nonce: u16,
    ) -> Result<u128> {
        // Menghitung dan mengembalikan exchange rate untuk operasi normal
        Ok(get_hops_exchange_rate(
            // Meneruskan daftar sumber dari oracle
            &ctx.accounts.oracle.sources,
            // Meneruskan remaining accounts untuk sumber harga
            ctx.remaining_accounts,
            // Flag false untuk operasi normal (bukan liquidate)
            Some(false),
        )?)
    }
}
