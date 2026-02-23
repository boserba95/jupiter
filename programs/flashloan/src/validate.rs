use anchor_lang::prelude::*;
use anchor_lang::solana_program::instruction::Instruction;
use anchor_lang::solana_program::sysvar::instructions::{
    load_current_index_checked, load_instruction_at_checked,
};
use solana_program::{instruction::get_stack_height, serialize_utils::read_u16};

use crate::constants;
use crate::errors::ErrorCodes;
use crate::state::context::Flashloan;

// Fungsi untuk memvalidasi parameter flashloan borrow
pub fn validate_flashloan(ctx: &Context<Flashloan>, amount: u64) -> Result<()> {
    // Memeriksa apakah amount lebih kecil dari jumlah minimum flashloan yang diizinkan
    if amount < constants::MIN_FLASHLOAN_AMOUNT {
        // Mengembalikan error jika amount di bawah minimum
        return Err(ErrorCodes::FlashloanInvalidParams.into());
    }

    // Mendapatkan referensi ke instruction sysvar account
    let ix_sysvar_account = &ctx.accounts.instruction_sysvar.to_account_info();
    // Memuat index instruksi saat ini dari sysvar dengan pengecekan
    let current_index = load_current_index_checked(ix_sysvar_account)?;
    // Memuat instruksi saat ini dari sysvar dengan pengecekan
    let current_ixs = load_instruction_at_checked(current_index as usize, ix_sysvar_account)?;

    // Memverifikasi bahwa instruksi saat ini berasal dari program flashloan
    // verify that the current instruction is from flashloan program
    if current_ixs.program_id != *ctx.program_id {
        // Mengembalikan error jika program_id tidak sesuai dengan program flashloan
        return Err(ErrorCodes::FlashloanInvalidParams.into());
    }

    // Memeriksa apakah tidak ada CPI call ke program flashloan (stack height harus <= 1)
    // No cpi calls are allowed to flashloan program
    if get_stack_height() > constants::FLASHLOAN_STACK_HEIGHT {
        // Mengembalikan error jika ada CPI call yang tidak diizinkan
        return Err(ErrorCodes::FlashloanCPICallNotAllowed.into());
    }

    // Memvalidasi bahwa ada instruksi payback yang sesuai dalam transaksi yang sama
    // Validate that there's a corresponding payback instruction in the same transaction
    validate_payback_instruction_exists(ctx, amount, current_index, ix_sysvar_account)?;

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memvalidasi keberadaan instruksi payback yang sesuai
fn validate_payback_instruction_exists(
    // Context yang berisi akun-akun flashloan
    ctx: &Context<Flashloan>,
    // Jumlah yang dipinjam melalui flashloan
    borrow_amount: u64,
    // Index instruksi borrow saat ini
    current_index: u16,
    // Referensi ke instruction sysvar account
    ix_sysvar_account: &AccountInfo,
) -> Result<()> {
    // Mendapatkan total jumlah instruksi dalam transaksi
    let total_instructions = get_instruction_count(ix_sysvar_account)?;

    // Menentukan posisi awal pencarian (setelah instruksi borrow saat ini)
    let search_start = current_index + 1;

    // Menginisialisasi flag untuk melacak apakah payback instruction ditemukan
    let mut payback_found = false;

    // Melakukan iterasi dari belakang ke depan untuk mencari instruksi payback
    for i in (search_start..total_instructions).rev() {
        // Mencoba memuat instruksi pada posisi i dengan pengecekan
        match load_instruction_at_checked(i as usize, ix_sysvar_account) {
            // Jika berhasil memuat instruksi
            Ok(instruction) => {
                // Memeriksa apakah instruksi berasal dari program flashloan
                if instruction.program_id != *ctx.program_id {
                    // Jika bukan dari program flashloan, lanjut ke instruksi berikutnya
                    continue;
                }

                // Memeriksa apakah instruksi adalah instruksi payback yang valid
                match is_flashloan_payback_instruction(&instruction, borrow_amount, ctx) {
                    // Jika instruksi adalah payback yang valid
                    Ok(true) => {
                        // Memeriksa apakah sudah ada payback instruction sebelumnya
                        payback_found = if payback_found {
                            // Jika sudah ada, kembalikan error multiple paybacks
                            return Err(ErrorCodes::FlashloanMultiplePaybacksFound.into());
                        } else {
                            // Jika belum ada, set flag payback_found menjadi true
                            true
                        };

                        // Lanjut ke instruksi berikutnya untuk memastikan tidak ada multiple paybacks
                        continue;
                    }

                    // Jika instruksi bukan payback yang valid
                    Ok(false) => {
                        // Throw error jika instruksi invalid ditemukan
                        // throw error if invalid instruction is found
                        return Err(ErrorCodes::FlashloanInvalidInstruction.into());
                    }

                    // Jika terjadi error saat memeriksa instruksi
                    Err(_) => {
                        // Mengembalikan error payback not found
                        return Err(ErrorCodes::FlashloanPaybackNotFound.into());
                    }
                }
            }

            // Jika gagal memuat instruksi
            Err(_) => {
                // Mengembalikan error payback not found
                return Err(ErrorCodes::FlashloanPaybackNotFound.into());
            }
        }
    }

    // Memeriksa apakah payback instruction ditemukan setelah loop selesai
    if !payback_found {
        // Mengembalikan error jika payback instruction tidak ditemukan
        return Err(ErrorCodes::FlashloanPaybackNotFound.into());
    }

    // Mengembalikan Ok jika payback instruction ditemukan
    Ok(())
}

// Fungsi untuk mendapatkan jumlah total instruksi dari instruction sysvar
fn get_instruction_count(ix_sysvar_account: &AccountInfo) -> Result<u16> {
    // Meminjam data dari instruction sysvar account untuk dibaca
    let data = ix_sysvar_account.try_borrow_data()?;

    // Menginisialisasi offset untuk membaca data
    let mut current: usize = 0;
    // Membaca u16 (2 byte) dari data sysvar yang merepresentasikan jumlah instruksi
    let count =
        read_u16(&mut current, &data).map_err(|_| ErrorCodes::FlashloanInvalidInstructionSysvar)?;

    // Mengembalikan jumlah instruksi dalam Ok
    Ok(count)
}

// Fungsi untuk memeriksa apakah instruksi adalah instruksi payback flashloan yang valid
fn is_flashloan_payback_instruction(
    // Referensi ke instruksi yang akan diperiksa
    instruction: &Instruction,
    // Jumlah yang diharapkan untuk payback
    expected_amount: u64,
    // Context yang berisi informasi flashloan
    ctx: &Context<Flashloan>,
) -> Result<bool> {
    // Memeriksa apakah panjang data instruksi adalah 16 byte (8 byte discriminator + 8 byte amount)
    // 8 bytes discriminator + 8 bytes amount
    if instruction.data.len() != 16 {
        // Mengembalikan false jika panjang data tidak sesuai
        return Ok(false);
    }

    // Mendapatkan semua account infos dari context
    let account_infos = ctx.accounts.to_account_infos();

    // Memeriksa apakah jumlah akun dalam instruksi sesuai dengan jumlah akun di context
    if instruction.accounts.len() != account_infos.len() {
        // Mengembalikan false jika jumlah akun tidak sesuai
        return Ok(false);
    }

    // Melakukan iterasi untuk memeriksa setiap akun
    for (i, account) in account_infos.iter().enumerate() {
        // Memeriksa apakah pubkey akun dalam instruksi sesuai dengan pubkey akun di context
        if instruction.accounts[i].pubkey == account.key() {
            // Jika sesuai, lanjut ke akun berikutnya
            continue;
        } else {
            // Jika tidak sesuai, mengembalikan false
            return Ok(false);
        }
    }

    // Mengekstrak discriminator (8 byte pertama) dari data instruksi
    let discriminator = &instruction.data[0..8];

    // Memeriksa apakah discriminator sesuai dengan FLASHLOAN_PAYBACK_DISCRIMINATOR
    if discriminator != constants::FLASHLOAN_PAYBACK_DISCRIMINATOR {
        // Mengembalikan false jika discriminator tidak sesuai
        return Ok(false);
    }

    // Mengekstrak 8 byte amount dari data instruksi (byte 8-16)
    let amount_bytes: [u8; 8] = instruction.data[8..16]
        // Mencoba mengkonversi slice menjadi array [u8; 8]
        .try_into()
        // Jika gagal, kembalikan error invalid instruction data
        .map_err(|_| ErrorCodes::FlashloanInvalidInstructionData)?;

    // Mengkonversi byte array menjadi u64 dengan format little-endian
    let instruction_amount = u64::from_le_bytes(amount_bytes);

    // Memeriksa apakah amount dalam instruksi sesuai dengan expected_amount
    if instruction_amount != expected_amount {
        // Mengembalikan false jika amount tidak sesuai
        return Ok(false);
    }

    // Mengembalikan true jika semua validasi berhasil
    Ok(true)
}

// Fungsi untuk memvalidasi parameter flashloan payback
pub fn validate_flashloan_payback(active_flashloan_amount: u64, amount: u64) -> Result<()> {
    // Memeriksa apakah amount lebih kecil dari jumlah minimum flashloan yang diizinkan
    if amount < constants::MIN_FLASHLOAN_AMOUNT {
        // Mengembalikan error jika amount di bawah minimum
        return Err(ErrorCodes::FlashloanInvalidParams.into());
    }

    // Memeriksa apakah amount yang dibayarkan sesuai dengan active_flashloan_amount
    if amount != active_flashloan_amount {
        // Mengembalikan error jika amount tidak sesuai dengan jumlah yang dipinjam
        return Err(ErrorCodes::FlashloanInvalidParams.into());
    }

    // Memeriksa apakah tidak ada CPI call ke program flashloan (stack height harus <= 1)
    // No cpi calls are allowed to flashloan program
    if get_stack_height() > constants::FLASHLOAN_STACK_HEIGHT {
        // Mengembalikan error jika ada CPI call yang tidak diizinkan
        return Err(ErrorCodes::FlashloanCPICallNotAllowed.into());
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}
