use anchor_lang::prelude::*;

use crate::{
    constants::{
        EXCHANGE_PRICES_PRECISION, FOUR_DECIMALS, LOWER_DECIMALS_OPERATE, MAX_OPERATE, MIN_OPERATE,
        MIN_OPERATE_LOWER_DECIMALS_AMOUNT, THREE_DECIMALS,
    },
    errors::ErrorCodes,
    invokes::{OracleCpiAccounts, RATE_OUTPUT_DECIMALS},
    state::*,
};

use library::math::{casting::*, safe_math::*, tick::TickMath, u256::safe_multiply_divide};
use liquidity::state::UserSupplyPosition;

// Fungsi untuk mendapatkan dan memvalidasi exchange rate dari oracle
pub fn get_sanitized_exchange_rate(
    // Referensi mutable ke exchange rate yang akan divalidasi dan dimodifikasi
    exchange_rate: &mut u128,
    // Harga exchange untuk supply token
    supply_ex_price: u128,
    // Harga exchange untuk borrow token
    borrow_ex_price: u128,
) -> Result<u128> {
    // Membuat salinan dari exchange_rate untuk diproses
    let mut exchange_rate = exchange_rate.clone();

    // Note if price would come back as 0 `get_tick_at_ratio` will fail
    // Memeriksa apakah exchange_rate berada dalam range yang valid (10^6 hingga 10^24)
    if exchange_rate > 10u128.pow(24) || exchange_rate < 10u128.pow(6) {
        // capping to 1B USD per 1 Bitcoin at 15 oracle precision
        // Mengembalikan error jika exchange_rate di luar range
        return Err(error!(ErrorCodes::VaultInvalidOraclePrice));
    }

    // Mengalikan exchange_rate dengan supply_ex_price dan membagi dengan borrow_ex_price
    exchange_rate = safe_multiply_divide(exchange_rate, supply_ex_price, borrow_ex_price)?;

    // Memeriksa apakah hasil perhitungan adalah 0
    if exchange_rate == 0 {
        // Mengembalikan error jika exchange_rate menjadi 0
        return Err(error!(ErrorCodes::VaultInvalidOraclePrice));
    }

    // capping oracle pricing: This means we are restricting collateral price to never go above 1e26
    // Above 1e26 precisions gets too low for calculations
    // This will never happen for all good token pairs (for example, WBTC/USD pair when WBTC price is $1M, oracle price will come as 1e21)
    // Restricting oracle price doesn't pose any risk to protocol as we are capping collateral price, meaning if price is above 1e26
    // user is simply not able to borrow more

    // Membatasi exchange_rate maksimal ke 10^26 untuk menjaga presisi perhitungan
    if exchange_rate > 10u128.pow(26) {
        // Mengatur exchange_rate ke 10^26 jika melebihi batas
        exchange_rate = 10u128.pow(26);
    }

    // Mengembalikan exchange_rate yang sudah divalidasi dan dibatasi
    Ok(exchange_rate)
}

