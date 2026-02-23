use anchor_lang::prelude::*;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
// Mendefinisikan enum ErrorCodes yang berisi semua error yang mungkin terjadi pada liquidity program
pub enum ErrorCodes {
    // Bagian komentar untuk error admin module
    /***********************************|
    |         Admin Module              |
    |__________________________________*/
    
    // Atribut untuk pesan error ketika user class tidak dapat di-pause
    #[msg("ADMIN_MODULE_USER_CLASS_NOT_PAUSABLE")]
    // Error ketika mencoba mem-pause user class yang tidak dapat di-pause
    UserClassNotPausable,

    // Atribut untuk pesan error ketika user class tidak ditemukan
    #[msg("ADMIN_MODULE_USER_CLASS_NOT_FOUND")]
    // Error ketika user class yang dicari tidak ditemukan dalam sistem
    UserClassNotFound,

    // Atribut untuk pesan error ketika user sudah dalam status pause
    #[msg("ADMIN_MODULE_USER_ALREADY_PAUSED")]
    // Error ketika mencoba mem-pause user yang sudah dalam status pause
    UserAlreadyPaused,

    // Atribut untuk pesan error ketika user sudah dalam status unpause
    #[msg("ADMIN_MODULE_USER_ALREADY_UNPAUSED")]
    // Error ketika mencoba mem-unpause user yang sudah dalam status unpause
    UserAlreadyUnpaused,

    // Atribut untuk pesan error ketika signer bukan liquidity authority
    #[msg("ADMIN_MODULE_ONLY_LIQUIDITY_AUTHORITY")]
    // Error ketika signer tidak memiliki hak akses sebagai liquidity authority
    OnlyLiquidityAuthority,

    // Atribut untuk pesan error ketika signer bukan salah satu auth yang diizinkan
    #[msg("ADMIN_MODULE_ONLY_AUTH")]
    // Error ketika signer tidak memiliki hak akses sebagai salah satu auth yang diizinkan
    OnlyAuth,

    // Atribut untuk pesan error ketika signer bukan salah satu guardians
    #[msg("ADMIN_MODULE_ONLY_GUARDIANS")]
    // Error ketika signer tidak memiliki hak akses sebagai salah satu guardians
    OnlyGuardians,

    // Atribut untuk pesan error ketika parameter tidak valid
    #[msg("ADMIN_MODULE_INVALID_PARAMS")]
    // Error ketika parameter yang diberikan tidak sesuai dengan format atau nilai yang diharapkan
    InvalidParams,

    // Atribut untuk pesan error ketika urutan konfigurasi tidak valid
    #[msg("ADMIN_MODULE_INVALID_CONFIG_ORDER")]
    // Error ketika konfigurasi dilakukan dengan urutan yang tidak sesuai
    InvalidConfigOrder,

    // Atribut untuk pesan error ketika status sudah diatur sebelumnya
    #[msg("ADMIN_MODULE_STATUS_ALREADY_SET")]
    // Error ketika mencoba mengatur status yang sudah diatur sebelumnya
    StatusAlreadySet,

    // Atribut untuk pesan error ketika limit tidak boleh nol
    #[msg("ADMIN_MODULE_LIMITS_CAN_NOT_BE_ZERO")]
    // Error ketika limit yang diberikan adalah nol (tidak diizinkan)
    LimitsCannotBeZero,

    // Atribut untuk pesan error ketika jumlah auth mencapai maksimal
    #[msg("ADMIN_MODULE_MAX_AUTH_COUNT")]
    // Error ketika jumlah auth yang terdaftar sudah mencapai batas maksimal
    MaxAuthCountReached,

    // Atribut untuk pesan error ketika jumlah user classes mencapai maksimal
    #[msg("ADMIN_MODULE_MAX_USER_CLASSES")]
    // Error ketika jumlah user classes yang terdaftar sudah mencapai batas maksimal
    MaxUserClassesReached,

    // Bagian komentar untuk error user module
    /***********************************|
    |          User Module              |
    |__________________________________*/
    
    // Atribut untuk pesan error ketika balance tidak cukup
    #[msg("USER_MODULE_INSUFFICIENT_BALANCE")]
    // Error ketika balance akun tidak cukup untuk melakukan operasi
    InsufficientBalance,

