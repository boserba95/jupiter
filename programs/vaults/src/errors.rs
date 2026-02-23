use anchor_lang::prelude::*;

// Macro untuk mendefinisikan enum error yang dapat digunakan dalam Anchor program
#[error_code]
// Enum yang berisi semua error codes yang mungkin terjadi dalam vault program
pub enum ErrorCodes {
    // Bagian error untuk operasi Vault
    /***********************************|
    |            Vault                  |
    |__________________________________*/
    // Kesalahan ketika tick berikutnya tidak ditemukan dalam struktur data vault
    #[msg(VAULT_NEXT_TICK_NOT_FOUND)]
    VaultNextTickNotFound,

    // Kesalahan ketika mint token dari position tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_POSITION_MINT)]
    VaultInvalidPositionMint,

    // Kesalahan ketika tick ID tidak sesuai dengan ID liquidation yang diberikan
    #[msg(VAULT_TICK_ID_LIQUIDATION_MISMATCH)]
    VaultTickIdLiquidationMismatch,

    // Kesalahan ketika jumlah token dalam position tidak valid
    #[msg(VAULT_INVALID_POSITION_TOKEN_AMOUNT)]
    VaultInvalidPositionTokenAmount,

    // Kesalahan ketika index dari remaining accounts tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_REMAINING_ACCOUNTS_INDICES)]
    VaultInvalidRemainingAccountsIndices,

    // Kesalahan ketika vault ID dalam tick has debt tidak sesuai dengan vault ID yang diharapkan
    #[msg(VAULT_TICK_HAS_DEBT_VAULT_ID_MISMATCH)]
    VaultTickHasDebtVaultIdMismatch,

    // Kesalahan ketika vault ID dalam branch tidak sesuai dengan vault ID yang diharapkan
    #[msg(VAULT_BRANCH_VAULT_ID_MISMATCH)]
    VaultBranchVaultIdMismatch,

    // Kesalahan ketika vault ID dalam tick tidak sesuai dengan vault ID yang diharapkan
    #[msg(VAULT_TICK_VAULT_ID_MISMATCH)]
    VaultTickVaultIdMismatch,

    // Kesalahan ketika jumlah desimal token tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_DECIMALS)]
    VaultInvalidDecimals,

    // Kesalahan ketika jumlah operasi (supply/borrow) tidak valid atau terlalu kecil
    #[msg(VAULT_INVALID_OPERATE_AMOUNT)]
    VaultInvalidOperateAmount,

    // Kesalahan ketika tick kosong dan tidak dapat digunakan untuk operasi
    #[msg(VAULT_TICK_IS_EMPTY)]
    VaultTickIsEmpty,

    // Kesalahan ketika posisi user berada di atas collateral factor yang diizinkan
    #[msg(VAULT_POSITION_ABOVE_CF)]
    VaultPositionAboveCF,

    // Kesalahan ketika tick teratas tidak ditemukan dalam struktur data vault
    #[msg(VAULT_TOP_TICK_DOES_NOT_EXIST)]
    VaultTopTickDoesNotExist,

    // Kesalahan ketika slippage dalam liquidasi melebihi batas yang diizinkan
    #[msg(VAULT_EXCESS_SLIPPAGE_LIQUIDATION)]
    VaultExcessSlippageLiquidation,

    // Kesalahan ketika signer bukan rebalancer yang sah untuk operasi rebalance
    #[msg(VAULT_NOT_REBALANCER)]
    VaultNotRebalancer,

    // Kesalahan ketika token belum diinisialisasi dalam vault
    #[msg(VAULT_TOKEN_NOT_INITIALIZED)]
    VaultTokenNotInitialized,

    // Kesalahan ketika collateral user melebihi debt yang diizinkan
    #[msg(VAULT_USER_COLLATERAL_DEBT_EXCEED)]
    VaultUserCollateralDebtExceed,

    // Kesalahan ketika user mencoba withdraw collateral lebih dari yang diizinkan
    #[msg(VAULT_EXCESS_COLLATERAL_WITHDRAWAL)]
    VaultExcessCollateralWithdrawal,

    // Kesalahan ketika user mencoba payback debt lebih dari yang dimiliki
    #[msg(VAULT_EXCESS_DEBT_PAYBACK)]
    VaultExcessDebtPayback,

    // Kesalahan ketika user mencoba withdraw lebih dari operate limit yang ditetapkan
    #[msg(VAULT_WITHDRAW_MORE_THAN_OPERATE_LIMIT)]
    VaultWithdrawMoreThanOperateLimit,

    // Kesalahan ketika jumlah liquidation tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_LIQUIDATION_AMT)]
    VaultInvalidLiquidationAmt,

    // Kesalahan ketika hasil liquidation tidak sesuai dengan yang diharapkan
    #[msg(VAULT_LIQUIDATION_RESULT)]
    VaultLiquidationResult,

    // Kesalahan ketika debt dalam branch terlalu rendah untuk operasi
    #[msg(VAULT_BRANCH_DEBT_TOO_LOW)]
    VaultBranchDebtTooLow,

