use anchor_lang::prelude::*;

use crate::{
    constants::{FOUR_DECIMALS, THREE_DECIMALS, X30},
    errors::ErrorCodes,
    invokes::{OracleCpiAccounts, RATE_OUTPUT_DECIMALS},
    state::*,
};

use library::math::{
    casting::*,
    safe_math::*,
    tick::TickMath,
    u256::{safe_multiply_divide, safe_multiply_divide_result},
};

// Fungsi untuk menyelesaikan proses liquidation dan memperbarui state
#[allow(clippy::too_many_arguments)]
pub fn end_liquidate<'info>(
    // Referensi mutable ke data liquidity saat ini yang sedang diproses
    current_data: &mut CurrentLiquidity,
    // Referensi mutable ke variabel memory tick untuk menyimpan informasi tick akhir
    tick_info: &mut TickMemoryVars,
    // Referensi mutable ke variabel memory branch untuk menyimpan informasi branch
    branch_in_memory: &mut BranchMemoryVars,
    // Referensi mutable ke jumlah debt yang sudah dilunasi
    debt_liquidated: &mut u128,
    // Referensi mutable ke jumlah collateral yang sudah dilunasi
    col_liquidated: &mut u128,
    // Rasio collateral per debt yang digunakan untuk perhitungan
    col_per_debt: u128,
    // Minimum debt yang harus tersisa di branch setelah liquidation
    minimum_branch_debt: u128,
) -> Result<()> {
    // Memeriksa apakah debt yang dilunasi >= debt yang tersisa untuk dilunasi
    if *debt_liquidated >= current_data.debt_remaining {
        // Liquidation berakhir antara currentTick & refTick
        // Tidak semua debt yang dapat dilunasi benar-benar dilunasi -> hitung ulang
        // Atur debt_liquidated ke debt_remaining karena itu adalah maksimum yang bisa dilunasi
        *debt_liquidated = current_data.debt_remaining;
        // debt_liquidated di sini terkait dengan parameter input liquidation amount jadi menggunakan u256 safe multiply untuk memastikan tidak ada overflow
        // Hitung collateral yang dilunasi berdasarkan debt dan col_per_debt ratio
        *col_liquidated = safe_multiply_divide(
            *debt_liquidated,
            col_per_debt,
            10u128.pow(RATE_OUTPUT_DECIMALS),
        )?;

        // Liquidating to debt. Calculate final ratio after liquidation
        // Hitung rasio akhir setelah liquidation dengan mengurangi debt dan collateral dari total
        // liquidatable debt - debtLiquidated / liquidatable col - colLiquidated
        let final_ratio: u128 = current_data.get_final_ratio(*col_liquidated, *debt_liquidated)?;

        // Fetching tick of where liquidation ended
        // Ambil tick dan ratio_one_less dari final_ratio yang dihitung
        let (mut final_tick, ratio_one_less) = TickMath::get_tick_at_ratio(final_ratio)?;

        // Memeriksa apakah final_tick lebih kecil dari ref_tick dan partials sudah penuh (X30)
        if (final_tick < current_data.ref_tick) && (tick_info.partials == X30) {
            // This situation might never happen
            // Jika ini terjadi maka mungkin ada edge case precision dari beberapa wei yang mengembalikan 1 tick lebih kecil
            // If the above were to ever happen then tickInfo_.tick only be currentData_.refTick - 1
            // Dalam kasus ini partial akan sangat dekat dengan penuh (X30)
            // Increasing tick by 2 and making partial as 1 which is basically very very near to currentData_.refTick
            // Tambahkan tick sebesar 2 untuk mengkompensasi edge case precision
            final_tick = final_tick.safe_add(2)?;
            // Atur partials ke 1 yang berarti sangat dekat dengan ref_tick
            tick_info.set_partials(1)?;
        } else {
            // Increasing tick by 1 as final ratio will probably be a partial
            // Tambahkan tick sebesar 1 karena final ratio kemungkinan adalah partial
            final_tick = final_tick.safe_add(1)?;

            // Tentukan existing_partials berdasarkan apakah ref_tick sudah dilunasi dan final_tick sama dengan ref_tick
            let existing_partials =
                if current_data.is_ref_tick_liquidated() && final_tick == current_data.ref_tick {
                    // Jika ref_tick sudah dilunasi dan final_tick sama dengan ref_tick, gunakan partials saat ini
                    tick_info.partials
                } else {
                    // Jika tidak, gunakan 0
                    0
                };

            // Taking edge cases where partial comes as 0 or X30 meaning perfect tick
            // Ambil edge cases di mana partial menjadi 0 atau X30 yang berarti perfect tick
            // Hence, increasing or reducing it by 1 as liquidation tick cannot be perfect tick
            // Oleh karena itu, tambahkan atau kurangi sebesar 1 karena liquidation tick tidak bisa perfect tick
            // Hitung partials baru berdasarkan ratio_one_less dan final_ratio
            tick_info.set_partials(get_tick_partials(ratio_one_less, final_ratio)?)?;

            // Validasi bahwa ref_partials aman untuk tick yang diberikan
            current_data
                .check_is_ref_partials_safe_for_tick(existing_partials, tick_info.partials)?;
        }

        // Atur final_tick ke tick_info
        tick_info.set_tick(final_tick);
    } else {
        // End in liquidation threshold
        // Liquidation berakhir di liquidation threshold
        // finalRatio_ = current_data.ref_ratio
        // Increasing liquidation threshold tick by 1 partial. With 1 partial it'll reach to the next tick
        // Tambahkan liquidation threshold tick sebesar 1. Dengan 1 partial akan mencapai tick berikutnya
        // Ratio change will be negligible. Doing this as liquidation threshold tick can also be a perfect non-liquidated tick
        // Perubahan rasio akan sangat kecil. Melakukan ini karena liquidation threshold tick juga bisa perfect non-liquidated tick
        // Atur tick ke ref_tick + 1
        tick_info.set_tick(current_data.ref_tick.safe_add(1)?);

        // Making partial as 1 so it doesn't stay perfect tick
        // Atur partials ke 1 sehingga tidak tetap perfect tick
        tick_info.set_partials(1)?;
        // Length is not needed as only partials are written to storage
        // Panjang tidak diperlukan karena hanya partials yang ditulis ke storage
    }

    // debtFactor = debtFactor * (liquidatableDebt - debtLiquidated) / liquidatableDebt
    // Hitung debt factor baru berdasarkan debt yang dilunasi
    // -> debtFactor * leftOverDebt / liquidatableDebt
    let debt_factor = current_data.get_debt_factor(*debt_liquidated)?;

    // Perbarui total debt dan collateral yang dilunasi di current_data
    current_data.update_totals(*debt_liquidated, *col_liquidated)?;

    // Updating branch's debt factor & write to storage as liquidation is over
    // Perbarui debt factor branch dan tulis ke storage karena liquidation sudah selesai
    // Using branch.debt_factor.mul_div_big_number() to match the Solidity .mulDivBigNumber()
    // Menggunakan branch.debt_factor.mul_div_big_number() untuk match dengan Solidity .mulDivBigNumber()
    branch_in_memory.update_branch_debt_factor(debt_factor)?;

    // Memeriksa apakah debt yang tersisa di branch lebih kecil dari minimum_branch_debt
    if current_data.debt < minimum_branch_debt {
        // This can happen when someone tries to create a dust tick
        // Ini bisa terjadi ketika seseorang mencoba membuat dust tick
        return Err(error!(ErrorCodes::VaultBranchDebtTooLow));
    }

    Ok(())
}

