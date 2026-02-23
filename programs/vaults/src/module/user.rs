use anchor_lang::prelude::*;

use crate::{constants::*, errors::ErrorCodes, events::*, invokes::*, state::*, utils::*};

use library::token::*;
use library::{
    math::{bn::*, casting::*, safe_math::*, tick::TickMath},
    structs::TokenTransferParams,
};
use liquidity::state::TransferType;

// Fungsi untuk menginisialisasi posisi baru di vault
pub fn init_position<'info>(
    // Context yang berisi akun-akun yang diperlukan untuk inisialisasi posisi
    ctx: Context<InitPosition>,
    // ID vault tempat posisi akan dibuat
    vault_id: u16,
    // ID posisi berikutnya yang akan digunakan
    next_position_id: u32,
) -> Result<()> {
    // Memverifikasi parameter dan state sebelum inisialisasi
    verify_init_position(&ctx, vault_id, next_position_id)?;

    // Memuat dan menginisialisasi akun posisi baru
    let mut position = ctx.accounts.position.load_init()?;

    // Menetapkan tick awal posisi ke COLD_TICK (posisi tanpa hutang)
    position.tick = COLD_TICK;
    // Menyimpan ID vault ke dalam posisi
    position.vault_id = vault_id;
    // Menandai posisi sebagai supply-only position (hanya menyimpan, tidak meminjam)
    position.set_is_supply_only_position(true)?;
    // Menyimpan ID NFT posisi
    position.nft_id = next_position_id;
    // Menyimpan alamat mint token posisi
    position.position_mint = ctx.accounts.position_mint.key();

    // Memuat state vault untuk diperbarui
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Menambah total jumlah posisi di vault
    vault_state.increase_total_positions();
    // Memperbarui ID posisi berikutnya
    vault_state.update_next_position_id();

    // Mengambil referensi ke akun admin vault
    let vault_admin = &ctx.accounts.vault_admin;
    // Membuat seed untuk signing CPI calls sebagai vault admin
    let signer_seeds: &[&[&[u8]]] = &[&[VAULT_ADMIN_SEED, &[vault_admin.bump]]];

    // Menginisialisasi metadata token untuk posisi
    ctx.accounts.initialize_token_metadata(vault_id)?;

    // Mint token posisi dan menghapus authority dari admin
    mint_position_token_and_remove_authority(
        // Akun admin vault sebagai pemilik awal
        &ctx.accounts.vault_admin,
        // Mint account untuk token posisi
        &ctx.accounts.position_mint,
        // Token account untuk menerima token yang di-mint
        &ctx.accounts.position_token_account,
        // Program token untuk melakukan operasi mint
        &ctx.accounts.token_program,
        // Seeds untuk signing sebagai vault admin
        &signer_seeds,
    )?;

    // Mengembalikan kesuksesan
    Ok(())
}

// Fungsi untuk menutup posisi yang sudah ada
pub fn close_position<'info>(
    // Context yang berisi akun-akun yang diperlukan untuk menutup posisi
    ctx: Context<ClosePosition>,
    // ID vault tempat posisi berada
    vault_id: u16,
    // ID posisi yang akan ditutup
    position_id: u32,
) -> Result<()> {
    // Memverifikasi bahwa posisi valid dan dapat ditutup
    verify_close_position(&ctx, vault_id, position_id)?;

    // Membakar token posisi dan metadata (juga menutup token account)
    ctx.accounts.burn_token_metadata()?;

    // Memuat state vault untuk diperbarui
    let mut vault_state = ctx.accounts.vault_state.load_mut()?;
    // Mengurangi total jumlah posisi di vault
    vault_state.decrease_total_positions();

    // Mengeluarkan event log untuk menutup posisi
    emit!(LogClosePosition {
        // Alamat pengguna yang menutup posisi
        signer: ctx.accounts.signer.key(),
        // ID posisi yang ditutup
        position_id,
        // ID vault tempat posisi berada
        vault_id,
        // Alamat mint token posisi
        position_mint: ctx.accounts.position_mint.key(),
    });

    // Mengembalikan kesuksesan
    Ok(())
}

