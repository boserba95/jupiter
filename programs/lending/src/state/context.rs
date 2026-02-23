use anchor_lang::prelude::*;
use anchor_spl::{
    associated_token::AssociatedToken,
    token_interface::{Mint, TokenAccount, TokenInterface},
};
use mpl_token_metadata::{
    instructions::CreateV1CpiBuilder,
    types::{PrintSupply, TokenStandard},
    ID as TOKEN_METADATA_PROGRAM_ID,
};

use crate::{constant::PROTOCOL_INIT_AUTH, errors::ErrorCodes};
use lending_reward_rate_model::state::LendingRewardsRateModel;
use liquidity::state::{TokenReserve, UserSupplyPosition};

use crate::invokes::*;
use crate::state::*;
use crate::utils::helpers::{convert_to_assets, get_liquidity_exchange_price};

// Konstanta URL untuk metadata token fToken yang disimpan di CDN
const JL_TOKEN_URI: &str = "https://cdn.instadapp.io/solana/tokens/metadata/";

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context inisialisasi admin lending
pub struct InitLendingAdmin<'info> {
    // Akun signer yang akan membayar biaya inisialisasi
    #[account(mut)]
    pub authority: Signer<'info>,

    // Akun PDA untuk menyimpan data admin lending yang diinisialisasi
    #[account(
        init,
        payer = authority,
        space = 8 + LendingAdmin::INIT_SPACE,
        seeds = [LENDING_ADMIN_SEED],
        bump,
    )]
    pub lending_admin: Account<'info, LendingAdmin>,

    // Program system untuk membuat akun baru
    pub system_program: Program<'info, System>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Macro untuk mendefinisikan parameter instruksi yang akan diterima
#[instruction(symbol: String, liquidity_program: Pubkey)]
// Struct untuk context inisialisasi lending untuk token tertentu
pub struct InitLending<'info> {
    // @dev Hanya auths yang dapat menginisialisasi lending
    // Akun signer yang harus merupakan salah satu auth atau PROTOCOL_INIT_AUTH
    #[account(mut, constraint = lending_admin.auths.contains(&signer.key()) || signer.key() == PROTOCOL_INIT_AUTH @ ErrorCodes::FTokenOnlyAuth)]
    pub signer: Signer<'info>,

    // Akun PDA admin lending dengan constraint has_one untuk memverifikasi liquidity_program
    #[account(mut, has_one = liquidity_program)]
    pub lending_admin: Account<'info, LendingAdmin>,

    // Akun mint token yang akan di-lending dengan constraint owner adalah token_program
    #[account(owner = token_program.key())]
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun PDA untuk mint fToken yang akan dibuat dengan seeds dari mint
    #[account(
        init,
        seeds = [F_TOKEN_MINT_SEED, mint.key().as_ref()],
        bump,
        payer = signer,
        mint::decimals = mint.decimals,
        mint::authority = lending_admin,
        mint::token_program = token_program,
    )]
    pub f_token_mint: Box<InterfaceAccount<'info, Mint>>,

    /// CHECK: Metadata account PDA
    // Akun metadata untuk fToken yang akan dibuat oleh Metaplex
    #[account(
        mut,
        seeds = [METAPLEX_METADATA_SEED, TOKEN_METADATA_PROGRAM_ID.as_ref(), f_token_mint.key().as_ref()],
        bump,
        seeds::program = TOKEN_METADATA_PROGRAM_ID,
    )]
    pub metadata_account: UncheckedAccount<'info>,

    // Akun PDA untuk menyimpan data lending dengan seeds dari mint dan f_token_mint
    #[account(
        init,
        payer = signer,
        space = 8 + Lending::INIT_SPACE,
        seeds = [LENDING_SEED, mint.key().as_ref(), f_token_mint.key().as_ref()],
        bump,
    )]
    pub lending: Account<'info, Lending>,

    // Akun token reserve dari liquidity program untuk token yang akan di-lending
    #[account(has_one = mint, owner = liquidity_program)]
    pub token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Program token interface untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Program system untuk operasi akun umum
    pub system_program: Program<'info, System>,

    /// CHECK: Sysvar Instructions account
    // Akun sysvar instruction untuk memverifikasi instruksi dalam transaksi
    #[account(address = anchor_lang::solana_program::sysvar::instructions::ID)]
    pub sysvar_instruction: UncheckedAccount<'info>,

    /// CHECK: Metaplex Token Metadata program
    // Akun program Metaplex Token Metadata untuk membuat metadata token
    #[account(address = TOKEN_METADATA_PROGRAM_ID)]
    pub metadata_program: UncheckedAccount<'info>,

    // Sysvar rent untuk perhitungan biaya penyimpanan akun
    pub rent: Sysvar<'info, Rent>,
}

