use anchor_lang::prelude::*;
use anchor_lang::solana_program::pubkey::Pubkey;

mod constants;
mod errors;
mod events;
mod invokes;
mod state;
mod validate;

use crate::{constants::GOVERNANCE_MS, errors::ErrorCodes};
use events::*;
use state::*;

use invokes::liquidity_layer::{OperateInstructionParams, PreOperateInstructionParams};
use library::{structs::TokenTransferParams, token::transfer_spl_tokens};
use validate::{validate_flashloan, validate_flashloan_payback};

use library::math::{casting::*, safe_math::*};

// Mengkonfigurasi program ID untuk feature staging
#[cfg(feature = "staging")]
// Mendeklarasikan ID program untuk environment staging
declare_id!("aaae6RAZNe4wLgKkjKnJxqQ15B58yPUdcygDbTUpXo3");

// Mengkonfigurasi program ID untuk feature non-staging (production)
#[cfg(not(feature = "staging"))]
// Mendeklarasikan ID program untuk environment production
declare_id!("jupgfSgfuAXv4B6R2Uxu85Z1qdzgju79s6MfZekN6XS");

// Macro untuk mendefinisikan modul program Anchor
#[program]
// Mendefinisikan modul flashloan yang berisi semua instruksi program
pub mod flashloan {

    // Mengimpor semua item dari parent scope (use super::*)
    use super::*;

    // Bagian komentar untuk modul admin
    /***********************************|
    |           Admin Module             |
    |__________________________________*/

    // Fungsi untuk menginisialisasi admin flashloan dengan parameter konfigurasi
    pub fn init_flashloan_admin(
        // Context yang berisi akun-akun yang diperlukan untuk inisialisasi
        ctx: Context<InitFlashloanAdmin>,
        // Alamat pubkey authority yang akan mengelola flashloan
        authority: Pubkey,
        // Biaya flashloan dalam basis points
        flashloan_fee: u16,
        // Alamat pubkey program liquidity yang akan digunakan
        liquidity_program: Pubkey,
    ) -> Result<()> {
        // Mendapatkan referensi mutable ke akun flashloan_admin
        let flashloan_admin = &mut ctx.accounts.flashloan_admin;
        // Memanggil method init untuk menginisialisasi flashloan_admin dengan parameter
        flashloan_admin.init(
            // Meneruskan authority ke method init
            authority,
            // Meneruskan flashloan_fee ke method init
            flashloan_fee,
            // Meneruskan liquidity_program ke method init
            liquidity_program,
            // Meneruskan bump seed dari context ke method init
            ctx.bumps.flashloan_admin,
        )?;

        // Mengembalikan Ok jika inisialisasi berhasil
        Ok(())
    }

    // Fungsi untuk memperbarui authority (pemilik) protokol flashloan
    pub fn update_authority(
        // Context yang berisi akun-akun yang diperlukan untuk update authority
        context: Context<UpdateAuthority>,
        // Alamat pubkey authority baru yang akan diatur
        new_authority: Pubkey,
    ) -> Result<()> {
        // Memeriksa apakah signer adalah authority yang sah
        if context.accounts.authority.key() != context.accounts.flashloan_admin.authority {
            // Komentar untuk pengecekan tambahan keamanan di atas context.rs
            // second check on top of context.rs to be extra sure
            // Mengembalikan error jika authority tidak valid
            return Err(ErrorCodes::FlashloanInvalidAuthority.into());
        }

        // Memeriksa apakah new_authority adalah GOVERNANCE_MS yang diizinkan
        if new_authority != GOVERNANCE_MS {
            // Mengembalikan error jika new_authority bukan GOVERNANCE_MS
            return Err(ErrorCodes::FlashloanInvalidParams.into());
        }

        // Mengubah authority di flashloan_admin menjadi new_authority
        context.accounts.flashloan_admin.authority = new_authority;

        // Emit event LogUpdateAuthority dengan new_authority
        emit!(LogUpdateAuthority {
            // Meneruskan new_authority ke event
            new_authority: new_authority,
        });

        // Mengembalikan Ok jika update authority berhasil
        Ok(())
    }

