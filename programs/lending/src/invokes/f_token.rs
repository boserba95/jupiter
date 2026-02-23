use anchor_lang::{
    prelude::{AccountInfo, CpiContext},
    Result,
};

use anchor_spl::token_interface;

// Fungsi untuk melakukan mint token dengan menggunakan signer (PDA)
pub fn mint_with_signer<'info>(
    // AccountInfo untuk token program yang akan di-invoke
    token_program: AccountInfo<'info>,
    // AccountInfo untuk mint token yang akan di-mint
    token_mint: AccountInfo<'info>,
    // AccountInfo untuk authority mint yang memiliki hak untuk mint token
    token_mint_authority: AccountInfo<'info>,
    // AccountInfo untuk associated token account user yang akan menerima token
    user_token_ata: AccountInfo<'info>,
    // Signer seeds untuk PDA signing dalam format &[&[&[u8]]]
    authority_signer_seeds: &[&[&[u8]]],
    // Jumlah token yang akan di-mint
    mint_amount: u64,
) -> Result<()> {
    // Melakukan CPI call ke token program untuk mint token
    token_interface::mint_to(
        // Membuat CPI context dengan signer seeds untuk PDA signing
        CpiContext::new_with_signer(
            // Meneruskan token program yang akan di-invoke
            token_program,
            // Membuat struktur akun untuk operasi mint_to
            token_interface::MintTo {
                // Mengatur mint account yang akan di-mint
                mint: token_mint,
                // Mengatur akun tujuan yang akan menerima token
                to: user_token_ata,
                // Mengatur authority yang memiliki hak untuk mint
                authority: token_mint_authority,
            },
            // Meneruskan signer seeds untuk PDA signing
            authority_signer_seeds,
        ),
        // Meneruskan jumlah token yang akan di-mint
        mint_amount,
    )?;

    // Mengembalikan Ok jika mint berhasil
    Ok(())
}

// Fungsi untuk melakukan burn (pembakaran) token dari user
pub fn burn<'info>(
    // AccountInfo untuk mint token yang akan di-burn
    token_mint: AccountInfo<'info>,
    // AccountInfo untuk associated token account user yang akan di-burn
    user_token_ata: AccountInfo<'info>,
    // AccountInfo untuk user yang memiliki hak untuk burn token
    user: AccountInfo<'info>,
    // AccountInfo untuk token program yang akan di-invoke
    token_program: AccountInfo<'info>,
    // Jumlah token yang akan di-burn
    burn_amount: u64,
) -> Result<()> {
    // Melakukan CPI call ke token program untuk burn token
    token_interface::burn(
        // Membuat CPI context tanpa signer seeds karena user menandatangani langsung
        CpiContext::new(
            // Meneruskan token program yang akan di-invoke
            token_program,
            // Membuat struktur akun untuk operasi burn
            token_interface::Burn {
                // Mengatur mint account yang akan di-burn
                mint: token_mint,
                // Mengatur akun sumber yang akan di-burn
                from: user_token_ata,
                // Mengatur authority yang memiliki hak untuk burn
                authority: user,
            },
        ),
        // Meneruskan jumlah token yang akan di-burn
        burn_amount,
    )?;

    // Mengembalikan Ok jika burn berhasil
    Ok(())
}
