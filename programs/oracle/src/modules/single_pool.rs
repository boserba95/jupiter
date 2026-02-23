use anchor_lang::prelude::*;
#[allow(deprecated)]
use anchor_lang::solana_program::{
    account_info::AccountInfo, program::get_return_data, program_pack::Pack,
};
use solana_program::program::invoke;
#[allow(deprecated)]
use solana_program::{
    borsh0_10::try_from_slice_unchecked,
    stake::instruction::get_minimum_delegation,
    stake::program::id as stake_program_id,
    stake::state::{Stake, StakeStateV2},
};
use spl_single_pool::{find_pool_address, find_pool_mint_address, find_pool_stake_address};
use spl_token::state::Mint;

use crate::constants::{FACTOR, LAMPORTS_PER_SOL, SINGLE_POOL_ACCOUNTS_COUNT};
use crate::errors::ErrorCodes;
use crate::state::{Price, Sources};
use library::math::casting::Cast;
use library::math::safe_math::SafeMath;

// Fungsi untuk mengambil minimum delegation dari stake program melalui CPI
fn fetch_minimum_delegation_via_cpi() -> Result<u64> {
    // Membuat instruksi untuk mendapatkan minimum delegation dari stake program
    let ix = get_minimum_delegation();

    // Melakukan invoke CPI ke stake program tanpa passing account (hanya instruksi)
    invoke(&ix, &[])?;

    // Memeriksa apakah ada return data dari CPI call
    if let Some((pid, data)) = get_return_data() {
        // Memeriksa apakah program ID adalah stake program dan data minimal 8 bytes
        if pid != stake_program_id() || data.len() < 8 {
            // Mengembalikan error jika return params tidak valid
            return err!(ErrorCodes::InvalidStakePoolReturnParams);
        }

        // Membuat buffer 8 bytes untuk menyimpan data minimum delegation
        let mut buf = [0u8; 8];
        // Menyalin 8 byte pertama dari data ke buffer
        buf.copy_from_slice(&data[..8]);
        // Mengkonversi buffer dari little-endian bytes ke u64 dan mengembalikannya
        Ok(u64::from_le_bytes(buf))
    } else {
        // Mengembalikan error jika tidak ada return data dari CPI
        err!(ErrorCodes::CpiToStakeProgramFailed)
    }
}

// Fungsi untuk memvalidasi bahwa 3 account single pool berturut-turut valid
pub fn validate_single_pool_sources(sources: &[Sources]) -> Result<()> {
    // Memeriksa apakah jumlah sumber adalah SINGLE_POOL_ACCOUNTS_COUNT (3)
    if sources.len() != SINGLE_POOL_ACCOUNTS_COUNT {
        // Mengembalikan error jika jumlah sumber tidak sesuai
        return err!(ErrorCodes::InvalidSourcesLength);
    }

    // Mengambil referensi dari sumber pertama (stake account source)
    let stake_account_source = &sources[0];
    // Memeriksa apakah stake account source valid (pubkey, divisor, multiplier tidak 0, dll)
    if !stake_account_source.is_valid() {
        // Mengembalikan error jika stake account source tidak valid
        return err!(ErrorCodes::InvalidParams);
    }

    // Memeriksa apakah tipe sumber adalah single pool
    if !stake_account_source.is_single_pool_source() {
        // Mengembalikan error jika tipe sumber bukan single pool
        return err!(ErrorCodes::InvalidSource);
    }

    // Mengambil referensi dari sumber kedua (mint source)
    let mint_source = &sources[1];
    // Memeriksa apakah tipe sumber adalah single pool
    if !mint_source.is_single_pool_source() {
        // Mengembalikan error jika tipe sumber bukan single pool
        return err!(ErrorCodes::InvalidSource);
    }

    // Memeriksa apakah mint source valid (pubkey, divisor, multiplier tidak 0, dll)
    if !mint_source.is_valid() {
        // Mengembalikan error jika mint source tidak valid
        return err!(ErrorCodes::InvalidParams);
    }

    // Mengambil referensi dari sumber ketiga (stake program source)
    let stake_program_source = &sources[2];
    // Memeriksa apakah source pubkey adalah stake program ID
    if stake_program_source.source != stake_program_id() {
        // Mengembalikan error jika source bukan stake program
        return err!(ErrorCodes::InvalidSource);
    }

    // Memeriksa apakah tipe sumber adalah single pool
    if !stake_program_source.is_single_pool_source() {
        // Mengembalikan error jika tipe sumber bukan single pool
        return err!(ErrorCodes::InvalidSource);
    }

    // Memeriksa apakah stake program source valid (pubkey, divisor, multiplier tidak 0, dll)
    if !stake_program_source.is_valid() {
        // Mengembalikan error jika stake program source tidak valid
        return err!(ErrorCodes::InvalidParams);
    }

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}