// Implementasi method untuk struct InitLending
impl InitLending<'_> {
    // Fungsi untuk menginisialisasi metadata token fToken
    pub fn initialize_token_metadata(&self, symbol: String) -> Result<()> {
        // Membuat nama metadata dengan format "jupiter lend {SYMBOL}"
        let metadata_name = format!("jupiter lend {}", symbol.to_uppercase());
        // Membuat simbol metadata dengan format "jl{SYMBOL}"
        let metadata_symbol = format!("jl{}", symbol.to_uppercase());
        // Membuat URI metadata dengan format "{JL_TOKEN_URI}{symbol}.json"
        let metadata_uri = JL_TOKEN_URI.to_owned() + &format!("{}.json", symbol.to_lowercase());

        // Membuat signer seeds untuk PDA signing dengan LENDING_ADMIN_SEED dan bump
        let signer_seeds: &[&[&[u8]]] = &[&[LENDING_ADMIN_SEED, &[self.lending_admin.bump]]];

        // Membuat CPI builder untuk membuat metadata token di Metaplex
        CreateV1CpiBuilder::new(&self.metadata_program)
            // Mengatur metadata account yang akan dibuat
            .metadata(&self.metadata_account)
            // Mengatur mint account untuk metadata
            .mint(&self.f_token_mint.to_account_info(), false)
            // Mengatur authority yang dapat mengubah metadata
            .authority(&self.lending_admin.to_account_info())
            // Mengatur update authority yang dapat mengubah metadata di masa depan
            .update_authority(&self.lending_admin.to_account_info(), true)
            // Mengatur payer untuk biaya pembuatan metadata
            .payer(&self.signer.to_account_info())
            // Mengatur system program untuk operasi akun
            .system_program(&self.system_program)
            // Mengatur sysvar instruction untuk verifikasi
            .sysvar_instructions(&self.sysvar_instruction.to_account_info())
            // Mengatur SPL token program untuk operasi token
            .spl_token_program(Some(&self.token_program.to_account_info()))
            // Mengatur token standard sebagai Fungible
            .token_standard(TokenStandard::Fungible)
            // Mengatur seller fee basis points menjadi 0 (tidak ada royalti)
            .seller_fee_basis_points(0)
            // Mengatur print supply sebagai Unlimited (tidak terbatas)
            .print_supply(PrintSupply::Unlimited)
            // Mengatur nama metadata
            .name(metadata_name.clone())
            // Mengatur simbol metadata
            .symbol(metadata_symbol.clone())
            // Mengatur URI metadata
            .uri(metadata_uri)
            // Mengatur jumlah desimal metadata
            .decimals(self.f_token_mint.decimals)
            // Melakukan invoke dengan signer seeds untuk PDA signing
            .invoke_signed(signer_seeds)?;

        // Mengembalikan Ok jika pembuatan metadata berhasil
        Ok(())
    }
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Macro untuk mendefinisikan parameter instruksi yang akan diterima
#[instruction(mint: Pubkey)]
// Struct untuk context pengaturan rewards rate model
pub struct SetRewardsRateModel<'info> {
    // @dev Hanya auths yang dapat memperbarui rewards rate model
    // Akun signer yang harus merupakan salah satu auth
    #[account(constraint = lending_admin.auths.contains(&signer.key()) @ ErrorCodes::FTokenOnlyAuth)]
    pub signer: Signer<'info>,

    // Akun PDA admin lending
    #[account()]
    pub lending_admin: Account<'info, LendingAdmin>,

    // Akun lending yang akan diperbarui dengan constraint has_one untuk mint dan f_token_mint
    #[account(mut, has_one = mint, has_one = f_token_mint)]
    pub lending: Account<'info, Lending>,

    // Akun mint fToken
    #[account()]
    pub f_token_mint: Box<InterfaceAccount<'info, Mint>>,

    // Akun rewards rate model baru dengan constraint has_one untuk mint
    #[account(has_one = mint)]
    pub new_rewards_rate_model: Box<Account<'info, LendingRewardsRateModel>>,

    // Akun token reserve dari liquidity program dengan constraint has_one untuk mint dan address
    #[account(has_one = mint, address = lending.token_reserves_liquidity)]
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update authority lending
pub struct UpdateAuthority<'info> {
    // @dev Hanya authority yang dapat memperbarui authority
    // Akun signer yang harus merupakan authority saat ini dari lending_admin
    #[account(address = lending_admin.authority @ ErrorCodes::FTokenOnlyAuthority)]
    pub signer: Signer<'info>,

    // Akun PDA admin lending yang akan diperbarui authority-nya
    #[account(mut)]
    pub lending_admin: Account<'info, LendingAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update auths lending
