use anchor_lang::prelude::*;

use crate::{errors::ErrorCodes, structs::TokenTransferParams};
use anchor_spl::token::{self};
use anchor_spl::token_interface::{self, Mint, TokenAccount, TransferChecked};
use anchor_spl::{
    token::spl_token,
    token_2022::spl_token_2022,
    token_interface::spl_token_2022::extension::{
        BaseStateWithExtensions, ExtensionType, StateWithExtensions,
    },
};

// Fungsi untuk mendapatkan saldo dari token account
pub fn balance_of(token_account: &AccountInfo) -> Result<u64> {
    // Mengakses jumlah token dari token account menggunakan accessor
    let amount = token::accessor::amount(token_account)?;
    // Mengembalikan jumlah token dalam Ok
    Ok(amount)
}

// Fungsi untuk mendapatkan jumlah desimal dari mint token
pub fn decimals(token_account: &Mint) -> Result<u8> {
    // Mengakses field decimals dari mint account
    let decimals = token_account.decimals;
    // Mengembalikan jumlah desimal dalam Ok
    Ok(decimals)
}

// Fungsi untuk mendapatkan total supply dari mint token
pub fn total_supply(token_account: &Mint) -> Result<u64> {
    // Mengakses field supply dari mint account
    let total_supply = token_account.supply;
    // Mengembalikan total supply dalam Ok
    Ok(total_supply)
}

// Fungsi untuk melakukan transfer token SPL dengan parameter terstruktur
pub fn transfer_spl_tokens(params: TokenTransferParams) -> Result<()> {
    // Melakukan destructuring pada params untuk mengekstrak setiap field
    let TokenTransferParams {
        source,
        destination,
        authority,
        amount,
        token_program,
        signer_seeds,
        mint,
    } = params;

    // Mendapatkan jumlah desimal dari mint untuk transfer yang akurat
    let decimals = decimals(&mint)?;

    // Membuat struktur akun untuk transfer dengan interface token
    let transfer_accounts = TransferChecked {
        // Mengatur akun sumber untuk transfer
        from: source.clone(),
        // Mengatur akun tujuan untuk menerima token
        to: destination.clone(),
        // Mengatur akun authority yang menandatangani transaksi
        authority: authority.clone(),
        // Mengatur mint account untuk verifikasi token
        mint: mint.to_account_info(),
    };

    // Memeriksa apakah ada signer seeds untuk PDA signing
    if let Some(seeds) = signer_seeds {
        // Jika ada seeds, lakukan transfer dengan signer context
        token_interface::transfer_checked(
            // Membuat CPI context dengan signer seeds untuk PDA
            CpiContext::new_with_signer(token_program.clone(), transfer_accounts, seeds),
            // Jumlah token yang akan ditransfer
            amount,
            // Jumlah desimal untuk verifikasi amount
            decimals,
        )?
    } else {
        // Jika tidak ada seeds, lakukan transfer tanpa signer context
        token_interface::transfer_checked(
            // Membuat CPI context tanpa signer seeds
            CpiContext::new(token_program.clone(), transfer_accounts),
            // Jumlah token yang akan ditransfer
            amount,
            // Jumlah desimal untuk verifikasi amount
            decimals,
        )?
    }

    // Mengembalikan Ok jika transfer berhasil
    Ok(())
}

// Mendefinisikan array konstanta untuk extension type yang diizinkan pada token 2022
const WHITELISTED_EXTENSIONS: &[ExtensionType] = &[
    // Extension untuk metadata pointer
    ExtensionType::MetadataPointer,
    // Extension untuk konfigurasi transfer fee
    ExtensionType::TransferFeeConfig,
    // Extension untuk metadata token
    ExtensionType::TokenMetadata,
    // Extension untuk transfer hook
    ExtensionType::TransferHook,
    // Extension untuk default account state
    ExtensionType::DefaultAccountState,
    // Extension untuk confidential transfer fee config
    ExtensionType::ConfidentialTransferFeeConfig,
    // Extension untuk confidential transfer mint
    ExtensionType::ConfidentialTransferMint,
    // Extension untuk permanent delegate
    ExtensionType::PermanentDelegate,
    // Extension untuk mint close authority
    ExtensionType::MintCloseAuthority,
];