// Fungsi untuk memeriksa apakah posisi pengguna aman setelah operasi
pub fn check_if_position_safe<'info>(
    // Referensi ke context yang berisi accounts dan remaining_accounts
    ctx: &Context<'_, '_, 'info, 'info, Operate<'info>>,
    // Referensi ke variabel memory yang berisi informasi posisi setelah operasi
    memory_vars: &Box<OperateMemoryVars>,
    // Faktor collateral untuk validasi (dalam 3 desimal)
    collateral_factor: u128,
    // Threshold liquidation untuk validasi (dalam 3 desimal)
    liquidation_threshold: u128,
    // Harga exchange untuk supply token
    supply_ex_price: u128,
    // Harga exchange untuk borrow token
    borrow_ex_price: u128,
    // Jumlah collateral baru yang ditambah (positif) atau dikurangi (negatif)
    new_col: i128,
    // Jumlah debt baru yang ditambah (positif) atau dikurangi (negatif)
    new_debt: i128,
    // Vector yang berisi indeks untuk mengakses remaining_accounts
    remaining_accounts_indices: &Vec<u8>,
) -> Result<()> {
    // if debt is greater than 0 & transaction includes borrow or withdraw (incl. combinations such as deposit + borrow etc.)
    // -> check collateral factor
    // for deposit / payback -> check liquidation threshold.
    // calc for net debt can be unchecked as memory_vars.dust_debt_raw can not be > memory_vars.debt_raw:
    // memory_vars.dust_debt_raw is the result of memory_vars.debt_raw - x where x > 0 see _addDebtToTickWrite()

    // Oracle returns price at 100% ratio.
    // debt price w.r.t to col in 1e15
    // Mengatur start_index ke 0 untuk mengambil oracle sources
    let start_index: usize = 0;
    // Menghitung end_index dengan menambahkan panjang oracle sources dari remaining_accounts_indices[0]
    let end_index: usize = start_index + remaining_accounts_indices[0].cast::<usize>()?;

    // Memeriksa apakah remaining_accounts memiliki cukup akun untuk oracle sources
    if ctx.remaining_accounts.len() < end_index {
        // Mengembalikan error jika remaining_accounts terlalu pendek
        return Err(error!(ErrorCodes::VaultOperateRemainingAccountsTooShort));
    }

    // Mengambil slice dari remaining_accounts dan mengkonversi ke AccountInfo
    let remaining_accounts = ctx
        .remaining_accounts
        .iter()
        // Mengambil akun hingga end_index
        .take(end_index)
        // Melewati akun dari start_index
        .skip(start_index)
        // Mengkonversi setiap akun ke AccountInfo
        .map(|x| x.to_account_info())
        // Mengumpulkan hasil ke dalam vector
        .collect::<Vec<_>>();

    // Mengambil nonce dari oracle account untuk CPI call
    let nonce: u16 = ctx.accounts.oracle.nonce;
    // Membuat struct OracleCpiAccounts dengan oracle_program, oracle, dan remaining_accounts
    let oracle_cpi_accounts = OracleCpiAccounts {
        // Mengambil oracle_program dari context
        oracle_program: ctx.accounts.oracle_program.to_account_info(),
        // Mengambil oracle dari context
        oracle: ctx.accounts.oracle.to_account_info(),
        // Menggunakan remaining_accounts yang sudah diproses
        remaining_accounts: remaining_accounts,
    };

    // Melakukan CPI call ke oracle untuk mendapatkan kedua exchange rate (liquidate dan operate)
    let (mut exchange_rate_liquidate, mut exchange_rate_operate): (u128, u128) =
        oracle_cpi_accounts.get_both_exchange_rate(nonce)?;

    // Menentukan exchange_rate, threshold, dan error_code berdasarkan tipe operasi
    let (exchange_rate, threshold, error_code) = if new_col < 0 || new_debt > 0 {
        // withdraw or borrow, check collateral factor
        // Jika ada withdraw atau borrow, gunakan exchange_rate_operate dan collateral_factor
        (
            // Menggunakan exchange_rate_operate untuk withdraw/borrow
            &mut exchange_rate_operate,
            // Menggunakan collateral_factor untuk validasi
            collateral_factor,
            // Error code untuk posisi di atas collateral factor
            ErrorCodes::VaultPositionAboveCF,
        )
    } else {
        // deposit or payback, check liquidation threshold
        // Jika ada deposit atau payback, gunakan exchange_rate_liquidate dan liquidation_threshold
        (
            // Menggunakan exchange_rate_liquidate untuk deposit/payback
            &mut exchange_rate_liquidate,
            // Menggunakan liquidation_threshold untuk validasi
            liquidation_threshold,
            // Error code untuk posisi di atas liquidation threshold
            ErrorCodes::VaultPositionAboveLiquidationThreshold,
        )
    };

    // Memvalidasi dan membatasi exchange_rate menggunakan fungsi get_sanitized_exchange_rate
    *exchange_rate = get_sanitized_exchange_rate(exchange_rate, supply_ex_price, borrow_ex_price)?;

    // Calculate ratio (at cf or lt depending above), then convert to tick boundary
    // Menghitung check_ratio dengan mengalikan exchange_rate dengan threshold dan membagi dengan THREE_DECIMALS
    let mut check_ratio: u128 = (*exchange_rate)
        // Mengalikan dengan threshold (collateral_factor atau liquidation_threshold)
        .safe_mul(threshold)?
        // Membagi dengan THREE_DECIMALS untuk mendapatkan rasio
        .safe_div(THREE_DECIMALS)?;

    // Mengkonversi check_ratio ke skala TickMath dengan mengalikan dengan ZERO_TICK_SCALED_RATIO dan membagi dengan 10^RATE_OUTPUT_DECIMALS
    check_ratio = safe_multiply_divide(
        // Menggunakan check_ratio yang sudah dihitung
        check_ratio,
        // Mengalikan dengan ZERO_TICK_SCALED_RATIO
        TickMath::ZERO_TICK_SCALED_RATIO,
        // Membagi dengan 10^RATE_OUTPUT_DECIMALS
        10u128.pow(RATE_OUTPUT_DECIMALS),
    )?;

    // Memeriksa apakah tick pengguna lebih besar dari tick pada check_ratio
    if memory_vars.tick > TickMath::get_tick_at_ratio(check_ratio)?.0 {
        // Exceeded safety boundary
        // For CF: Above CF, user should only be allowed to reduce ratio either by paying debt or by depositing more collateral.
        //          Not comparing collateral as user can potentially use safe/deleverage to reduce tick & debt.
        //          On use of safe/deleverage, collateral will decrease but debt will decrease as well making the overall position safer.
        // For LT: User must bring position into safe territory with deposit or payback, not just slightly safer but still above LT.
        // Mengembalikan error jika posisi melebihi batas keamanan
        return Err(error!(error_code));
    }

    // Mengembalikan Ok jika posisi aman
    Ok(())
}

