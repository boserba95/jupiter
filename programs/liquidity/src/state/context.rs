use anchor_lang::prelude::*;

use anchor_spl::associated_token::AssociatedToken;
use anchor_spl::token_interface::{Mint, TokenAccount, TokenInterface};

use crate::constants::PROTOCOL_INIT_AUTH;
use crate::{errors::*, state::*};

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk pre-operate
#[instruction(mint: Pubkey)]
// Struct context untuk pre-operate instruction
pub struct PreOperate<'info> {
    // Signer yang merupakan protocol yang melakukan operasi
    #[account()]
    pub protocol: Signer<'info>,

    // Liquidity account yang harus tidak dalam status lockdown
    #[account(constraint = !liquidity.is_locked() @ ErrorCodes::ProtocolLockdown)]
    pub liquidity: Box<Account<'info, Liquidity>>,

    // Optional user supply position yang harus memiliki protocol dan mint yang sesuai
    #[account(has_one = protocol, has_one = mint)]
    pub user_supply_position: Option<AccountLoader<'info, UserSupplyPosition>>,
    // Optional user borrow position yang harus memiliki protocol dan mint yang sesuai
    #[account(has_one = protocol, has_one = mint)]
    pub user_borrow_position: Option<AccountLoader<'info, UserBorrowPosition>>,

    // Vault token account yang merupakan associated token account dari liquidity
    #[account(
        associated_token::mint = mint,
        associated_token::authority = liquidity,
        associated_token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,

    // Token reserve yang harus memiliki mint dan vault yang sesuai
    #[account(mut, has_one = mint, has_one = vault)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // Associated token program untuk operasi token
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Token program untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk operate
#[instruction(_supply_amount: i128, _borrow_amount: i128, withdraw_to: Pubkey, borrow_to: Pubkey)]
// Struct context untuk operate instruction
pub struct Operate<'info> {
    // Signer yang merupakan protocol yang melakukan operasi
    #[account()]
    pub protocol: Signer<'info>,

    // Liquidity account yang harus tidak dalam status lockdown
    #[account(constraint = !liquidity.is_locked() @ ErrorCodes::ProtocolLockdown)]
    pub liquidity: Box<Account<'info, Liquidity>>,

    // Token reserve yang mutable dan harus memiliki mint dan vault yang sesuai
    #[account(mut, has_one = mint, has_one = vault)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // Mint token yang akan dioperasikan
    #[account()]
    pub mint: InterfaceAccount<'info, Mint>,

    // Vault token account yang mutable dan merupakan associated token account dari liquidity
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = liquidity,
        associated_token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,

    // Optional user supply position yang mutable dan harus memiliki protocol yang sesuai
    #[account(mut, has_one = protocol)]
    pub user_supply_position: Option<AccountLoader<'info, UserSupplyPosition>>,
    // Optional user borrow position yang mutable dan harus memiliki protocol yang sesuai
    #[account(mut, has_one = protocol)]
    pub user_borrow_position: Option<AccountLoader<'info, UserBorrowPosition>>,

    // Rate model yang harus memiliki mint yang sesuai
    #[account(has_one = mint)]
    pub rate_model: AccountLoader<'info, RateModel>,

    // Optional withdraw to account yang mutable dan merupakan associated token account dari withdraw_to
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = withdraw_to,
        associated_token::token_program = token_program
    )]
    pub withdraw_to_account: Option<Box<InterfaceAccount<'info, TokenAccount>>>,

    // Optional borrow to account yang mutable dan merupakan associated token account dari borrow_to
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = borrow_to,
        associated_token::token_program = token_program
    )]
    pub borrow_to_account: Option<Box<InterfaceAccount<'info, TokenAccount>>>,

    // Optional borrow claim account yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub borrow_claim_account: Option<AccountLoader<'info, UserClaim>>,

    // Optional withdraw claim account yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub withdraw_claim_account: Option<AccountLoader<'info, UserClaim>>,

    // Token program untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Associated token program untuk operasi token
    pub associated_token_program: Program<'info, AssociatedToken>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk init claim account
#[instruction(mint: Pubkey, user: Pubkey)]
// Struct context untuk init claim account instruction
pub struct InitClaimAccount<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Claim account yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        payer = signer,
        seeds = [USER_CLAIM_SEED, user.key().as_ref(), mint.key().as_ref()],
        space = 8 + UserClaim::INIT_SPACE,
        bump
    )]
    pub claim_account: AccountLoader<'info, UserClaim>,

    // System program untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk close claim account