    // Atribut untuk pesan error ketika user supply position diperlukan
    #[msg("USER_MODULE_USER_SUPPLY_POSITION_REQUIRED")]
    // Error ketika user supply position diperlukan tetapi tidak ditemukan atau tidak valid
    UserSupplyPositionRequired,

    // Atribut untuk pesan error ketika user borrow position diperlukan
    #[msg("USER_MODULE_USER_BORROW_POSITION_REQUIRED")]
    // Error ketika user borrow position diperlukan tetapi tidak ditemukan atau tidak valid
    UserBorrowPositionRequired,

    // Atribut untuk pesan error ketika claim account diperlukan
    #[msg("USER_MODULE_CLAIM_ACCOUNT_REQUIRED")]
    // Error ketika claim account diperlukan tetapi tidak ditemukan atau tidak valid
    ClaimAccountRequired,

    // Atribut untuk pesan error ketika withdraw to account diperlukan
    #[msg("USER_MODULE_WITHDRAW_TO_ACCOUNT_REQUIRED")]
    // Error ketika withdraw to account diperlukan tetapi tidak ditemukan atau tidak valid
    WithdrawToAccountRequired,

    // Atribut untuk pesan error ketika borrow to account diperlukan
    #[msg("USER_MODULE_BORROW_TO_ACCOUNT_REQUIRED")]
    // Error ketika borrow to account diperlukan tetapi tidak ditemukan atau tidak valid
    BorrowToAccountRequired,

    // Atribut untuk pesan error ketika jumlah claim tidak valid
    #[msg("USER_MODULE_INVALID_CLAIM_AMOUNT")]
    // Error ketika jumlah claim yang diberikan tidak valid atau tidak sesuai
    InvalidClaimAmount,

    // Atribut untuk pesan error ketika tidak ada jumlah untuk di-claim
    #[msg("USER_MODULE_NO_AMOUNT_TO_CLAIM")]
    // Error ketika tidak ada jumlah yang tersedia untuk di-claim
    NoAmountToClaim,

    // Atribut untuk pesan error ketika amount tidak boleh nol
    #[msg("USER_MODULE_AMOUNT_NOT_ZERO")]
    // Error ketika amount yang diberikan adalah nol (tidak diizinkan)
    AmountNotZero,

    // Atribut untuk pesan error ketika terjadi overflow pada nilai
    #[msg("USER_MODULE_VALUE_OVERFLOW")]
    // Error ketika nilai yang dihitung melebihi batas maksimal yang diizinkan
    ValueOverflow,

    // Atribut untuk pesan error ketika transfer type tidak valid
    #[msg("USER_MODULE_INVALID_TRANSFER_TYPE")]
    // Error ketika transfer type yang diberikan tidak valid atau tidak dikenali
    InvalidTransferType,

    // Atribut untuk pesan error ketika mint tidak sesuai
    #[msg("USER_MODULE_MINT_MISMATCH")]
    // Error ketika mint token yang diberikan tidak sesuai dengan yang diharapkan
    MintMismatch,

    // Atribut untuk pesan error ketika user tidak didefinisikan
    #[msg("USER_MODULE_USER_NOT_DEFINED")]
    // Error ketika user yang dicari tidak didefinisikan dalam sistem
    UserNotDefined,

    // Atribut untuk pesan error ketika user claim tidak valid
    #[msg("USER_MODULE_INVALID_USER_CLAIM")]
    // Error ketika user claim yang diberikan tidak valid atau tidak sesuai
    InvalidUserClaim,

    /// @notice thrown when user operations are paused for an interacted token
    // Atribut untuk pesan error ketika operasi user di-pause
    #[msg("USER_MODULE_USER_PAUSED")]
    // Error ketika operasi user di-pause untuk token yang berinteraksi
    UserPaused,

    /// @notice thrown when user's try to withdraw below withdrawal limit
    // Atribut untuk pesan error ketika withdrawal limit tercapai
    #[msg("USER_MODULE_WITHDRAWAL_LIMIT_REACHED")]
    // Error ketika user mencoba withdraw di bawah withdrawal limit yang ditetapkan
    WithdrawalLimitReached,

    /// @notice thrown when user's try to borrow above borrow limit
    // Atribut untuk pesan error ketika borrow limit tercapai
    #[msg("USER_MODULE_BORROW_LIMIT_REACHED")]
    // Error ketika user mencoba borrow di atas borrow limit yang ditetapkan
    BorrowLimitReached,

