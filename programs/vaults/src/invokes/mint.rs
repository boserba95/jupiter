use anchor_lang::prelude::*;
use anchor_spl::token::{self, MintTo, SetAuthority};
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::state::VaultAdmin;

// Fungsi untuk mint position token dan menghapus authority mint setelah itu
pub fn mint_position_token_and_remove_authority<'info>(
    // Referensi dari vault admin account yang memiliki authority untuk mint
    admin: &Account<'info, VaultAdmin>,
    // Referensi dari mint account untuk position NFT
    position_mint: &InterfaceAccount<'info, Mint>,
    // Referensi dari token account penerima position token
    position_token_account: &InterfaceAccount<'info, TokenAccount>,
    // Referensi dari SPL token program untuk melakukan operasi mint
    token_program: &Interface<'info, TokenInterface>,
    // Signer seeds untuk derivasi PDA vault admin
    seeds: &[&[&[u8]]],
) -> Result<()> {
    // Melakukan mint position token ke token account
    mint_position_token(
        // Meneruskan referensi admin
        admin,
        // Meneruskan referensi position mint
        position_mint,
        // Meneruskan referensi position token account
        position_token_account,
        // Meneruskan referensi token program
        token_program,
        // Meneruskan signer seeds
        seeds,
    )?;
    // Menghapus authority mint dari position mint setelah mint selesai
    remove_position_token_mint_authority(admin, position_mint, token_program, seeds)
}

// Fungsi private untuk melakukan mint position token sebanyak 1 unit
fn mint_position_token<'info>(
    // Referensi dari vault admin account yang memiliki authority untuk mint
    admin: &Account<'info, VaultAdmin>,
    // Referensi dari mint account untuk position NFT
    position_mint: &InterfaceAccount<'info, Mint>,
    // Referensi dari token account penerima position token
    position_token_account: &InterfaceAccount<'info, TokenAccount>,
    // Referensi dari SPL token program untuk melakukan operasi mint
    token_program: &Interface<'info, TokenInterface>,
    // Signer seeds untuk derivasi PDA vault admin
    seeds: &[&[&[u8]]],
) -> Result<()> {
    // Melakukan CPI call ke SPL token program untuk mint token
    token::mint_to(
        // Membuat CPI context dengan signer seeds untuk PDA signing
        CpiContext::new_with_signer(
            // Mengkonversi token program ke account info untuk CPI
            token_program.to_account_info(),
            // Membuat struct MintTo dengan mint, to, dan authority account
            MintTo {
                // Meneruskan position mint account
                mint: position_mint.to_account_info(),
                // Meneruskan position token account sebagai penerima token
                to: position_token_account.to_account_info(),
                // Meneruskan admin account sebagai authority untuk mint
                authority: admin.to_account_info(),
            },
            // Meneruskan signer seeds untuk PDA signing
            seeds,
        ),
        // Jumlah token yang akan di-mint (1 unit untuk NFT)
        1,
    )?;
    // Mengembalikan Ok jika mint berhasil
    Ok(())
}

// Fungsi private untuk menghapus authority mint dari position mint
fn remove_position_token_mint_authority<'info>(
    // Referensi dari vault admin account yang memiliki authority saat ini
    admin: &Account<'info, VaultAdmin>,
    // Referensi dari mint account yang akan dihapus authority-nya
    position_mint: &InterfaceAccount<'info, Mint>,
    // Referensi dari SPL token program untuk melakukan operasi set authority
    token_program: &Interface<'info, TokenInterface>,
    // Signer seeds untuk derivasi PDA vault admin
    seeds: &[&[&[u8]]],
) -> Result<()> {
    // Melakukan CPI call ke SPL token program untuk menghapus authority
    token::set_authority(
        // Membuat CPI context dengan signer seeds untuk PDA signing
        CpiContext::new_with_signer(
            // Mengkonversi token program ke account info untuk CPI
            token_program.to_account_info(),
            // Membuat struct SetAuthority dengan mint dan current authority account
            SetAuthority {
                // Meneruskan position mint account yang akan diubah authority-nya
                account_or_mint: position_mint.to_account_info(),
                // Meneruskan admin account sebagai current authority
                current_authority: admin.to_account_info(),
            },
            // Meneruskan signer seeds untuk PDA signing
            seeds,
        ),
        // Menentukan tipe authority yang akan dihapus (MintTokens)
        spl_token::instruction::AuthorityType::MintTokens,
        // Mengatur new authority menjadi None untuk menghapus authority
        None,
    )?;
    // Mengembalikan Ok jika set authority berhasil
    Ok(())
}