// Fungsi untuk memeriksa apakah withdrawal aman berdasarkan withdrawal gap
pub fn check_if_withdrawal_safe_for_withdrawal_gap(
    // Withdrawal gap dalam 3 desimal (100 = 10%)
    withdrawal_gap: u64,
    // Jumlah collateral yang akan diwithdraw (negatif)
    new_col: i128,
    // Harga exchange untuk liquidity supply token
    liquidity_ex_price: u128,
    // Referensi ke user supply position account dari liquidity
    user_supply_position: &AccountLoader<UserSupplyPosition>,
) -> Result<()> {
    // Jika withdrawal_gap adalah 0, tidak ada batasan withdrawal
    if withdrawal_gap == 0 {
        // Mengembalikan Ok tanpa validasi lebih lanjut
        return Ok(());
    }

    // Memuat user supply position account dari liquidity
    let user_supply_position_account = user_supply_position.load()?;

    // Mengambil withdrawal limit dan vault supply position amount dari user supply position
    let (liquidity_withdrawal_limit, vault_supply_position_amount) =
        // Menghitung withdrawal limit sebelum operasi
        user_supply_position_account.calc_withdrawal_limit_before_operate()?;

    // Jika liquidity_withdrawal_limit adalah 0, tidak ada batasan withdrawal
    if liquidity_withdrawal_limit == 0 {
        // Mengembalikan Ok tanpa validasi lebih lanjut
        return Ok(());
    }

    // Menghitung jumlah withdrawal pengguna dalam format raw
    let user_withdrawal = new_col
        // Mengambil absolute value dari new_col
        .abs()
        // Mengkonversi ke u128
        .cast::<u128>()?
        // Mengalikan dengan EXCHANGE_PRICES_PRECISION untuk scaling
        .safe_mul(EXCHANGE_PRICES_PRECISION)?
        // Membagi dengan liquidity_ex_price untuk mendapatkan raw amount
        .safe_div(liquidity_ex_price)?;

    // max is vault's supply * 1000 -> Overflowing is impossible.
    // Menghitung available withdrawal dengan mengurangi withdrawal gap dari vault supply position
    let available_withdrawal = vault_supply_position_amount
        // Mengalikan dengan (THREE_DECIMALS - withdrawal_gap) untuk menghitung available amount
        .safe_mul(THREE_DECIMALS.safe_sub(withdrawal_gap.cast()?)?)?
        // Membagi dengan THREE_DECIMALS untuk mendapatkan hasil akhir
        .safe_div(THREE_DECIMALS)?;

    // (liquidityUserSupply - withdrawalGap - liquidityWithdrawalLimit) should NOT be less than user's withdrawal
    // Memeriksa apakah available withdrawal dikurangi withdrawal limit lebih besar dari user withdrawal
    if (available_withdrawal.saturating_sub(liquidity_withdrawal_limit)) < user_withdrawal {
        // Mengembalikan error jika user withdrawal melebihi batas yang diizinkan
        return Err(error!(ErrorCodes::VaultWithdrawMoreThanOperateLimit));
    }

    // Mengembalikan Ok jika withdrawal aman
    Ok(())
}