    // Fungsi untuk menjeda (pause) protokol flashloan
    pub fn pause_protocol(ctx: Context<FlashloanProtocol>) -> Result<()> {
        // Mendapatkan referensi mutable ke akun flashloan_admin
        let flashloan_admin = &mut ctx.accounts.flashloan_admin;
        // Memanggil method pause_protocol untuk menjeda protokol
        flashloan_admin.pause_protocol()?;

        // Emit event PauseProtocol untuk menandakan protokol dijeda
        emit!(PauseProtocol {});

        // Mengembalikan Ok jika pause berhasil
        Ok(())
    }

    // Fungsi untuk mengaktifkan kembali protokol flashloan
    pub fn activate_protocol(ctx: Context<FlashloanProtocol>) -> Result<()> {
        // Mendapatkan referensi mutable ke akun flashloan_admin
        let flashloan_admin = &mut ctx.accounts.flashloan_admin;
        // Memanggil method activate_protocol untuk mengaktifkan protokol
        flashloan_admin.activate_protocol()?;

        // Emit event ActivateProtocol untuk menandakan protokol diaktifkan
        emit!(ActivateProtocol {});

        // Mengembalikan Ok jika aktivasi berhasil
        Ok(())
    }

    // Fungsi untuk mengatur biaya flashloan
    pub fn set_flashloan_fee(ctx: Context<FlashloanProtocol>, flashloan_fee: u16) -> Result<()> {
        // Mendapatkan referensi mutable ke akun flashloan_admin
        let flashloan_admin = &mut ctx.accounts.flashloan_admin;
        // Memanggil method set_flashloan_fee untuk mengatur biaya
        flashloan_admin.set_flashloan_fee(flashloan_fee)?;

        // Emit event SetFlashloanFee dengan nilai biaya baru
        emit!(SetFlashloanFee { flashloan_fee });

        // Mengembalikan Ok jika pengaturan biaya berhasil
        Ok(())
    }

    // Bagian komentar untuk modul flashloan
    /***********************************|
    |           Flashloan Module        |
    |__________________________________*/

    // Fungsi untuk meminjam token melalui flashloan
    pub fn flashloan_borrow(ctx: Context<Flashloan>, amount: u64) -> Result<()> {
        // Memvalidasi flashloan dengan amount yang diberikan
        validate_flashloan(&ctx, amount)?;

        // Memeriksa apakah protokol dalam status pause
        if ctx.accounts.flashloan_admin.is_paused() {
            // Mengembalikan error jika protokol sedang dijeda
            return Err(ErrorCodes::FlashloanPaused.into());
        }

        // Mendapatkan bump seed dan mengatur flashloan sebagai aktif dalam satu blok
        let bump = {
            // Mendapatkan referensi mutable ke flashloan_admin
            let flashloan_admin = &mut ctx.accounts.flashloan_admin;
            // Mengatur flashloan sebagai aktif dengan amount yang diberikan
            flashloan_admin.set_flashloan_as_active(amount)?;
            // Mengembalikan bump seed dari flashloan_admin
            flashloan_admin.bump
        };

        // Mendapatkan akun-akun yang diperlukan untuk operasi borrow
        let accounts = ctx.accounts.get_borrow_accounts();
        // Membuat signer seeds untuk PDA signing dengan FLASHLOAN_ADMIN_SEED dan bump
        let signer_seeds: &[&[&[u8]]] = &[&[FLASHLOAN_ADMIN_SEED, &[bump]]];

        // Memanggil operate_with_signer untuk melakukan operasi borrow di liquidity program
        accounts.operate_with_signer(
            // Membuat parameter operasi dengan supply_amount 0 dan borrow_amount positif
            OperateInstructionParams {
                // Supply amount adalah 0 karena ini operasi borrow
                supply_amount: 0,
                // Borrow amount adalah amount yang dikonversi ke i128 (positif untuk borrow)
                borrow_amount: amount.cast::<i128>()?, // borrow amount is positive
                // Withdraw to adalah liquidity address karena ini instruksi borrow
                withdraw_to: ctx.accounts.liquidity.key(), // withdraw to liquidity address itself, as this is borrow instruction
                // Borrow to adalah signer address untuk menerima token yang dipinjam
                borrow_to: ctx.accounts.signer.key(),      // borrow to happens at signer address
            },
            // Meneruskan signer seeds untuk PDA signing
            signer_seeds,
        )?;

        // Mengembalikan Ok jika borrow berhasil
        Ok(())
    }