    // Kesalahan ketika debt dalam tick terlalu rendah untuk operasi
    #[msg(VAULT_TICK_DEBT_TOO_LOW)]
    VaultTickDebtTooLow,

    // Kesalahan ketika harga exchange dari liquidity tidak sesuai dengan yang diharapkan
    #[msg(VAULT_LIQUIDITY_EXCHANGE_PRICE_UNEXPECTED)]
    VaultLiquidityExchangePriceUnexpected,

    // Kesalahan ketika debt user terlalu rendah untuk operasi
    #[msg(VAULT_USER_DEBT_TOO_LOW)]
    VaultUserDebtTooLow,

    // Kesalahan ketika operasi payback atau deposit tidak valid
    #[msg(VAULT_INVALID_PAYBACK_OR_DEPOSIT)]
    VaultInvalidPaybackOrDeposit,

    // Kesalahan ketika operasi liquidation tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_LIQUIDATION)]
    VaultInvalidLiquidation,

    // Kesalahan ketika tidak ada yang perlu di-rebalance dalam vault
    #[msg(VAULT_NOTHING_TO_REBALANCE)]
    VaultNothingToRebalance,

    // Kesalahan ketika operasi liquidation gagal atau di-revert
    #[msg(VAULT_LIQUIDATION_REVERTS)]
    VaultLiquidationReverts,

    // Kesalahan ketika harga dari oracle tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_ORACLE_PRICE)]
    VaultInvalidOraclePrice,

    // Kesalahan ketika branch tidak ditemukan dalam struktur data vault
    #[msg(VAULT_BRANCH_NOT_FOUND)]
    VaultBranchNotFound,

    // Kesalahan ketika tick tidak ditemukan dalam struktur data vault
    #[msg(VAULT_TICK_NOT_FOUND)]
    VaultTickNotFound,

    // Kesalahan ketika tick has debt tidak ditemukan dalam struktur data vault
    #[msg(VAULT_TICK_HAS_DEBT_NOT_FOUND)]
    VaultTickHasDebtNotFound,

    // Kesalahan ketika tick tidak sesuai dengan yang diharapkan
    #[msg(VAULT_TICK_MISMATCH)]
    VaultTickMismatch,

    // Kesalahan ketika vault ID tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_VAULT_ID)]
    VaultInvalidVaultId,

    // Kesalahan ketika next position ID tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_NEXT_POSITION_ID)]
    VaultInvalidNextPositionId,

    // Kesalahan ketika position ID tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_POSITION_ID)]
    VaultInvalidPositionId,

    // Kesalahan ketika position tidak kosong dan tidak dapat dihapus
    #[msg(VAULT_POSITION_NOT_EMPTY)]
    VaultPositionNotEmpty,

    // Kesalahan ketika mint token supply tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_SUPPLY_MINT)]
    VaultInvalidSupplyMint,

    // Kesalahan ketika mint token borrow tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_BORROW_MINT)]
    VaultInvalidBorrowMint,

    // Kesalahan ketika oracle account tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_ORACLE)]
    VaultInvalidOracle,

    // Kesalahan ketika tick tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_TICK)]
    VaultInvalidTick,

    // Kesalahan ketika program ID dari liquidity program tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_LIQUIDITY_PROGRAM)]
    VaultInvalidLiquidityProgram,

    // Kesalahan ketika authority dari position tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_POSITION_AUTHORITY)]
    VaultInvalidPositionAuthority,

    // Kesalahan ketika oracle tidak valid atau tidak dapat digunakan
    #[msg(VAULT_ORACLE_NOT_VALID)]
    VaultOracleNotValid,

    // Kesalahan ketika owner dari branch account tidak valid atau tidak sesuai
    #[msg(VAULT_BRANCH_OWNER_NOT_VALID)]
    VaultBranchOwnerNotValid,

    // Kesalahan ketika owner dari tick has debt account tidak valid atau tidak sesuai
    #[msg(VAULT_TICK_HAS_DEBT_OWNER_NOT_VALID)]
    VaultTickHasDebtOwnerNotValid,

    // Kesalahan ketika owner dari tick data account tidak valid atau tidak sesuai
    #[msg(VAULT_TICK_DATA_OWNER_NOT_VALID)]
    VaultTickOwnerNotValid,

    // Kesalahan ketika jumlah remaining accounts untuk liquidate terlalu sedikit
    #[msg(VAULT_LIQUIDATE_REMAINING_ACCOUNTS_TOO_SHORT)]
    VaultLiquidateRemainingAccountsTooShort,

    // Kesalahan ketika jumlah remaining accounts untuk operate terlalu sedikit
    #[msg(VAULT_OPERATE_REMAINING_ACCOUNTS_TOO_SHORT)]
    VaultOperateRemainingAccountsTooShort,

    // Kesalahan ketika branch ke-0 (zeroth branch) tidak valid atau tidak sesuai
    #[msg(VAULT_INVALID_ZEROTH_BRANCH)]
    VaultInvalidZerothBranch,