// Fungsi untuk memeriksa apakah rasio aman untuk operasi deposit
pub fn check_if_ratio_safe_for_deposit(
    // Referensi ke variabel memory yang berisi informasi posisi setelah operasi
    memory_vars: &Box<OperateMemoryVars>,
    // Referensi ke state lama yang berisi informasi posisi sebelum operasi
    old_state: &OldState,
    // Net debt raw baru setelah operasi (total debt - dust debt)
    new_net_debt_raw: u128,
) -> Result<()> {
    // Menghitung rasio baru berdasarkan net debt raw baru dan collateral raw
    let new_ratio = memory_vars.get_new_ratio(new_net_debt_raw)?;
    // Mengambil rasio lama dari state sebelum operasi
    let old_ratio = old_state.get_old_ratio()?;

    // Memeriksa apakah rasio baru lebih besar dari rasio lama
    if new_ratio > old_ratio {
        // Mengembalikan error jika rasio meningkat (posisi menjadi lebih berisiko)
        return Err(error!(ErrorCodes::VaultInvalidPaybackOrDeposit));
    }

    // Mengembalikan Ok jika rasio aman (menurun atau tetap)
    Ok(())
}

// Fungsi untuk menambahkan debt pengguna ke tick dan menghitung dust debt
pub fn add_debt_to_tick<'info>(
    // Referensi mutable ke tick data account yang akan diupdate
    tick_data: &mut AccountLoader<'info, Tick>,
    // Referensi mutable ke tick ID liquidation account untuk menyimpan status liquidation
    tick_id_liquidation: &mut AccountLoader<'info, TickIdLiquidation>,
    // Referensi ke tick has debt accounts untuk update bit tracking
    tick_has_debt_accounts: &Box<TickHasDebtAccounts<'info>>,
    // Total collateral raw pengguna
    total_col_raw: u128,
    // Net debt raw pengguna (total debt - dust debt)
    net_debt_raw: u128,
    // Minimum debt yang diizinkan
    min_debt: u128,
) -> Result<(i32, u32, u128, u128)> {
    // Memeriksa apakah net debt raw lebih kecil dari minimum debt
    if net_debt_raw < min_debt {
        // Mengembalikan error jika debt terlalu kecil
        return Err(error!(ErrorCodes::VaultUserDebtTooLow));
    }

    // Calculate ratio
    // Menghitung rasio dengan mengalikan net_debt_raw dengan ZERO_TICK_SCALED_RATIO dan membagi dengan total_col_raw
    let ratio: u128 = net_debt_raw
        // Mengalikan dengan ZERO_TICK_SCALED_RATIO untuk scaling
        .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
        // Membagi dengan total_col_raw untuk mendapatkan rasio
        .safe_div(total_col_raw)?;

    // Get tick at ratio (floor)
    // Mengambil tick pada rasio yang dihitung (pembulatan ke bawah)
    let (mut tick, ratio_at_tick) = TickMath::get_tick_at_ratio(ratio)?;

    // Increase tick by 1 and ratio by one tick (1.0015x)
    // Menambahkan tick sebesar 1 untuk memastikan pengguna berada di tick yang lebih tinggi
    tick = tick.safe_add(1)?;
    // Menghitung rasio baru pada tick yang lebih tinggi
    let ratio_new: u128 = ratio_at_tick
        // Mengalikan dengan TICK_SPACING untuk mendapatkan rasio pada tick berikutnya
        .safe_mul(TickMath::TICK_SPACING)?
        // Membagi dengan FOUR_DECIMALS untuk normalisasi
        .safe_div(FOUR_DECIMALS)?;

    // Calculate user's debt with the adjusted ratio
    // Menghitung debt raw pengguna dengan rasio yang disesuaikan
    let user_raw_debt: u128 = ratio_new
        // Mengalikan dengan total_col_raw
        .safe_mul(total_col_raw)?
        // Melakukan right shift sebesar TickMath::SHIFT untuk pembagian
        .safe_shr(TickMath::SHIFT)?;

    // Menghitung dust debt sebagai selisih antara user_raw_debt dan net_debt_raw
    let dust_debt: u128 = user_raw_debt.safe_sub(net_debt_raw)?;

    // Memuat tick data dengan mutable access
    let mut tick_data_load = tick_data.load_mut()?;
    // Memvalidasi bahwa tick yang dimuat sesuai dengan tick yang akan diupdate
    tick_data_load.validate(tick)?;

    // Mengambil total_ids dari tick data (jumlah ID yang pernah dibuat untuk tick ini)
    let mut tick_id: u32 = tick_data_load.total_ids;
    // Mendeklarasikan variabel untuk menyimpan debt baru di tick
    let tick_new_debt;

    // Memeriksa apakah tick sudah diinisialisasi dan belum dilunasi
    if tick_id > 0 && !tick_data_load.is_liquidated() {
        // Current debt in the tick
        // Mengambil debt raw yang sudah ada di tick
        let tick_existing_raw_debt = tick_data_load.get_raw_debt()?;

        // Tick's already initialized and not liquidated. Hence simply add the debt
        // Menambahkan debt pengguna ke debt yang sudah ada di tick
        tick_new_debt = tick_existing_raw_debt.safe_add(user_raw_debt)?;

        // Memeriksa apakah tick sebelumnya tidak memiliki debt
        if tick_existing_raw_debt == 0 {
            // Mengupdate bit tracking untuk menandai tick memiliki debt
            tick_has_debt_accounts.update_tick_has_debt(tick, true)?;
        }
    } else {
        // Liquidation happened or tick getting initialized for the first time
        // Jika tick sudah pernah dilunasi atau baru pertama kali diinisialisasi
        if tick_id > 0 {
            // Tick sudah pernah dilunasi sebelumnya
            // Memuat tick ID liquidation account dengan mutable access
            let mut tick_id_liquidation_load = tick_id_liquidation.load_mut()?;

            // Check that tick_id_liquidation matches the tick we're updating
            // Memvalidasi bahwa tick_id_liquidation sesuai dengan tick dan tick_id yang akan diupdate
            tick_id_liquidation_load.validate(tick, tick_id)?;

            // Liquidation happened, move data to tickID
            // Find the right set in the liquidation data
            // Menyimpan status liquidation tick ke tick_id_liquidation account
            tick_id_liquidation_load.set_tick_status(
                // Menggunakan tick_id untuk menentukan set mana yang akan diupdate
                tick_id,
                // Menggunakan flag is_fully_liquidated dari tick data lama
                tick_data_load.is_fully_liquidated(),
                // Menggunakan liquidation_branch_id dari tick data lama
                tick_data_load.liquidation_branch_id,
                // Menggunakan debt_factor dari tick data lama
                tick_data_load.debt_factor,
            );
        }

        // Mengatur tick_new_debt ke user_raw_debt karena tick baru atau sudah dilunasi
        tick_new_debt = user_raw_debt;
        // Mengupdate bit tracking untuk menandai tick memiliki debt
        tick_has_debt_accounts.update_tick_has_debt(tick, true)?;
        // Menambahkan tick_id sebesar 1 untuk tick berikutnya
        tick_id = tick_id + 1;
        // Menyimpan total_ids baru ke tick data
        tick_data_load.total_ids = tick_id;
    }

    // Memeriksa apakah debt baru di tick lebih kecil dari minimum debt
    if tick_new_debt < min_debt {
        // Mengembalikan error jika debt di tick terlalu kecil
        return Err(error!(ErrorCodes::VaultTickDebtTooLow));
    }

    // reset data
    // Mereset flag is_liquidated ke 0 karena tick baru tidak dilunasi
    tick_data_load.is_liquidated = 0;
    // Mereset flag is_fully_liquidated ke 0 karena tick baru tidak 100% dilunasi
    tick_data_load.is_fully_liquidated = 0;
    // Mereset liquidation_branch_id ke 0 karena tick baru tidak dilunasi
    tick_data_load.liquidation_branch_id = 0;
    // Mereset debt_factor ke 0 karena tick baru tidak dilunasi
    tick_data_load.debt_factor = 0;
    // Menyimpan debt baru ke tick data
    tick_data_load.set_raw_debt(tick_new_debt)?;

    // Mengembalikan tuple berisi (tick, tick_id, user_raw_debt, dust_debt)
    Ok((tick, tick_id, user_raw_debt, dust_debt))
}

