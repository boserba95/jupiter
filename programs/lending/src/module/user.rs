use anchor_lang::prelude::*;

use crate::errors::*;
use crate::state::context::*;
use crate::utils::{
    deposit::{deposit_internal, mint_internal},
    withdraw::{redeem_internal, withdraw_internal},
};

///////////////////////////////////////////////////////////////
//                            DEPOSIT
///////////////////////////////////////////////////////////////

/// @notice If `amount` equals u64::MAX then the whole balance of `signer` is deposited.
///         Recommended to use `deposit_with_min_amount_out()` with a `min_amount_out` param instead to set acceptable limit.
/// @return shares_ actually minted shares
// Fungsi untuk melakukan deposit token ke lending dan menerima fToken shares
pub fn deposit(ctx: Context<Deposit>, amount: u64) -> Result<u64> {
    // Memanggil fungsi deposit_internal untuk melakukan deposit dengan amount yang diberikan
    let shares_minted: u64 = deposit_internal(ctx, amount)?;

    // Mengembalikan jumlah shares yang di-mint dalam Ok
    Ok(shares_minted)
}

/// @notice same as deposit() but with an additional setting for minimum output amount.
/// reverts with `FTokenMinAmountOut()` if `min_amount_out` of shares is not reached
// Fungsi untuk melakukan deposit dengan validasi jumlah minimum shares yang diterima
pub fn deposit_with_min_amount_out(
    // Context yang berisi akun-akun yang diperlukan untuk deposit
    ctx: Context<Deposit>,
    // Jumlah aset (underlying token) yang akan di-deposit
    amount: u64,
    // Jumlah minimum shares yang harus diterima (slippage protection)
    min_amount_out: u64,
) -> Result<()> {
    // Memanggil fungsi deposit_internal untuk melakukan deposit dengan amount yang diberikan
    let shares_minted: u64 = deposit_internal(ctx, amount)?;

    // Memeriksa apakah jumlah shares yang di-mint lebih kecil dari minimum yang diharapkan
    if shares_minted < min_amount_out {
        // Mengembalikan error jika shares yang diterima di bawah minimum
        return Err(ErrorCodes::FTokenMinAmountOut.into());
    }

    // Mengembalikan Ok jika deposit berhasil dan memenuhi minimum shares
    Ok(())
}

///////////////////////////////////////////////////////////////
//                            MINT
///////////////////////////////////////////////////////////////
/// @notice If `shares` equals u64::MAX then the whole balance of `msg.sender` is deposited.
///         Note there might be tiny inaccuracies between requested `shares` and actually received shares amount.
///         Recommended to use `deposit()` over mint because it is more gas efficient and less likely to revert.
///         Recommended to use `mint()` with a `minAmountOut` param instead to set acceptable limit.
/// @return assets deposited assets amount
///
// Fungsi untuk melakukan mint fToken shares dengan mendeposit aset
pub fn mint(ctx: Context<Deposit>, shares: u64) -> Result<u64> {
    // Memanggil fungsi mint_internal untuk melakukan mint dengan shares yang diberikan
    let assets = mint_internal(ctx, shares)?;
    // Mengembalikan jumlah aset yang di-deposit dalam Ok
    Ok(assets)
}

/// @notice same as mint() but with an additional setting for maximum assets input amount.
/// reverts with `FTokenMaxAmount()` if `maxAssets` of assets is surpassed to mint `shares`.
// Fungsi untuk melakukan mint dengan validasi jumlah maksimum aset yang di-deposit
pub fn mint_with_max_assets(
    // Context yang berisi akun-akun yang diperlukan untuk mint
    ctx: Context<Deposit>,
    // Jumlah fToken shares yang akan di-mint
    shares: u64,
    // Jumlah maksimum aset yang boleh di-deposit (slippage protection)
    max_assets: u64,
) -> Result<u64> {
    // Memanggil fungsi mint_internal untuk melakukan mint dengan shares yang diberikan
    let assets = mint_internal(ctx, shares)?;

    // Memeriksa apakah max_assets tidak nol dan aset yang dibutuhkan melebihi maksimum
    if max_assets != 0 && assets > max_assets {
        // Mengembalikan error jika aset yang dibutuhkan melebihi maksimum
        return Err(ErrorCodes::FTokenMaxAmount.into());
    }

    // Mengembalikan jumlah aset yang di-deposit dalam Ok
    Ok(assets)
}

