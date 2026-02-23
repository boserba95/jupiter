use anchor_lang::prelude::*;

// Mendefinisikan tipe alias untuk Result yang menggunakan ErrorCodes sebagai error type
pub type FluidResult<T = ()> = std::result::Result<T, ErrorCodes>;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
pub enum ErrorCodes {
    // Kesalahan yang terjadi dalam operasi matematika
    #[msg(LIBRARY_MATH_ERROR)]
    LibraryMathError,

    // Kesalahan saat melakukan casting/konversi tipe data
    #[msg(LIBRARY_CASTING_ERROR)]
    LibraryCastingFailure,

    // Kesalahan yang terjadi dalam operasi big number
    #[msg(LIBRARY_BN_ERROR)]
    LibraryBnError,

    // Kesalahan pembagian dengan nol
    #[msg(LIBRARY_DIVISION_BY_ZERO)]
    LibraryDivisionByZero,

    // Kesalahan ketika tick berada di luar batas yang diizinkan
    #[msg(LIBRARY_TICK_OUT_OF_BOUNDS)]
    LibraryTickOutOfBounds,

    // Kesalahan ketika rasio tick berada di luar batas yang diizinkan
    #[msg(LIBRARY_TICK_RATIO_OUT_OF_BOUNDS)]
    LibraryTickRatioOutOfBounds,

    // Kesalahan pembagian dengan nol dalam operasi tick
    #[msg(LIBRARY_TICK_DIVISION_BY_ZERO)]
    LibraryTickDivisionByZero,

    // Kesalahan overflow yang terjadi dalam perhitungan tick
    #[msg(LIBRARY_TICK_OVERFLOW)]
    LibraryTickOverflow,

    // Kesalahan ketika rasio sempurna tick tidak valid
    #[msg(LIBRARY_TICK_INVALID_PERFECT_RATIO)]
    LibraryTickInvalidPerfectRatio,

    // Kesalahan saat melakukan down cast dari U256 ke tipe yang lebih kecil
    #[msg(LIBRARY_U256_NUMBER_DOWN_CAST_ERROR)]
    LibraryU256NumberDownCastError,

    // Kesalahan ketika akun token tidak valid atau tidak sesuai
    #[msg(LIBRARY_INVALID_TOKEN_ACCOUNT)]
    LibraryInvalidTokenAccount,

    // Kesalahan ketika token extension tidak didukung
    #[msg(LIBRARY_UNSUPPORTED_TOKEN_EXTENSION)]
    LibraryUnsupportedTokenExtension,

    // Kesalahan ketika mint token tidak valid atau tidak sesuai
    #[msg(LIBRARY_INVALID_TOKEN_MINT)]
    LibraryInvalidTokenMint,
}