// Fungsi private untuk memeriksa apakah jumlah operasi valid
fn check_if_amount_is_valid(amount: i128, decimals: u8) -> Result<()> {
    // If greater than 4 decimals, use MIN_OPERATE, otherwise use MIN_OPERATE_LOWER_DECIMALS_AMOUNT (10)
    // Menentukan minimum amount berdasarkan jumlah desimal token
    let minimum_amount = if decimals >= LOWER_DECIMALS_OPERATE {
        // Jika desimal >= 4, gunakan MIN_OPERATE standar
        MIN_OPERATE
    } else {
        // Jika desimal < 4, gunakan MIN_OPERATE_LOWER_DECIMALS_AMOUNT yang lebih kecil
        MIN_OPERATE_LOWER_DECIMALS_AMOUNT
    };

    // Memeriksa apakah amount valid (tidak terlalu kecil dan tidak terlalu besar)
    if
    // withdrawal or deposit or borrow or payback cannot be too small
    // Jika amount tidak 0 dan absolute value lebih kecil dari minimum_amount
    (amount != 0 && amount.unsigned_abs() < minimum_amount )
        // amounts must not be too big
        // Atau jika amount tidak i128::MIN dan absolute value lebih besar dari MAX_OPERATE
        || (amount != i128::MIN && amount.unsigned_abs() > MAX_OPERATE)
    {
        // Mengembalikan error jika amount tidak valid
        return Err(error!(ErrorCodes::VaultInvalidOperateAmount));
    }

    // Mengembalikan Ok jika amount valid
    Ok(())
}

// Fungsi untuk memverifikasi bahwa jumlah operasi valid
pub fn verify_operate_amounts(
    // Jumlah collateral baru yang ditambah (positif) atau dikurangi (negatif)
    new_col: i128,
    // Jumlah debt baru yang ditambah (positif) atau dikurangi (negatif)
    new_debt: i128,
    // Jumlah desimal dari collateral token
    col_decimals: u8,
    // Jumlah desimal dari debt token
    debt_decimals: u8,
) -> Result<()> {
    // Memeriksa apakah baik new_col maupun new_debt adalah 0
    if new_col == 0 && new_debt == 0 {
        // Mengembalikan error jika tidak ada operasi yang dilakukan
        return Err(error!(ErrorCodes::VaultInvalidOperateAmount));
    }

    // Memvalidasi bahwa new_col valid berdasarkan col_decimals
    check_if_amount_is_valid(new_col, col_decimals)?;
    // Memvalidasi bahwa new_debt valid berdasarkan debt_decimals
    check_if_amount_is_valid(new_debt, debt_decimals)?;

    // Mengembalikan Ok jika semua validasi berhasil
    Ok(())
}