#[instruction(mint: Pubkey)]
// Struct context untuk close claim account instruction
pub struct CloseClaimAccount<'info> {
    // Signer yang merupakan user pemilik claim account
    #[account(mut)]
    pub user: Signer<'info>,

    // Claim account yang akan ditutup dengan constraint balance harus 0
    #[account(
        mut, 
        has_one = user, 
        has_one = mint, 
        constraint = claim_account.load()?.amount == 0 @ ErrorCodes::AmountNotZero,
        close = user
    )]
    pub claim_account: AccountLoader<'info, UserClaim>,

    // System program untuk menutup akun
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk claim
#[instruction(recipient: Pubkey)]
// Struct context untuk claim instruction
pub struct Claim<'info> {
    // Signer yang merupakan user yang melakukan claim
    #[account()]
    pub user: Signer<'info>,

    // Liquidity account yang harus tidak dalam status lockdown
    #[account(constraint = !liquidity.is_locked() @ ErrorCodes::ProtocolLockdown)]
    pub liquidity: Box<Account<'info, Liquidity>>,

    // Token reserve yang mutable dan harus memiliki mint dan vault yang sesuai
    #[account(mut, has_one = mint, has_one = vault)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // Mint token yang akan di-claim
    #[account()]
    pub mint: InterfaceAccount<'info, Mint>,

    // Recipient token account yang mutable dan merupakan associated token account dari recipient
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = recipient,
        associated_token::token_program = token_program
    )]
    pub recipient_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Vault token account yang mutable dan merupakan associated token account dari liquidity
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = liquidity,
        associated_token::token_program = token_program
    )]
    pub vault: Box<InterfaceAccount<'info, TokenAccount>>,

    // Claim account yang mutable dan harus memiliki user dan mint yang sesuai
    #[account(mut, has_one = user, has_one = mint)]
    pub claim_account: AccountLoader<'info, UserClaim>,

    // Token program untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Associated token program untuk operasi token
    pub associated_token_program: Program<'info, AssociatedToken>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk init liquidity instruction
pub struct InitLiquidity<'info> {
    // Signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub signer: Signer<'info>,

    // Liquidity account yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        seeds = [LIQUIDITY_SEED],
        payer = signer,
        space = 8 + Liquidity::INIT_SPACE,
        bump
    )]
    pub liquidity: Account<'info, Liquidity>,

    // Authorization list account yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        seeds = [AUTH_LIST_SEED],
        payer = signer,
        space = 8 + AuthorizationList::INIT_SPACE,
        bump
    )]
    pub auth_list: Account<'info, AuthorizationList>,

    // System program untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk init token reserve instruction
pub struct InitTokenReserve<'info> {
    // Signer yang merupakan authority dan akan membayar biaya inisialisasi
    #[account(mut)]
    pub authority: Signer<'info>,

    // Liquidity account yang sudah ada
    #[account()]
    pub liquidity: Account<'info, Liquidity>,

    // Authorization list yang harus berisi authority atau authority adalah PROTOCOL_INIT_AUTH
    #[account(
        constraint = auth_list.auth_users.contains(&authority.key()) || authority.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::OnlyAuth
    )]
    pub auth_list: Account<'info, AuthorizationList>,

    // Mint token yang akan diinisialisasi reserve-nya
    pub mint: InterfaceAccount<'info, Mint>,

    // Vault token account yang akan diinisialisasi atau sudah ada
    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = mint,
        associated_token::authority = liquidity,
        associated_token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    // Rate model yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        payer = authority,
        seeds = [RATE_MODEL_SEED, mint.key().as_ref()],
        space = 8 + RateModel::INIT_SPACE,
        bump,
    )]
    pub rate_model: AccountLoader<'info, RateModel>,

    // Token reserve yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        payer = authority,
        seeds = [RESERVE_SEED, mint.key().as_ref()],
        space = 8 + TokenReserve::INIT_SPACE,
        bump,
    )]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // Token program untuk operasi token
    pub token_program: Interface<'info, TokenInterface>,
    // Associated token program untuk operasi token
    pub associated_token_program: Program<'info, AssociatedToken>,
    // System program untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk init new protocol