// Fungsi untuk mendapatkan tick liquidation dari harga oracle
#[allow(clippy::too_many_arguments)]
pub fn get_ticks_from_oracle_price<'info>(
    // Referensi ke context yang berisi accounts dan remaining_accounts
    ctx: &Context<'_, '_, 'info, 'info, Liquidate<'info>>,
    // Referensi ke konfigurasi vault
    vault_config: &VaultConfig,
    // Harga exchange untuk supply token
    supply_ex_price: u128,
    // Harga exchange untuk borrow token
    borrow_ex_price: u128,
    // Vector yang berisi indeks untuk mengakses remaining_accounts
    remaining_accounts_indices: &Vec<u8>,
) -> Result<(u128, i32, i32)> {
    // Atur start_index ke 0
    let start_index: usize = 0;
    // Hitung end_index dengan menambahkan panjang oracle sources dari remaining_accounts_indices[0]
    let end_index: usize = start_index + remaining_accounts_indices[0].cast::<usize>()?;

    // Validasi bahwa remaining_accounts memiliki cukup akun untuk oracle sources
    if ctx.remaining_accounts.len() < end_index {
        return Err(error!(ErrorCodes::VaultLiquidateRemainingAccountsTooShort));
    }

    // Ambil slice dari remaining_accounts dari start_index hingga end_index dan konversi ke AccountInfo
    let remaining_accounts = ctx
        .remaining_accounts
        .iter()
        .take(end_index)
        .skip(start_index)
        .map(|x| x.to_account_info())
        .collect::<Vec<_>>();

    // Ambil nonce dari oracle account
    let nonce: u16 = ctx.accounts.oracle.nonce;
    // Buat OracleCpiAccounts dengan oracle_program, oracle, dan remaining_accounts
    let oracle_cpi_accounts = OracleCpiAccounts {
        oracle_program: ctx.accounts.oracle_program.to_account_info(),
        oracle: ctx.accounts.oracle.to_account_info(),
        remaining_accounts: remaining_accounts,
    };

    // Ambil exchange rate dari oracle melalui CPI call
    let exchange_rate: u128 = oracle_cpi_accounts.get_exchange_rate_liquidate(nonce)?;

    // Note if price would come back as 0 `get_tick_at_ratio` will fail
    // Catatan jika harga kembali sebagai 0 `get_tick_at_ratio` akan gagal
    // Validasi bahwa exchange_rate tidak melebihi 10^24 dan tidak sama dengan 0
    if exchange_rate > 10u128.pow(24) || exchange_rate == 0 {
        // capping to 1B USD per 1 Bitcoin at 15 oracle precision
        // Membatasi ke 1B USD per 1 Bitcoin pada 15 oracle precision
        return Err(error!(ErrorCodes::VaultInvalidOraclePrice));
    }

    // max possible debt_per_col = 1e24 * 1e19 / 1e12 so 1e31. must be done in u256 to avoid potential overflow.
    // Hitung debt_per_col dengan mengalikan exchange_rate dengan supply_ex_price dan membagi dengan borrow_ex_price
    // (exchange prices can only ever increase ensured in load_exchange_prices)
    // (harga exchange hanya bisa naik dijamin di load_exchange_prices)
    let debt_per_col_result =
        safe_multiply_divide_result(exchange_rate, supply_ex_price, borrow_ex_price)?;

    // Ambil debt_per_col dengan pembulatan ke bawah dari hasil
    let mut debt_per_col = debt_per_col_result.get(); // Use floor for ratio calculations

    // Validasi bahwa debt_per_col tidak sama dengan 0
    if debt_per_col == 0 {
        return Err(error!(ErrorCodes::VaultInvalidOraclePrice));
    }

    // capping oracle pricing to 1e26 after applying exchange prices to guarantee enough precision
    // Batasi oracle pricing ke 1e26 setelah menerapkan exchange prices untuk menjamin presisi yang cukup
    if debt_per_col > 10u128.pow(26) {
        debt_per_col = 10u128.pow(26);
    }

    // For col_per_debt, we need to round up the debt_per_col to ensure col_per_debt rounds down
    // Untuk col_per_debt, kami perlu membulatkan ke atas debt_per_col untuk memastikan col_per_debt membulatkan ke bawah
    let debt_per_col_rounded_up = debt_per_col_result.get_ceil()?;

    // Raw colPerDebt in 15 decimals, at minimum this comes out at 1e4 precision
    // Hitung raw_col_per_debt dengan membagi 10^(RATE_OUTPUT_DECIMALS * 2) dengan debt_per_col_rounded_up
    let raw_col_per_debt: u128 = 10u128
        .pow(RATE_OUTPUT_DECIMALS * 2)
        .safe_div(debt_per_col_rounded_up)?;

    // debt_per_col max possible = 1e26, min possible = 21646 (does not reach MIN_RATIO, see below)
    // raw_col_per_debt max possible = 1e30 / 21646 = ~4e25, min possible = 1e4

    // Calculate col_per_debt with liquidation penalty
    // Hitung col_per_debt dengan menambahkan liquidation penalty ke raw_col_per_debt
    // Liquidation penalty in 4 decimals (1e2 = 1%)
    // Penalti liquidation dalam 4 desimal (1e2 = 1%)
    let col_per_debt: u128 = raw_col_per_debt
        .safe_mul(FOUR_DECIMALS.safe_add(vault_config.liquidation_penalty.cast()?)?)?
        .safe_div(FOUR_DECIMALS)?;

    // considering "ratioX48" supports between 6093 and 13002088133096036565414295:

    // when debt_per_col = 1 we do 281474976710656 / 1e15 = 0. <- below MIN RATIO, would error in get_tick_at_ratio()
    // error for any where debt_per_col < ~22000 (x * 281474976710656 / 1e15 = 6093 -> x = 21646, plus consider LT)

    // debt_per_col must max ever end up so that 4e25 * 281474976710656 / 1e15 = 11258999068426240000000000
    //                             fits into max ratio of                        13002088133096036565414295
    // setting to allow up to max 1e26 to cover range of possibilities around liquidation threshold.

    // Calculate liquidation tick (tick at liquidation threshold ratio)
    // Hitung liquidation tick (tick pada liquidation threshold ratio)
    // Convert debt_per_col to get ratio at liquidation threshold
    // Konversi debt_per_col untuk mendapatkan rasio pada liquidation threshold
    let liquidation_ratio: u128 = safe_multiply_divide(
        debt_per_col,
        TickMath::ZERO_TICK_SCALED_RATIO,
        10u128.pow(RATE_OUTPUT_DECIMALS),
    )?;

    // Liquidation threshold in 3 decimals (900 = 90%)
    // Hitung threshold_ratio dengan mengalikan liquidation_ratio dengan liquidation_threshold dan membagi dengan THREE_DECIMALS
    let threshold_ratio: u128 = liquidation_ratio
        .safe_mul(vault_config.liquidation_threshold.cast()?)?
        .safe_div(THREE_DECIMALS)?;

    // Ambil liquidation_tick dari threshold_ratio
    let (liquidation_tick, _) = TickMath::get_tick_at_ratio(threshold_ratio)?;

    // Calculate liquidation max limit tick (tick at max limit ratio)
    // Hitung liquidation max limit tick (tick pada max limit ratio)
    let max_ratio: u128 = liquidation_ratio
        .safe_mul(vault_config.liquidation_max_limit.cast()?)?
        .safe_div(THREE_DECIMALS)?;

    // get liquidation max limit tick (tick at liquidation max limit ratio)
    // Ambil max_tick dari max_ratio
    let (max_tick, _) = TickMath::get_tick_at_ratio(max_ratio)?;

    // Kembalikan tuple berisi col_per_debt, liquidation_tick, dan max_tick
    Ok((col_per_debt, liquidation_tick, max_tick))
}