// Fungsi utama untuk melakukan operasi pada posisi (deposit, withdraw, borrow, payback)
pub fn operate<'info>(
    // Context dengan lifetime yang fleksibel untuk remaining accounts
    ctx: Context<'_, '_, 'info, 'info, Operate<'info>>,
    // Jumlah kolateral baru (positif untuk deposit, negatif untuk withdraw)
    new_col: i128,
    // Jumlah hutang baru (positif untuk borrow, negatif untuk payback)
    new_debt: i128,
    // Tipe transfer opsional (misalnya CLAIM)
    transfer_type: Option<TransferType>,
    // Indeks untuk mengakses remaining accounts (oracle, branch, tick_has_debt)
    remaining_accounts_indices: Vec<u8>,
) -> Result<(u32, i128, i128)> {
    // Memverifikasi bahwa operasi valid
    verify_operate(&ctx)?;

    // remaining_accounts_indices[0] adalah panjang oracle sources
    // remaining_accounts_indices[1] adalah panjang branch accounts
    // remaining_accounts_indices[2] adalah panjang tick has debt array
    // Memverifikasi bahwa ada tepat 3 indeks
    if remaining_accounts_indices.len() != 3 {
        return Err(error!(ErrorCodes::VaultInvalidRemainingAccountsIndices));
    }

    // Memverifikasi jumlah operasi sesuai dengan desimal token
    verify_operate_amounts(
        new_col,
        new_debt,
        ctx.accounts.supply_token.decimals,
        ctx.accounts.borrow_token.decimals,
    )?;

    // Memeriksa authority posisi hanya untuk withdraw atau borrow
    if new_col < 0 || new_debt > 0 {
        verify_position_authority_interface(
            &ctx.accounts.position_token_account,
            &ctx.accounts.signer,
        )?;
    }

    // Menskalakan jumlah kolateral, kecuali untuk max withdraw atau payback
    let mut new_col: i128 = if new_col == i128::MIN {
        // Jika nilai minimum, tetap gunakan nilai minimum
        i128::MIN
    } else {
        // Jika tidak, skalakan sesuai desimal token supply
        scale_amounts(new_col, ctx.accounts.supply_token.decimals)?
    };

    // Menskalakan jumlah hutang, kecuali untuk max withdraw atau payback
    let mut new_debt: i128 = if new_debt == i128::MIN {
        // Jika nilai minimum, tetap gunakan nilai minimum
        i128::MIN
    } else {
        // Jika tidak, skalakan sesuai desimal token borrow
        scale_amounts(new_debt, ctx.accounts.borrow_token.decimals)?
    };

    // Memuat posisi untuk diperbarui
    let mut position = ctx.accounts.position.load_mut()?;

    // Blok untuk mengelola borrow checker dan melakukan perhitungan kompleks
    let (vault_config_bump, vault_id, memory_vars, old_state, new_col_final, new_debt_final) = {
        // Memuat konfigurasi vault (read-only)
        let vault_config = ctx.accounts.vault_config.load()?;
        // Memuat state vault untuk diperbarui
        let mut vault_state = ctx.accounts.vault_state.load_mut()?;

        // Membuat struktur untuk menyimpan variabel sementara selama operasi
        let mut memory_vars: Box<OperateMemoryVars> = Box::new(OperateMemoryVars::default());
        // Mengambil top tick dari vault state
        let mut top_tick = vault_state.get_top_tick();

        // Mengekstrak informasi posisi saat ini (kolateral, hutang, tick, dll)
        (
            memory_vars.col_raw,
            memory_vars.dust_debt_raw,
            memory_vars.debt_raw,
            memory_vars.tick,
            memory_vars.tick_id,
        ) = position.get_position_info()?;

        // Mengambil akun tick_has_debt dari remaining accounts
        let tick_has_debt_accounts = get_tick_has_debt_from_remaining_accounts_operate(
            &ctx.remaining_accounts,
            &remaining_accounts_indices,
            vault_state.vault_id,
        )?;

        // Mendapatkan hutang dan supply terbaru posisi (jika posisi memiliki hutang = bukan posisi baru)
        if memory_vars.tick > COLD_TICK {
            // Mengambil branch accounts dari remaining accounts
            let mut branch_accounts = get_branches_from_remaining_accounts(
                &ctx.remaining_accounts,
                &remaining_accounts_indices,
                vault_state.vault_id,
            )?;

            // Memuat data tick saat ini untuk diperbarui
            let mut tick_data = ctx.accounts.current_position_tick.load_mut()?;

            // Memeriksa apakah pengguna telah di-liquidate
            // Memeriksa jika tick di-liquidate ATAU total IDs tick lebih besar dari tick ID pengguna
            if tick_data.is_liquidated() || tick_data.total_ids > memory_vars.tick_id {
                // Pengguna telah di-liquidate - ambil posisi terbaru
                // Mendapatkan posisi yang diperbarui setelah liquidation
                let branch_id = memory_vars.fetch_latest_position(
                    &tick_data,
                    &ctx.accounts.current_position_tick_id,
                    &branch_accounts,
                )?;
                // @dev memory_vars diperbarui di dalam fetch_latest_position

                // Jika hutang raw lebih besar dari dust debt
                if memory_vars.debt_raw > memory_vars.dust_debt_raw {
                    // Memuat branch yang akan diperbarui
                    let mut branch_to_update = branch_accounts.load_mut(branch_id)?;
                    // Memperbarui liquidity hutang di branch
                    branch_to_update.update_debt_liquidity(
                        memory_vars.debt_raw,
                        get_minimum_branch_debt(ctx.accounts.borrow_token.decimals)?,
                    )?;

                    // Mengkonversi hutang raw posisi ke hutang net posisi
                    memory_vars.debt_raw = memory_vars.get_net_debt_raw()?;
                } else {
                    // Di-liquidate 100% atau hampir 100%
                    // Serap dust debt ke dalam vault state
                    vault_state.update_absorbed_dust_debt_amount(
                        memory_vars.dust_debt_raw.cast()?,
                        memory_vars.debt_raw.cast()?,
                    )?;

                    // Set hutang dan kolateral ke 0
                    memory_vars.debt_raw = 0;
                    memory_vars.col_raw = 0;
                }
            } else {
                // Memeriksa apakah tick memiliki hutang (jika tidak, ada yang salah)
                // Require di bawah dapat gagal ketika liquidity pengguna sangat rendah (kurang dari $1)
                // Menambahkan require berarti pengguna vault tidak akan bisa berinteraksi kecuali ada yang membuat liquidity di tick menjadi non-zero
                // Alasan menambahkan adalah tick sudah dihapus dari mana-mana. Menghapusnya lagi bisa merusak sesuatu? Lebih baik hapus kasus itu sepenuhnya
                if tick_data.raw_debt == 0 {
                    return Err(error!(ErrorCodes::VaultTickIsEmpty));
                }

                // Mendapatkan hutang raw di tick
                let debt_in_tick = tick_data.get_raw_debt()?;

                // Menghitung hutang yang tersisa di tick
                let mut remaining_debt: u128 = debt_in_tick.saturating_sub(memory_vars.debt_raw);

                // Jika hutang terlalu rendah, set ke nol
                if remaining_debt < get_minimum_tick_debt(ctx.accounts.borrow_token.decimals)? {
                    remaining_debt = 0;

                    // Jika hutang menjadi 0, hapus tick dari tick_has_debt
                    if memory_vars.tick == top_tick {
                        // Set top tick baru dan perbarui vault state
                        top_tick = vault_state
                            .set_top_tick(&mut branch_accounts, &tick_has_debt_accounts)?;
                    }

                    // Perbarui tick_has_debt untuk menandai tick tidak memiliki hutang
                    tick_has_debt_accounts.update_tick_has_debt(memory_vars.tick, false)?;
                }

                // Perbarui data tick dengan hutang yang tersisa
                tick_data.set_raw_debt(remaining_debt)?;
                // Konversi hutang raw posisi ke hutang net posisi
                memory_vars.debt_raw = memory_vars.get_net_debt_raw()?;
            }

            // Reset dust debt setelah pemrosesan
            memory_vars.dust_debt_raw = 0;
        }

        // Memuat harga exchange dari vault state
        let (
            liquidity_supply_ex_price,
            _, // liquidity_borrow_ex_price
            supply_ex_price,
            borrow_ex_price,
        ) = vault_state.load_exchange_prices(
            &vault_config,
            &ctx.accounts.supply_token_reserves_liquidity,
            &ctx.accounts.borrow_token_reserves_liquidity,
        )?;

        // Membuat struktur untuk menyimpan state lama sebelum operasi
        let old_state: Box<OldState> = Box::new(OldState {
            // Kolateral raw sebelum operasi
            old_col_raw: memory_vars.col_raw,
            // Hutang net raw sebelum operasi
            old_net_debt_raw: memory_vars.debt_raw,
            // Tick sebelum operasi
            old_tick: memory_vars.tick,
        });

        // Menghitung informasi posisi baru setelah operasi
        (new_col, new_debt, memory_vars.col_raw, memory_vars.debt_raw) = position
            .get_new_position_info(
                // Informasi jumlah yang akan dioperasikan
                Box::new(AmountInfo {
                    new_col,
                    new_debt,
                    col_raw: memory_vars.col_raw,
                    debt_raw: memory_vars.debt_raw,
                }),
                // Harga exchange untuk perhitungan
                Box::new(VaultExchangePrices {
                    supply_ex_price,
                    borrow_ex_price,
                    borrow_fee: vault_config.borrow_fee,
                }),
            )?;

        // Jika posisi tidak memiliki kolateral atau hutang dan pengguna mengirim type(int).min untuk withdraw dan payback maka hasilnya 0
        // Tidak ada masalah jika tetap 0 tapi lebih baik throw di sini untuk menghindari pengecekan potensi masalah
        if new_col == 0 && new_debt == 0 {
            return Err(error!(ErrorCodes::VaultInvalidOperateAmount));
        }

        // Jika posisi akan memiliki hutang setelah operasi
        if memory_vars.debt_raw > 0 {
            // Menambahkan hutang ke tick baru
            (
                memory_vars.tick,
                memory_vars.tick_id,
                memory_vars.debt_raw,
                memory_vars.dust_debt_raw,
            ) = add_debt_to_tick(
                // Update hutang di tick baru
                &mut ctx.accounts.final_position_tick,
                &mut ctx.accounts.final_position_tick_id,
                // Akun tick_has_debt untuk tracking
                &tick_has_debt_accounts,
                // Kolateral raw untuk perhitungan
                memory_vars.col_raw,
                // Hutang yang diskalakan
                memory_vars.get_scaled_debt(None)?,
                // Minimum hutang yang diizinkan
                get_minimum_debt(ctx.accounts.borrow_token.decimals)?,
            )?;

            // Menghitung hutang net raw baru
            let new_net_debt_raw = memory_vars.get_net_debt_raw()?;

            // Jika payback dan hutang net meningkat, kembalikan error
            if new_debt < 0 && new_net_debt_raw > old_state.old_net_debt_raw {
                // Siapa pun dapat membayar hutang posisi mana pun
                // Oleh karena itu, secara eksplisit memeriksa hutang harus berkurang
                return Err(error!(ErrorCodes::VaultInvalidPaybackOrDeposit));
            }

            // Jika deposit dan tidak ada hutang baru, periksa rasio aman
            if new_col > 0 && new_debt == 0 {
                check_if_ratio_safe_for_deposit(&memory_vars, &old_state, new_net_debt_raw)?;
            }

            // Jika tick baru adalah top tick atau lebih tinggi
            if memory_vars.tick >= top_tick {
                // Perbarui top tick di vault state dengan tick baru
                vault_state.update_topmost_tick(memory_vars.tick, &mut ctx.accounts.new_branch)?;
            }
        } else {
            // Jika tidak ada hutang, set tick ke COLD_TICK (posisi supply-only)
            memory_vars.tick = COLD_TICK;
            // debtRaw_ tetap 0 dalam situasi ini
            // Posisi jenis ini tidak akan memiliki tick. Artinya akan menjadi posisi supply.
        }

        // Jika posisi bukan posisi supply, periksa apakah aman untuk borrow atau withdraw
        if memory_vars.tick != COLD_TICK {
            // Jika hutang > 0 & transaksi termasuk borrow atau withdraw (termasuk kombinasi seperti deposit + borrow dll)
            // -> periksa collateral factor
            check_if_position_safe(
                &ctx,
                &memory_vars,
                // Collateral factor untuk perhitungan
                vault_config.collateral_factor.cast()?,
                // Liquidation threshold untuk perhitungan
                vault_config.liquidation_threshold.cast()?,
                // Harga exchange untuk perhitungan
                supply_ex_price,
                borrow_ex_price,
                // Jumlah operasi baru
                new_col,
                new_debt,
                // Indeks remaining accounts
                &remaining_accounts_indices,
            )?;
        }

        // Perbarui posisi setelah operasi
        position.update_position_after_operate(&memory_vars)?;

        // Mengeluarkan event log untuk posisi pengguna setelah operasi
        emit!(LogUserPosition {
            // Alamat pengguna
            user: ctx.accounts.signer.key(),
            // ID NFT posisi
            nft_id: position.nft_id,
            // ID vault
            vault_id: vault_state.vault_id,
            // Alamat mint token posisi
            position_mint: position.position_mint,
            // Tick posisi saat ini
            tick: memory_vars.tick,
            // Kolateral yang tidak diskalakan
            col: unscale_amounts(
                memory_vars.col_raw.cast()?,
                ctx.accounts.supply_token.decimals
            )?
            .cast()?,
            // Hutang yang tidak diskalakan
            borrow: unscale_amounts(
                memory_vars.debt_raw.cast()?,
                ctx.accounts.borrow_token.decimals
            )?
            .cast()?,
        });

        // Tidak menskalakan new_col untuk pengecekan withdrawal gap
        new_col = unscale_amounts(new_col, ctx.accounts.supply_token.decimals)?;

        // Withdrawal gap untuk memastikan selalu ada liquidity untuk liquidation
        // Misalnya jika allowance withdrawal adalah 15% pada liquidity maka kita bisa membatasi allowance withdrawal operate ke 10%
        // ini akan memungkinkan fungsi liquidate mendapatkan buffer ekstra 5% untuk potensi liquidations
        if new_col < 0 {
            // Periksa apakah withdrawal aman berdasarkan withdrawal gap
            check_if_withdrawal_safe_for_withdrawal_gap(
                // Withdrawal gap dari konfigurasi
                vault_config.withdraw_gap.cast()?,
                // Jumlah withdrawal
                new_col,
                // Harga exchange liquidity supply
                liquidity_supply_ex_price,
                // Posisi supply vault di liquidity
                &ctx.accounts.vault_supply_position_on_liquidity,
            )?;
        } else if new_col > 0 {
            // Safe round up untuk deposit setelah unscaling, sehingga deposit ke LL terjadi dengan jumlah > yang dipertanggungjawabkan
            new_col = new_col.safe_add(1)?;
        }

        // Tidak menskalakan new_debt
        new_debt = unscale_amounts(new_debt, ctx.accounts.borrow_token.decimals)?;
        if new_debt < 0 {
            // Safe round up untuk payback setelah unscaling, sehingga payback ke LL terjadi dengan jumlah > yang dipertanggungjawabkan
            new_debt = new_debt.safe_sub(1)?;
            // Pembulatan seperti ini akan menyebabkan rebalance() menghasilkan keuntungan:
            // jumlah supply yang dilacak untuk vault di LL > jumlah yang dilacak di vault itu sendiri
            // jumlah borrow yang dilacak untuk vault di LL < jumlah yang dilacak di vault itu sendiri
        }

        // Mengembalikan nilai-nilai yang diperlukan untuk CPI calls
        (
            vault_config.bump,
            vault_state.vault_id,
            memory_vars,
            old_state,
            new_col,  // kembalikan jumlah yang tidak diskalakan
            new_debt, // kembalikan jumlah yang tidak diskalakan
        )
    };

    // Sekarang kita dapat dengan aman melakukan CPI calls tanpa konflik borrow
    // Mengkonversi vault_id ke bytes untuk seed
    let vault_id_bytes = vault_id.to_le_bytes();
    // Membuat signer seeds untuk CPI calls sebagai vault config
    let signer_seeds: &[&[&[u8]]] = &[&[
        VAULT_CONFIG_SEED,
        vault_id_bytes.as_slice(),
        &[vault_config_bump],
    ]];

    // Jika ada deposit (new_col_final > 0)
    if new_col_final > 0 {
        // Mengambil akun-akun yang diperlukan untuk deposit
        let accounts = ctx.accounts.get_deposit_accounts();

        // Melakukan pre-operate untuk deposit
        accounts.pre_operate_with_signer(
            PreOperateInstructionParams {
                // Mint token supply
                mint: ctx.accounts.supply_token.key(),
            },
            signer_seeds,
            true,
        )?;

        // Pertama, tangani transfer token
        transfer_spl_tokens(TokenTransferParams {
            // Sumber token dari pengguna
            source: ctx.accounts.signer_supply_token_account.to_account_info(),
            // Tujuan token ke vault
            destination: ctx.accounts.vault_supply_token_account.to_account_info(),
            // Authority pengguna untuk transfer
            authority: ctx.accounts.signer.to_account_info(),
            // Jumlah yang ditransfer
            amount: new_col_final.cast()?,
            // Program token untuk melakukan transfer
            token_program: ctx.accounts.supply_token_program.to_account_info(),
            // Tidak ada signer seeds untuk transfer dari pengguna
            signer_seeds: None,
            // Mint token supply
            mint: *ctx.accounts.supply_token.clone(),
        })?;

        // Melakukan operate untuk deposit ke liquidity program
        accounts.operate_with_signer(
            OperateInstructionParams {
                // Jumlah supply yang di-deposit
                supply_amount: new_col_final,
                // Tidak ada borrow
                borrow_amount: 0,
                // Withdraw ke liquidity PDA (default)
                withdraw_to: ctx.accounts.liquidity.key(),
                // Borrow ke liquidity PDA (default)
                borrow_to: ctx.accounts.liquidity.key(),
                // Mint token supply
                mint: ctx.accounts.supply_token.key(),
                // Tidak ada transfer type untuk deposit
                transfer_type: None,
            },
            signer_seeds,
        )?;
    }

    // Jika ada payback (new_debt_final < 0)
    if new_debt_final < 0 {
        // Mengambil akun-akun yang diperlukan untuk payback
        let accounts = ctx.accounts.get_payback_accounts();

        // Melakukan pre-operate untuk payback
        accounts.pre_operate_with_signer(
            PreOperateInstructionParams {
                // Mint token borrow
                mint: ctx.accounts.borrow_token.key(),
            },
            signer_seeds,
            false,
        )?;

        // PAYBACK - Transfer token borrow ke vault
        transfer_spl_tokens(TokenTransferParams {
            // Sumber token dari pengguna
            source: ctx.accounts.signer_borrow_token_account.to_account_info(),
            // Tujuan token ke vault
            destination: ctx.accounts.vault_borrow_token_account.to_account_info(),
            // Authority pengguna untuk transfer
            authority: ctx.accounts.signer.to_account_info(),
            // Jumlah yang ditransfer (abs karena new_debt_final < 0, tapi transfer amount > 0)
            amount: new_debt_final.abs().cast()?,
            // Program token untuk melakukan transfer
            token_program: ctx.accounts.borrow_token_program.to_account_info(),
            // Tidak ada signer seeds untuk transfer dari pengguna
            signer_seeds: None,
            // Mint token borrow
            mint: *ctx.accounts.borrow_token.clone(),
        })?;

        // Melakukan operate untuk payback ke liquidity program
        accounts.operate_with_signer(
            OperateInstructionParams {
                // Tidak ada supply
                supply_amount: 0,
                // Jumlah hutang yang dibayar
                borrow_amount: new_debt_final,
                // Withdraw ke liquidity PDA (default)
                withdraw_to: ctx.accounts.liquidity.key(),
                // Borrow ke liquidity PDA (default)
                borrow_to: ctx.accounts.liquidity.key(),
                // Mint token borrow
                mint: ctx.accounts.borrow_token.key(),
                // Tidak ada transfer type untuk payback
                transfer_type: None,
            },
            signer_seeds,
        )?;
    }

    // Jika ada withdraw (new_col_final < 0)
    if new_col_final < 0 {
        // Memeriksa apakah transfer type adalah CLAIM
        let is_claim_type =
            transfer_type.is_some() && transfer_type.clone().unwrap() == TransferType::CLAIM;

        // WITHDRAW - Melakukan operasi withdraw
        ctx.accounts
            .get_withdraw_accounts(is_claim_type)?
            .operate_with_signer(
                OperateInstructionParams {
                    // Jumlah supply yang di-withdraw
                    supply_amount: new_col_final,
                    // Tidak ada borrow
                    borrow_amount: 0,
                    // Withdraw ke alamat penerima
                    withdraw_to: ctx.accounts.get_recipient()?.key(),
                    // Borrow ke liquidity PDA (default)
                    borrow_to: ctx.accounts.liquidity.key(),
                    // Mint token supply
                    mint: ctx.accounts.supply_token.key(),
                    // Transfer type jika CLAIM
                    transfer_type: if is_claim_type {
                        Some(TransferType::CLAIM)
                    } else {
                        None
                    },
                },
                signer_seeds,
            )?;
    }

    // Jika ada borrow (new_debt_final > 0)
    if new_debt_final > 0 {
        // Memeriksa apakah transfer type adalah CLAIM
        let is_claim_type =
            transfer_type.is_some() && transfer_type.unwrap() == TransferType::CLAIM;

        // BORROW - Melakukan operasi borrow
        ctx.accounts
            .get_borrow_accounts(is_claim_type)?
            .operate_with_signer(
                OperateInstructionParams {
                    // Tidak ada supply
                    supply_amount: 0,
                    // Jumlah hutang yang dipinjam
                    borrow_amount: new_debt_final,
                    // Withdraw ke liquidity PDA (default)
                    withdraw_to: ctx.accounts.liquidity.key(),
                    // Borrow ke alamat penerima
                    borrow_to: ctx.accounts.get_recipient()?.key(),
                    // Mint token borrow
                    mint: ctx.accounts.borrow_token.key(),
                    // Transfer type jika CLAIM
                    transfer_type: if is_claim_type {
                        Some(TransferType::CLAIM)
                    } else {
                        None
                    },
                },
                signer_seeds,
            )?;
    }

    // Blok untuk memperbarui state vault akhir
    {
        // Memuat state vault untuk diperbarui
        let mut vault_state = ctx.accounts.vault_state.load_mut()?;

        // Perbarui total supply di vault
        vault_state.update_total_supply(memory_vars.col_raw, old_state.old_col_raw)?;
        // Perbarui total borrow di vault
        vault_state
            .update_total_borrow(memory_vars.get_net_debt_raw()?, old_state.old_net_debt_raw)?;
    }

    // Mengeluarkan event log untuk operasi
    emit!(LogOperate {
        // Alamat pengguna yang melakukan operasi
        signer: ctx.accounts.signer.key(),
        // ID NFT posisi
        nft_id: position.nft_id,
        // Jumlah kolateral baru
        new_col: new_col_final,
        // Jumlah hutang baru
        new_debt: new_debt_final,
        // Alamat penerima untuk withdraw/borrow
        to: ctx.accounts.get_recipient()?.key(),
    });

    // Mengembalikan ID posisi, kolateral baru, dan hutang baru
    Ok((position.nft_id, new_col_final, new_debt_final))
}