#[instruction(supply_mint: Pubkey, borrow_mint: Pubkey, protocol: Pubkey)]
// Struct context untuk init new protocol instruction
pub struct InitNewProtocol<'info> {
    // Signer yang merupakan authority dan akan membayar biaya inisialisasi
    #[account(mut)]
    pub authority: Signer<'info>,

    // Authorization list yang harus berisi authority atau authority adalah PROTOCOL_INIT_AUTH
    #[account(
        constraint = auth_list.auth_users.contains(&authority.key()) || authority.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::OnlyAuth
    )]
    pub auth_list: Account<'info, AuthorizationList>,

    // User supply position yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        payer = authority,
        seeds = [USER_SUPPLY_POSITION_SEED, supply_mint.key().as_ref(), protocol.key().as_ref()],
        space = 8 + UserSupplyPosition::INIT_SPACE,
        bump,
    )]
    pub user_supply_position: AccountLoader<'info, UserSupplyPosition>,

    // User borrow position yang akan diinisialisasi dengan PDA derivation
    #[account(
        init,
        payer = authority,
        seeds = [USER_BORROW_POSITION_SEED, borrow_mint.key().as_ref(), protocol.key().as_ref()],
        space = 8 + UserBorrowPosition::INIT_SPACE,
        bump,
    )]
    pub user_borrow_position: AccountLoader<'info, UserBorrowPosition>,

    // System program untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update authority instruction
pub struct UpdateAuthority<'info> {
    // Signer yang harus merupakan authority saat ini dari liquidity
    #[account(address = liquidity.authority @ ErrorCodes::OnlyLiquidityAuthority)]
    pub authority: Signer<'info>,

    // Liquidity account yang mutable dan akan diupdate authority-nya
    #[account(mut)]
    pub liquidity: Account<'info, Liquidity>,

    // Authorization list yang mutable dan akan diupdate
    #[account(mut)]
    pub auth_list: Account<'info, AuthorizationList>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update auths instruction
pub struct UpdateAuths<'info> {
    // Signer yang harus merupakan authority saat ini dari liquidity
    #[account(address = liquidity.authority @ ErrorCodes::OnlyLiquidityAuthority)]
    pub authority: Signer<'info>,

    // Liquidity account yang readonly
    #[account()]
    pub liquidity: Account<'info, Liquidity>,

    // Authorization list yang mutable dan akan diupdate
    #[account(mut)]
    pub auth_list: Account<'info, AuthorizationList>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update revenue collector instruction
pub struct UpdateRevenueCollector<'info> {
    // Signer yang harus merupakan authority saat ini dari liquidity
    #[account(address = liquidity.authority @ ErrorCodes::OnlyLiquidityAuthority)]
    pub authority: Signer<'info>,

    // Liquidity account yang mutable dan akan diupdate revenue collector-nya
    #[account(mut)]
    pub liquidity: Account<'info, Liquidity>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk collect revenue instruction
pub struct CollectRevenue<'info> {
    // Signer yang merupakan authority dan akan membayar biaya jika diperlukan
    #[account(mut)]
    pub authority: Signer<'info>,

    // Liquidity account yang readonly
    #[account()]
    pub liquidity: Account<'info, Liquidity>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,

    // Mint token yang akan dikumpulkan revenue-nya
    pub mint: InterfaceAccount<'info, Mint>,

    // Revenue collector account yang akan diinisialisasi atau sudah ada
    #[account(
        init_if_needed,
        payer = authority,
        associated_token::mint = mint,
        associated_token::authority = revenue_collector,
        associated_token::token_program = token_program
    )]
    pub revenue_collector_account: InterfaceAccount<'info, TokenAccount>,

    // Revenue collector address yang harus sesuai dengan liquidity.revenue_collector
    #[account(address = liquidity.revenue_collector)]
    /// CHECK: This account is used a read only, and is revenue collector
    pub revenue_collector: UncheckedAccount<'info>,

    // Token reserve yang mutable dan harus memiliki mint dan vault yang sesuai
    #[account(mut, has_one = mint, has_one = vault)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // Vault token account yang mutable dan merupakan associated token account dari liquidity
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = liquidity,
        associated_token::token_program = token_program
    )]
    pub vault: InterfaceAccount<'info, TokenAccount>,

    // Token program untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Associated token program untuk operasi token
    pub associated_token_program: Program<'info, AssociatedToken>,
    // System program untuk membuat akun baru jika diperlukan
    pub system_program: Program<'info, System>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk change status instruction
pub struct ChangeStatus<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Liquidity account yang mutable dan akan diupdate status-nya
    #[account(mut)]
    pub liquidity: Account<'info, Liquidity>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update rate data instruction
