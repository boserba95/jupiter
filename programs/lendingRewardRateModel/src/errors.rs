use anchor_lang::prelude::*;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
// Mendefinisikan enum ErrorCodes yang berisi semua error yang mungkin terjadi pada lending reward rate model
pub enum ErrorCodes {
    // Atribut untuk pesan error ketika parameter tidak valid
    #[msg("LENDING_REWARD_RATE_MODEL_INVALID_PARAMS")]
    // Error ketika parameter yang diberikan tidak sesuai dengan format atau nilai yang diharapkan
    InvalidParams,

    // Atribut untuk pesan error ketika rewards sudah berhenti
    #[msg("LENDING_REWARD_RATE_MODEL_ALREADY_STOPPED")]
    // Error ketika mencoba melakukan operasi pada rewards yang sudah berhenti
    AlreadyStopped,

    // Atribut untuk pesan error ketika rewards berikutnya sudah dalam antrian
    #[msg("LENDING_REWARD_RATE_MODEL_NEXT_REWARDS_QUEUED")]
    // Error ketika mencoba mengatur rewards berikutnya padahal sudah ada dalam antrian
    NextRewardsQueued,

    // Atribut untuk pesan error ketika rewards belum berakhir
    #[msg("LENDING_REWARD_RATE_MODEL_NOT_ENDED")]
    // Error ketika mencoba melakukan operasi yang memerlukan rewards berakhir tetapi belum berakhir
    NotEnded,

    // Atribut untuk pesan error ketika tidak ada rewards dalam antrian
    #[msg("LENDING_REWARD_RATE_MODEL_NO_QUEUED_REWARDS")]
    // Error ketika mencoba melakukan operasi pada rewards dalam antrian tetapi tidak ada
    NoQueuedRewards,

    // Atribut untuk pesan error ketika harus melakukan transisi ke rewards berikutnya
    #[msg("LENDING_REWARD_RATE_MODEL_MUST_TRANSITION_TO_NEXT")]
    // Error ketika rewards saat ini sudah berakhir dan harus melakukan transisi ke rewards berikutnya
    MustTransitionToNext,

    // Atribut untuk pesan error ketika rewards belum dimulai
    #[msg("LENDING_REWARD_RATE_MODEL_NO_REWARDS_STARTED")]
    // Error ketika mencoba melakukan operasi tetapi rewards belum dimulai
    NoRewardsStarted,

    // Atribut untuk pesan error ketika jumlah authority mencapai maksimal
    #[msg("LENDING_REWARD_RATE_MODEL_MAX_AUTH_COUNT_REACHED")]
    // Error ketika jumlah authority yang terdaftar sudah mencapai batas maksimal
    MaxAuthCountReached,

    // Atribut untuk pesan error ketika signer bukan authority utama
    #[msg("LENDING_REWARD_RATE_MODEL_ONLY_AUTHORITY")]
    // Error ketika signer bukan authority utama dari reward rate model
    OnlyAuthority,

    // Atribut untuk pesan error ketika signer bukan salah satu auth yang diizinkan
    #[msg("LENDING_REWARD_RATE_MODEL_ONLY_AUTH")]
    // Error ketika signer tidak memiliki hak akses sebagai salah satu auth yang diizinkan
    OnlyAuths,

    // Atribut untuk pesan error ketika CPI ke lending program gagal
    #[msg("LENDING_REWARD_RATE_MODEL_CPI_TO_LENDING_PROGRAM_FAILED")]
    // Error ketika Cross-Program Invocation ke lending program tidak berhasil
    CpiToLendingProgramFailed,

    // Atribut untuk pesan error ketika program lending tidak sesuai
    #[msg("LENDING_REWARD_RATE_MODEL_INVALID_LENDING_PROGRAM")]
    // Error ketika program lending yang diberikan tidak sesuai dengan yang terdaftar
    InvalidLendingProgram,

    // Atribut untuk pesan error ketika mint token tidak valid
    #[msg("LENDING_REWARD_RATE_MODEL_INVALID_MINT")]
    // Error ketika mint token yang diberikan tidak valid atau tidak sesuai
    InvalidMint,
}