pub fn liquidate<'info>(
    ctx: Context<'_, '_, 'info, 'info, Liquidate<'info>>,
    debt_amt: u64, // jumlah utang yang akan dilunasi
    col_per_unit_debt: u128, // min collateral per unit utang dalam 1e15
    absorb: bool, // flag untuk menyerap debu likuiditas
    transfer_type: Option<TransferType>, // tipe transfer opsional
    remaining_accounts_indices: Vec<u8>, // indeks untuk oracle sources, branches, ticks, tick has debt
) -> Result<(u128, u128)> {
    // verifikasi parameter dan akun untuk liquidate
    verify_liquidate(&ctx)?;

    // remaining_accounts_indices[0] adalah panjang oracle sources
    // remaining_accounts_indices[1] adalah panjang branch accounts
    // remaining_accounts_indices[2] adalah panjang tick accounts
    // remaining_accounts_indices[3] adalah panjang tick has debt array
    
    // validasi bahwa ada tepat 4 indeks yang diberikan
    if remaining_accounts_indices.len() != 4 {
        return Err(error!(ErrorCodes::VaultInvalidRemainingAccountsIndices));
    }

    // blok untuk mengekstrak vault_id, bump, dan jumlah aktual
    let (vault_id, bump, actual_debt_amt, actual_col_amt) = {
        // muat state vault dan config vault
        let mut vault_state = ctx.accounts.vault_state.load_mut()?;
        let vault_config = ctx.accounts.vault_config.load()?;

        // cek apakah topmost tick valid (bukan COLD_TICK)
        if vault_state.topmost_tick == COLD_TICK {
            return Err(error!(ErrorCodes::VaultTopTickDoesNotExist));
        }

        // skalakan jumlah utang sesuai desimal token
        let debt_amt = scale_amounts(debt_amt.cast()?, ctx.accounts.borrow_token.decimals)?;

        // ambil harga exchange dari vault state
        // Below are exchange prices of vaults
        let (
            _,               // liquidity_supply_ex_price
            _,               // liquidity_borrow_ex_price
            supply_ex_price, // vault_supply_ex_price
            borrow_ex_price, // vault_borrow_ex_price
        ) = vault_state.load_exchange_prices(
            &vault_config,
            &ctx.accounts.supply_token_reserves_liquidity,
            &ctx.accounts.borrow_token_reserves_liquidity,
        )?;

        // inisialisasi struktur untuk menyimpan data likuiditas saat ini
        let mut current_data: Box<CurrentLiquidity> = Box::new(CurrentLiquidity::default());

        // @dev setup tick dalam memory vars untuk liquidation
        // ambil tick liquidation dan max tick dari harga oracle
        let (col_per_debt, liquidation_tick, max_tick) = get_ticks_from_oracle_price(
            &ctx,
            &vault_config,
            supply_ex_price,
            borrow_ex_price,
            &remaining_accounts_indices,
        )?;

        // ambil akun tick_has_debt dari remaining accounts
        let tick_has_debt_accounts = get_tick_has_debt_from_remaining_accounts_liquidate(
            &ctx.remaining_accounts,
            &remaining_accounts_indices,
            vault_state.vault_id,
        )?;

        // ambil akun branch dari remaining accounts
        let branch_accounts = get_branches_from_remaining_accounts(
            &ctx.remaining_accounts,
            &remaining_accounts_indices,
            vault_state.vault_id,
        )?;

        // ambil akun tick dari remaining accounts
        let tick_accounts = get_ticks_from_remaining_accounts(
            &ctx.remaining_accounts,
            &remaining_accounts_indices,
            vault_state.vault_id,
        )?;

        // simpan tick awal untuk logging
        let vault_liquidation_start_tick = vault_state.topmost_tick;

        // cek apakah tick melebihi batas maksimal, jika ya serap terlebih dahulu
        if vault_state.topmost_tick > max_tick {
            // panggil fungsi absorb untuk menangani bad debt di atas batas maksimal
            // @dev passing vault_state sebagai mutable reference, akan diupdate di dalam fungsi absorb
            let (col_absorbed, debt_absorbed) = self::absorb(
                &mut vault_state,
                &tick_accounts,
                &tick_has_debt_accounts,
                &branch_accounts,
                &mut ctx.accounts.new_branch,
                max_tick,
            )?;

            // emit event untuk mencatat penyerapan
            emit!(LogAbsorb {
                col_amount: unscale_amounts(col_absorbed, ctx.accounts.supply_token.decimals)?
                    .cast()?,
                debt_amount: unscale_amounts(debt_absorbed, ctx.accounts.borrow_token.decimals)?
                    .cast()?,
            });

            // jika debt_amt adalah 0, hanya ingin menyerap saja
            if debt_amt == 0 {
                // If debt_amt was 0, we just wanted to absorb
                return Ok((0, 0));
            }
        }

        // ambil tick saat ini dari vault state
        current_data.tick = vault_state.topmost_tick;

        // validasi bahwa jumlah utang minimal
        if debt_amt < get_minimum_debt(ctx.accounts.borrow_token.decimals)?.cast::<i128>()? {
            return Err(error!(ErrorCodes::VaultInvalidLiquidationAmt));
        }

        // ambil status tick saat ini
        current_data.tick_status = vault_state.get_tick_status();

        // inisialisasi struktur untuk menyimpan data tick dalam memory
        let mut tick_info: Box<TickMemoryVars> = Box::new(TickMemoryVars::default());
        tick_info.tick = current_data.tick;

        // hitung sisa utang yang perlu dilunasi
        // debtAmt_ harus kurang dari 2**128 & EXCHANGE_PRICES_PRECISION adalah 1e12
        current_data.debt_remaining = debt_amt
            .cast::<u128>()?
            .safe_mul(EXCHANGE_PRICES_PRECISION)?
            .safe_div(borrow_ex_price)?;

        // ambil total utang untuk pengecekan minimum
        let total_debt: u128 = vault_state.get_total_borrow()?;

        // validasi bahwa jumlah liquidation cukup signifikan terhadap total utang
        if total_debt.safe_div(BILLION)? > current_data.debt_remaining {
            // if liquidation amount is less than 1e9 of total debt then revert
            // so if total debt is $1B then minimum liquidation limit = $1
            // so if total debt is $1T then minimum liquidation limit = $1000
            // partials precision is slightly above 1e9 so this will make sure that on every liquidation at least 1 partial gets liquidated
            // not sure if it can result in any issue but restricting amount further more to remove very low amount scenarios totally
            return Err(error!(ErrorCodes::VaultInvalidLiquidationAmt));
        }

        // tangani likuiditas yang diserap terlebih dahulu jika diminta
        if absorb {
            vault_state.absorb_dust_amount_for_liquidate(&mut current_data)?;
        }

        // current tick harus lebih besar dari liquidationTick dan tidak boleh lebih besar dari maxTick karena absorb akan berjalan
        if current_data.tick > liquidation_tick && current_data.debt_remaining > 0 {
            // inisialisasi struktur untuk menyimpan data branch dalam memory
            // branch related stuffs
            let mut branch: Box<BranchMemoryVars> = Box::new(BranchMemoryVars::default());

            {
                // @dev current branch harus ada dalam branch accounts
                let branch_0 = branch_accounts.load(vault_state.current_branch_id)?;
                branch.set_branch_data_in_memory(&branch_0)?;
            }

            // inisialisasi next_tick dengan COLD_TICK
            let mut next_tick = COLD_TICK;

            // cek apakah tick saat ini adalah perfect tick
            if current_data.is_perfect_tick() {
                // top tick tidak dilunasi. Karenanya ini adalah perfect tick.
                current_data.ratio = TickMath::get_ratio_at_tick(tick_info.tick)?;
                // if current tick in liquidation is a perfect tick then it is also the next tick that has debt.
                next_tick = current_data.tick;
            } else {
                // ambil ratio dan partials dari current partials
                (current_data.ratio, tick_info.partials) = get_current_partials_ratio(
                    branch.data.minima_tick_partials,
                    TickMath::get_ratio_at_tick(tick_info.tick)?,
                )?;

                // cek edge case: liquidation tick+1 == current tick dan partials == 1
                // ini berarti tidak ada yang perlu dilunasi lagi
                if liquidation_tick + 1 == tick_info.tick && tick_info.partials == 1 {
                    // jika to_ address adalah dead address, revert dengan jumlah yang dilunasi
                    // ini dapat digunakan dalam resolver untuk menemukan jumlah maksimal yang dapat dilunasi
                    if ctx.accounts.to.key() == ADDRESS_DEAD {
                        // revert with liquidated amounts if to_ address is the dead address.
                        // this can be used in a resolver to find the max liquidatable amounts
                        let topmost_tick = vault_state.topmost_tick;
                        msg!("VaultLiquidationResult: [{}, {}, {}]", 0, 0, topmost_tick);
                        return Err(error!(ErrorCodes::VaultLiquidationResult));
                    }

                    return Err(error!(ErrorCodes::VaultInvalidLiquidation));
                }
            }

            // flag untuk iterasi pertama
            let mut is_first_iteration = true;
            // Main liquidation loop - loop utama untuk melunasi utang
            loop {
                // ambil utang tambahan dari tick atau branch
                let additional_debt: u128 = if current_data.is_perfect_tick() {
                    // not liquidated -> ambil utang dari data tick itu sendiri
                    // Update tick di storage dengan menghapus utang & menambah koneksi ke branch
                    let mut tick_data = tick_accounts.load_mut(current_data.tick)?;

                    // ambil raw debt dari tick
                    let debt = tick_data.get_raw_debt()?;
                    // tandai tick sebagai sudah dilunasi
                    tick_data.set_liquidated(branch.id, branch.debt_factor);

                    debt
                } else {
                    // Tick sudah dilunasi - ambil utang dari data branch
                    branch.data.debt_liquidity.cast()?
                    // debt in branch
                };

                // tambahkan utang baru ke active debt untuk liquidation
                current_data.debt = current_data.debt.safe_add(additional_debt)?;

                // tambahkan collateral baru ke active collateral untuk liquidation
                // Ratio dalam 2**48 decimals, karenanya kalikan utang dengan 2**48 untuk mendapat collateral yang tepat
                current_data.col = current_data.col.safe_add(
                    additional_debt
                        .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)?
                        .safe_div(current_data.ratio)?,
                )?;

                // cari tick berikutnya dengan utang atau cek apakah mencapai threshold liquidation
                if (next_tick == current_data.tick && current_data.is_perfect_tick())
                    || is_first_iteration
                {
                    // set flag iterasi pertama menjadi false
                    is_first_iteration = false;

                    // ambil tick berikutnya yang memiliki utang
                    next_tick = tick_has_debt_accounts.fetch_next_tick_liquidate(
                        current_data.tick,
                        liquidation_tick,
                        current_data.is_perfect_tick(), // in 1st loop tickStatus can be 2. Meaning not a perfect current tick
                    )?;
                }

                // ambil reference tick dan status-nya
                (current_data.ref_tick, current_data.ref_tick_status) =
                    get_next_ref_tick(branch.minima_tick, next_tick, liquidation_tick)?;

                // cek apakah reference tick sudah dilunasi
                if current_data.is_ref_tick_liquidated() {
                    // gabungkan current branch dengan base branch
                    // ambil base branch data untuk mendapat partial dari base branch
                    let base_branch_id = branch.data.connected_branch_id;

                    // cari branch yang sesuai dalam list
                    let base_branch = branch_accounts.load(base_branch_id)?;
                    branch.set_base_branch_data(&base_branch)?;

                    // ambil ratio dan partials dari base branch
                    (current_data.ref_ratio, tick_info.partials) = get_current_partials_ratio(
                        base_branch.minima_tick_partials,
                        TickMath::get_ratio_at_tick(current_data.ref_tick)?,
                    )?;
                } else {
                    // refTickStatus hanya bisa 1 (next tick dari perfect tick) atau 3 (liquidation threshold tick)
                    current_data.ref_ratio = TickMath::get_ratio_at_tick(current_data.ref_tick)?;
                    tick_info.partials = X30;
                }

                // Formula: (debt_ - x) / (col_ - (x * colPerDebt_)) = ratioEnd_
                // x = ((ratioEnd_ * col) - debt_) / ((colPerDebt_ * ratioEnd_) - 1)
                // x adalah debt_liquidated
                // col_ = debt_ / ratioStart_ -> (current_data.debt / current_data.ratio)
                // ratioEnd_ adalah current_data.ref_ratio
                //
                // Hasil perhitungan numerator & denominator selalu negatif
                // yang akan saling membatalkan untuk memberikan output positif, jadi bisa aman cast ke u128.
                // Untuk numerator:
                // ratioStart hanya bisa >= ratioEnd jadi bagian pertama hanya bisa mengurangi current_data.debt
                // current_data.debt berkurang - current_data.debt original * 1e27 -> hanya bisa angka negatif
                // Untuk denominator:
                // col_per_debt dan current_data.ref_ratio berbanding terbalik satu sama lain.
                // Nilai maksimal yang bisa mereka capai adalah ~9.97e26 yang merupakan 0.3% jauh dari 100%
                // karena liquidation threshold + liquidation penalty tidak pernah bisa > 99.7%.
                // Ini juga bisa diverifikasi dengan kembali dari min / max ratio values lebih atas.
                // Sebagai optimasi kita bisa inverse numerator dan denominator subtraction untuk langsung dapat angka positif.

                // hitung utang yang akan dilunasi
                let mut debt_liquidated: u128 = current_data.get_debt_liquidated(col_per_debt)?;

                // hitung collateral yang akan dilunasi
                // extremely unlikely to overflow mengingat debt_liquidated realistically dalam u64.
                let mut col_liquidated: u128 = debt_liquidated
                    .safe_mul(col_per_debt)?
                    .safe_div(10u128.pow(RATE_OUTPUT_DECIMALS))?;

                // sesuaikan untuk edge case
                if current_data.debt == debt_liquidated {
                    debt_liquidated = debt_liquidated.safe_sub(1)?;
                }

                // cek apakah sudah mencapai akhir liquidation atau threshold tick
                if debt_liquidated >= current_data.debt_remaining
                    || current_data.is_ref_tick_liquidation_threshold()
                {
                    // @dev tick_has_debt_data sudah diupdate di fetch_next_tick_liquidate

                    // akhir liquidation karena jumlah penuh dilunasi atau threshold tick tercapai
                    end_liquidate(
                        &mut current_data,
                        &mut tick_info,
                        &mut branch,
                        &mut debt_liquidated,
                        &mut col_liquidated,
                        col_per_debt,
                        get_minimum_branch_debt(ctx.accounts.borrow_token.decimals)?,
                    )?;

                    // muat dan update branch di akhir liquidation
                    let mut branch_to_update = branch_accounts.load_mut(branch.id)?;

                    branch_to_update.update_state_at_liq_end(
                        tick_info.tick,
                        tick_info.partials,
                        current_data.debt,
                        branch.debt_factor.cast()?,
                    )?;

                    // update vault state di akhir liquidation
                    vault_state.update_state_at_liq_end(tick_info.tick, branch.id)?;

                    // emit event untuk mencatat info liquidation
                    emit!(LogLiquidateInfo {
                        vault_id: vault_config.vault_id,
                        start_tick: vault_liquidation_start_tick, // start tick of liquidation, pre absorb
                        end_tick: vault_state.topmost_tick,
                    });

                    // keluar dari loop
                    break;
                }

                // hitung debt factor baru
                // debtFactor = debtFactor * (liquidatableDebt - debtLiquidated) / liquidatableDebt
                // -> debtFactor * leftOverDebt / liquidatableDebt
                let debt_factor = current_data.get_debt_factor(debt_liquidated)?;

                // kurangi sisa utang yang perlu dilunasi
                current_data.reduce_debt_remaining(debt_liquidated)?;

                // update total yang dilunasi
                current_data.update_totals(debt_liquidated, col_liquidated)?;

                // update branch debt factor menggunakan mulDivBigNumber equivalent
                branch.update_branch_debt_factor(debt_factor)?;

                // cek apakah reference tick sudah dilunasi
                if current_data.is_ref_tick_liquidated() {
                    // Ref tick adalah minima dari base branch, jadi perlu merge current branch ke base branch
                    // dan jadikan base branch sebagai current branch

                    // ambil debt factor dari base branch
                    let new_branch_debt_factor = branch.base_branch_data.debt_factor;

                    // muat current branch untuk diupdate
                    let mut current_branch = branch_accounts.load_mut(branch.id)?;

                    // merge current branch dengan base branch
                    current_branch.merge_with_base_branch(div_big_number(
                        new_branch_debt_factor,
                        branch.debt_factor,
                    )?)?;

                    // update debt factor branch
                    branch.debt_factor = new_branch_debt_factor;

                    // update branch variables untuk menggunakan base branch sekarang
                    branch.update_branch_to_base_branch();
                }

                // jadikan reference tick sebagai current tick untuk iterasi berikutnya
                current_data.update_next_iterations_with_ref();
            }
        }

        // hitung jumlah token net menggunakan exchange price
        let (mut actual_debt_amt, mut actual_col_amt) = current_data.get_actual_amounts(
            borrow_ex_price,
            supply_ex_price,
            debt_amt.cast()?,
            vault_config.vault_id,
        )?;

        // unscale jumlah utang sesuai desimal token
        actual_debt_amt =
            unscale_amounts_up(actual_debt_amt.cast()?, ctx.accounts.borrow_token.decimals)?
                .cast::<u128>()?;

        // unscale jumlah collateral sesuai desimal token
        actual_col_amt =
            unscale_amounts(actual_col_amt.cast()?, ctx.accounts.supply_token.decimals)?
                .cast::<u128>()?;

        // cek apakah slippage tolerance terpenuhi
        if actual_col_amt
            .safe_mul(10u128.pow(RATE_OUTPUT_DECIMALS))?
            .safe_div(actual_debt_amt)?
            < col_per_unit_debt
        {
            return Err(error!(ErrorCodes::VaultExcessSlippageLiquidation));
        }

        // kurangi total supply vault
        vault_state.reduce_total_supply(current_data.total_col_liq)?;
        // kurangi total borrow vault
        vault_state.reduce_total_borrow(current_data.total_debt_liq)?;

        // return vault_id, bump, dan jumlah aktual
        (
            vault_config.vault_id,
            vault_config.bump,
            actual_debt_amt, // return unscaled amount
            actual_col_amt,  // return unscaled amount
        )
    };

    // cek apakah to address adalah dead address
    if ctx.accounts.to.key() == ADDRESS_DEAD {
        // ambil topmost tick dari vault state
        let topmost_tick = ctx.accounts.vault_state.load()?.topmost_tick;
        // revert dengan jumlah yang dilunasi jika to_ address adalah dead address.
        // ini dapat digunakan dalam resolver untuk menemukan jumlah maksimal yang dapat dilunasi.
        msg!(
            "VaultLiquidationResult: [{}, {}, {}]",
            actual_col_amt,
            actual_debt_amt,
            topmost_tick
        );
        return Err(error!(ErrorCodes::VaultLiquidationResult));
    }

    // PAYBACK AND WITHDRAW AT LIQUIDITY - LUNASI DAN TARIK DI LIQUIDITY
    {
        // konversi vault_id ke bytes untuk seed
        let vault_id_bytes = vault_id.to_le_bytes();
        // setup signer seeds untuk PDA
        let signer_seeds: &[&[&[u8]]] = &[&[VAULT_CONFIG_SEED, vault_id_bytes.as_slice(), &[bump]]];

        // ambil akun untuk payback
        let accounts = &ctx.accounts.get_payback_accounts();

        // panggil pre_operate untuk setup env untuk incoming borrow token di LL::operate
        accounts.pre_operate_with_signer(
            PreOperateInstructionParams {
                mint: ctx.accounts.borrow_token.key(),
            },
            signer_seeds,
            false,
        )?;

        // transfer borrow token ke vault
        transfer_spl_tokens(TokenTransferParams {
            source: ctx.accounts.signer_token_account.to_account_info(), // signer borrow token account
            destination: ctx.accounts.vault_borrow_token_account.to_account_info(), // vault borrow token account
            authority: ctx.accounts.signer.to_account_info(),                       // msg.sender
            amount: actual_debt_amt.cast()?,
            token_program: ctx.accounts.borrow_token_program.to_account_info(),
            signer_seeds: None,
            mint: *ctx.accounts.borrow_token.clone(),
        })?;

        // lunasi di liquidity
        accounts.operate_with_signer(
            OperateInstructionParams {
                supply_amount: 0,
                borrow_amount: actual_debt_amt.cast::<i128>()?.safe_mul(-1)?, // negatif untuk payback
                withdraw_to: ctx.accounts.liquidity.key(), // default withdraw_to adalah liquidity PDA itu sendiri
                borrow_to: ctx.accounts.liquidity.key(), // default borrow_to adalah liquidity PDA itu sendiri
                mint: ctx.accounts.borrow_token.key(),
                transfer_type: None, // tidak digunakan untuk payback
            },
            signer_seeds,
        )?;

        // cek apakah transfer type adalah CLAIM
        let is_claim_type =
            transfer_type.is_some() && transfer_type.unwrap() == TransferType::CLAIM;

        // ambil akun untuk withdraw
        let accounts = ctx.accounts.get_withdraw_accounts(is_claim_type)?;

        // tarik di liquidity
        accounts.operate_with_signer(
            OperateInstructionParams {
                supply_amount: actual_col_amt.cast::<i128>()?.safe_mul(-1)?, // negatif untuk withdraw
                borrow_amount: 0,
                withdraw_to: ctx.accounts.to.key(), // withdraw_to akan ke to address
                borrow_to: ctx.accounts.liquidity.key(), // default borrow_to adalah liquidity PDA itu sendiri
                mint: ctx.accounts.supply_token.key(),
                transfer_type: if is_claim_type {
                    Some(TransferType::CLAIM)
                } else {
                    None
                },
            },
            signer_seeds,
        )?;
    }

    // emit event untuk mencatat liquidation
    emit!(LogLiquidate {
        signer: ctx.accounts.signer.key(),
        col_amount: actual_col_amt.cast()?,
        debt_amount: actual_debt_amt.cast()?,
        to: ctx.accounts.to.key(),
    });

    // return jumlah collateral dan utang yang dilunasi
    Ok((actual_col_amt.cast()?, actual_debt_amt.cast()?))
}

