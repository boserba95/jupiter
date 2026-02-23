use anchor_lang::prelude::*;
use std::collections::HashMap;

pub mod constants;
pub mod errors;
pub mod events;
pub mod invokes;
pub mod state;

use crate::constants::*;
use crate::errors::*;
use crate::events::*;
use crate::state::*;

use library::structs::AddressBool;
use library::token::check_for_token_extensions_only_mint;

// Mengkonfigurasi program ID untuk feature staging
#[cfg(feature = "staging")]
// Mendeklarasikan ID program untuk environment staging
declare_id!("68LHLkpgjAvo6Lgd9FT6KYEX4FWn1911EohSXxHYMFjc");

// Mengkonfigurasi program ID untuk feature non-staging (production)
#[cfg(not(feature = "staging"))]
// Mendeklarasikan ID program untuk environment production
declare_id!("jup7TthsMgcR9Y3L277b8Eo9uboVSmu1utkuXHNUKar");

// Macro untuk mendefinisikan modul program Anchor
#[program]
// Mendefinisikan modul lending_reward_rate_model yang berisi semua instruksi program
pub mod lending_reward_rate_model {
    // Mengimpor semua item dari parent scope (use super::*)
    use super::*;

    // Fungsi untuk menginisialisasi admin lending rewards dengan parameter konfigurasi
    pub fn init_lending_rewards_admin(
        // Context yang berisi akun-akun yang diperlukan untuk inisialisasi
        ctx: Context<InitLendingRewardsAdmin>,
        // Alamat pubkey authority yang akan mengelola lending rewards
        authority: Pubkey,
        // Alamat pubkey program lending yang akan digunakan
        lending_program: Pubkey,
    ) -> Result<()> {
        // Mendapatkan referensi mutable ke akun lending_rewards_admin
        let lending_rewards_admin = &mut ctx.accounts.lending_rewards_admin;

        // Memeriksa apakah authority atau lending_program adalah pubkey default (tidak valid)
        if authority == Pubkey::default() || lending_program == Pubkey::default() {
            // Mengembalikan error jika parameter tidak valid
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Mengatur authority dengan nilai yang diberikan
        lending_rewards_admin.authority = authority;
        // Mengatur lending_program dengan nilai yang diberikan
        lending_rewards_admin.lending_program = lending_program;
        // Menambahkan authority ke dalam daftar auths sebagai governance account
        lending_rewards_admin.auths.push(authority);
        // Mengatur bump seed dengan nilai dari context
        lending_rewards_admin.bump = ctx.bumps.lending_rewards_admin;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk memperbarui authority (pemilik) protokol lending rewards
    pub fn update_authority(
        // Context yang berisi akun-akun yang diperlukan untuk update authority
        context: Context<UpdateAuthority>,
        // Alamat pubkey authority baru yang akan diatur
        new_authority: Pubkey,
    ) -> Result<()> {
        // Memeriksa apakah signer adalah authority yang sah
        if context.accounts.authority.key() != context.accounts.lending_rewards_admin.authority {
            // Pengecekan tambahan keamanan di atas context.rs untuk memastikan
            // second check on top of context.rs to be extra sure
            // Mengembalikan error jika authority tidak valid
            return Err(ErrorCodes::OnlyAuthority.into());
        }

        // Memeriksa apakah new_authority adalah GOVERNANCE_MS yang diizinkan
        if new_authority != GOVERNANCE_MS {
            // Mengembalikan error jika new_authority bukan GOVERNANCE_MS
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Menyimpan authority lama untuk dihapus dari auths
        let old_authority = context.accounts.lending_rewards_admin.authority.clone();

        // Mengatur authority dengan new_authority
        context.accounts.lending_rewards_admin.authority = new_authority;

        // Membuat HashMap dari daftar auths yang ada dengan status true
        let mut auth_map: HashMap<Pubkey, bool> = context
            // Mengakses lending_rewards_admin dari context
            .accounts
            // Mengakses lending_rewards_admin
            .lending_rewards_admin
            // Mengakses auths dari lending_rewards_admin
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
        context.accounts.lending_rewards_admin.auths = auth_map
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

    // Fungsi untuk memperbarui status authority yang diizinkan
    pub fn update_auths(
        // Context yang berisi akun-akun yang diperlukan untuk update auths
        context: Context<UpdateAuths>,
        // Vector yang berisi pasangan alamat dan status boolean untuk setiap authority
        auth_status: Vec<AddressBool>,
    ) -> Result<()> {
        // Membuat HashMap dari daftar auths yang ada dengan status true
        let mut auth_map: HashMap<Pubkey, bool> = context
            // Mengakses lending_rewards_admin dari context
            .accounts
            // Mengakses lending_rewards_admin
            .lending_rewards_admin
            // Mengakses auths dari lending_rewards_admin
            .auths
            // Melakukan iterasi untuk setiap address dalam auths
            .iter()
            // Memetakan setiap address menjadi tuple (address, true)
            .map(|addr: &Pubkey| (*addr, true))
            // Mengumpulkan hasil menjadi HashMap
            .collect();

        // Membuat pubkey default untuk perbandingan
        let default_pubkey: Pubkey = Pubkey::default();
        // Mengambil authority dari lending_rewards_admin
        let authority = context.accounts.lending_rewards_admin.authority;

        // Melakukan iterasi untuk setiap auth_status yang diberikan
        for auth in auth_status.iter() {
            // Memeriksa apakah address adalah default pubkey atau authority dengan status false
            if auth.addr == default_pubkey || (auth.addr == authority && !auth.value) {
                // Mengembalikan error jika kondisi tidak valid
                return Err(ErrorCodes::InvalidParams.into());
            }

            // Memasukkan atau memperbarui status authority dalam auth_map
            auth_map.insert(auth.addr, auth.value);
        }

        // Memeriksa apakah auth_map kosong setelah update
        if auth_map.len() == 0 {
            // Mengembalikan error jika tidak ada authority yang tersisa
            return Err(ErrorCodes::InvalidParams.into());
        }

        // Memperbarui auths dengan hanya authority yang memiliki status true
        context.accounts.lending_rewards_admin.auths = auth_map
            // Mengkonversi HashMap menjadi iterator
            .into_iter()
            // Memfilter hanya entry dengan value true
            .filter(|(_, value)| *value)
            // Memetakan setiap entry menjadi address saja
            .map(|(addr, _)| addr)
            // Mengumpulkan hasil menjadi Vec<Pubkey>
            .collect();

        // Memeriksa apakah jumlah auths tidak melebihi batas maksimal
        if context.accounts.lending_rewards_admin.auths.len() > MAX_AUTH_COUNT {
            // Mengembalikan error jika jumlah auths terlalu banyak
            return Err(ErrorCodes::MaxAuthCountReached.into());
        }

        // Emit event LogUpdateAuths dengan auth_status yang diperbarui
        emit!(LogUpdateAuths {
            // Meneruskan auth_status ke event
            auth_status: auth_status.clone(),
        });

        // Mengembalikan Ok jika update berhasil
        Ok(())
    }

    // Fungsi untuk menginisialisasi lending rewards rate model untuk token tertentu
    pub fn init_lending_rewards_rate_model(
        // Context yang berisi akun-akun yang diperlukan untuk inisialisasi
        ctx: Context<InitLendingRewardsRateModel>,
    ) -> Result<()> {
        // Melakukan pengecekan token extensions hanya pada mint token
        // @dev check for token extensions during init for new rewards rate model
        check_for_token_extensions_only_mint(&ctx.accounts.mint)?;

        // Mendapatkan referensi mutable ke akun lending_rewards_rate_model
        let lending_rewards_rate_model = &mut ctx.accounts.lending_rewards_rate_model;

        // Mengatur mint dengan pubkey dari mint account
        lending_rewards_rate_model.mint = ctx.accounts.mint.key();
        // Mengatur bump seed dengan nilai dari context
        lending_rewards_rate_model.bump = ctx.bumps.lending_rewards_rate_model;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk menghentikan rewards pada lending rewards rate model
    pub fn stop_rewards(ctx: Context<LendingRewards>) -> Result<()> {
        // Memanggil method stop dari context accounts
        ctx.accounts.stop()
    }

    // Fungsi untuk memulai rewards pada lending rewards rate model
    pub fn start_rewards(
        // Context yang berisi akun-akun yang diperlukan untuk start rewards
        ctx: Context<LendingRewards>,
        // Jumlah total reward yang akan didistribusikan selama periode rewards
        reward_amount: u64,
        // Durasi periode rewards dalam detik
        duration: u64,
        // Timestamp Unix ketika rewards dimulai
        start_time: u64,
        // TVL awal untuk menentukan kapan rewards mulai dihitung
        start_tvl: u64,
    ) -> Result<()> {
        // Memanggil method start dari context accounts dengan parameter
        ctx.accounts
            .start(reward_amount, duration, start_time, start_tvl)
    }

    // Fungsi untuk membatalkan rewards yang sudah dalam antrian
    pub fn cancel_queued_rewards(ctx: Context<LendingRewards>) -> Result<()> {
        // Memanggil method cancel dari context accounts
        ctx.accounts.cancel()
    }

    // Fungsi untuk memasukkan rewards berikutnya ke dalam antrian
    pub fn queue_next_rewards(
        // Context yang berisi akun-akun yang diperlukan untuk queue next rewards
        ctx: Context<LendingRewards>,
        // Jumlah total reward untuk periode rewards berikutnya
        reward_amount: u64,
        // Durasi periode rewards berikutnya dalam detik
        duration: u64,
    ) -> Result<()> {
        // Memanggil method queue dari context accounts dengan parameter
        ctx.accounts.queue(reward_amount, duration)
    }

    // Fungsi untuk melakukan transisi ke rewards berikutnya
    pub fn transition_to_next_rewards(ctx: Context<TransitionToNextRewards>) -> Result<()> {
        // Memanggil method next dari context accounts
        ctx.accounts.next()
    }
}
