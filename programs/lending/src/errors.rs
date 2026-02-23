use anchor_lang::prelude::*;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
// Mendefinisikan enum ErrorCodes yang berisi semua error yang mungkin terjadi pada fToken
pub enum ErrorCodes {
    // Bagian komentar untuk error fToken
    /***********************************|
    |               fToken              |
    |__________________________________*/
    
    // Atribut untuk pesan error ketika deposit terlalu kecil
    #[msg("F_TOKEN_DEPOSIT_INSIGNIFICANT")]
    // Error ketika jumlah deposit tidak signifikan atau di bawah batas minimum
    FTokenDepositInsignificant,

    // Atribut untuk pesan error ketika jumlah output minimum tidak terpenuhi
    #[msg("F_TOKEN_MIN_AMOUNT_OUT")]
    // Error ketika jumlah token yang diterima lebih kecil dari minimum yang diharapkan
    FTokenMinAmountOut,

    // Atribut untuk pesan error ketika jumlah deposit melebihi maksimal
    #[msg("F_TOKEN_MAX_AMOUNT")]
    // Error ketika jumlah deposit melebihi batas maksimal yang diizinkan
    FTokenMaxAmount,

    // Atribut untuk pesan error ketika parameter tidak valid
    #[msg("F_TOKEN_INVALID_PARAMS")]
    // Error ketika parameter yang diberikan tidak sesuai dengan format atau nilai yang diharapkan
    FTokenInvalidParams,

    // Atribut untuk pesan error ketika reward rate model sudah diatur
    #[msg("F_TOKEN_REWARDS_RATE_MODEL_ALREADY_SET")]
    // Error ketika mencoba mengatur reward rate model yang sudah pernah diatur sebelumnya
    FTokenRewardsRateModelAlreadySet,

    // Atribut untuk pesan error ketika jumlah authority mencapai maksimal
    #[msg("F_TOKEN_MAX_AUTH_COUNT")]
    // Error ketika jumlah authority yang terdaftar sudah mencapai batas maksimal
    FTokenMaxAuthCountReached,

    // Atribut untuk pesan error ketika harga exchange dari liquidity tidak sesuai
    #[msg("F_TOKEN_LIQUIDITY_EXCHANGE_PRICE_UNEXPECTED")]
    // Error ketika harga exchange yang diterima dari liquidity program tidak sesuai dengan yang diharapkan
    FTokenLiquidityExchangePriceUnexpected,

    // Atribut untuk pesan error ketika CPI ke liquidity program gagal
    #[msg("F_TOKEN_CPI_TO_LIQUIDITY_FAILED")]
    // Error ketika Cross-Program Invocation ke liquidity program tidak berhasil
    FTokenCpiToLiquidityFailed,

    // Atribut untuk pesan error ketika signer bukan authority yang diizinkan
    #[msg("F_TOKEN_ONLY_AUTH")]
    // Error ketika signer tidak memiliki hak akses sebagai authority yang diizinkan
    FTokenOnlyAuth,

    // Atribut untuk pesan error ketika signer bukan authority utama
    #[msg("F_TOKEN_ONLY_AUTHORITY")]
    // Error ketika signer bukan authority utama dari fToken
    FTokenOnlyAuthority,

    // Atribut untuk pesan error ketika signer bukan rebalancer
    #[msg("F_TOKEN_ONLY_REBALANCER")]
    // Error ketika signer tidak memiliki hak akses sebagai rebalancer
    FTokenOnlyRebalancer,

    // Atribut untuk pesan error ketika user supply position tidak ditemukan
    #[msg("F_TOKEN_USER_SUPPLY_POSITION_REQUIRED")]
    // Error ketika user supply position diperlukan tetapi tidak ditemukan atau tidak valid
    FTokenUserSupplyPositionRequired,

    // Atribut untuk pesan error ketika program liquidity tidak sesuai
    #[msg("F_TOKEN_LIQUIDITY_PROGRAM_MISMATCH")]
    // Error ketika program liquidity yang diberikan tidak sesuai dengan yang terdaftar di fToken
    FTokenLiquidityProgramMismatch,
}