///////////////////////////////////////////////////////////////
//                            WITHDRAW
///////////////////////////////////////////////////////////////

/// @notice If `assets` equals u64::MAX then the whole fToken balance of `owner_` is withdrawn. This does not
///         consider withdrawal limit at Liquidity so best to check with max withdrawable amount before.
///         Note there might be tiny inaccuracies between requested `assets` and actually received assets amount.
///         Recommended to use `withdraw()` with a `minAmountOut` param instead to set acceptable limit.
/// @return shares_ burned shares
// Fungsi untuk melakukan withdraw aset dari lending dengan membakar fToken shares
pub fn withdraw(ctx: Context<Withdraw>, assets: u64) -> Result<u64> {
    // Memanggil fungsi withdraw_internal untuk melakukan withdraw dengan assets yang diberikan
    let shares_burned = withdraw_internal(ctx, assets)?;

    // Mengembalikan jumlah shares yang di-burn dalam Ok
    Ok(shares_burned)
}

/// @notice same as withdraw() but with an additional setting for maximum shares burned.
/// reverts with `FTokenMaxAmount()` if `maxSharesBurn` of shares burned is surpassed.
// Fungsi untuk melakukan withdraw dengan validasi jumlah maksimum shares yang di-burn
pub fn withdraw_with_max_shares_burn(
    // Context yang berisi akun-akun yang diperlukan untuk withdraw
    ctx: Context<Withdraw>,
    // Jumlah aset (underlying token) yang akan di-withdraw
    assets: u64,
    // Jumlah maksimum shares yang boleh di-burn (slippage protection)
    max_shares_burn: u64,
) -> Result<u64> {
    // Memanggil fungsi withdraw_internal untuk melakukan withdraw dengan assets yang diberikan
    let shares_burned = withdraw_internal(ctx, assets)?;

    // Memeriksa apakah max_shares_burn tidak nol dan shares yang di-burn melebihi maksimum
    if max_shares_burn != 0 && shares_burned > max_shares_burn {
        // Mengembalikan error jika shares yang di-burn melebihi maksimum
        return Err(ErrorCodes::FTokenMaxAmount.into());
    }

    // Mengembalikan jumlah shares yang di-burn dalam Ok
    Ok(shares_burned)
}

///////////////////////////////////////////////////////////////
//                            REDEEM
///////////////////////////////////////////////////////////////

/// @notice If `shares` equals u64::MAX then the whole balance of `owner` is withdrawn.
///         Recommended to use `withdraw()` over redeem because it is more gas efficient and can set specific amount.
///         Recommended to use `redeem()` with a `minAmountOut` param instead to set acceptable limit.
/// @return assets withdrawn assets amount
// Fungsi untuk melakukan redeem fToken shares dan menerima aset
pub fn redeem(ctx: Context<Withdraw>, shares: u64) -> Result<u64> {
    // Memanggil fungsi redeem_internal untuk melakukan redeem dengan shares yang diberikan
    let assets = redeem_internal(ctx, shares)?;

    // Mengembalikan jumlah aset yang diterima dalam Ok
    Ok(assets)
}

/// @notice same as redeem() but with an additional setting for minimum output amount.
/// reverts with `FTokenMinAmountOut()` if `minAmountOut` of assets is not reached.
// Fungsi untuk melakukan redeem dengan validasi jumlah minimum aset yang diterima
pub fn redeem_with_min_amount_out(
    // Context yang berisi akun-akun yang diperlukan untuk redeem
    ctx: Context<Withdraw>,
    // Jumlah fToken shares yang akan di-redeem
    shares: u64,
    // Jumlah minimum aset yang harus diterima (slippage protection)
    min_amount_out: u64,
) -> Result<()> {
    // Memanggil fungsi redeem_internal untuk melakukan redeem dengan shares yang diberikan
    let assets = redeem_internal(ctx, shares)?;

    // Memeriksa apakah jumlah aset yang diterima lebih kecil dari minimum yang diharapkan
    if assets < min_amount_out {
        // Mengembalikan error jika aset yang diterima di bawah minimum
        return Err(ErrorCodes::FTokenMinAmountOut.into());
    }

    // Mengembalikan Ok jika redeem berhasil dan memenuhi minimum aset
    Ok(())
}
