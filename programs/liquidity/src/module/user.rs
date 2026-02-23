use anchor_lang::prelude::*;

use crate::utils::token::handle_transfer_or_claim;
use crate::{constants::*, errors::*, events::*, state::*};
use library::{
    math::{casting::*, safe_math::*},
    structs::TokenTransferParams,
    token::*,
};

/// @notice Pre-operate function to set interacting protocol and timestamp before calling the operate function
/// @param _mint mint to operate on
// Fungsi untuk menyiapkan state sebelum operasi supply/borrow dilakukan
pub fn pre_operate(ctx: Context<PreOperate>, _mint: Pubkey) -> Result<()> {
    // Memuat token_reserve untuk diupdate dengan informasi interaksi
    let mut token_reserve = ctx.accounts.token_reserve.load_mut()?;

    // One of the positions must be present
    // Memeriksa apakah minimal salah satu dari user_supply_position atau user_borrow_position ada
    if ctx.accounts.user_supply_position.is_none() && ctx.accounts.user_borrow_position.is_none() {
        // Mengembalikan error jika kedua position tidak ada
        return Err(ErrorCodes::InvalidParams.into());
    }

    // set interacting protocol and timestamp
    // Mengatur protocol yang sedang berinteraksi dengan liquidity pool
    token_reserve.interacting_protocol = ctx.accounts.protocol.key();
    // Mengatur timestamp Unix saat ini sebagai waktu interaksi
    token_reserve.interacting_timestamp = Clock::get()?.unix_timestamp.cast()?;
    // Mengatur balance vault saat ini sebagai balance awal untuk verifikasi transfer
    token_reserve.interacting_balance = balance_of(&ctx.accounts.vault.to_account_info())?;

    // Mengembalikan Ok jika pre-operate berhasil
    Ok(())
}

