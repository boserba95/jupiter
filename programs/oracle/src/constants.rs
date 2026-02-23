use anchor_lang::prelude::*;

// Jumlah desimal untuk output rate dari oracle (10^15)
pub const RATE_OUTPUT_DECIMALS: u32 = 15;
// Jumlah maksimal sumber harga yang dapat digunakan
pub const MAX_SOURCES: usize = 4;
// Jumlah maksimal authority yang dapat dikonfigurasi
pub const MAX_AUTH_COUNT: usize = 10;

// Jumlah detik dalam satu jam
pub const SECONDS_PER_HOUR: u64 = 3600;
// Umur maksimal harga untuk operasi normal dalam detik (10 menit)
pub const MAX_AGE_OPERATE: u64 = 600; // should be in seconds -> 10 minutes

// Umur maksimal harga untuk liquidasi dalam detik (2 jam, persyaratan lebih longgar untuk keamanan protocol)
pub const MAX_AGE_LIQUIDATE: u64 = 7200; // should be in seconds, less requirements on liquidate() to keep protocol safe -> 2hrs

// Faktor skala confidence untuk liquidasi (menolak jika confidence < 1/25 = 4% dari harga)
pub const CONFIDENCE_SCALE_FACTOR_LIQUIDATE: u64 = 25; // Rejects if confidence < 1/25 = 4% of price
// Faktor skala confidence untuk operasi normal (menolak jika confidence < 1/50 = 2% dari harga)
pub const CONFIDENCE_SCALE_FACTOR_OPERATE: u64 = 50; // Rejects if confidence < 1/50 = 2% of price

// Nilai maksimal divisor untuk perhitungan (10^10)
pub const MAX_DIVISOR: u128 = 10u128.pow(10);
// Nilai maksimal multiplier untuk perhitungan (10^10)
pub const MAX_MULTIPLIER: u128 = 10u128.pow(10);

// Alamat pubkey dari governance multisig yang mengelola protocol
pub const GOVERNANCE_MS: Pubkey = pubkey!("HqPrpa4ESBDnRHRWaiYtjv4xe93wvCS9NNZtDwR89cVa");

// Batas maksimal fee ceiling sebesar 0.5% (dalam basis points: 5 = 0.5%)
pub const MAX_FEE_CEILING: u64 = 5;

// Rata-rata waktu slot dalam milidetik (400ms per slot di Solana)
pub const AVG_SLOT_TIME_IN_MILLISECONDS: u64 = 400;

// Jumlah lamports dalam satu SOL (1 SOL = 1 miliar lamports)
pub const LAMPORTS_PER_SOL: u64 = 1_000_000_000;

// Faktor konversi untuk rate output (10^RATE_OUTPUT_DECIMALS = 10^15)
pub const FACTOR: u128 = 10u128.pow(RATE_OUTPUT_DECIMALS);

// Jumlah milidetik dalam satu detik
pub const MILLISECONDS_PER_SECOND: u64 = 1000;
// Nilai default untuk divisor (tidak ada pembagian)
pub const DEFAULT_DIVISOR: u128 = 1;
// Nilai default untuk multiplier (tidak ada perkalian)
pub const DEFAULT_MULTIPLIER: u128 = 1;

// Jumlah accounts yang diperlukan untuk single pool (3 accounts)
pub const SINGLE_POOL_ACCOUNTS_COUNT: usize = 3;
// Jumlah accounts yang diperlukan untuk Jupiter Lend (4 accounts)
pub const JUP_LEND_ACCOUNTS_COUNT: usize = 4;