    // Fungsi untuk membayar kembali flashloan beserta biaya
    pub fn flashloan_payback(ctx: Context<Flashloan>, amount: u64) -> Result<()> {
        // Mendapatkan jumlah flashloan aktif dari flashloan_admin
        let active_flashloan_amount = ctx.accounts.flashloan_admin.active_flashloan_amount;

        // Memvalidasi flashloan payback dengan active_flashloan_amount dan amount
        validate_flashloan_payback(active_flashloan_amount, amount)?;

        // Memeriksa apakah protokol dalam status pause
        if ctx.accounts.flashloan_admin.is_paused() {
            // Mengembalikan error jika protokol sedang dijeda
            return Err(ErrorCodes::FlashloanPaused.into());
        }

        // Menghitung jumlah yang harus dibayar termasuk biaya flashloan
        let amount_with_fee: u64 = ctx
            // Mengakses flashloan_admin dari context
            .accounts
            // Mengakses flashloan_admin
            .flashloan_admin
            // Memanggil method get_expected_payback_amount untuk menghitung total pembayaran
            .get_expected_payback_amount(amount)?;

        // Mendapatkan bump seed dari flashloan_admin
        let bump = ctx.accounts.flashloan_admin.bump;
        // Membuat signer seeds untuk PDA signing dengan FLASHLOAN_ADMIN_SEED dan bump
        let signer_seeds: &[&[&[u8]]] = &[&[FLASHLOAN_ADMIN_SEED, &[bump]]];
        // Mendapatkan akun-akun yang diperlukan untuk operasi payback
        let accounts = ctx.accounts.get_payback_accounts();

        // Memanggil pre_operate_with_signer untuk persiapan operasi payback
        // payback
        accounts.pre_operate_with_signer(
            // Membuat parameter pre-operate dengan mint yang digunakan
            PreOperateInstructionParams {
                // Meneruskan mint key untuk verifikasi
                mint: ctx.accounts.mint.key(),
            },
            // Meneruskan signer seeds untuk PDA signing
            signer_seeds,
        )?;

        // Mentransfer token termasuk biaya ke vault
        // Transfer the amount including fee to the vault
        transfer_spl_tokens(TokenTransferParams {
            // Mengatur akun sumber dari signer_borrow_token_account
            source: ctx.accounts.signer_borrow_token_account.to_account_info(),
            // Mengatur akun tujuan ke vault
            destination: ctx.accounts.vault.to_account_info(),
            // Mengatur authority adalah signer yang melakukan transfer
            authority: ctx.accounts.signer.to_account_info(),
            // Mengatur amount termasuk biaya flashloan
            amount: amount_with_fee,
            // Mengatur token_program untuk transfer
            token_program: ctx.accounts.token_program.to_account_info(),
            // Tidak ada signer seeds karena signer menandatangani langsung
            signer_seeds: None,
            // Mengatur mint untuk verifikasi transfer
            mint: ctx.accounts.mint.clone(),
        })?;

        // Memanggil operate_with_signer untuk melakukan operasi payback di liquidity program
        // Call operate for the payback in exact amounts
        accounts.operate_with_signer(
            // Membuat parameter operasi dengan supply_amount 0 dan borrow_amount negatif
            OperateInstructionParams {
                // Supply amount adalah 0 karena ini operasi payback borrow
                supply_amount: 0,
                // Borrow amount adalah negative dari active_flashloan_amount untuk payback
                borrow_amount: active_flashloan_amount.cast::<i128>()?.safe_mul(-1)?, // payback amount is negative
                // Withdraw to adalah liquidity PDA untuk default
                withdraw_to: ctx.accounts.liquidity.key(), // default withdraw_to will be liquidity PDA itself
                // Borrow to adalah liquidity PDA untuk default
                borrow_to: ctx.accounts.liquidity.key(), // default borrow_to will be liquidity PDA itself
            },
            // Meneruskan signer seeds untuk PDA signing
            signer_seeds,
        )?;

        // Mengatur flashloan sebagai tidak aktif setelah pembayaran berhasil
        {
            // Mendapatkan referensi mutable ke flashloan_admin
            let flashloan_admin = &mut ctx.accounts.flashloan_admin;
            // Memanggil method set_flashloan_as_inactive untuk menandai flashloan selesai
            flashloan_admin.set_flashloan_as_inactive()?;
        }

        // Mengembalikan Ok jika payback berhasil
        Ok(())
    }
}
