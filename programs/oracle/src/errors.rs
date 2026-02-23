use anchor_lang::prelude::*;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
// Enum yang berisi semua error codes yang mungkin terjadi dalam oracle program
pub enum ErrorCodes {
    // Kesalahan ketika harga yang diperoleh tidak valid atau tidak sesuai format
    #[msg(PRICE_NOT_VALID)]
    PriceNotValid,

    // Kesalahan ketika harga yang diperoleh terlalu lama/kadaluarsa (melampaui MAX_AGE)
    #[msg(PRICE_TOO_OLD)]
    PriceTooOld,

    // Kesalahan ketika rate yang dihitung adalah nol (pembagian dengan nol atau nilai nol)
    #[msg(RATE_ZERO)]
    RateZero,

    // Kesalahan ketika parameter yang diberikan tidak valid atau tidak sesuai
    #[msg(INVALID_PARAMS)]
    InvalidParams,

    // Kesalahan ketika multiplier dan divisor dari sumber Pyth tidak valid
    #[msg(INVALID_PYTH_SOURCE_MULTIPLIER_AND_DIVISOR)]
    InvalidPythSourceMultiplierAndDivisor,

    // Kesalahan ketika sumber harga yang diberikan tidak valid atau tidak didukung
    #[msg(INVALID_SOURCE)]
    InvalidSource,

    // Kesalahan ketika jumlah sumber harga tidak sesuai dengan yang diharapkan
    #[msg(INVALID_SOURCES_LENGTH)]
    InvalidSourcesLength,

    // Kesalahan ketika signer bukan authority yang sah dari oracle admin
    #[msg(ORACLE_ADMIN_ONLY_AUTHORITY)]
    OracleAdminOnlyAuthority,

    // Kesalahan ketika signer bukan auth yang terdaftar dalam oracle admin
    #[msg(ORACLE_ADMIN_ONLY_AUTH)]
    OracleAdminOnlyAuth,

    // Kesalahan ketika jumlah auth yang terdaftar sudah mencapai batas maksimal
    #[msg(ORACLE_ADMIN_MAX_AUTH_COUNT_REACHED)]
    OracleAdminMaxAuthCountReached,

    // Kesalahan ketika parameter yang diberikan untuk oracle admin tidak valid
    #[msg(ORACLE_ADMIN_INVALID_PARAMS)]
    OracleAdminInvalidParams,

    // Kesalahan ketika nonce yang diberikan tidak sesuai dengan nonce yang tersimpan
    #[msg(ORACLE_NONCE_MISMATCH)]
    OracleNonceMismatch,

    // Kesalahan ketika confidence dari harga tidak cukup tinggi untuk operasi
    #[msg(PRICE_CONFIDENCE_NOT_SUFFICIENT)]
    PriceConfidenceNotSufficient,

    // Kesalahan ketika stake pool belum di-refresh dengan harga terbaru
    #[msg(STAKE_POOL_NOT_REFRESHED)]
    StakePoolNotRefreshed,

    // Kesalahan ketika harga yang diperoleh tidak valid atau di luar batas yang diizinkan
    #[msg(INVALID_PRICE)]
    InvalidPrice,

    // Kesalahan ketika fee yang dikonfigurasi terlalu tinggi (melebihi MAX_FEE_CEILING)
    #[msg(FEE_TOO_HIGH)]
    FeeTooHigh,

    // Kesalahan ketika harga dari Redstone mengalami overflow dalam perhitungan
    #[msg(REDSTONE_PRICE_OVERFLOW)]
    RedstonePriceOverflow,

    // Kesalahan ketika timestamp diharapkan tetapi tidak ditemukan dalam data
    #[msg(TIMESTAMP_EXPECTED)]
    TimestampExpected,

    // Kesalahan ketika CPI call ke stake program gagal
    #[msg(CPI_TO_STAKE_PROGRAM_FAILED)]
    CpiToStakeProgramFailed,

    // Kesalahan ketika parameter return dari stake pool tidak valid
    #[msg(INVALID_STAKE_POOL_RETURN_PARAMS)]
    InvalidStakePoolReturnParams,

    // Kesalahan ketika membaca harga dari Chainlink gagal atau data tidak valid
    #[msg(CHAINLINK_PRICE_READ_ERROR)]
    ChainlinkPriceReadError,

    // Kesalahan ketika total supply token dari single pool adalah nol
    #[msg(SINGLE_POOL_TOKEN_SUPPLY_ZERO)]
    SinglePoolTokenSupplyZero,

    // Kesalahan ketika stake account dari single pool tidak valid atau tidak sesuai
    #[msg(SINGLE_POOL_INVALID_STAKE_ACCOUNT)]
    SinglePoolInvalidStakeAccount,

    // Kesalahan ketika mint token dari single pool tidak valid atau tidak sesuai
    #[msg(SINGLE_POOL_INVALID_MINT)]
    SinglePoolInvalidMint,

    // Kesalahan ketika account dari Jupiter Lend tidak sesuai dengan yang diharapkan
    #[msg(JUP_LEND_ACCOUNT_MISMATCH)]
    JupLendAccountMismatch,
}
