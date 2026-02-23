use anchor_lang::prelude::*;

/// Presisi yang digunakan untuk harga exchange
// Konstanta presisi untuk harga exchange (1 triliun = 10^12)
pub const EXCHANGE_PRICES_PRECISION: u128 = 10u128.pow(12); // 1e12

/// Jumlah desimal token minimum yang diizinkan
// Konstanta jumlah desimal minimum untuk token (2 desimal)
pub const MIN_TOKEN_DECIMALS: u8 = 2;

/// Jumlah desimal token maksimum yang diizinkan
// Konstanta jumlah desimal maksimum untuk token (9 desimal)
pub const MAX_TOKEN_DECIMALS: u8 = 9;

/// Jumlah minimum dan maksimum yang dapat diterima untuk fungsi operate
// Konstanta jumlah minimum untuk operasi (10 unit)
pub const MIN_OPERATE_AMOUNT: u128 = 10;
// Konstanta jumlah maksimum untuk operasi (sama dengan i64::MAX)
pub const MAX_OPERATE: u128 = i64::MAX as u128;

/// Detik per tahun (mengabaikan tahun kabisat)
// Konstanta jumlah detik dalam satu tahun (365 hari * 24 jam * 60 menit * 60 detik)
pub const SECONDS_PER_YEAR: u128 = 365 * 24 * 60 * 60;

/// Batas jumlah token maksimum:
/// karena jumlah total supply maksimum dari mint adalah u64 dalam spl token mint, kami dapat menggunakan ukuran u60 untuk aman di semua kasus realistis
// Konstanta batas jumlah token maksimum (2^60 - 1)
pub const MAX_TOKEN_AMOUNT_CAP: u128 = (1u128 << 60) - 1;

/// Kelebihan jumlah input maksimum (1% = 100)
// Konstanta kelebihan jumlah input maksimum dalam basis points (100 = 1%)
pub const MAX_INPUT_AMOUNT_EXCESS: u128 = 100;

// Konstanta untuk 4 desimal (10000 = 10^4)
pub const FOUR_DECIMALS: u128 = 10u128.pow(4); // 1e4

// Konstanta untuk 12 desimal (1 triliun = 10^12)
pub const TWELVE_DECIMALS: u128 = 10u128.pow(12); // 1e12

// Konstanta untuk nilai heksadesimal 0x3fff (16383 dalam desimal)
pub const X14: u128 = 0x3fff;
// Konstanta untuk nilai heksadesimal 0xffffff (16777215 dalam desimal)
pub const X24: u128 = 0xffffff;

// Konstanta pubkey untuk Wrapped SOL (wSOL) token
pub const WSOL: Pubkey = pubkey!("So11111111111111111111111111111111111111112");

/// @dev jumlah maksimal auth yang diizinkan
// Konstanta jumlah maksimal authority yang diizinkan dalam sistem
pub const MAX_AUTH_COUNT: usize = 10;

/// @dev jumlah maksimal user classes yang diizinkan
// Konstanta jumlah maksimal user classes yang diizinkan dalam sistem
pub const MAX_USER_CLASSES: usize = 100;

/// solusi hardcoded sementara untuk memberikan dev team MS hak non-problematic untuk mempercepat setup protokol baru. akan ditingkatkan nanti
// Konstanta pubkey untuk authority awal protocol yang digunakan oleh dev team (solusi sementara)
pub const PROTOCOL_INIT_AUTH: Pubkey = pubkey!("3H8C6yYTXUcN9RRRDmcLDt3e4aZLYRRX4x2HbEjTqQAA");

// Konstanta pubkey untuk governance multisig yang mengelola protocol
pub const GOVERNANCE_MS: Pubkey = pubkey!("HqPrpa4ESBDnRHRWaiYtjv4xe93wvCS9NNZtDwR89cVa");