/// @notice Single function which handles supply, withdraw, borrow & payback
/// @param supply_amount if +ve then supply, if -ve then withdraw, if 0 then nothing
/// @param borrow_amount if +ve then borrow, if -ve then payback, if 0 then nothing
/// @param withdraw_to address to withdraw to
/// @param borrow_to address to borrow to
/// @param mint mint to operate on
/// @return supply_exchange_price updated supplyExchangePrice
/// @return borrow_exchange_price updated borrowExchangePrice
// Fungsi utama untuk menangani supply, withdraw, borrow, dan payback dalam satu transaksi
pub fn operate(
    ctx: Context<Operate>,
    supply_amount: i128, // Used max available in rust i128.
    // Jumlah supply (positif) atau withdraw (negatif) yang akan dioperasikan
    borrow_amount: i128,
    // Jumlah borrow (positif) atau payback (negatif) yang akan dioperasikan
    withdraw_to: Pubkey,
    // Alamat tujuan untuk token yang di-withdraw
    borrow_to: Pubkey,
    // Alamat tujuan untuk token yang di-borrow
    transfer_type: TransferType,
    // Tipe transfer (direct atau claim)
) -> Result<(u64, u64)> {
    // Memeriksa apakah supply_amount dan borrow_amount keduanya hampir nol
    if supply_amount.unsigned_abs() < MIN_OPERATE_AMOUNT
        && borrow_amount.unsigned_abs() < MIN_OPERATE_AMOUNT
    {
        // Mengembalikan error jika kedua amount hampir nol
        return Err(ErrorCodes::OperateAmountsNearlyZero.into());
    }

    // Memeriksa apakah supply_amount atau borrow_amount melebihi batas maksimal
    if supply_amount.unsigned_abs() > MAX_OPERATE || borrow_amount.unsigned_abs() > MAX_OPERATE {
        // Mengembalikan error jika amount terlalu besar
        return Err(ErrorCodes::OperateAmountTooBig.into());
    }

    // Memeriksa apakah withdraw_to atau borrow_to tidak didefinisikan saat diperlukan
    if (supply_amount < 0 && withdraw_to == Pubkey::default())
        || (borrow_amount > 0 && borrow_to == Pubkey::default())
    {
        // Mengembalikan error jika alamat tujuan tidak didefinisikan
        return Err(ErrorCodes::UserNotDefined.into());
    }

    // operateAmountIn: deposit + payback
    // Menghitung total jumlah token yang masuk (supply + payback)
    let operate_amount_in: u128 = (supply_amount)
        // Mengambil nilai maksimal antara supply_amount dan 0 (hanya supply yang positif)
        .max(0)
        // Menambahkan dengan nilai maksimal antara -borrow_amount dan 0 (hanya payback yang positif)
        .safe_add((-borrow_amount).max(0))?
        // Mengkonversi dari i128 ke u128
        .cast()?;

    // Memuat token_reserve untuk diupdate dengan hasil operasi
    let mut token_reserve = ctx.accounts.token_reserve.load_mut()?;
    // Mengambil mint token yang akan dioperasikan
    let mint = ctx.accounts.mint.clone();

    // Memeriksa apakah ada token yang masuk (supply atau payback)
    if operate_amount_in > 0 {
        // check if the protocol interacting with LL is the same as the one in the token reserve
        // Memeriksa apakah protocol yang berinteraksi sama dengan yang tersimpan di token_reserve
        if token_reserve.interacting_protocol != ctx.accounts.protocol.key()
            // Memeriksa apakah timestamp interaksi masih sama (dalam blok yang sama)
            || token_reserve.interacting_timestamp != Clock::get()?.unix_timestamp.cast::<u64>()?
        {
            // Mengembalikan error jika pre_operate belum dipanggil atau sudah expired
            return Err(ErrorCodes::DepositExpected.into());
        }

        // Mengambil balance vault yang tercatat saat pre_operate dipanggil
        let last_recorded_balance: u128 = token_reserve.get_interacting_balance()?;

        // Mengambil balance vault saat ini
        let final_recorded_balance: u128 =
            balance_of(&ctx.accounts.vault.to_account_info())?.cast()?;

        // final balance - initial balance
        // Menghitung jumlah token yang benar-benar masuk ke vault
        let net_amount_in: u128 = final_recorded_balance.safe_sub(last_recorded_balance)?;

        // Memeriksa apakah net_amount_in sesuai dengan operate_amount_in (dengan toleransi 1%)
        if net_amount_in < operate_amount_in
            // Memeriksa apakah net_amount_in tidak melebihi operate_amount_in + 1% (MAX_INPUT_AMOUNT_EXCESS)
            || net_amount_in
                > operate_amount_in
                    // Menambahkan 1% ke operate_amount_in
                    .safe_mul(FOUR_DECIMALS.safe_add(MAX_INPUT_AMOUNT_EXCESS)?)?
                    // Membagi dengan FOUR_DECIMALS untuk mendapatkan nilai sebenarnya
                    .safe_div(FOUR_DECIMALS)?
        {
            // Mengembalikan error jika transfer amount di luar batas yang diizinkan
            return Err(ErrorCodes::TransferAmountOutOfBounds.into());
        }
    }

    // Menghitung harga exchange supply dan borrow berdasarkan waktu yang telah berlalu
    let (supply_exchange_price, borrow_exchange_price) =
        token_reserve.calculate_exchange_prices()?;

    // Memeriksa apakah ada operasi supply atau withdraw
    if supply_amount != 0 {
        // Memuat user_supply_position untuk diupdate
        let mut user_supply_position = ctx
            .accounts
            .user_supply_position
            .as_mut()
            // Mengembalikan error jika user_supply_position tidak ada
            .ok_or(ErrorCodes::UserSupplyPositionRequired)?
            // Memuat data dari account
            .load_mut()?;

        // Memeriksa apakah mint dalam user_supply_position sesuai dengan mint yang dioperasikan
        if user_supply_position.mint != mint.key() {
            // Mengembalikan error jika mint tidak sesuai
            return Err(ErrorCodes::MintMismatch.into());
        }

        // Melakukan operasi supply atau withdraw dan mendapatkan jumlah perubahan
        let (new_supply_interest_raw, new_supply_interest_free) =
            user_supply_position.supply_or_withdraw(supply_amount, supply_exchange_price)?;

        // Memeriksa apakah perubahan adalah dalam mode dengan interest
        if new_supply_interest_free == 0 {
            // Mengupdate total supply dengan interest di token_reserve
            token_reserve.set_new_total_supply_with_interest(new_supply_interest_raw)?;
        } else {
            // Mengupdate total supply tanpa interest di token_reserve
            token_reserve.set_new_total_supply_interest_free(new_supply_interest_free)?;
        }
    }

    // Memeriksa apakah ada operasi borrow atau payback
    if borrow_amount != 0 {
        // Memuat user_borrow_position untuk diupdate
        let mut user_borrow_position = ctx
            .accounts
            .user_borrow_position
            .as_mut()
            // Mengembalikan error jika user_borrow_position tidak ada
            .ok_or(ErrorCodes::UserBorrowPositionRequired)?
            // Memuat data dari account
            .load_mut()?;

        // Memeriksa apakah mint dalam user_borrow_position sesuai dengan mint yang dioperasikan
        if user_borrow_position.mint != mint.key() {
            // Mengembalikan error jika mint tidak sesuai
            return Err(ErrorCodes::MintMismatch.into());
        }

        // Melakukan operasi borrow atau payback dan mendapatkan jumlah perubahan
        let (new_borrow_interest_raw, new_borrow_interest_free) =
            user_borrow_position.borrow_or_payback(borrow_amount, borrow_exchange_price)?;

        // Memeriksa apakah perubahan adalah dalam mode dengan interest
        if new_borrow_interest_free == 0 {
            // Mengupdate total borrow dengan interest di token_reserve
            token_reserve.set_new_total_borrow_with_interest(new_borrow_interest_raw)?;
        } else {
            // borrow or payback interest free -> normal amount
            // Mengupdate total borrow tanpa interest di token_reserve
            token_reserve.set_new_total_borrow_interest_free(new_borrow_interest_free)?;
        }
    }

    // calculate utilization. If there is no supply, utilization must be 0 (avoid division by 0)
    // Calculate utilization over scaled values to avoid precision loss from rounding.
    // Menghitung utilization berdasarkan total borrow dan total supply
    let utilization: u16 = token_reserve.calc_utilization(
        // Harga exchange supply untuk konversi raw ke normal
        supply_exchange_price,
        // Harga exchange borrow untuk konversi raw ke normal
        borrow_exchange_price,
        // Jumlah supply yang dioperasikan (untuk perhitungan overflow check)
        Some(supply_amount),
        // Jumlah borrow yang dioperasikan (untuk perhitungan overflow check)
        Some(borrow_amount),
    )?;

    // for borrow operations, ensure max utilization is not reached
    // Memeriksa apakah ada operasi borrow dan utilization tidak melebihi batas maksimal
    if borrow_amount > 0 && utilization > token_reserve.max_utilization {
        // Mengembalikan error jika max utilization tercapai
        return Err(ErrorCodes::MaxUtilizationReached.into());
    }

    // Memuat rate_model untuk menghitung borrow rate baru
    let rate_model = ctx.accounts.rate_model.load()?;
    // Menghitung borrow rate baru berdasarkan utilization
    let new_borrow_rate: u16 = rate_model.calc_borrow_rate_from_utilization(utilization.cast()?)?;

    // Update the TokenReserve account with new values
    // Mengatur borrow rate baru
    token_reserve.borrow_rate = new_borrow_rate;
    // Mengatur utilization terakhir yang dihitung
    token_reserve.last_utilization = utilization;
    // Mengatur timestamp update terakhir ke waktu saat ini
    token_reserve.last_update_timestamp = Clock::get()?.unix_timestamp.cast()?;

    // update exchange prices
    // Mengatur harga exchange supply yang baru
    token_reserve.supply_exchange_price = supply_exchange_price.cast()?;
    // Mengatur harga exchange borrow yang baru
    token_reserve.borrow_exchange_price = borrow_exchange_price.cast()?;

    // Reset interacting state
    // Mereset state interaksi (protocol, timestamp, balance) untuk operasi berikutnya
    token_reserve.reset_interacting_state()?;

    // Sending tokens to user at the end after updating everything
    // Only transfer to user in case of withdraw or borrow
    // Do not transfer for same amounts in same operate(): supply(+) == borrow(+), withdraw(-) == payback(-) (DEX protocol use-case)
    // Memeriksa apakah ada token yang perlu ditransfer ke user (withdraw atau borrow)
    if supply_amount < 0 || borrow_amount > 0 {
        // Set up the amounts to transfer
        // Menghitung jumlah token borrow yang akan ditransfer (hanya jika positif)
        let borrow_transfer_amount: u64 = (borrow_amount).max(0).cast()?;
        // Menghitung jumlah token withdraw yang akan ditransfer (hanya jika positif)
        let withdraw_transfer_amount: u64 = (-supply_amount).max(0).cast()?;
        // Membuat signer seeds untuk PDA signing dengan LIQUIDITY_SEED dan bump
        let liquidity_seeds: &[&[u8]] = &[LIQUIDITY_SEED, &[ctx.accounts.liquidity.bump]];

        // Memeriksa apakah ada withdraw dan borrow dengan alamat tujuan yang sama
        if withdraw_transfer_amount > 0 && borrow_transfer_amount > 0 && withdraw_to == borrow_to {
            // If user is doing borrow & withdraw together and address for both is the same
            // Then transfer tokens of borrow & withdraw together
            // Menghitung total jumlah token yang akan ditransfer
            let total_amount: u64 = withdraw_transfer_amount.safe_add(borrow_transfer_amount)?;

            // Mengambil akun tujuan untuk withdraw
            let withdraw_to_account = ctx
                .accounts
                .withdraw_to_account
                .as_ref()
                // Mengembalikan error jika akun tujuan tidak ada
                .ok_or(ErrorCodes::WithdrawToAccountRequired)?;

            // Melakukan transfer atau menambahkan ke claim account
            let claim_amount = handle_transfer_or_claim(
                // Tipe transfer (direct atau claim)
                &transfer_type,
                // Alamat penerima
                withdraw_to,
                // Akun claim untuk mode claim
                ctx.accounts.withdraw_claim_account.as_ref(),
                // Total claim amount yang sudah ada
                token_reserve.total_claim_amount,
                // Parameter transfer token
                TokenTransferParams {
                    // Akun sumber (vault)
                    source: ctx.accounts.vault.to_account_info(),
                    // Akun tujuan
                    destination: withdraw_to_account.to_account_info(),
                    // Authority untuk signing (liquidity PDA)
                    authority: ctx.accounts.liquidity.to_account_info(), // the liquidity PDA owns the authority to transfer the tokens
                    // Jumlah token yang ditransfer
                    amount: total_amount,
                    // Token program untuk transfer
                    token_program: ctx.accounts.token_program.to_account_info(),
                    // Signer seeds untuk PDA signing
                    signer_seeds: Some(&[&liquidity_seeds]),
                    // Mint token
                    mint: ctx.accounts.mint.clone(),
                },
            )?;

            // Memeriksa apakah ada claim amount yang ditambahkan
            if claim_amount > 0 {
                // Menambahkan claim amount ke total claim amount di token_reserve
                token_reserve.add_claim_amount(claim_amount)?;
            }
        } else {
            // Memeriksa apakah ada withdraw yang perlu ditransfer
            if withdraw_transfer_amount > 0 {
                // Mengambil akun tujuan untuk withdraw
                let withdraw_to_account = ctx
                    .accounts
                    .withdraw_to_account
                    .as_ref()
                    // Mengembalikan error jika akun tujuan tidak ada
                    .ok_or(ErrorCodes::WithdrawToAccountRequired)?;

                // Melakukan transfer atau menambahkan ke claim account untuk withdraw
                let claim_amount = handle_transfer_or_claim(
                    // Tipe transfer (direct atau claim)
                    &transfer_type,
                    // Alamat penerima
                    withdraw_to,
                    // Akun claim untuk mode claim
                    ctx.accounts.withdraw_claim_account.as_ref(),
                    // Total claim amount yang sudah ada
                    token_reserve.total_claim_amount,
                    // Parameter transfer token
                    TokenTransferParams {
                        // Akun sumber (vault)
                        source: ctx.accounts.vault.to_account_info(),
                        // Akun tujuan
                        destination: withdraw_to_account.to_account_info(),
                        // Authority untuk signing (liquidity PDA)
                        authority: ctx.accounts.liquidity.to_account_info(), // the liquidity PDA owns the authority to transfer the tokens
                        // Jumlah token yang ditransfer
                        amount: withdraw_transfer_amount,
                        // Token program untuk transfer
                        token_program: ctx.accounts.token_program.to_account_info(),
                        // Signer seeds untuk PDA signing
                        signer_seeds: Some(&[&liquidity_seeds]),
                        // Mint token
                        mint: ctx.accounts.mint.clone(),
                    },
                )?;

                // Memeriksa apakah ada claim amount yang ditambahkan
                if claim_amount > 0 {
                    // Menambahkan claim amount ke total claim amount di token_reserve
                    token_reserve.add_claim_amount(claim_amount)?;
                }
            }

            // Memeriksa apakah ada borrow yang perlu ditransfer
            if borrow_transfer_amount > 0 {
                // Mengambil akun tujuan untuk borrow
                let borrow_to_account = ctx
                    .accounts
                    .borrow_to_account
                    .as_ref()
                    // Mengembalikan error jika akun tujuan tidak ada
                    .ok_or(ErrorCodes::BorrowToAccountRequired)?;

                // Melakukan transfer atau menambahkan ke claim account untuk borrow
                let claim_amount = handle_transfer_or_claim(
                    // Tipe transfer (direct atau claim)
                    &transfer_type,
                    // Alamat penerima
                    borrow_to,
                    // Akun claim untuk mode claim
                    ctx.accounts.borrow_claim_account.as_ref(),
                    // Total claim amount yang sudah ada
                    token_reserve.total_claim_amount,
                    // Parameter transfer token
                    TokenTransferParams {
                        // Akun sumber (vault)
                        source: ctx.accounts.vault.to_account_info(),
                        // Akun tujuan
                        destination: borrow_to_account.to_account_info(),
                        // Authority untuk signing (liquidity PDA)
                        authority: ctx.accounts.liquidity.to_account_info(), // the liquidity PDA owns the authority to transfer the tokens
                        // Jumlah token yang ditransfer
                        amount: borrow_transfer_amount,
                        // Token program untuk transfer
                        token_program: ctx.accounts.token_program.to_account_info(),
                        // Signer seeds untuk PDA signing
                        signer_seeds: Some(&[&liquidity_seeds]),
                        // Mint token
                        mint: ctx.accounts.mint.clone(),
                    },
                )?;

                // Memeriksa apakah ada claim amount yang ditambahkan
                if claim_amount > 0 {
                    // Menambahkan claim amount ke total claim amount di token_reserve
                    token_reserve.add_claim_amount(claim_amount)?;
                }
            }
        }
    }

    // Emit event untuk mencatat operasi yang dilakukan
    emit!(LogOperate {
        // Alamat protocol yang melakukan operasi
        user: ctx.accounts.protocol.key(),
        // Mint token yang dioperasikan
        token: token_reserve.mint,
        // Jumlah supply yang dioperasikan
        supply_amount: supply_amount,
        // Jumlah borrow yang dioperasikan
        borrow_amount: borrow_amount,
        // Alamat tujuan untuk withdraw
        withdraw_to: withdraw_to,
        // Alamat tujuan untuk borrow
        borrow_to: borrow_to,
        // Harga exchange supply setelah operasi
        supply_exchange_price: token_reserve.supply_exchange_price,
        // Harga exchange borrow setelah operasi
        borrow_exchange_price: token_reserve.borrow_exchange_price,
    });

    // Return exchange prices
    // Mengembalikan harga exchange supply dan borrow yang baru
    Ok((supply_exchange_price.cast()?, borrow_exchange_price.cast()?))
}