#[allow(clippy::too_many_arguments)]
fn absorb<'info>(
    vault_state: &mut VaultState, // state vault yang akan diupdate
    tick_accounts: &Box<TickAccounts<'info>>, // akun-akun tick untuk diproses
    tick_has_debt_accounts: &Box<TickHasDebtAccounts<'info>>, // akun-akun tick yang memiliki utang
    branch_accounts: &BranchAccounts, // akun-akun branch untuk diproses
    new_branch: &AccountLoader<'_, Branch>, // akun branch baru yang akan dibuat
    max_tick: i32, // tick maksimal untuk absorb
) -> Result<(i128, i128)> {
    // ambil tick berikutnya dan jumlah collateral & utang yang diserap
    let (next_tick, mut col_absorbed, mut debt_absorbed) = tick_has_debt_accounts
        .fetch_next_tick_absorb(
            tick_accounts,
            vault_state.topmost_tick.safe_add(1)?, // mulai dari tick setelah topmost tick
            max_tick, // batas maksimal tick
        )?;

    // Proses branches - memproses branch-branch yang ada
    let mut branch_data = BranchMemoryVars::default(); // inisialisasi memory vars untuk branch
    let mut new_branch_id = 0; // jika tetap 0, berarti perlu membuat branch baru

    branch_data.id = vault_state.current_branch_id; // set id branch ke current branch id
    branch_data.set_branch_data_load(&branch_accounts.get(branch_data.id)?)?; // load data branch

    if !vault_state.is_branch_liquidated() {
        // jika current branch belum dilunasi, bisa digunakan sebagai branch baru jika diperlukan
        new_branch_id = branch_data.id; // set new branch id ke current branch id

        // Cek minima tick dari base branch
        if branch_data.data.connected_minima_tick != COLD_TICK {
            // jika base branch ada, jadikan base branch sebagai current liquidatable branch
            branch_data.id = branch_data.data.connected_branch_id; // set id ke connected branch id
            branch_data.minima_tick = branch_data.data.connected_minima_tick; // set minima tick ke connected minima tick

            branch_data.set_branch_data_load(&branch_accounts.get(branch_data.id)?)?; // load data branch baru
        } else {
            // current branch adalah base branch, perlu setup base branch baru
            branch_data.id = 0; // reset id branch
            branch_data.reset_branch_data(); // reset data branch
            branch_data.minima_tick = COLD_TICK; // set minima tick ke COLD_TICK
        }
    } else {
        // current branch sudah dilunasi
        branch_data.minima_tick = branch_data.data.minima_tick; // ambil minima tick dari data branch
    }

    // Loop untuk memproses semua branch yang minima tick-nya di atas max tick
    while branch_data.minima_tick > max_tick {
        // Cek base branch, jika ada dan minima tick di atas max tick maka lunasi
        let current_ratio = branch_data.get_current_ratio_from_minima_tick()?; // hitung ratio saat ini dari minima tick
        let branch_debt: u128 = branch_data.data.debt_liquidity.cast()?; // ambil utang branch

        // Serap utang & collateral branch
        debt_absorbed = debt_absorbed.safe_add(branch_debt)?; // tambah total utang yang diserap
        col_absorbed = col_absorbed.safe_add(
            branch_debt
                .safe_mul(TickMath::ZERO_TICK_SCALED_RATIO)? // kalikan utang dengan zero tick scaled ratio
                .safe_div(current_ratio)?, // bagi dengan current ratio untuk dapat collateral
        )?;

        // Tutup branch (tandai status sebagai 3)
        let mut branch_to_update = branch_accounts.load_mut(branch_data.id)?; // load branch untuk diupdate

        branch_to_update.set_state_after_absorb(&branch_data.data); // set state branch setelah absorb

        // Cari branch berikutnya untuk diproses
        if branch_data.data.connected_minima_tick != COLD_TICK {
            // jika ada base branch, jadikan base branch sebagai current liquidatable branch
            branch_data.id = branch_data.data.connected_branch_id; // set id ke connected branch id
            branch_data.minima_tick = branch_data.data.connected_minima_tick; // set minima tick ke connected minima tick

            branch_data.set_branch_data_load(&branch_accounts.get(branch_data.id)?)?; // load data branch baru
        } else {
            // current branch adalah base branch, tidak ada branch lagi untuk diproses
            branch_data.id = 0; // reset id branch
            branch_data.reset_branch_data(); // reset data branch
            branch_data.minima_tick = COLD_TICK; // set minima tick ke COLD_TICK
        }
    }

    // Update vault state berdasarkan next tick dan status branch
    if next_tick >= branch_data.minima_tick {
        // top tick baru belum dilunasi
        if next_tick > COLD_TICK {
            vault_state.topmost_tick = next_tick; // set topmost tick ke next tick
        } else {
            vault_state.reset_top_tick(); // reset topmost tick
        }

        let init_new_branch = new_branch_id == 0; // cek apakah perlu membuat branch baru
        if init_new_branch {
            vault_state.update_branch_info_by_one(); // increment total branch id
            new_branch_id = vault_state.total_branch_id; // set new branch id ke total branch id
        } else {
            // menggunakan branch yang sudah ada dan belum dilunasi
            vault_state.reset_branch_liquidated(); // reset status branch liquidated
        }

        if branch_data.minima_tick > COLD_TICK {
            // jika ada base branch
            let mut new_branch_loader = new_branch.load_mut()?; // load branch baru
            if new_branch_id != new_branch_loader.branch_id {
                return Err(error!(ErrorCodes::VaultNewBranchInvalid)); // error jika branch id tidak sesuai
            }

            new_branch_loader.reset_branch_data(); // reset data branch baru
            new_branch_loader.set_connections(branch_data.id, branch_data.minima_tick)?; // set koneksi ke base branch
        } else {
            // tidak ada base branch
            let mut branch_to_clear = if init_new_branch {
                let new_branch_loader = new_branch.load_mut()?; // load branch baru
                if new_branch_id != new_branch_loader.branch_id {
                    return Err(error!(ErrorCodes::VaultNewBranchInvalid)); // error jika branch id tidak sesuai
                }

                new_branch_loader
            } else {
                branch_accounts.load_mut(new_branch_id)? // load branch dari accounts
            };

            branch_to_clear.reset_branch_data(); // reset data branch
        }
    } else {
        // top tick baru sudah dilunasi
        vault_state.update_state_at_liq_end(branch_data.minima_tick, branch_data.id)?; // update state vault di akhir liquidation

        if new_branch_id != 0 {
            vault_state.total_branch_id = new_branch_id.safe_sub(1)?; // kurangi total branch id sebesar 1

            let mut branch_to_clear = branch_accounts.load_mut(new_branch_id)?; // load branch untuk dihapus

            if new_branch_id != branch_to_clear.branch_id {
                return Err(error!(ErrorCodes::VaultNewBranchInvalid)); // error jika branch id tidak sesuai
            }

            branch_to_clear.reset_branch_data(); // reset data branch
        }
    }

    vault_state.add_absorbed_col_amount(col_absorbed)?; // tambah jumlah collateral yang diserap ke vault state
    vault_state.add_absorbed_debt_amount(debt_absorbed)?; // tambah jumlah utang yang diserap ke vault state

    Ok((col_absorbed.cast()?, debt_absorbed.cast()?)) // return jumlah collateral dan utang yang diserap
}