pub struct UpdateRateData<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,

    // Rate model yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub rate_model: AccountLoader<'info, RateModel>,

    // Mint token yang akan diupdate rate data-nya
    pub mint: InterfaceAccount<'info, Mint>,

    // Token reserve yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update token config instruction
pub struct UpdateTokenConfig<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,

    // Rate model yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub rate_model: AccountLoader<'info, RateModel>,

    // Mint token yang akan diupdate config-nya
    pub mint: InterfaceAccount<'info, Mint>,

    // Token reserve yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update user class instruction
pub struct UpdateUserClass<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Authorization list yang mutable dan harus berisi authority
    #[account(mut, constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk update user withdrawal limit
#[instruction(new_limit: u128, protocol: Pubkey, mint: Pubkey)]
// Struct context untuk update user withdrawal limit instruction
pub struct UpdateUserWithdrawalLimit<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,

    // User supply position yang mutable dan harus memiliki mint dan protocol yang sesuai
    #[account(mut, has_one = mint, has_one = protocol)]
    pub user_supply_position: AccountLoader<'info, UserSupplyPosition>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update user supply config instruction
pub struct UpdateUserSupplyConfig<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Protocol account yang readonly dan tidak diverifikasi (unchecked)
    #[account()]
    /// CHECK: This account is used a read only, and is the protocol account
    pub protocol: UncheckedAccount<'info>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,

    // Rate model yang harus memiliki mint yang sesuai
    #[account(has_one = mint)]
    pub rate_model: AccountLoader<'info, RateModel>,

    // Mint token yang akan diupdate config supply-nya
    pub mint: InterfaceAccount<'info, Mint>,

    // Token reserve yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // User supply position yang mutable dan harus memiliki mint dan protocol yang sesuai
    #[account(mut, has_one = mint, has_one = protocol)]
    pub user_supply_position: AccountLoader<'info, UserSupplyPosition>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Struct context untuk update user borrow config instruction
pub struct UpdateUserBorrowConfig<'info> {
    // Signer yang merupakan authority
    #[account()]
    pub authority: Signer<'info>,

    // Protocol account yang readonly dan tidak diverifikasi (unchecked)
    #[account()]
    /// CHECK: This account is used a read only, and is the protocol account
    pub protocol: UncheckedAccount<'info>,

    // Authorization list yang harus berisi authority
    #[account(constraint = auth_list.auth_users.contains(&authority.key()) @ ErrorCodes::OnlyAuth)]
    pub auth_list: Account<'info, AuthorizationList>,

    // Rate model yang harus memiliki mint yang sesuai
    #[account(has_one = mint)]
    pub rate_model: AccountLoader<'info, RateModel>,

    // Mint token yang akan diupdate config borrow-nya
    pub mint: InterfaceAccount<'info, Mint>,

    // Token reserve yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // User borrow position yang mutable dan harus memiliki mint dan protocol yang sesuai
    #[account(mut, has_one = mint, has_one = protocol)]
    pub user_borrow_position: AccountLoader<'info, UserBorrowPosition>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk pause user
#[instruction(protocol: Pubkey)]
// Struct context untuk pause user instruction
pub struct PauseUser<'info> {
    // Signer yang merupakan guardian
    #[account()]
    pub authority: Signer<'info>,

    // Authorization list yang harus berisi authority dalam guardians
    #[account(constraint = auth_list.guardians.contains(&authority.key()) @ ErrorCodes::OnlyGuardians)]
    pub auth_list: Account<'info, AuthorizationList>,

    // User supply position yang mutable dan harus memiliki protocol yang sesuai
    #[account(mut, has_one = protocol)]
    pub user_supply_position: AccountLoader<'info, UserSupplyPosition>,
    // User borrow position yang mutable dan harus memiliki protocol yang sesuai
    #[account(mut, has_one = protocol)]
    pub user_borrow_position: AccountLoader<'info, UserBorrowPosition>,
}

// Macro untuk mendefinisikan struct sebagai Anchor Accounts context
#[derive(Accounts)]
// Instruksi parameter untuk update exchange price
#[instruction(mint: Pubkey)]
// Struct context untuk update exchange price instruction
pub struct UpdateExchangePrice<'info> {
    // Token reserve yang mutable dan harus memiliki mint yang sesuai
    #[account(mut, has_one = mint)]
    pub token_reserve: AccountLoader<'info, TokenReserve>,

    // Rate model yang harus memiliki mint yang sesuai
    #[account(has_one = mint)]
    pub rate_model: AccountLoader<'info, RateModel>,
}
