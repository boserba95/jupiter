use anchor_lang::prelude::*;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
// Mendefinisikan enum ErrorCodes yang berisi semua error yang mungkin terjadi
pub enum ErrorCodes {
    // Bagian komentar untuk error flashloan
    /***********************************|
    |               Flashloan             |
    |__________________________________*/
    
    // Atribut untuk pesan error ketika authority tidak valid
    #[msg("FLASHLOAN_INVALID_AUTHORITY")]
    // Error ketika authority yang menandatangani transaksi tidak sesuai dengan yang diharapkan
    FlashloanInvalidAuthority,

    // Atribut untuk pesan error ketika biaya terlalu tinggi
    #[msg("FLASHLOAN_FEE_TOO_HIGH")]
    // Error ketika biaya flashloan melebihi batas maksimal yang diizinkan
    FlashloanFeeTooHigh,

    // Atribut untuk pesan error ketika parameter tidak valid
    #[msg("FLASHLOAN_INVALID_PARAMS")]
    // Error ketika parameter yang diberikan tidak sesuai dengan format atau nilai yang diharapkan
    FlashloanInvalidParams,

    // Atribut untuk pesan error ketika flashloan sudah aktif
    #[msg("FLASHLOAN_ALREADY_ACTIVE")]
    // Error ketika mencoba mengaktifkan flashloan yang sudah dalam status aktif
    FlashloanAlreadyActive,

    // Atribut untuk pesan error ketika flashloan sudah tidak aktif
    #[msg("FLASHLOAN_ALREADY_INACTIVE")]
    // Error ketika mencoba menonaktifkan flashloan yang sudah dalam status tidak aktif
    FlashloanAlreadyInactive,

    // Atribut untuk pesan error ketika CPI ke liquidity pool gagal
    #[msg("FLASHLOAN_CPI_TO_LIQUIDITY_FAILED")]
    // Error ketika Cross-Program Invocation ke liquidity pool tidak berhasil
    FlashloanCpiToLiquidityFailed,

    // Atribut untuk pesan error ketika flashloan tidak diizinkan di slot ini
    #[msg("FLASHLOAN_NOT_ALLOWED_IN_THIS_SLOT")]
    // Error ketika flashloan tidak diizinkan untuk dieksekusi pada slot blockchain saat ini
    FlashloanNotAllowedInThisSlot,

    // Atribut untuk pesan error ketika instruction sysvar tidak valid
    #[msg("FLASHLOAN_INVALID_INSTRUCTION_SYSVAR")]
    // Error ketika system variable untuk instruksi tidak valid atau tidak dapat diakses
    FlashloanInvalidInstructionSysvar,

    // Atribut untuk pesan error ketika data instruksi tidak valid
    #[msg("FLASHLOAN_INVALID_INSTRUCTION_DATA")]
    // Error ketika data instruksi yang diterima tidak sesuai format atau tidak dapat di-parse
    FlashloanInvalidInstructionData,

    // Atribut untuk pesan error ketika instruksi payback tidak ditemukan
    #[msg("FLASHLOAN_PAYBACK_NOT_FOUND")]
    // Error ketika instruksi pembayaran kembali flashloan tidak ditemukan dalam transaksi
    FlashloanPaybackNotFound,

    // Atribut untuk pesan error ketika instruksi tidak valid
    #[msg("FLASHLOAN_INVALID_INSTRUCTION")]
    // Error ketika instruksi yang diberikan tidak valid atau tidak dikenali
    FlashloanInvalidInstruction,

    // Atribut untuk pesan error ketika flashloan dalam status pause
    #[msg("FLASHLOAN_PAUSED")]
    // Error ketika flashloan sedang dalam status pause dan tidak dapat digunakan
    FlashloanPaused,

    // Atribut untuk pesan error ketika CPI call tidak diizinkan
    #[msg("FLASHLOAN_CPICALL_NOT_ALLOWED")]
    // Error ketika Cross-Program Invocation tidak diizinkan dalam konteks flashloan saat ini
    FlashloanCPICallNotAllowed,

    // Atribut untuk pesan error ketika ditemukan multiple payback
    #[msg("FLASHLOAN_MULTIPLE_PAYBACKS_FOUND")]
    // Error ketika ditemukan lebih dari satu instruksi pembayaran kembali dalam transaksi yang sama
    FlashloanMultiplePaybacksFound,
}