pub struct UpdateAuths<'info> {
    // @dev Hanya authority yang dapat memperbarui auths
    // Akun signer yang harus merupakan authority saat ini dari lending_admin
    #[account(address = lending_admin.authority @ ErrorCodes::FTokenOnlyAuthority)]
    pub signer: Signer<'info>,

    // Akun PDA admin lending yang akan diperbarui auths-nya
    #[account(mut)]
    pub lending_admin: Account<'info, LendingAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update rebalancer lending
pub struct UpdateRebalancer<'info> {
    // Akun signer yang harus merupakan salah satu auth
    #[account(constraint = lending_admin.auths.contains(&signer.key()) @ ErrorCodes::FTokenOnlyAuth)]
    pub signer: Signer<'info>,

    // Akun PDA admin lending yang akan diperbarui rebalancer-nya
    #[account(mut)]
    pub lending_admin: Account<'info, LendingAdmin>,
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Macro untuk mendefinisikan parameter instruksi yang akan diterima
#[instruction(_amount: u64)]
// Struct untuk context deposit token ke lending
pub struct Deposit<'info> {
    // Depositor (pengguna yang melakukan deposit)
    // Akun signer yang melakukan deposit
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun token signer untuk token yang akan di-deposit
    #[account(
        mut,
        token::mint = mint,
        token::authority = signer,
        token::token_program = token_program
    )]
    pub depositor_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Akun token signer untuk menerima fToken shares
    #[account(
        mut,
        token::mint = f_token_mint,
        token::authority = signer,
        token::token_program = token_program
    )]
    pub recipient_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Akun mint token yang akan di-deposit
    #[account()]
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun PDA admin lending dengan constraint has_one untuk liquidity_program
    #[account(has_one = liquidity_program)]
    pub lending_admin: Box<Account<'info, LendingAdmin>>,

    // Akun lending dengan constraint has_one untuk mint dan f_token_mint
    #[account(mut, has_one = mint, has_one = f_token_mint)]
    pub lending: Box<Account<'info, Lending>>,

    // Akun mint fToken yang akan di-mint
    #[account(mut)]
    pub f_token_mint: Box<InterfaceAccount<'info, Mint>>,

    // Di sini kami akan mendaftar semua akun liquidity yang diperlukan untuk CPI call ke liquidity program
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev tidak ada verifikasi akun di sini, karena sudah ditangani di liquidity program,
    // Oleh karena itu memuat mereka sebagai UncheckedAccount

    // Tidak perlu memverifikasi kunci liquidity program di sini, karena akan diverifikasi di CPI call liquidity program
    // No need to verify liquidity program key here, as it will be verified in liquidity program CPI call
    // Akun token reserve dari liquidity program untuk supply token
    #[account(mut, address = lending.token_reserves_liquidity)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Akun posisi supply dari liquidity program untuk melacak deposit
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub lending_supply_position_on_liquidity: AccountLoader<'info, UserSupplyPosition>,

    // Akun rate model dari liquidity program untuk perhitungan bunga
    #[account()]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub rate_model: UncheckedAccount<'info>,

    // Akun vault dari liquidity program untuk menyimpan token yang di-deposit
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub vault: UncheckedAccount<'info>,

    // Liquidity PDA yang akan digunakan untuk semua operasi liquidity
    // Liquidity PDA, which will be used for all the liquidity operations
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    /// CHECK: Aman, kami memverifikasi alamat di PDA lending_admin
    // Akun program liquidity yang akan di-invoke melalui CPI
    pub liquidity_program: UncheckedAccount<'info>,

    // Sekarang kami akan menambahkan akun rewards rate model untuk perhitungan rewards rate
    // Akun rewards rate model dengan constraint address dan has_one untuk mint
    #[account(address = lending.rewards_rate_model, has_one = mint)]
    pub rewards_rate_model: Box<Account<'info, LendingRewardsRateModel>>,

    // Program token interface untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat/mengelola associated token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program system untuk operasi akun umum
    pub system_program: Program<'info, System>,
}