// Fungsi untuk memvalidasi extension pada token 2022 mint
fn validate_token_extensions_2022(mint: &AccountInfo) -> Result<()> {
    // Meminjam data dari mint account untuk dibaca
    let mint_data = mint.data.borrow();
    // Melakukan unpacking data mint dengan extension support
    let mint = StateWithExtensions::<spl_token_2022::state::Mint>::unpack(&mint_data)?;

    // Melakukan iterasi untuk setiap extension type pada mint
    for mint_ext in mint.get_extension_types()? {
        // Memeriksa apakah extension type ada dalam whitelist
        if !WHITELISTED_EXTENSIONS.contains(&mint_ext) {
            // Jika tidak ada dalam whitelist, kembalikan error unsupported extension
            return err!(ErrorCodes::LibraryUnsupportedTokenExtension);
        }

        // Melakukan pattern matching untuk setiap extension type yang diizinkan
        match mint_ext {
            // Menangani extension TransferFeeConfig
            ExtensionType::TransferFeeConfig => {
                // Mengekstrak extension TransferFeeConfig dari mint
                let ext = mint
                    .get_extension::<spl_token_2022::extension::transfer_fee::TransferFeeConfig>(
                    )?;
                // Memeriksa apakah transfer fee basis points adalah 0 (tidak ada fee)
                if <u16>::from(ext.older_transfer_fee.transfer_fee_basis_points) != 0
                    || <u16>::from(ext.newer_transfer_fee.transfer_fee_basis_points) != 0
                {
                    // Jika ada transfer fee, kembalikan error unsupported extension
                    return err!(ErrorCodes::LibraryUnsupportedTokenExtension);
                }
            }
            // Menangani extension TransferHook
            ExtensionType::TransferHook => {
                // Mengekstrak extension TransferHook dari mint
                let ext =
                    mint.get_extension::<spl_token_2022::extension::transfer_hook::TransferHook>()?;
                // Mengkonversi program_id menjadi Option<Pubkey>
                let hook_program_id: Option<Pubkey> = ext.program_id.into();
                // Memeriksa apakah ada hook program yang terdaftar
                if hook_program_id.is_some() {
                    // Jika ada hook program, kembalikan error unsupported extension
                    return err!(ErrorCodes::LibraryUnsupportedTokenExtension);
                }
            }
            // Menangani extension DefaultAccountState
            ExtensionType::DefaultAccountState => {
                // Mengekstrak extension DefaultAccountState dari mint
                let ext = mint.get_extension::<spl_token_2022::extension::default_account_state::DefaultAccountState>()?;
                // Memeriksa apakah default account state adalah Initialized
                if ext.state != spl_token_2022::state::AccountState::Initialized as u8 {
                    // Jika state bukan Initialized, kembalikan error unsupported extension
                    return err!(ErrorCodes::LibraryUnsupportedTokenExtension);
                }
            }
            // Menangani extension lainnya yang ada dalam whitelist
            _ => {}
        }
    }
    // Mengembalikan Ok jika semua extension valid
    Ok(())
}

// Fungsi untuk memvalidasi extension pada mint account saja
pub fn check_for_token_extensions_only_mint(mint: &InterfaceAccount<'_, Mint>) -> Result<()> {
    // Mengkonversi mint interface account menjadi account info
    let mint_info = mint.to_account_info();

    // Memeriksa apakah mint dimiliki oleh legacy SPL token program
    // Jika mint dimiliki oleh legacy SPL token program, tidak perlu validasi extension
    if mint_info.owner == &spl_token::ID {
        // Kembalikan Ok karena legacy SPL token tidak memiliki extension
        return Ok(());
    }

    // Mint dimiliki oleh token program 2022
    // Memeriksa apakah mint adalah native WSOL dari token 2022
    // Reject token program 2022 WSOL mint
    if spl_token_2022::native_mint::check_id(&mint.key()) {
        // Jika mint adalah WSOL 2022, kembalikan error invalid token mint
        return err!(ErrorCodes::LibraryInvalidTokenMint);
    }

    // Melakukan validasi extension pada mint account
    validate_token_extensions_2022(&mint_info)
}

// Fungsi untuk memvalidasi extension pada mint dan token account
pub fn check_for_token_extensions(
    // Parameter mint account dengan interface trait
    mint: &InterfaceAccount<'_, Mint>,
    // Parameter token account dengan interface trait
    token_account: &InterfaceAccount<'_, TokenAccount>,
) -> Result<()> {
    // Mengkonversi mint interface account menjadi account info
    let mint_info = mint.to_account_info();

    // Memeriksa apakah mint dimiliki oleh legacy SPL token program
    // Jika mint dimiliki oleh legacy SPL token program, tidak perlu validasi extension
    if mint_info.owner == &spl_token::ID {
        // Kembalikan Ok karena legacy SPL token tidak memiliki extension
        return Ok(());
    }

    // Mint dimiliki oleh token program 2022
    // Memeriksa apakah mint adalah native WSOL dari token 2022
    // Reject token program 2022 WSOL mint
    if spl_token_2022::native_mint::check_id(&mint.key()) {
        // Jika mint adalah WSOL 2022, kembalikan error invalid token mint
        return err!(ErrorCodes::LibraryInvalidTokenMint);
    }

    // Mengkonversi token account interface account menjadi account info
    let token_acc_info = token_account.to_account_info();
    // Memeriksa apakah token account dimiliki oleh legacy SPL token program
    // Jika token account dimiliki oleh legacy SPL token program, itu tidak valid untuk token 2022
    if token_acc_info.owner == &spl_token::ID {
        // Jika token account adalah legacy SPL, kembalikan error invalid token account
        return Err(error!(ErrorCodes::LibraryInvalidTokenAccount));
    }

    // Melakukan validasi extension pada mint account
    validate_token_extensions_2022(&mint_info)
}
