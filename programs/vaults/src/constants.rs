use anchor_lang::prelude::*;

// Presisi yang digunakan untuk harga exchange (1e12)
/// Precision used for exchange prices
pub const EXCHANGE_PRICES_PRECISION: u128 = liquidity::constants::EXCHANGE_PRICES_PRECISION; // 1e12

// Faktor skala untuk harga exchange selama perhitungan (1e18)
/// Scale factor for exchange prices during calculations
pub const EXCHANGE_PRICE_SCALE_FACTOR: u128 = 10u128.pow(18); // 1e18

// Jumlah desimal maksimal yang diizinkan untuk token (9 desimal)
/// Maximum token decimals allowed
pub const MAX_TOKEN_DECIMALS: u8 = 9;

// Jumlah detik dalam satu tahun (365 * 24 * 60 * 60)
pub const SECONDS_PER_YEAR: u128 = 31_536_000; // 365 * 24 * 60 * 60

// Satu miliar (1e9)
pub const BILLION: u128 = 10u128.pow(9); // 1e9

// Empat desimal (1e4 atau 10_000)
pub const FOUR_DECIMALS: u128 = 10_000; // 1e4

// Tiga desimal (1e3 atau 1_000)
pub const THREE_DECIMALS: u128 = 1000; // 1e3

// Alamat pubkey dari dead account (semua byte adalah 0)
/// Address of dead account
pub const ADDRESS_DEAD: Pubkey = Pubkey::new_from_array([0; 32]);

// Faktor debt branch awal dengan 35 bit dan 15 bit yang diisi
// Rumus: (2**35 - 1) << 2**14
/// Initializing branch debt factor. 35 | 15 bit number. Where full 35 bits and 15th bit is occupied.
/// Making the total number as (2**35 - 1) << 2**14.
pub const INITIAL_BRANCH_DEBT_FACTOR: u128 = (X35 << 15) | (1 << 14);

// Konstanta untuk 10 bit (0x3ff = 1023 dalam desimal)
pub const X10: u128 = 0x3ff;
// Konstanta untuk 16 bit (0xffff = 65535 dalam desimal)
pub const X16: u128 = 0xffff;
// Konstanta untuk 30 bit (0x3FFFFFFF = 1073741823 dalam desimal)
pub const X30: u128 = 0x3FFFFFFF;
// Konstanta untuk 35 bit (0x7ffffffff = 34359738367 dalam desimal)
pub const X35: u128 = 0x7ffffffff;

// Jumlah minimum dan maksimal yang dapat diterima untuk operasi
// Minimum adalah 1e3, maksimal adalah i64::MAX
// Minimum and max acceptable operate amounts
pub const MIN_OPERATE: u128 = 1_000; // 1e3
pub const MAX_OPERATE: u128 = i64::MAX as u128;

// Threshold desimal untuk operasi dengan desimal rendah (< 4 desimal)
pub const LOWER_DECIMALS_OPERATE: u8 = 4;
// Jumlah minimum untuk operasi dengan desimal rendah
pub const MIN_OPERATE_LOWER_DECIMALS_AMOUNT: u128 = 10;

// Jumlah debt minimum yang dapat diterima (1e3 untuk token 9 desimal, menjadi 1e6 setelah scaling untuk 6 desimal)
// Minimum acceptable debt amount
pub const MIN_DEBT: u128 = 1_000; // 1e3 for a 9 decimals token, becomes 1e6 for 6 decimals token after scaling
// Jumlah debt minimum untuk token dengan desimal rendah (< 4 desimal)
pub const MIN_DEBT_LOWER_DECIMALS: u128 = 10; // for decimals < 4, minimum debt is 1, for 2 decimals after scaling it becomes 1e7

// Jumlah branch debt minimum (1e2 untuk token 9 desimal, menjadi 1e5 setelah scaling untuk 6 desimal)
// Minimum branch debt
pub const MINIMUM_BRANCH_DEBT: u128 = 100; // 1e2 for a 9 decimals token, becomes 1e5 for 6 decimals token after scaling
// Jumlah branch debt minimum untuk token dengan desimal rendah (< 4 desimal)
pub const MINIMUM_BRANCH_DEBT_LOWER_DECIMALS: u128 = 5; // for decimals < 4, minimum branch debt is 5, for 2 decimals after scaling it becomes 5e7

// Jumlah tick debt minimum (1e2 untuk token 9 desimal, menjadi 1e5 setelah scaling untuk 6 desimal)
// Minimum tick debt
// @dev always make sure that minimum tick debt is smaller than minimum debt and minimum operate amount
pub const MINIMUM_TICK_DEBT: u128 = 100; // 1e2 for a 9 decimals token, becomes 1e5 for 6 decimals token after scaling
// Jumlah tick debt minimum untuk token dengan desimal rendah (< 4 desimal)
pub const MINIMUM_TICK_DEBT_LOWER_DECIMALS: u128 = 5; // for decimals < 4, minimum tick debt is 5, for 2 decimals after scaling it becomes 5e7

// Penalti liquidasi maksimal (99.7% dalam basis points)
pub const MAX_LIQUIDATION_PENALTY: u16 = 9970; // 99.7%

// Perbedaan rounding maksimal yang diizinkan antara actual_debt_amt dan debt_amount (1e2)
// Max allowed liquidation rounding difference between actual_debt_amt and debt_amount
pub const MAX_LIQUIDATION_ROUNDING_DIFF: u128 = 100; // 1e2

// Jumlah maksimal auth yang diizinkan (10 auth)
/// @dev max allowed auth count
pub const MAX_AUTH_COUNT: usize = 10;

// Solusi hardcoded sementara untuk memberikan dev team MS hak akses tanpa masalah untuk mempercepat setup protocol baru
/// temporary hardcoded solution to give dev team MS non-problematic rights to speed up setting up new protocols. to be improved later
pub const PROTOCOL_INIT_AUTH: Pubkey = pubkey!("3H8C6yYTXUcN9RRRDmcLDt3e4aZLYRRX4x2HbEjTqQAA");

// Alamat pubkey dari governance multisig yang mengelola protocol
pub const GOVERNANCE_MS: Pubkey = pubkey!("HqPrpa4ESBDnRHRWaiYtjv4xe93wvCS9NNZtDwR89cVa");