// Implementasi method untuk struct Deposit dengan lifetime 'info
impl<'info> Deposit<'info> {
    // Fungsi untuk membuat akun-akun yang digunakan untuk operasi deposit
    pub fn get_deposit_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan struct OperateCpiAccounts dengan akun-akun yang dikonfigurasi
        OperateCpiAccounts {
            // Meneruskan liquidity_program ke OperateCpiAccounts
            liquidity_program: self.liquidity_program.to_account_info(),
            // Meneruskan lending sebagai protocol ke OperateCpiAccounts (lending PDA supplying)
            protocol: self.lending.to_account_info(), // lending PDA supplying
            // Meneruskan liquidity ke OperateCpiAccounts
            liquidity: self.liquidity.to_account_info(),
            // Meneruskan supply_token_reserves_liquidity sebagai token_reserve (karena kami melakukan supply)
            token_reserve: self.supply_token_reserves_liquidity.to_account_info(), // as we are supplying, so pass the supply token reserve

            // Meneruskan vault ke OperateCpiAccounts
            vault: self.vault.to_account_info(),

            // Meneruskan lending_supply_position_on_liquidity sebagai user_supply_position
            user_supply_position: Some(self.lending_supply_position_on_liquidity.to_account_info()),
            // Tidak ada borrow position untuk lending
            user_borrow_position: None, // No borrow position for lending

            // Meneruskan rate_model ke OperateCpiAccounts
            rate_model: self.rate_model.to_account_info(),

            // @dev Karena ini adalah instruksi deposit, kami tidak melakukan withdraw atau borrow atau claim
            // passing these as None
            // Tidak ada withdraw_to_account karena ini operasi deposit
            withdraw_to_account: None,
            // Tidak ada borrow_to_account karena ini operasi deposit
            borrow_to_account: None,

            // Tidak ada borrow_claim_account untuk operasi ini
            borrow_claim_account: None,
            // Tidak ada withdraw_claim_account untuk operasi ini
            withdraw_claim_account: None,
            // Meneruskan mint ke OperateCpiAccounts
            mint: self.mint.to_account_info(),

            // Meneruskan token_program ke OperateCpiAccounts
            token_program: self.token_program.to_account_info(),
            // Meneruskan associated_token_program ke OperateCpiAccounts
            associated_token_program: self.associated_token_program.to_account_info(),
        }
    }

    // Fungsi untuk mempratinjau jumlah aset yang akan diterima dari mint shares
    pub fn preview_mint(&self, shares: u64) -> Result<u64> {
        // Mengambil harga exchange liquidity dari token reserve
        let liquidity_exchange_price =
            get_liquidity_exchange_price(&self.supply_token_reserves_liquidity)?;

        // Mengkonversi shares menjadi aset dengan harga exchange
        convert_to_assets(
            // Meneruskan lending untuk perhitungan
            &self.lending,
            // Meneruskan f_token_mint untuk perhitungan
            &self.f_token_mint,
            // Meneruskan rewards_rate_model untuk perhitungan
            &self.rewards_rate_model,
            // Meneruskan liquidity_exchange_price untuk perhitungan
            liquidity_exchange_price,
            // Meneruskan shares yang akan dikonversi
            shares,
            // Membulatkan ke atas (true) untuk mint
            true,
        )
    }

    // Fungsi untuk mendapatkan jumlah aset yang sedang di-supply di liquidity program
    pub fn get_supply_position_amount(&self) -> Result<u128> {
        // Membuat scope untuk memuat dan mengakses supply position
        let amount = {
            // Memuat data dari AccountLoader
            let position = self.lending_supply_position_on_liquidity.load()?;
            // Mengakses field amount dari position
            position.get_amount()?
        }; // Ref<UserSupplyPosition> dijatuhkan di sini, melepaskan borrow

        // Mengembalikan jumlah aset dalam Ok
        Ok(amount)
    }
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context withdraw token dari lending
pub struct Withdraw<'info> {
    // Akun signer yang melakukan withdraw
    #[account(mut)]
    pub signer: Signer<'info>,

    // Akun token signer untuk fToken yang akan di-burn
    #[account(
        mut,
        token::mint = f_token_mint,
        token::authority = signer,
        token::token_program = token_program
    )]
    pub owner_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Akun token signer untuk menerima underlying token
    #[account(
        mut,
        token::mint = mint,
        token::authority = signer,
        token::token_program = token_program
    )]
    pub recipient_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Akun PDA admin lending dengan constraint has_one untuk liquidity_program
    #[account(has_one = liquidity_program)]
    pub lending_admin: Account<'info, LendingAdmin>,

    // Akun lending dengan constraint has_one untuk mint dan f_token_mint
    #[account(mut, has_one = mint, has_one = f_token_mint)]
    pub lending: Account<'info, Lending>,

    // Akun mint token yang akan di-withdraw
    #[account()]
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun mint fToken yang akan di-burn
    #[account(mut)]
    pub f_token_mint: Box<InterfaceAccount<'info, Mint>>,

    // Di sini kami akan mendaftar semua akun liquidity yang diperlukan untuk CPI call ke liquidity program
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev tidak ada verifikasi akun di sini, karena sudah ditangani di liquidity program,
    // Oleh karena itu memuat mereka sebagai UncheckedAccount
    // Akun token reserve dari liquidity program untuk supply token
    #[account(mut, address = lending.token_reserves_liquidity)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Akun posisi supply dari liquidity program untuk melacak deposit
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub lending_supply_position_on_liquidity: UncheckedAccount<'info>,

    // Akun rate model dari liquidity program untuk perhitungan bunga
    #[account()]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub rate_model: UncheckedAccount<'info>,

    // Akun vault dari liquidity program untuk menyimpan token
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub vault: UncheckedAccount<'info>,

    // Akun claim opsional untuk withdraw claim
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub claim_account: Option<UncheckedAccount<'info>>,

    // Liquidity PDA yang akan digunakan untuk semua operasi liquidity
    // Liquidity PDA, which will be used for all the liquidity operations
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    /// CHECK: Aman, kami memverifikasi alamat di PDA lending_admin
    // Akun program liquidity yang akan di-invoke melalui CPI
    pub liquidity_program: UncheckedAccount<'info>,

    // Akun rewards rate model
    // Rewards rate model accounts
    #[account(address = lending.rewards_rate_model, has_one = mint)]
    pub rewards_rate_model: Box<Account<'info, LendingRewardsRateModel>>,

    // Program token interface untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat/mengelola associated token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program system untuk operasi akun umum
    pub system_program: Program<'info, System>,
}