    /// @notice thrown when user sent supply/withdraw and borrow/payback both are nearly MIN_OPERATE_AMOUNT
    // Atribut untuk pesan error ketika operate amounts hampir nol
    #[msg("USER_MODULE_OPERATE_AMOUNTS_ZERO")]
    // Error ketika supply/withdraw dan borrow/payback keduanya hampir MIN_OPERATE_AMOUNT
    OperateAmountsNearlyZero,

    /// @notice thrown when user sent supply/withdraw and borrow/payback both are nearly MIN_OPERATE_AMOUNT
    // Atribut untuk pesan error ketika operate amount terlalu besar
    #[msg("USER_MODULE_OPERATE_AMOUNTS_TOO_BIG")]
    // Error ketika supply/withdraw dan borrow/payback keduanya terlalu besar
    OperateAmountTooBig,

    /// @notice thrown when user sent supply/withdraw and borrow/payback both are nearly MIN_OPERATE_AMOUNT
    // Atribut untuk pesan error ketika operate amounts tidak cukup
    #[msg("USER_MODULE_OPERATE_AMOUNTS_INSUFFICIENT")]
    // Error ketika supply/withdraw dan borrow/payback keduanya tidak cukup
    OperateAmountsInsufficient,

    /// @notice thrown when user did send excess or insufficient amount (beyond rounding issues)
    // Atribut untuk pesan error ketika transfer amount di luar batas
    #[msg("USER_MODULE_TRANSFER_AMOUNT_OUT_OF_BOUNDS")]
    // Error ketika user mengirim excess atau insufficient amount (di luar rounding issues)
    TransferAmountOutOfBounds,

    /// @notice thrown when there is supply / payback in Liquidity, but last instruction is not transfer
    // Atribut untuk pesan error ketika operate call tidak diizinkan
    #[msg("FORBIDDEN_OPERATE_CALL")]
    // Error ketika ada supply/payback di Liquidity tetapi instruksi terakhir bukan transfer
    ForbiddenOperateCall,

    /// @notice thrown when user's try to borrow above max utilization
    // Atribut untuk pesan error ketika max utilization tercapai
    #[msg("USER_MODULE_MAX_UTILIZATION_REACHED")]
    // Error ketika user mencoba borrow di atas max utilization yang ditetapkan
    MaxUtilizationReached,

    /// @notice all ValueOverflow errors below are thrown if a certain input param or calc result overflows the allowed
    // Atribut untuk pesan error ketika total supply overflow
    #[msg("USER_MODULE_VALUE_OVERFLOW_TOTAL_SUPPLY")]
    // Error ketika total supply melebihi batas maksimal yang diizinkan
    ValueOverflowTotalSupply,
    
    // Atribut untuk pesan error ketika total borrow overflow
    #[msg("USER_MODULE_VALUE_OVERFLOW_TOTAL_BORROW")]
    // Error ketika total borrow melebihi batas maksimal yang diizinkan
    ValueOverflowTotalBorrow,

    // Atribut untuk pesan error ketika deposit diharapkan
    #[msg("USER_MODULE_DEPOSIT_EXPECTED")]
    // Error ketika deposit diharapkan tetapi tidak ditemukan
    DepositExpected,

    // Bagian komentar untuk error liquidity helpers
    /***********************************|
    |         LiquidityHelpers          |
    |__________________________________*/
    
    // LiquidityCalcs errors
    // Atribut untuk pesan error ketika harga exchange adalah nol
    #[msg("LIQUIDITY_CALCS_EXCHANGE_PRICE_ZERO")]
    // Error ketika harga exchange adalah nol (tidak valid)
    ExchangePriceZero,

    // Atribut untuk pesan error ketika rate version tidak didukung
    #[msg("LIQUIDITY_CALCS_UNSUPPORTED_RATE_VERSION")]
    // Error ketika rate version yang diberikan tidak didukung oleh sistem
    UnsupportedRateVersion,

    // Atribut untuk pesan error ketika borrow rate negatif
    #[msg("LIQUIDITY_CALCS_BORROW_RATE_NEGATIVE")]
    // Error ketika borrow rate yang dihitung adalah negatif (tidak valid)
    BorrowRateNegative,

    // Protocol lockdown
    // Atribut untuk pesan error ketika protocol di-lockdown
    #[msg("PROTOCOL_LOCKDOWN")]
    // Error ketika protocol dalam status lockdown dan tidak dapat digunakan
    ProtocolLockdown,
}