pub fn rebalance<'info>(
    ctx: Context<'_, '_, 'info, 'info, Rebalance<'info>>, // context untuk rebalance instruction
) -> Result<(i128, i128)> {
    verify_rebalance(&ctx)?; // verifikasi parameter dan akun untuk rebalance

    let vault_state = ctx.accounts.vault_state.load()?; // load vault state
    let vault_config = ctx.accounts.vault_config.load()?; // load vault config

    // Ambil harga exchange
    let (liq_supply_ex_price, liq_borrow_ex_price, vault_supply_ex_price, vault_borrow_ex_price) =
        vault_state.load_exchange_prices(
            &vault_config,
            &ctx.accounts.supply_token_reserves_liquidity,
            &ctx.accounts.borrow_token_reserves_liquidity,
        )?;

    let supply_position = ctx.accounts.vault_supply_position_on_liquidity.load()?; // load supply position di liquidity

    let total_supply_liquidity = supply_position
        .get_amount()? // ambil jumlah supply
        .safe_mul(liq_supply_ex_price)? // kalikan dengan exchange price liquidity
        .safe_div(EXCHANGE_PRICES_PRECISION)?; // bagi dengan precision

    let borrow_position = ctx.accounts.vault_borrow_position_on_liquidity.load()?; // load borrow position di liquidity

    let total_borrow_liquidity = borrow_position
        .get_amount()? // ambil jumlah borrow
        .safe_mul(liq_borrow_ex_price)? // kalikan dengan exchange price liquidity
        .safe_div(EXCHANGE_PRICES_PRECISION)?; // bagi dengan precision

    let mut total_supply_vault = vault_state
        .get_total_supply()? // ambil total supply vault
        .safe_mul(vault_supply_ex_price)? // kalikan dengan exchange price vault
        .safe_div(EXCHANGE_PRICES_PRECISION)?; // bagi dengan precision

    // Unscale total supply vault sesuai desimal token
    total_supply_vault = unscale_amounts(
        total_supply_vault.cast()?,
        ctx.accounts.supply_token.decimals,
    )?
    .cast::<u128>()?;

    let mut total_borrow_vault = vault_state
        .get_total_borrow()? // ambil total borrow vault
        .safe_mul(vault_borrow_ex_price)? // kalikan dengan exchange price vault
        .safe_div(EXCHANGE_PRICES_PRECISION)?; // bagi dengan precision

    // Unscale total borrow vault sesuai desimal token
    total_borrow_vault = unscale_amounts(
        total_borrow_vault.cast()?,
        ctx.accounts.borrow_token.decimals,
    )?
    .cast::<u128>()?;

    let mut supply_amt: i128 = 0; // inisialisasi jumlah supply yang akan direbalance
    let mut borrow_amt: i128 = 0; // inisialisasi jumlah borrow yang akan direbalance

    let vault_id = vault_config.vault_id; // ambil vault id
    let vault_id_bytes = vault_id.to_le_bytes(); // konversi vault id ke bytes
    let signer_seeds: &[&[&[u8]]] = &[&[
        VAULT_CONFIG_SEED,
        vault_id_bytes.as_slice(),
        &[vault_config.bump],
    ]]; // setup signer seeds untuk PDA

    drop(supply_position); // drop supply position untuk membebaskan reference
    drop(borrow_position); // drop borrow position untuk membebaskan reference

    // Rebalance supply - menyeimbangkan supply antara vault dan liquidity
    if total_supply_vault > total_supply_liquidity {
        // jika supply vault lebih besar dari supply liquidity, ambil dari rebalancer dan supply ke liquidity
        supply_amt = (total_supply_vault - total_supply_liquidity).cast()?; // hitung jumlah supply yang diperlukan
        let accounts = ctx.accounts.get_deposit_accounts(); // ambil akun untuk deposit

        accounts.pre_operate_with_signer(
            PreOperateInstructionParams {
                mint: ctx.accounts.supply_token.key(),
            },
            signer_seeds,
            true,
        )?;

        transfer_spl_tokens(TokenTransferParams {
            source: ctx
                .accounts
                .rebalancer_supply_token_account
                .to_account_info(), // dari rebalancer supply token account
            destination: ctx.accounts.vault_supply_token_account.to_account_info(), // ke vault supply token account
            authority: ctx.accounts.rebalancer.to_account_info(), // authority adalah rebalancer
            amount: supply_amt.cast()?, // jumlah yang ditransfer
            token_program: ctx.accounts.supply_token_program.to_account_info(),
            signer_seeds: None,
            mint: *ctx.accounts.supply_token.clone(),
        })?;

        // deposit di liquidity
        accounts.operate_with_signer(
            OperateInstructionParams {
                supply_amount: supply_amt, // jumlah supply
                borrow_amount: 0,
                withdraw_to: ctx.accounts.liquidity.key(), // default withdraw_to adalah liquidity PDA itu sendiri
                borrow_to: ctx.accounts.liquidity.key(), // default borrow_to adalah liquidity PDA itu sendiri
                mint: ctx.accounts.supply_token.key(),
                transfer_type: None, // tidak digunakan untuk deposit
            },
            signer_seeds,
        )?;
    } else if total_supply_liquidity > total_supply_vault {
        // jika supply liquidity lebih besar dari supply vault, tarik dari liquidity dan kirim ke rebalancer
        supply_amt = (total_supply_liquidity - total_supply_vault)
            .cast::<i128>()? // konversi ke i128
            .safe_mul(-1)?; // kalikan dengan -1 untuk withdraw

        // Tarik dari Liquidity contract dan kirim ke revenue contract.
        // Ini adalah skenario ketika vault user mendapat APR ETH lebih rendah dari Liquidity contract.
        // Ketika supply rate magnifier kurang dari 1.
        ctx.accounts.get_withdraw_accounts().operate_with_signer(
            OperateInstructionParams {
                supply_amount: supply_amt, // withdraw dari liquidity
                borrow_amount: 0,
                withdraw_to: ctx.accounts.rebalancer.key(), // withdraw_to adalah rebalancer address
                borrow_to: ctx.accounts.liquidity.key(), // borrow_to adalah liquidity PDA itu sendiri
                mint: ctx.accounts.supply_token.key(),
                transfer_type: None, // tidak digunakan untuk withdraw di rebalance
            },
            signer_seeds,
        )?;
    }

    // Rebalance borrow - menyeimbangkan borrow antara vault dan liquidity
    if total_borrow_vault > total_borrow_liquidity {
        // jika borrow vault lebih besar dari borrow liquidity, pinjam dari liquidity dan kirim ke rebalancer
        borrow_amt = (total_borrow_vault - total_borrow_liquidity).cast()?; // hitung jumlah borrow yang diperlukan

        // Pinjam dari Liquidity contract dan kirim ke revenue/rebalance contract
        // Ini adalah skenario ketika vault mengenakan borrow lebih tinggi kepada user daripada Liquidity contract.
        // Ketika borrow rate magnifier lebih besar dari 1.
        ctx.accounts.get_borrow_accounts().operate_with_signer(
            OperateInstructionParams {
                supply_amount: 0,
                borrow_amount: borrow_amt, // jumlah borrow
                withdraw_to: ctx.accounts.liquidity.key(), // default withdraw_to adalah liquidity PDA itu sendiri
                borrow_to: ctx.accounts.rebalancer.key(),  // borrow_to adalah rebalancer address
                mint: ctx.accounts.borrow_token.key(),
                transfer_type: None, // tidak digunakan untuk borrow di rebalance
            },
            signer_seeds,
        )?;
    } else if total_borrow_liquidity > total_borrow_vault {
        // jika borrow liquidity lebih besar dari borrow vault, transfer dari rebalancer dan lunasi di liquidity
        borrow_amt = (total_borrow_liquidity - total_borrow_vault)
            .cast::<i128>()? // konversi ke i128
            .safe_mul(-1)?; // kalikan dengan -1 untuk payback

        // Transfer dari revenue/rebalance contract dan lunasi di Liquidity contract
        // Ini adalah skenario ketika vault protocol mendapat rewards jadi effective borrow rate untuk user rendah.
        // Atau kasus ketika borrow rate magnifier kurang dari 1

        let accounts = ctx.accounts.get_payback_accounts(); // ambil akun untuk payback

        accounts.pre_operate_with_signer(
            PreOperateInstructionParams {
                mint: ctx.accounts.borrow_token.key(),
            },
            signer_seeds,
            false,
        )?;

        transfer_spl_tokens(TokenTransferParams {
            source: ctx
                .accounts
                .rebalancer_borrow_token_account
                .to_account_info(), // dari rebalancer borrow token account
            destination: ctx.accounts.vault_borrow_token_account.to_account_info(), // ke vault borrow token account
            authority: ctx.accounts.rebalancer.to_account_info(), // authority adalah rebalancer
            amount: borrow_amt.abs().cast()?, // jumlah yang ditransfer (absolute value)
            token_program: ctx.accounts.borrow_token_program.to_account_info(),
            signer_seeds: None,
            mint: *ctx.accounts.borrow_token.clone(),
        })?;

        accounts.operate_with_signer(
            OperateInstructionParams {
                supply_amount: 0,
                borrow_amount: borrow_amt, // lunasi di liquidity
                withdraw_to: ctx.accounts.liquidity.key(), // default withdraw_to adalah liquidity PDA itu sendiri
                borrow_to: ctx.accounts.liquidity.key(), // default borrow_to adalah liquidity PDA itu sendiri
                mint: ctx.accounts.borrow_token.key(),
                transfer_type: None, // tidak digunakan untuk payback di rebalance
            },
            signer_seeds,
        )?;
    }

    if supply_amt == 0 && borrow_amt == 0 {
        // jika tidak ada yang perlu direbalance, return error
        return Err(error!(ErrorCodes::VaultNothingToRebalance));
    }

    emit!(LogRebalance {
        supply_amt, // emit jumlah supply yang direbalance
        borrow_amt, // emit jumlah borrow yang direbalance
    });

    Ok((supply_amt, borrow_amt)) // return jumlah supply dan borrow yang direbalance
}