// Implementasi method untuk struct Withdraw dengan lifetime 'info
impl<'info> Withdraw<'info> {
    // Fungsi untuk membuat akun-akun yang digunakan untuk operasi withdraw
    pub fn get_withdraw_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan struct OperateCpiAccounts dengan akun-akun yang dikonfigurasi
        OperateCpiAccounts {
            // Meneruskan liquidity_program ke OperateCpiAccounts
            liquidity_program: self.liquidity_program.to_account_info(),
            // Meneruskan lending sebagai protocol ke OperateCpiAccounts
            protocol: self.lending.to_account_info(),
            // Meneruskan liquidity ke OperateCpiAccounts
            liquidity: self.liquidity.to_account_info(),
            // Meneruskan supply_token_reserves_liquidity sebagai token_reserve
            token_reserve: self.supply_token_reserves_liquidity.to_account_info(),

            // Meneruskan vault ke OperateCpiAccounts
            vault: self.vault.to_account_info(),

            // Meneruskan lending_supply_position_on_liquidity sebagai user_supply_position
            user_supply_position: Some(self.lending_supply_position_on_liquidity.to_account_info()),
            // Tidak ada borrow position untuk lending
            user_borrow_position: None, // No borrow position for lending

            // Meneruskan rate_model ke OperateCpiAccounts
            rate_model: self.rate_model.to_account_info(),

            // Meneruskan recipient_token_account sebagai withdraw_to_account (akun penerima token)
            withdraw_to_account: Some(self.recipient_token_account.to_account_info()), // Receiver's token account
            // Tidak ada borrow_to_account karena ini operasi withdraw
            borrow_to_account: None, // @dev As this is withdraw instruction, we are not borrowing passing None

            // Tidak ada borrow_claim_account untuk operasi ini
            borrow_claim_account: None,
            // Tidak ada withdraw_claim_account untuk operasi ini (tidak diperlukan untuk withdraw, karena transferType adalah direct)
            withdraw_claim_account: None, // Not required for withdraw, as the transferType is direct
            // Meneruskan mint ke OperateCpiAccounts
            mint: self.mint.to_account_info(),

            // Meneruskan token_program ke OperateCpiAccounts
            token_program: self.token_program.to_account_info(),
            // Meneruskan associated_token_program ke OperateCpiAccounts
            associated_token_program: self.associated_token_program.to_account_info(),
        }
    }

    // Fungsi untuk mempratinjau jumlah aset yang akan diterima dari redeem shares
    pub fn preview_redeem(&self, shares: u64) -> Result<u64> {
        // Mengambil harga exchange liquidity dari token reserve
        let liquidity_exchange_price =
            get_liquidity_exchange_price(&self.supply_token_reserves_liquidity)?;

        // Mengkonversi shares menjadi aset dengan harga exchange
        convert_to_assets(
            // Meneruskan lending untuk perhitungan
            &self.lending,
            // Meneruskan f_token_mint untuk perhitungan
            &self.f_token_mint,
            // Meneruskan rewards_rate_model untuk perhitungan
            &self.rewards_rate_model,
            // Meneruskan liquidity_exchange_price untuk perhitungan
            liquidity_exchange_price,
            // Meneruskan shares yang akan dikonversi
            shares,
            // Membulatkan ke bawah (false) untuk redeem
            false,
        )
    }
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context rebalancing pada lending
pub struct Rebalance<'info> {
    // Akun signer yang harus merupakan rebalancer dari lending_admin
    #[account(mut, address = lending_admin.rebalancer @ ErrorCodes::FTokenOnlyRebalancer)]
    pub signer: Signer<'info>,

    // Akun associated token signer untuk token yang akan di-deposit
    #[account(
        mut,
        associated_token::mint = mint,
        associated_token::authority = signer,
        associated_token::token_program = token_program
    )]
    pub depositor_token_account: Box<InterfaceAccount<'info, TokenAccount>>,

    // Akun PDA admin lending dengan constraint has_one untuk liquidity_program
    #[account(has_one = liquidity_program)]
    pub lending_admin: Account<'info, LendingAdmin>,

    // Akun lending dengan constraint has_one untuk mint dan f_token_mint
    #[account(mut, has_one = mint, has_one = f_token_mint)]
    pub lending: Account<'info, Lending>,

    // Akun mint token yang akan di-rebalance
    #[account()]
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun mint fToken
    #[account(mut)]
    pub f_token_mint: Box<InterfaceAccount<'info, Mint>>,

    // Di sini kami akan mendaftar semua akun liquidity yang diperlukan untuk CPI call ke liquidity program
    // Here we will list all liquidity accounts, needed for CPI call to liquidity program
    // @dev tidak ada verifikasi akun di sini, karena sudah ditangani di liquidity program,
    // Oleh karena itu memuat mereka sebagai UncheckedAccount
    // Akun token reserve dari liquidity program untuk supply token
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Akun posisi supply dari liquidity program untuk melacak deposit
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub lending_supply_position_on_liquidity: AccountLoader<'info, UserSupplyPosition>,

    // Akun rate model dari liquidity program untuk perhitungan bunga
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub rate_model: UncheckedAccount<'info>,

    // Akun vault dari liquidity program untuk menyimpan token
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub vault: UncheckedAccount<'info>,

    // Liquidity PDA yang akan digunakan untuk semua operasi liquidity
    // Liquidity PDA, which will be used for all the liquidity operations
    #[account(mut)]
    /// CHECK: Aman karena akan diverifikasi di liquidity program CPI call
    pub liquidity: UncheckedAccount<'info>,

    /// CHECK: Aman, kami memverifikasi alamat di PDA lending_admin
    // Akun program liquidity yang akan di-invoke melalui CPI
    pub liquidity_program: UncheckedAccount<'info>,

    // Akun rewards rate model
    // Rewards rate model accounts
    #[account(address = lending.rewards_rate_model, has_one = mint)]
    pub rewards_rate_model: Box<Account<'info, LendingRewardsRateModel>>,

    // Program token interface untuk operasi transfer token
    pub token_program: Interface<'info, TokenInterface>,
    // Program associated token untuk membuat/mengelola associated token account
    pub associated_token_program: Program<'info, AssociatedToken>,
    // Program system untuk operasi akun umum
    pub system_program: Program<'info, System>,
}

