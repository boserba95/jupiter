use anchor_lang::prelude::*;

use crate::constants::{
    AVG_SLOT_TIME_IN_MILLISECONDS, DEFAULT_DIVISOR, DEFAULT_MULTIPLIER, JUP_LEND_ACCOUNTS_COUNT,
    MAX_AGE_LIQUIDATE, MAX_AGE_OPERATE, RATE_OUTPUT_DECIMALS, SINGLE_POOL_ACCOUNTS_COUNT,
};
use crate::errors::ErrorCodes;
use crate::modules::{
    read_chainlink_source, read_jup_lend_source, read_msol_pool_source, read_pyth_source,
    read_redstone_source, read_single_pool_source, read_stake_pool_source,
};
use crate::state::{SourceType, Sources};
use library::math::safe_math::SafeMath;
use library::math::u256::safe_multiply_divide;

// Struct untuk menyimpan daftar account sumber dan index informasi sumber
pub struct SourceAccounts<'info> {
    // Vector yang berisi account info dari sumber harga
    pub sources: Vec<AccountInfo<'info>>,
    // Index dari source_infos yang sesuai dengan sources ini
    pub source_info_index: usize,
}

// Fungsi untuk membaca harga dari sumber dan mengembalikan (harga, multiplier, divisor)
fn read_rate_from_source<'info>(
    // Vector yang berisi account info dari sumber harga
    source: Vec<AccountInfo<'info>>,
    // Informasi tentang sumber harga (tipe, invert, dll)
    source_info: Sources,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<(u128, u128, u128)> {
    // Melakukan pattern matching berdasarkan tipe sumber harga
    let price = match source_info.source_type {
        // Jika sumber adalah Pyth, baca dari account Pyth
        SourceType::Pyth => read_pyth_source(&source[0], is_liquidate)?.get()?,

        // Jika sumber adalah StakePool, baca dari account stake pool
        SourceType::StakePool => read_stake_pool_source(&source[0])?.get()?,

        // Jika sumber adalah MsolPool, baca dari account mSOL pool
        SourceType::MsolPool => read_msol_pool_source(&source[0])?.get()?,

        // Jika sumber adalah Redstone, baca dari account Redstone
        SourceType::Redstone => read_redstone_source(&source[0], is_liquidate)?.get()?,

        // Jika sumber adalah Chainlink, baca dari account Chainlink
        SourceType::Chainlink => read_chainlink_source(&source[0], is_liquidate)?.get()?,

        // Jika sumber adalah SinglePool, memerlukan 2 account (stake account dan mint account)
        SourceType::SinglePool => read_single_pool_source(&source[0], &source[1])?.get()?,

        // Jika sumber adalah JupLend, memerlukan 4 account (Lending, TokenReserve, RateModel, FTokenMint)
        SourceType::JupLend => {
            // Membaca dari 4 account JupLend
            read_jup_lend_source(&source[0], &source[1], &source[2], &source[3])?.get()?
        }

        // Jika tipe sumber tidak dikenali, kembalikan error
        #[allow(unreachable_patterns)]
        _ => {
            // Mengembalikan error untuk sumber yang tidak valid
            return err!(ErrorCodes::InvalidSource);
        }
    };

    // Mengembalikan harga yang sudah dibaca
    Ok(price)
}

// Fungsi untuk menghitung exchange rate untuk satu hop dalam path harga
fn get_exchange_rate_for_hop<'info>(
    // Vector yang berisi account info dari sumber harga
    source: Vec<AccountInfo<'info>>,
    // Informasi tentang sumber harga
    source_info: Sources,
    // Rate saat ini dari hop sebelumnya
    current_hop_rate: u128,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<u128> {
    // Membaca harga dari sumber dan mendapatkan (harga, multiplier, divisor)
    let (mut rate, multiplier, divisor) = read_rate_from_source(source, source_info, is_liquidate)?;

    // Mengalikan rate dengan multiplier dan membagi dengan divisor
    rate = rate.safe_mul(multiplier)?.saturating_div(divisor);

    // Memeriksa apakah rate lebih besar dari 0 dan invert flag adalah true
    if rate > 0 && source_info.invert {
        // Menginversi rate dengan formula: 10^(RATE_OUTPUT_DECIMALS * 2) / rate
        rate = 10u128.pow(RATE_OUTPUT_DECIMALS * 2).saturating_div(rate);
    }

    // Mengalikan rate dengan current_hop_rate dan membagi dengan 10^RATE_OUTPUT_DECIMALS
    rate = safe_multiply_divide(rate, current_hop_rate, 10u128.pow(RATE_OUTPUT_DECIMALS))?;

    // Mengembalikan rate yang sudah dihitung
    Ok(rate)
}