/// @notice Initialize claim account
/// @param mint mint to claim
/// @param user user to claim to
// Fungsi untuk menginisialisasi claim account bagi user
pub fn init_claim_account(
    ctx: Context<InitClaimAccount>,
    mint: Pubkey,
    // Mint token yang akan di-claim
    user: Pubkey,
    // Alamat user yang akan menerima claim
) -> Result<()> {
    // Memuat dan menginisialisasi claim_account
    let claim_account = &mut ctx.accounts.claim_account.load_init()?;
    // Mengatur user dan mint dalam claim_account
    claim_account.init(user, mint)?;

    // Mengembalikan Ok jika inisialisasi berhasil
    Ok(())
}

/// @notice Claim function to claim tokens from the liquidity pool
/// @param mint mint to claim
/// @param recipient address to claim to
// Fungsi untuk claim token dari liquidity pool
pub fn claim(ctx: Context<Claim>, recipient: Pubkey) -> Result<()> {
    // Memuat user_claim account untuk diupdate
    let user_claim = &mut ctx.accounts.claim_account.load_mut()?;
    // Memuat token_reserve untuk diupdate
    let mut token_reserve = ctx.accounts.token_reserve.load_mut()?;

    // Mengambil jumlah token yang dapat di-claim
    let amount = user_claim.balance();
    // Memeriksa apakah ada token yang dapat di-claim
    if amount == 0 {
        // Mengembalikan error jika tidak ada token untuk di-claim
        return Err(ErrorCodes::NoAmountToClaim.into());
    }

    // Mengurangi total claim amount di token_reserve
    token_reserve.reduce_claim_amount(amount)?;
    // Mereset balance user_claim menjadi 0
    user_claim.reset_balance()?;

    // Membuat signer seeds untuk PDA signing dengan LIQUIDITY_SEED dan bump
    let liquidity_seeds: &[&[u8]] = &[LIQUIDITY_SEED, &[ctx.accounts.liquidity.bump]];
    // Melakukan transfer token dari vault ke recipient
    transfer_spl_tokens(TokenTransferParams {
        // Akun sumber (vault)
        source: ctx.accounts.vault.to_account_info(),
        // Akun tujuan (recipient)
        destination: ctx.accounts.recipient_token_account.to_account_info(),
        // Authority untuk signing (liquidity PDA)
        authority: ctx.accounts.liquidity.to_account_info(),
        // Jumlah token yang ditransfer
        amount: amount,
        // Token program untuk transfer
        token_program: ctx.accounts.token_program.to_account_info(),
        // Signer seeds untuk PDA signing
        signer_seeds: Some(&[&liquidity_seeds]),
        // Mint token
        mint: ctx.accounts.mint.clone(),
    })?;

    // Emit event untuk mencatat claim yang dilakukan
    emit!(LogClaim {
        // Alamat user yang melakukan claim
        user: ctx.accounts.user.key(),
        // Mint token yang di-claim
        token: ctx.accounts.mint.key(),
        // Alamat penerima token
        recipient,
        // Jumlah token yang di-claim
        amount: amount,
    });

    // Mengembalikan Ok jika claim berhasil
    Ok(())
}