    // Kesalahan ketika CPI call ke liquidity program gagal
    #[msg(VAULT_CPI_TO_LIQUIDITY_FAILED)]
    VaultCpiToLiquidityFailed,

    // Kesalahan ketika CPI call ke oracle program gagal
    #[msg(VAULT_CPI_TO_ORACLE_FAILED)]
    VaultCpiToOracleFailed,

    // Kesalahan ketika signer bukan authority yang sah dari vault
    #[msg(VAULT_ONLY_AUTHORITY)]
    VaultOnlyAuthority,

    // Kesalahan ketika branch baru tidak valid atau tidak sesuai
    #[msg(VAULT_NEW_BRANCH_INVALID)]
    VaultNewBranchInvalid,

    // Kesalahan ketika index dari tick has debt tidak sesuai dengan yang diharapkan
    #[msg(VAULT_TICK_HAS_DEBT_INDEX_MISMATCH)]
    VaultTickHasDebtIndexMismatch,

    // Kesalahan ketika tick has debt berada di luar range yang diizinkan
    #[msg(VAULT_TICK_HAS_DEBT_OUT_OF_RANGE)]
    VaultTickHasDebtOutOfRange,

    // Kesalahan ketika user supply position diperlukan tetapi tidak disediakan
    #[msg(VAULT_USER_SUPPLY_POSITION_REQUIRED)]
    VaultUserSupplyPositionRequired,

    // Kesalahan ketika claim account diperlukan tetapi tidak disediakan
    #[msg(VAULT_CLAIM_ACCOUNT_REQUIRED)]
    VaultClaimAccountRequired,

    // Kesalahan ketika recipient withdraw account diperlukan tetapi tidak disediakan
    #[msg(VAULT_RECIPIENT_WITHDRAW_ACCOUNT_REQUIRED)]
    VaultRecipientWithdrawAccountRequired,

    // Kesalahan ketika recipient borrow account diperlukan tetapi tidak disediakan
    #[msg(VAULT_RECIPIENT_BORROW_ACCOUNT_REQUIRED)]
    VaultRecipientBorrowAccountRequired,

    // Kesalahan ketika posisi user berada di atas liquidation threshold yang diizinkan
    #[msg(VAULT_POSITION_ABOVE_LIQUIDATION_THRESHOLD)]
    VaultPositionAboveLiquidationThreshold,

    // Bagian error untuk operasi Vault Admin
    /***********************************|
    |            Vault Admin            |
    |__________________________________*/
    // Kesalahan ketika nilai parameter melebihi batas maksimal yang diizinkan
    #[msg(VAULT_ADMIN_VALUE_ABOVE_LIMIT)]
    VaultAdminValueAboveLimit,

    // Kesalahan ketika signer bukan auth yang terdaftar dalam vault admin
    #[msg(VAULT_ADMIN_ONLY_AUTH_ACCOUNTS)]
    VaultAdminOnlyAuths,

    // Kesalahan ketika alamat yang diberikan adalah zero address (tidak diizinkan)
    #[msg(VAULT_ADMIN_ADDRESS_ZERO_NOT_ALLOWED)]
    VaultAdminAddressZeroNotAllowed,

    // Kesalahan ketika vault ID dalam parameter tidak sesuai dengan vault ID yang diharapkan
    #[msg(VAULT_ADMIN_VAULT_ID_MISMATCH)]
    VaultAdminVaultIdMismatch,

    // Kesalahan ketika total IDs dalam parameter tidak sesuai dengan yang diharapkan
    #[msg(VAULT_ADMIN_TOTAL_IDS_MISMATCH)]
    VaultAdminTotalIdsMismatch,

    // Kesalahan ketika tick dalam parameter tidak sesuai dengan yang diharapkan
    #[msg(VAULT_ADMIN_TICK_MISMATCH)]
    VaultAdminTickMismatch,

    // Kesalahan ketika program ID dari liquidity program tidak sesuai dengan yang diharapkan
    #[msg(VAULT_ADMIN_LIQUIDITY_PROGRAM_MISMATCH)]
    VaultAdminLiquidityProgramMismatch,

    // Kesalahan ketika jumlah auth yang terdaftar sudah mencapai batas maksimal
    #[msg(VAULT_ADMIN_MAX_AUTH_COUNT_REACHED)]
    VaultAdminMaxAuthCountReached,

    // Kesalahan ketika parameter yang diberikan untuk vault admin tidak valid
    #[msg(VAULT_ADMIN_INVALID_PARAMS)]
    VaultAdminInvalidParams,

    // Kesalahan ketika signer bukan authority yang sah dari vault admin
    #[msg(VAULT_ADMIN_ONLY_AUTHORITY)]
    VaultAdminOnlyAuthority,

    // Kesalahan ketika program ID dari oracle program tidak sesuai dengan yang diharapkan
    #[msg(VAULT_ADMIN_ORACLE_PROGRAM_MISMATCH)]
    VaultAdminOracleProgramMismatch,
}