// Implementasi method untuk struct Rebalance dengan lifetime 'info
impl<'info> Rebalance<'info> {
    // Fungsi untuk membuat akun-akun yang digunakan untuk operasi rebalance
    pub fn get_rebalance_accounts(&self) -> OperateCpiAccounts<'info> {
        // Mengembalikan struct OperateCpiAccounts dengan akun-akun yang dikonfigurasi
        OperateCpiAccounts {
            // Meneruskan liquidity_program ke OperateCpiAccounts
            liquidity_program: self.liquidity_program.to_account_info(),
            // Meneruskan lending sebagai protocol ke OperateCpiAccounts (clone karena operasi ini tidak melakukan withdraw atau borrow)
            protocol: self.lending.to_account_info().clone(), // Since this operation is not withdrawing or borrowing, we can pass the lending PDA and their associated ATA
            // Meneruskan liquidity ke OperateCpiAccounts (karena operasi ini tidak melakukan withdraw atau borrow)
            liquidity: self.liquidity.to_account_info(), // Since this operation is not withdrawing or borrowing, we can pass the lending PDA and their associated ATA

            // Meneruskan supply_token_reserves_liquidity sebagai token_reserve (karena kami melakukan supply)
            token_reserve: self.supply_token_reserves_liquidity.to_account_info(), // as we are supplying, so pass the supply token reserve
            // Meneruskan vault ke OperateCpiAccounts
            vault: self.vault.to_account_info(),

            // Meneruskan lending_supply_position_on_liquidity sebagai user_supply_position
            user_supply_position: Some(self.lending_supply_position_on_liquidity.to_account_info()),
            // Tidak ada borrow position untuk lending
            user_borrow_position: None, // No borrow position for lending

            // Meneruskan rate_model ke OperateCpiAccounts
            rate_model: self.rate_model.to_account_info(),

            // @dev Karena ini adalah instruksi rebalance deposit, kami tidak melakukan withdraw atau borrow atau claim
            // passing these as None
            // Tidak ada withdraw_to_account karena ini operasi rebalance
            withdraw_to_account: None,
            // Tidak ada borrow_to_account karena ini operasi rebalance
            borrow_to_account: None,

            // Tidak ada borrow_claim_account untuk operasi ini
            borrow_claim_account: None,
            // Tidak ada withdraw_claim_account untuk operasi ini
            withdraw_claim_account: None,
            // Meneruskan mint ke OperateCpiAccounts
            mint: self.mint.to_account_info(),

            // Meneruskan token_program ke OperateCpiAccounts
            token_program: self.token_program.to_account_info(),
            // Meneruskan associated_token_program ke OperateCpiAccounts
            associated_token_program: self.associated_token_program.to_account_info(),
        }
    }
}

// Derive macro untuk Accounts yang memungkinkan struct digunakan sebagai context dalam instruksi
#[derive(Accounts)]
// Struct untuk context update rate (harga exchange)
pub struct UpdateRate<'info> {
    // Akun lending yang akan diperbarui dengan constraint has_one untuk mint dan f_token_mint
    #[account(mut, has_one = mint, has_one = f_token_mint)]
    pub lending: Account<'info, Lending>,

    // Akun mint token
    #[account()]
    pub mint: InterfaceAccount<'info, Mint>,

    // Akun mint fToken
    #[account()]
    pub f_token_mint: Box<InterfaceAccount<'info, Mint>>,

    // Akun token reserve dari liquidity program dengan constraint has_one untuk mint dan address
    #[account(has_one = mint, address = lending.token_reserves_liquidity)]
    pub supply_token_reserves_liquidity: AccountLoader<'info, TokenReserve>,

    // Akun rewards rate model
    // Rewards rate model account
    #[account(address = lending.rewards_rate_model)]
    pub rewards_rate_model: Box<Account<'info, LendingRewardsRateModel>>,
}