// Fungsi untuk memuat dan mengorganisir account sumber dari remaining_accounts
fn load_sources_from_remaining_accounts<'info>(
    // Vector yang berisi informasi tentang setiap sumber harga
    source_infos: &Vec<Sources>,
    // Array yang berisi semua account sumber yang tersisa
    remaining_accounts: &[AccountInfo<'info>],
) -> Result<Vec<SourceAccounts<'info>>> {
    // Memeriksa apakah jumlah remaining_accounts sesuai dengan jumlah source_infos
    if remaining_accounts.len() != source_infos.len() {
        // Mengembalikan error jika jumlah tidak sesuai
        return err!(ErrorCodes::InvalidParams);
    }

    // Membuat vector kosong untuk menyimpan daftar account sumber yang sudah diorganisir
    let mut source_accounts_list: Vec<SourceAccounts<'info>> = Vec::new();
    // Menginisialisasi index untuk iterasi
    let mut i = 0;

    // Loop untuk memproses setiap account sumber
    while i < remaining_accounts.len() {
        // Mengambil account pada index i
        let account = remaining_accounts[i].clone();

        // Memverifikasi bahwa account sumber valid dan sesuai dengan source_info
        source_infos[i].verify_source(&account)?;

        // Memeriksa apakah sumber adalah single pool (memerlukan 2 account)
        if source_infos[i].is_single_pool_source() {
            // Memeriksa apakah account berikutnya juga single pool source
            if !source_infos[i + 1].is_single_pool_source() {
                // Mengembalikan error jika account berikutnya bukan single pool source
                return err!(ErrorCodes::InvalidSource);
            }

            // Mengambil account berikutnya (mint account)
            let next_account = remaining_accounts[i + 1].clone();
            // Memverifikasi bahwa account berikutnya valid
            source_infos[i + 1].verify_source(&next_account)?;

            // Menambahkan kedua account ke dalam source_accounts_list
            source_accounts_list.push(SourceAccounts {
                // Menyimpan kedua account (stake account dan mint account)
                sources: vec![account, next_account],
                // Menyimpan index dari source_info yang sesuai
                source_info_index: i,
            });

            // Menambahkan index dengan SINGLE_POOL_ACCOUNTS_COUNT (2)
            i += SINGLE_POOL_ACCOUNTS_COUNT;
        } else if source_infos[i].is_jup_lend_source() {
            // Jika sumber adalah JupLend, memerlukan 4 account
            // Membuat vector dengan account pertama (Lending account)
            let mut jup_lend_accounts = vec![account];

            // Loop untuk mengambil 3 account berikutnya (TokenReserve, RateModel, FTokenMint)
            for j in 1..JUP_LEND_ACCOUNTS_COUNT {
                // Memeriksa apakah account pada index i+j adalah jup_lend_source
                if !source_infos[i + j].is_jup_lend_source() {
                    // Mengembalikan error jika bukan jup_lend_source
                    return err!(ErrorCodes::InvalidSource);
                }
                // Mengambil account pada index i+j
                let acc = remaining_accounts[i + j].clone();
                // Memverifikasi bahwa account valid
                source_infos[i + j].verify_source(&acc)?;
                // Menambahkan account ke dalam jup_lend_accounts
                jup_lend_accounts.push(acc);
            }

            // Menambahkan 4 account JupLend ke dalam source_accounts_list
            source_accounts_list.push(SourceAccounts {
                // Menyimpan 4 account JupLend
                sources: jup_lend_accounts,
                // Menyimpan index dari source_info yang sesuai
                source_info_index: i,
            });

            // Menambahkan index dengan JUP_LEND_ACCOUNTS_COUNT (4)
            i += JUP_LEND_ACCOUNTS_COUNT;
        } else {
            // Untuk sumber lainnya (Pyth, StakePool, MsolPool, Redstone, Chainlink), hanya 1 account
            // Menambahkan 1 account ke dalam source_accounts_list
            source_accounts_list.push(SourceAccounts {
                // Menyimpan 1 account
                sources: vec![account],
                // Menyimpan index dari source_info yang sesuai
                source_info_index: i,
            });

            // Menambahkan index dengan 1
            i += 1;
        }
    }

    // Mengembalikan daftar account sumber yang sudah diorganisir
    Ok(source_accounts_list)
}