// Fungsi untuk memvalidasi bahwa stake account dan mint account sesuai dengan voter pubkey
fn validate_stake_and_mint_accounts(
    // Alamat pubkey dari voter yang mendelegasikan stake
    voter_pubkey: Pubkey,
    // Account info dari single pool stake account
    single_pool_stake_account: &AccountInfo,
    // Account info dari single pool mint account
    single_pool_mint: &AccountInfo,
) -> Result<()> {
    // Mengambil program ID dari spl_single_pool
    let program_id = spl_single_pool::id();
    // Menghitung expected pool address berdasarkan program ID dan voter pubkey
    let pool = find_pool_address(&program_id, &voter_pubkey);
    // Menghitung expected stake account address berdasarkan program ID dan pool address
    let expected_stake = find_pool_stake_address(&program_id, &pool);
    // Menghitung expected mint account address berdasarkan program ID dan pool address
    let expected_mint = find_pool_mint_address(&program_id, &pool);

    // Memeriksa apakah stake account yang diberikan sesuai dengan expected stake account
    if expected_stake != single_pool_stake_account.key() {
        // Mengembalikan error jika stake account tidak sesuai
        return err!(ErrorCodes::SinglePoolInvalidStakeAccount);
    }

    // Memeriksa apakah mint account yang diberikan sesuai dengan expected mint account
    if expected_mint != single_pool_mint.key() {
        // Mengembalikan error jika mint account tidak sesuai
        return err!(ErrorCodes::SinglePoolInvalidMint);
    }

    // Mengembalikan Ok jika validasi berhasil
    Ok(())
}

// Fungsi untuk membaca stake data dari single pool stake account
fn get_single_pool_stake(
    // Account info dari single pool stake account
    single_pool_stake_account: &AccountInfo,
    // Account info dari single pool mint account
    single_pool_mint: &AccountInfo,
) -> Result<Stake> {
    // Macro untuk mengizinkan penggunaan fungsi deprecated try_from_slice_unchecked
    #[allow(deprecated)]
    // Melakukan deserialisasi data dari account menjadi struct StakeStateV2
    let stake_state =
        try_from_slice_unchecked::<StakeStateV2>(&single_pool_stake_account.data.borrow())?;

    // Mengekstrak stake data dari stake_state atau mengembalikan error jika tidak ada
    let stake = stake_state
        // Memanggil method stake() untuk mengambil stake data
        .stake()
        // Mengembalikan error jika stake data tidak ada
        .ok_or(ErrorCodes::SinglePoolInvalidStakeAccount)?;

    // Memvalidasi bahwa stake account dan mint account sesuai dengan voter pubkey dari delegation
    validate_stake_and_mint_accounts(
        // Meneruskan voter pubkey dari delegation
        stake.delegation.voter_pubkey,
        // Meneruskan referensi dari single pool stake account
        single_pool_stake_account,
        // Meneruskan referensi dari single pool mint account
        single_pool_mint,
    )?;

    // Mengembalikan stake data yang sudah divalidasi
    Ok(stake)
}

// Fungsi untuk membaca harga dari sumber single pool
pub fn read_single_pool_source(
    // Account info dari single pool stake account
    single_pool_stake_account: &AccountInfo,
    // Account info dari single pool mint account
    single_pool_mint: &AccountInfo,
) -> Result<Price> {
    // Meminjam data dari single pool mint account
    let mint_data = single_pool_mint.try_borrow_data()?;
    // Melakukan unpacking data mint dari slice menjadi struct Mint
    let mint = Mint::unpack_from_slice(&mint_data)?;
    // Mengambil total supply dari mint token
    let token_supply: u64 = mint.supply;

    // Memeriksa apakah token supply adalah 0 (tidak valid)
    if token_supply == 0 {
        // Mengembalikan error jika token supply adalah 0
        return err!(ErrorCodes::SinglePoolTokenSupplyZero);
    }

    // Membaca stake data dari single pool stake account
    let stake = get_single_pool_stake(single_pool_stake_account, single_pool_mint)?;
    // Mengambil jumlah stake yang didelegasikan
    let delegation_stake = stake.delegation.stake;

    // Mengambil minimum delegation dari stake program melalui CPI
    let minimum_delegation = fetch_minimum_delegation_via_cpi()?;
    // Menghitung minimum pool balance dengan mengambil maksimal antara minimum_delegation dan LAMPORTS_PER_SOL
    let minimum_pool_balance = core::cmp::max(minimum_delegation, LAMPORTS_PER_SOL);

    // Menghitung active stake dengan mengurangi delegation_stake dengan minimum_pool_balance
    let active_stake: u128 = delegation_stake.safe_sub(minimum_pool_balance)?.cast()?;

    // Membuat struct Price dengan harga yang sudah dihitung
    let price = Price {
        // Menghitung harga dengan mengalikan active_stake dengan FACTOR dan membagi dengan token_supply
        price: active_stake
            // Mengalikan dengan FACTOR (10^15)
            .safe_mul(FACTOR)?
            // Membagi dengan token_supply yang sudah dikonversi ke u128
            .safe_div(token_supply.cast()?)?,
        // Mengatur exponent menjadi None (tidak ada desimal tambahan)
        exponent: None,
    };

    // Mengembalikan Price struct yang sudah dibuat
    Ok(price)
}
