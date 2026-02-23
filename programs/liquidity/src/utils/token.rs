use anchor_lang::prelude::*;

use crate::{errors::ErrorCodes, state::TransferType, state::UserClaim};
use library::{structs::TokenTransferParams, token::*};

/// Handle transfer or claim
/// Returns amount of tokens added for claim
// Fungsi untuk menangani transfer token langsung atau melalui claim account
pub fn handle_transfer_or_claim(
    // Tipe transfer yang akan dilakukan (DIRECT atau CLAIM)
    transfer_type: &TransferType,
    // Alamat pubkey dari user yang akan menerima token
    claimer: Pubkey,
    // Optional claim account yang akan menyimpan token untuk di-claim kemudian
    claim_account: Option<&AccountLoader<UserClaim>>,
    // Jumlah claim amount yang sudah tersimpan sebelumnya
    last_stored_claim_amount: u64,
    // Parameter transfer token yang berisi source, destination, amount, dll
    transfer_params: TokenTransferParams,
) -> Result<u64> {
    // Mengambil balance dari akun sumber (vault)
    let balance = balance_of(&transfer_params.source)?;

    // Memeriksa apakah last_stored_claim_amount lebih besar dari balance
    if last_stored_claim_amount > balance {
        // Mengembalikan error jika claim amount yang tersimpan lebih besar dari balance
        return Err(ErrorCodes::InvalidClaimAmount.into());
    }

    // Menghitung available balance untuk transfer (balance - claim amount yang sudah ada)
    // Memeriksa apakah available balance cukup untuk transfer
    if balance - last_stored_claim_amount < transfer_params.amount {
        // Mengembalikan error jika balance tidak cukup
        return Err(ErrorCodes::InsufficientBalance.into());
    }

    // Melakukan pattern matching berdasarkan transfer_type
    match transfer_type {
        // Jika tipe transfer adalah DIRECT (transfer langsung ke user)
        TransferType::DIRECT => {
            // Melakukan transfer SPL token langsung ke user
            transfer_spl_tokens(transfer_params)?;
            // Mengembalikan 0 karena tidak ada claim amount yang ditambahkan
            Ok(0)
        }
        // Jika tipe transfer adalah CLAIM (transfer ke claim account)
        TransferType::CLAIM => {
            // Memuat claim account dari AccountLoader atau mengembalikan error jika tidak ada
            let mut claim_account = if let Some(claim_account) = claim_account {
                // Memuat data mutable dari claim account
                claim_account.load_mut()?
            } else {
                // Mengembalikan error jika claim account tidak disediakan
                return Err(ErrorCodes::ClaimAccountRequired.into());
            };

            // Memeriksa apakah user dalam claim account sesuai dengan claimer
            if claim_account.user != claimer {
                // Mengembalikan error jika user tidak sesuai
                return Err(ErrorCodes::InvalidUserClaim.into());
            }

            // Menambahkan amount ke claim account (approve untuk di-claim kemudian)
            claim_account.approve(transfer_params.amount)?;
            // Mengembalikan jumlah amount yang ditambahkan ke claim account
            return Ok(transfer_params.amount);
        }
        // Jika tipe transfer tidak dikenali
        _ => return Err(ErrorCodes::InvalidTransferType.into()),
    }
}