// Fungsi untuk menghitung exchange rate melalui multiple hops (path harga)
pub fn get_hops_exchange_rate<'info>(
    // Vector yang berisi informasi tentang setiap sumber harga
    source_infos: &Vec<Sources>,
    // Array yang berisi semua account sumber yang tersisa
    remaining_accounts: &[AccountInfo<'info>],
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<u128> {
    // Menginisialisasi rate dengan 10^RATE_OUTPUT_DECIMALS (nilai awal 1 dalam format output)
    let mut rate: u128 = 10u128.pow(RATE_OUTPUT_DECIMALS);

    // Memuat dan mengorganisir account sumber dari remaining_accounts
    let source_accounts_list =
        load_sources_from_remaining_accounts(source_infos, remaining_accounts)?;

    // Loop untuk memproses setiap hop dalam path harga
    for source_account in source_accounts_list.iter() {
        // Menghitung exchange rate untuk hop ini
        rate = get_exchange_rate_for_hop(
            // Meneruskan account sumber untuk hop ini
            source_account.sources.clone(),
            // Meneruskan informasi sumber untuk hop ini
            source_infos[source_account.source_info_index].clone(),
            // Meneruskan rate saat ini dari hop sebelumnya
            rate,
            // Meneruskan flag liquidate
            is_liquidate,
        )?;

        // Memeriksa apakah rate adalah 0 (tidak valid)
        if rate == 0 {
            // Mengembalikan error jika rate adalah 0
            return err!(ErrorCodes::RateZero);
        }
    }

    // Mengembalikan rate akhir setelah semua hop diproses
    Ok(rate)
}

// Fungsi untuk memverifikasi bahwa publish time tidak terlalu lama/kadaluarsa
pub fn verify_publish_time<'info>(
    // Timestamp Unix ketika harga dipublikasikan
    publish_time: u64,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<()> {
    // Mengambil timestamp Unix saat ini dari blockchain
    let current_time = Clock::get()?.unix_timestamp as u64;

    // Memeriksa apakah ini operasi liquidate atau normal
    // @dev reverts if current_time < publish_time
    if is_liquidate.is_some() && is_liquidate.unwrap() {
        // Jika operasi liquidate, gunakan MAX_AGE_LIQUIDATE (2 jam)
        if current_time.safe_sub(publish_time)? > MAX_AGE_LIQUIDATE {
            // Mengembalikan error jika harga terlalu lama untuk liquidate
            return err!(ErrorCodes::PriceTooOld);
        }
    } else {
        // Jika operasi normal, gunakan MAX_AGE_OPERATE (10 menit)
        if current_time.safe_sub(publish_time)? > MAX_AGE_OPERATE {
            // Mengembalikan error jika harga terlalu lama untuk operasi normal
            return err!(ErrorCodes::PriceTooOld);
        }
    }

    // Mengembalikan Ok jika publish time valid
    Ok(())
}

// Fungsi untuk memverifikasi bahwa publish slot tidak terlalu lama/kadaluarsa
pub fn verify_publish_time_with_slot<'info>(
    // Slot ketika harga dipublikasikan
    publish_slot: u64,
    // Flag untuk menentukan apakah ini operasi liquidate atau normal
    is_liquidate: Option<bool>,
) -> Result<()> {
    // Mengambil slot saat ini dari blockchain
    let current_slot = Clock::get()?.slot;

    // Menghitung waktu yang telah berlalu dalam milidetik
    let time_elapsed = current_slot
        // Mengurangi publish_slot dari current_slot untuk mendapatkan selisih slot
        .safe_sub(publish_slot)?
        // Mengalikan dengan AVG_SLOT_TIME_IN_MILLISECONDS (400ms per slot)
        .safe_mul(AVG_SLOT_TIME_IN_MILLISECONDS)?
        // Membagi dengan 1000 untuk mengkonversi dari milidetik ke detik
        .safe_div(1000)?;

    // Memeriksa apakah ini operasi liquidate atau normal
    // @dev reverts if current_time < publish_time
    if is_liquidate.is_some() && is_liquidate.unwrap() {
        // Jika operasi liquidate, gunakan MAX_AGE_LIQUIDATE (2 jam)
        if time_elapsed > MAX_AGE_LIQUIDATE {
            // Mengembalikan error jika harga terlalu lama untuk liquidate
            return err!(ErrorCodes::PriceTooOld);
        }
    } else {
        // Jika operasi normal, gunakan MAX_AGE_OPERATE (10 menit)
        if time_elapsed > MAX_AGE_OPERATE {
            // Mengembalikan error jika harga terlalu lama untuk operasi normal
            return err!(ErrorCodes::PriceTooOld);
        }
    }

    // Mengembalikan Ok jika publish time valid
    Ok(())
}

// Fungsi untuk menghitung multiplier dan divisor berdasarkan exponent
pub fn get_multiplier_and_divisor(
    // Exponent dari harga (menunjukkan jumlah desimal)
    exponent: u32,
) -> (u128, u128) {
    // Melakukan pattern matching untuk menentukan multiplier dan divisor
    match exponent > RATE_OUTPUT_DECIMALS {
        // Jika exponent lebih besar dari RATE_OUTPUT_DECIMALS
        true => (
            // Multiplier adalah DEFAULT_MULTIPLIER (1)
            DEFAULT_MULTIPLIER,
            // Divisor adalah 10^(exponent - RATE_OUTPUT_DECIMALS)
            10u128.pow(exponent - RATE_OUTPUT_DECIMALS),
        ),
        // Jika exponent lebih kecil atau sama dengan RATE_OUTPUT_DECIMALS
        false => (
            // Multiplier adalah 10^(RATE_OUTPUT_DECIMALS - exponent)
            10u128.pow(RATE_OUTPUT_DECIMALS - exponent),
            // Divisor adalah DEFAULT_DIVISOR (1)
            DEFAULT_DIVISOR
        ),
    }
}
