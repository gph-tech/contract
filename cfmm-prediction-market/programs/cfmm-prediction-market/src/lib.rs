use anchor_lang::prelude::*;
use anchor_lang::solana_program::account_info::AccountInfo;
use anchor_spl::{    associated_token::AssociatedToken,
    token::{self, Mint, Token, TokenAccount, Transfer},
};

mod errors;
pub mod math;
mod config;

use math::*;
pub use errors::ErrorCode;

// 使用不同环境的程序ID， 这里declare宏只接受字面量，所以需要手动更改
anchor_lang::declare_id!(       
    // "2ns7SbToGcpiLi6iVLD4B4s94zQjhsr2SqmKdkcz8iNA" // devnet 
     "BAVbwU5n3cgRuutnqYkZ6SV1qzjmpDdnHKamE8fohWkb"// staging mainnet
);

// 使用config模块中的配置
pub use config::fee;
pub use config::admin;
pub use config::global_fees::{GlobalFeeConfig, default_buy_fee_percentage, default_sell_fee_percentage, default_claim_fee_percentage, default_claim_unresolved_fee_percentage};

#[derive(Accounts)]
pub struct SetOperator<'info> {
    #[account(
        mut,
        seeds = [config::seeds::OPERATOR_SEED],
        bump
    )]
    pub operator: Account<'info, Operator>,
    #[account(mut)]
    pub authority: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[account]
pub struct Operator {
    pub address: Pubkey,
    pub bump: u8,
}


#[program]
pub mod cfmm_prediction_market {
    use super::*;
    pub use config::TIMELOCK_INTERVAL;

    /// 计算特定collateral token金额可以购买的份额数量（只读方法）
    /// - `outcome_index`: 结果索引
    /// - `token_amount`: 要花费的collateral token金额
    /// - 返回可获得的份额数量，如果无法计算则返回None
    pub fn calculate_shares_for_cost(
        ctx: Context<Calculate>,
        outcome_index: u8,
        token_amount: u64,
    ) -> Result<Option<u64>> {
        let prediction_pool = &ctx.accounts.prediction_pool;

        // 验证输入
        if prediction_pool.resolved
            || Clock::get()?.unix_timestamp >= prediction_pool.deadline
            || (outcome_index as usize) >= prediction_pool.outcomes.len()
            || token_amount == 0
        {
            return Ok(None);
        }

        // 从全局费用配置获取购买费用
        let global_fee_config = &ctx.accounts.global_fee_config;
        let fee_amount = calculate_fee(token_amount, global_fee_config.buy_fee_percentage as u64);
        let amount_after_fee = token_amount.checked_sub(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // 获取所有结果的份额，用于计算
        let outcome_shares: Vec<u64> = prediction_pool.outcomes.clone();

        // 使用CFMM算法计算可以购买的份额数量
        match calculate_cfmm_buy_shares(
            &outcome_shares,
            outcome_index as usize,
            amount_after_fee,
            prediction_pool.k,
        ) {
            Ok(shares) => Ok(Some(shares)),
            Err(_) => Ok(None), // 如果计算失败，返回None
        }
    }

    /// 计算卖出份额可以获得的collateral token金额
    /// - `outcome_index`: 结果索引
    /// - `shares_amount`: 要卖出的份额数量
    /// - 返回可获得的collateral token金额，如果无法计算则返回None
    pub fn calculate_sell_return(
        ctx: Context<CalculateWithPoolToken>,
        outcome_index: u8,
        shares_amount: u64,
    ) -> Result<Option<u64>> {
        let prediction_pool = &ctx.accounts.prediction_pool;

        // 验证输入 - 与sell_shares保持一致
        if prediction_pool.resolved
            || Clock::get()?.unix_timestamp >= prediction_pool.deadline
            || (outcome_index as usize) >= prediction_pool.outcomes.len()
            || shares_amount == 0
        {
            return Ok(None);
        }

        // 获取所有结果的份额，用于计算
        let outcome_shares: Vec<u64> = prediction_pool.outcomes.clone();

        // 使用CFMM算法计算可获得的collateral token数量
        let token_return = match calculate_cfmm_sell_tokens(
            &outcome_shares,
            outcome_index as usize,
            shares_amount,
            prediction_pool.k,
        ) {
            Ok(amount) => amount,
            Err(_) => return Ok(None), // 计算失败时返回None
        };

        // 从全局费用配置获取出售费用
        let global_fee_config = &ctx.accounts.global_fee_config;
        let amount_after_fee = match calculate_amount_after_fee(
            token_return,
            global_fee_config.sell_fee_percentage as u64,
        ) {
            Ok(amount) => amount,
            Err(_) => return Ok(None),
        };

        Ok(Some(amount_after_fee))
    }
    
    /// 计算并返回池子中各个outcome的价格向量
    /// 价格向量的计算方式：
    /// 1. 假设outcomes的shares数组为[R0, R1, R2]
    /// 2. 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2)
    /// 3. 价格向量为[F/R0, F/R1, F/R2]
    pub fn get_price_vector(ctx: Context<GetPriceVector>) -> Result<Vec<f64>> {
        let prediction_pool = &ctx.accounts.prediction_pool;
        
        // 获取所有结果的份额
        let outcome_shares = &prediction_pool.outcomes;
        
        // 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2 + ...)
        let mut sum_of_reciprocals = 0.0;
        for &share in outcome_shares.iter() {
            // 避免除以零
            if share == 0 {
                return err!(ErrorCode::InvalidSolutionRange);
            }
            sum_of_reciprocals += 1.0 / (share as f64);
        }
        
        // 避免除以零
        if sum_of_reciprocals == 0.0 {
            return err!(ErrorCode::InvalidSolutionRange);
        }
        
        let common_factor = 1.0 / sum_of_reciprocals;
        
        // 计算价格向量 [F/R0, F/R1, F/R2, ...]
        let price_vector: Vec<f64> = outcome_shares
            .iter()
            .map(|&share| common_factor / (share as f64))
            .collect();
        msg!("Price vector: {:?}", price_vector);
        
        Ok(price_vector)
    }

    pub fn initialize(ctx: Context<Initialize>) -> Result<()> {
        msg!("CFMM Prediction Market initialized");
        ctx.accounts.operator.address = admin::pubkey();
        ctx.accounts.operator.bump = ctx.bumps.operator;
        Ok(())
    }

    pub fn create_prediction_pool(
        ctx: Context<CreatePredictionPool>,
        outcomes: Vec<u64>,
        deadline: i64,
        create_timestamp: i64,
        initial_liquidity: u64,
    ) -> Result<()> {
        // 验证参数
        require!(outcomes.len() >= 2, ErrorCode::InvalidOutcomeCount);
        require!(
            deadline > Clock::get()?.unix_timestamp,
            ErrorCode::InvalidDeadline
        );
        require!(initial_liquidity > 0, ErrorCode::InvalidInitialLiquidity);
        
        // 找到最大的比例作为标准1
        let max_ratio = outcomes.iter().max().copied().unwrap_or(1);
        require!(max_ratio > 0, ErrorCode::ZeroTotalInitialShares);
        
        // 计算最终的份额：最大比例的对应initial_liquidity，其他按比例计算
        let final_outcome_shares: Vec<u64> = outcomes
            .iter()
            .map(|&ratio| {
                ((ratio as f64 / max_ratio as f64) * initial_liquidity as f64).round() as u64
            })
            .collect();

        // 验证每个结果的份额都大于0，防止市场无法交易
        for (_i, &share) in final_outcome_shares.iter().enumerate() {
            require!(share > 0, ErrorCode::InvalidOutcomeShares);
        }

        // 计算k值：各个outcome_shares取自然对数求和再除以数组长度
        let k_value = {
            let ln_sum: f64 = final_outcome_shares.iter()
                .map(|&share| (share as f64).ln())
                .sum();
            let k_float = ln_sum / final_outcome_shares.len() as f64;
            // 将f64类型的k_value乘以1e15并取整后存储为u64
            (k_float * 1_000_000_000_000_000.0).round() as u64
        };

        // 计算正确的PDA
        let (correct_pda, bump) = Pubkey::find_program_address(
            &[
                config::seeds::PREDICTION_POOL_SEED,
                ctx.accounts.authority.key().as_ref(),
                &create_timestamp.to_le_bytes(),
            ],
            ctx.program_id,
        );

        // 验证PDA
        require!(
            correct_pda == ctx.accounts.prediction_pool.key(),
            ErrorCode::InvalidPda
        );

        // 初始化预测池状态
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        prediction_pool.authority = ctx.accounts.authority.key();
        prediction_pool.collateral_token_mint = ctx.accounts.collateral_token_mint.key();
        prediction_pool.pool_token_account = ctx.accounts.pool_token_account.key();
        prediction_pool.version = 0;
        prediction_pool.deadline = deadline;
        prediction_pool.total_collateral_token_deposited = initial_liquidity;
        prediction_pool.k = k_value;
        
        // 使用计算后的最终份额初始化
        prediction_pool.outcomes = final_outcome_shares.clone();
            
        // 总 shares 等于初始流动性
        prediction_pool.total_shares = initial_liquidity;
        prediction_pool.total_fees_collected = 0;
        prediction_pool.resolved = false;
        prediction_pool.winning_outcome = -1;
        prediction_pool.admin_claimed = false;
        prediction_pool.bump = bump;
        prediction_pool.create_timestamp = create_timestamp;
        prediction_pool.status = config::PoolStatus::Active;

        // 初始化用户头寸
        let user_position = &mut ctx.accounts.user_position;
        user_position.user = ctx.accounts.authority.key();
        user_position.prediction_pool = ctx.accounts.prediction_pool.key();
        // 先初始化shares_per_outcome向量
        user_position.shares_per_outcome = vec![0; final_outcome_shares.len()];
        // 用户头寸初始化, 最大份额对应的是0，其他份额都为initial_liquidity减去final_outcomes对应的份额
        for (i, &share) in final_outcome_shares.iter().enumerate() {
            user_position.shares_per_outcome[i] = initial_liquidity - share;
        }

        user_position.claimed = false;
        user_position.bump = ctx.bumps.user_position;

        // 转移初始流动性（总和）
        let cpi_accounts = Transfer {
            from: ctx.accounts.authority_token_account.to_account_info(),
            to: ctx.accounts.pool_token_account.to_account_info(),
            authority: ctx.accounts.authority.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let cpi_ctx = CpiContext::new(cpi_program, cpi_accounts);
        // Transfer the initial_liquidity (collateral token amount) from authority to pool
        token::transfer(cpi_ctx, initial_liquidity)?;

        // 添加方便扫链程序识别的日志，增减initial_liquidity和各个outcome的shares
        msg!(
            "EVENT:POOL_CREATED:{}:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.authority.key(),
            create_timestamp,
            bump,
            initial_liquidity,
            final_outcome_shares.iter().map(|x| x.to_string()).collect::<Vec<String>>().join(":")
        );
 
        // 发出事件
        emit!(PredictionPoolCreated {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            authority: ctx.accounts.authority.key(),
            timestamp: create_timestamp,
            bump,
            initial_liquidity,
            outcome_shares: final_outcome_shares,
        });

        Ok(())
    }

    pub fn buy_shares(
        ctx: Context<BuyShares>,
        outcome_index: u8,
        amount: u64,
        min_shares_out: u64,
    ) -> Result<()> {
        // 使用局部变量来避免多次借用
        let resolved = ctx.accounts.prediction_pool.resolved;
        let deadline = ctx.accounts.prediction_pool.deadline;
        let fee_percentage = ctx.accounts.global_fee_config.buy_fee_percentage as u64;
        let outcomes_len = ctx.accounts.prediction_pool.outcomes.len();

        // 验证输入
        require!(!resolved, ErrorCode::PoolAlreadyResolved);
        require!(
            Clock::get()?.unix_timestamp < deadline,
            ErrorCode::PoolClosed
        );
        require!(
            ctx.accounts.prediction_pool.status != config::PoolStatus::Paused,
            ErrorCode::PoolSuspended
        );
        require!(
            (outcome_index as usize) < outcomes_len,
            ErrorCode::InvalidOutcomeIndex
        );
        require!(amount > 0, ErrorCode::InvalidAmount);

        // 获取所有结果的份额，用于计算
        let outcome_shares = &ctx.accounts.prediction_pool.outcomes;

        // 先扣除手续费再计算输出shares
        let fee_amount = calculate_fee(amount, fee_percentage);
        let amount_after_fee = amount.checked_sub(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // 基于CFMM公式计算可以购买的shares数量
        // 使用CFMM算法：输入amount的collateral token，计算能买到多少shares
        let shares_to_receive = calculate_cfmm_buy_shares(
            &outcome_shares,
            outcome_index as usize,
            amount_after_fee,
            ctx.accounts.prediction_pool.k,
        )?;
        
        // 检查滑点保护
        require!(shares_to_receive >= min_shares_out, ErrorCode::SlippageExceeded);

        // 从用户账户转账到池子（减去手续费的金额）
        let transfer_to_pool_instruction = Transfer {
            from: ctx.accounts.user_token_account.to_account_info(),
            to: ctx.accounts.pool_token_account.to_account_info(),
            authority: ctx.accounts.user.to_account_info(),
        };

        let cpi_ctx_pool = CpiContext::new(
            ctx.accounts.token_program.to_account_info(),
            transfer_to_pool_instruction,
        );

        // 执行转账到池子
        token::transfer(cpi_ctx_pool, amount_after_fee)?;

        // 从用户账户转账手续费到系统收费地址
        if fee_amount > 0 {
            let transfer_fee_instruction = Transfer {
                from: ctx.accounts.user_token_account.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: ctx.accounts.user.to_account_info(),
            };

            let cpi_ctx_fee = CpiContext::new(
                ctx.accounts.token_program.to_account_info(),
                transfer_fee_instruction,
            );

            // 执行转账手续费
            token::transfer(cpi_ctx_fee, fee_amount)?;
        }

        // 初始化或更新用户头寸
        let user_position = &mut ctx.accounts.user_position;

        // 检查是否需要初始化新头寸
        if user_position.user == Pubkey::default() {
            // 初始化用户头寸
            user_position.user = ctx.accounts.user.key();
            user_position.prediction_pool = ctx.accounts.prediction_pool.key();
            user_position.shares_per_outcome = vec![0; outcomes_len];
            user_position.claimed = false;
            user_position.bump = ctx.bumps.user_position;
        }

        // 第4步：更新用户头寸
        // The user receives 'shares_to_receive' for the specified outcome.
        user_position.shares_per_outcome[outcome_index as usize] = user_position.shares_per_outcome
            [outcome_index as usize]
            .checked_add(shares_to_receive).ok_or(ErrorCode::ArithmeticError)?;
        
        let total_shares_received = shares_to_receive; // For logging and event emission clarity

        // 更新池子状态 - 根据CFMM算法更新所有outcome的shares
        // 目标outcome减少shares_to_receive，其他outcome增加amount
        let amount_after_fee_for_shares = amount_after_fee;

        for (i, outcome_shares_mut) in ctx.accounts.prediction_pool.outcomes.iter_mut().enumerate() {
            if i == outcome_index as usize {
                *outcome_shares_mut = outcome_shares_mut.checked_add(amount_after_fee).and_then(|v| v.checked_sub(shares_to_receive)).ok_or(ErrorCode::ArithmeticError)?;
            } else {
                *outcome_shares_mut = outcome_shares_mut.checked_add(amount_after_fee_for_shares).ok_or(ErrorCode::ArithmeticError)?;
            }
        }
        
        // Update total_shares by adding the shares received by user
        ctx.accounts.prediction_pool.total_shares = ctx.accounts.prediction_pool.total_shares.checked_add(amount).ok_or(ErrorCode::ArithmeticError)?;

        // total_collateral_token_deposited in the pool also increases by the amount_after_fee (collateral token amount paid by user)
        ctx.accounts.prediction_pool.total_collateral_token_deposited = ctx
            .accounts
            .prediction_pool
            .total_collateral_token_deposited
            .checked_add(amount_after_fee).ok_or(ErrorCode::ArithmeticError)?;
            
        ctx.accounts.prediction_pool.total_fees_collected = ctx
            .accounts
            .prediction_pool
            .total_fees_collected
            .checked_add(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:SHARES_BOUGHT:{}:{}:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.user.key(),
            outcome_index,
            amount,
            total_shares_received,
            fee_amount,

            Clock::get()?.unix_timestamp
        );
        // 发出事件
        emit!(SharesBought {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            user: ctx.accounts.user.key(),
            outcome_index,
            amount,
            shares_received: total_shares_received,
            fee_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn sell_shares(
        ctx: Context<SellShares>,
        outcome_index: u8,
        amount: u64,
        min_amount_out: u64,
    ) -> Result<()> {
        // 使用局部变量来避免多次借用
        let resolved = ctx.accounts.prediction_pool.resolved;
        let deadline = ctx.accounts.prediction_pool.deadline;
        let fee_percentage = ctx.accounts.global_fee_config.sell_fee_percentage as u64;
        let outcomes_len = ctx.accounts.prediction_pool.outcomes.len();

        // 验证输入
        require!(!resolved, ErrorCode::PoolAlreadyResolved);
        require!(
            Clock::get()?.unix_timestamp < deadline,
            ErrorCode::PoolClosed
        );
        require!(
            ctx.accounts.prediction_pool.status != config::PoolStatus::Paused,
            ErrorCode::PoolSuspended
        );
        require!(
            (outcome_index as usize) < outcomes_len,
            ErrorCode::InvalidOutcomeIndex
        );
        require!(amount > 0, ErrorCode::InvalidAmount);

        let user_position = &mut ctx.accounts.user_position;

        // 检查用户是否有足够的份额出售
        require!(
            user_position.shares_per_outcome[outcome_index as usize] >= amount,
            ErrorCode::InsufficientShares
        );

        // 获取所有结果的份额，用于计算
        let outcome_shares = &ctx.accounts.prediction_pool.outcomes;

        // 计算δ，使得φ(R + Δ - Λ) = φ(R)
        let token_return = calculate_cfmm_sell_tokens(
            &outcome_shares,
            outcome_index as usize,
            amount,
            ctx.accounts.prediction_pool.k,
        )?;

        // 计算手续费和最终返回金额
        let amount_after_fee = calculate_amount_after_fee(token_return, fee_percentage as u64)?;
        let fee_amount = token_return.checked_sub(amount_after_fee).ok_or(ErrorCode::ArithmeticError)?;

        // 检查滑点保护
        require!(
            amount_after_fee >= min_amount_out,
            ErrorCode::SlippageExceeded
        );

        // 更新用户头寸
        user_position.shares_per_outcome[outcome_index as usize] =
            user_position.shares_per_outcome[outcome_index as usize].checked_sub(amount).ok_or(ErrorCode::ArithmeticError)?;

        // 更新池子状态
        // 这里实际上每个outcome shares都有变化，其中每个outcome的shares都减少了token_return，
        // 然后指定的outcome shares增加了amount
        for (i, shares) in ctx.accounts.prediction_pool.outcomes.iter_mut().enumerate() {
            if i == outcome_index as usize {
                *shares = shares.checked_add(amount).and_then(|v| v.checked_sub(token_return)).ok_or(ErrorCode::ArithmeticError)?;
            } else {
                *shares = shares.checked_sub(token_return).ok_or(ErrorCode::ArithmeticError)?;
            }
        }
        // 更新池子的total shares - 减少用户出售的份额
        ctx.accounts.prediction_pool.total_shares = ctx.accounts.prediction_pool.total_shares.checked_sub(token_return).ok_or(ErrorCode::ArithmeticError)?;

        ctx.accounts.prediction_pool.total_collateral_token_deposited = ctx
          .accounts
          .prediction_pool
          .total_collateral_token_deposited
          .checked_sub(token_return).ok_or(ErrorCode::ArithmeticError)?;
        ctx.accounts.prediction_pool.total_fees_collected = ctx
          .accounts
          .prediction_pool
         .total_fees_collected
         .checked_add(fee_amount).ok_or(ErrorCode::ArithmeticError)?;
        
        // 在 sell_shares 函数中添加以下验证
        let (expected_pda, _) = Pubkey::find_program_address(
            &[
                config::seeds::PREDICTION_POOL_SEED,
                ctx.accounts.prediction_pool.authority.key().as_ref(),
                &ctx.accounts.prediction_pool.create_timestamp.to_le_bytes(),
            ],
            ctx.program_id,
        );
        require!(
            expected_pda == ctx.accounts.prediction_pool.key(),
            ErrorCode::InvalidPda
        );

        // 正确的 PDA 签名方式
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            ctx.accounts.prediction_pool.authority.as_ref(),
            &ctx.accounts.prediction_pool.create_timestamp.to_le_bytes(),
            &[ctx.accounts.prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

        // 将用户应得的金额（扣除手续费后）从池子转账给用户
        let transfer_to_user_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.prediction_pool.to_account_info(),
        };

        let cpi_ctx_user = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_to_user_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx_user, amount_after_fee)?;

        // 如果有手续费且系统收费地址正确，将手续费从池子转账给系统收费地址
        if fee_amount > 0 {
            let transfer_fee_instruction = Transfer {
                from: ctx.accounts.pool_token_account.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: ctx.accounts.prediction_pool.to_account_info(),
            };

            let cpi_ctx_fee = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                transfer_fee_instruction,
                pool_signer,
            );

            token::transfer(cpi_ctx_fee, fee_amount)?;
        }

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:SHARES_SOLD:{}:{}:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.user.key(),
            outcome_index,
            amount,
            amount_after_fee,
            fee_amount,
            Clock::get()?.unix_timestamp
        );

        // 发出事件
        emit!(SharesSold {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            user: ctx.accounts.user.key(),
            outcome_index,
            shares_amount: amount,
            tokens_received: amount_after_fee,
            fee_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    // 新增的 sell_shares_v2 函数
    pub fn sell_shares_v2(
        ctx: Context<SellShares>,
        outcome_index: u8,
        amount: u64,
        min_amount_out: u64,
        resolution_amount: u64, // 仅限于多元选项使用（n>=3时）
    ) -> Result<()> {
        let resolved = ctx.accounts.prediction_pool.resolved;
        let deadline = ctx.accounts.prediction_pool.deadline;
        let fee_percentage = ctx.accounts.global_fee_config.sell_fee_percentage as u64;
        let outcomes_len = ctx.accounts.prediction_pool.outcomes.len();

        // 验证输入
        require!(!resolved, ErrorCode::PoolAlreadyResolved);
        require!(
            Clock::get()?.unix_timestamp < deadline,
            ErrorCode::PoolClosed
        );
        require!(
            ctx.accounts.prediction_pool.status != config::PoolStatus::Paused,
            ErrorCode::PoolSuspended
        );
        require!(
            (outcome_index as usize) < outcomes_len,
            ErrorCode::InvalidOutcomeIndex
        );
        require!(amount > 0, ErrorCode::InvalidAmount);

        if outcomes_len >= 3 {
            require!(resolution_amount > 0, ErrorCode::InvalidResolutionAmount);
        
            // 然后验证解是否在合理范围
            require!(
                resolution_amount <= ctx.accounts.prediction_pool.total_collateral_token_deposited,
                ErrorCode::InvalidResolutionAmount
            );

            // 根据解来计算新的k值，根pool里的k值做比较，如果两者相差绝对值小于1000则认为收敛
            let new_k = calculate_new_k(
                amount,
                resolution_amount,
                outcome_index as usize,
                ctx.accounts.prediction_pool.outcomes.clone(),
            )?;
            // 对于u64类型，需要使用条件判断来计算绝对值差异
            let diff = if new_k > ctx.accounts.prediction_pool.k {
                new_k - ctx.accounts.prediction_pool.k
            } else {
                ctx.accounts.prediction_pool.k - new_k
            };
            // 打印新旧K值
            msg!("Old K: {}, New K: {}", ctx.accounts.prediction_pool.k, new_k);
            // 打印差异值
            msg!("K diff: {}", diff);
            
            require!(
                diff < 500000000,
                ErrorCode::InvalidResolutionAmount
            );
        }

        let user_position = &mut ctx.accounts.user_position;
        // 检查用户是否有足够的份额出售
        require!(
            user_position.shares_per_outcome[outcome_index as usize] >= amount,
            ErrorCode::InsufficientShares
        );

        // 计算δ，使得φ(R + Δ - Λ) = φ(R)
        let token_return;
        if outcomes_len > 2 {
            token_return = amount.checked_sub(resolution_amount).ok_or(ErrorCode::ArithmeticError)? as u64;
        } else {
            let outcome_shares: Vec<u64> = ctx.accounts.prediction_pool.outcomes.clone();

            token_return = calculate_cfmm_sell_tokens(
                &outcome_shares, 
                outcome_index as usize,
                amount,
                ctx.accounts.prediction_pool.k,
            )?;
        }

        // 计算手续费和最终返回金额
        let amount_after_fee = calculate_amount_after_fee(token_return, fee_percentage)?;
        let fee_amount = token_return.checked_sub(amount_after_fee).ok_or(ErrorCode::ArithmeticError)?;

        // 检查滑点保护
        require!(
            amount_after_fee >= min_amount_out,
            ErrorCode::SlippageExceeded
        );

        // 更新用户头寸
        user_position.shares_per_outcome[outcome_index as usize] =
            user_position.shares_per_outcome[outcome_index as usize].checked_sub(amount).ok_or(ErrorCode::ArithmeticError)?;

        // 更新池子状态
        // 这里实际上每个outcome shares都有变化，其中每个outcome的shares都减少了token_return，
        // 然后指定的outcome shares增加了amount
        for (i, outcome) in ctx.accounts.prediction_pool.outcomes.iter_mut().enumerate() {
            if i == outcome_index as usize {
                *outcome = outcome.checked_add(amount).and_then(|v| v.checked_sub(token_return)).ok_or(ErrorCode::ArithmeticError)?;
            } else {
                *outcome = outcome.checked_sub(token_return).ok_or(ErrorCode::ArithmeticError)?;
            }
        }
        // 更新池子的total shares
        ctx.accounts.prediction_pool.total_shares = ctx.accounts.prediction_pool.total_shares.checked_sub(token_return).ok_or(ErrorCode::ArithmeticError)?;

        ctx.accounts.prediction_pool.total_collateral_token_deposited = ctx
          .accounts
          .prediction_pool
          .total_collateral_token_deposited
          .saturating_sub(token_return);
        ctx.accounts.prediction_pool.total_fees_collected = ctx
          .accounts
          .prediction_pool
         .total_fees_collected
         .saturating_add(fee_amount);
        
        // 在 sell_shares 函数中添加以下验证
        let (expected_pda, _) = Pubkey::find_program_address(
            &[
                config::seeds::PREDICTION_POOL_SEED,
                ctx.accounts.prediction_pool.authority.key().as_ref(),
                &ctx.accounts.prediction_pool.create_timestamp.to_le_bytes(),
            ],
            ctx.program_id,
        );
        require!(
            expected_pda == ctx.accounts.prediction_pool.key(),
            ErrorCode::InvalidPda
        );

        // 正确的 PDA 签名方式
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            ctx.accounts.prediction_pool.authority.as_ref(),
            &ctx.accounts.prediction_pool.create_timestamp.to_le_bytes(),
            &[ctx.accounts.prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

        // 将用户应得的金额（扣除手续费后）从池子转账给用户
        let transfer_to_user_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.prediction_pool.to_account_info(),
        };

        let cpi_ctx_user = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_to_user_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx_user, amount_after_fee)?;

        // 如果有手续费且系统收费地址正确，将手续费从池子转账给系统收费地址
        if fee_amount > 0 {
            let transfer_fee_instruction = Transfer {
                from: ctx.accounts.pool_token_account.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: ctx.accounts.prediction_pool.to_account_info(),
            };

            let cpi_ctx_fee = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                transfer_fee_instruction,
                pool_signer,
            );

            token::transfer(cpi_ctx_fee, fee_amount)?;
        }

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:SHARES_SOLD:{}:{}:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.user.key(),
            outcome_index,
            amount,
            amount_after_fee,
            fee_amount,
            Clock::get()?.unix_timestamp
        );

        // 发出事件
        emit!(SharesSold {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            user: ctx.accounts.user.key(),
            outcome_index,
            shares_amount: amount,
            tokens_received: amount_after_fee,
            fee_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn claim_winnings(ctx: Context<ClaimWinnings>) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let user_position = &mut ctx.accounts.user_position;

        // Check that pool is resolved
        require!(prediction_pool.resolved, ErrorCode::PoolNotResolved);
        require!(
            prediction_pool.status != config::PoolStatus::Paused,
            ErrorCode::PoolSuspended
        );
        require!(!user_position.claimed, ErrorCode::AlreadyClaimed);

        // Get the winning outcome
        let winning_outcome = prediction_pool.winning_outcome;
        require!(winning_outcome >= 0, ErrorCode::PoolNotResolved);

        // Calculate user's winnings
        let user_winning_shares = user_position.shares_per_outcome[winning_outcome as usize];

        // If user has no shares in winning outcome, they get nothing
        if user_winning_shares == 0 {
            msg!("User has no shares in winning outcome");
            // 这里应该返回一个ErrorCode::UserHasNoWinningShares错误码
            return Err(ErrorCode::UserHasNoWinningShares.into());
        }

        // Calculate total winning shares in the pool
        let total_winning_shares = prediction_pool.total_shares;
        
        /*
        let pool_balance = prediction_pool.total_collateral_token_deposited;

        // 使用math模块计算用户应得的代币数量
        let mut total_amount = calculate_winnings(user_winning_shares, total_winning_shares, pool_balance);
        // total_amount 应该是取collateral token的balance和total_collateral_token_deposited其中之一的最小值
        total_amount = std::cmp::min(total_amount, ctx.accounts.pool_token_account.amount);
        */

        let pool_balance = ctx.accounts.pool_token_account.amount;
        let total_amount = match prediction_pool.authority == ctx.accounts.user.key() {
            true => {
                // 如果是池子创建者，按照差额计算收益
                let delta = total_winning_shares
                    .checked_sub(user_winning_shares)
                    .ok_or(ErrorCode::ArithmeticError)?;
                if delta <= pool_balance {
                    pool_balance - delta
                } else {
                    0
                }
            }
            false => {
                // 否则按1:1比例计算
                user_winning_shares
            }
        };

        msg!(
            "Calculated winnings: collateral_token total_amount: {}, user_winning_shares: {}, total_winning_shares: {}, pool_balance: {}",
            total_amount,
            user_winning_shares,
            total_winning_shares,
            pool_balance
        );

        // 计算手续费
        let fee_percentage = ctx.accounts.global_fee_config.claim_fee_percentage as u64;
        let fee_amount = calculate_fee(total_amount, fee_percentage);
        let transfer_amount = total_amount.checked_sub(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // 更新总费用统计
        prediction_pool.total_fees_collected = prediction_pool.total_fees_collected.checked_add(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // Mark user position as claimed before transfer
        user_position.claimed = true;
        user_position.shares_per_outcome[winning_outcome as usize] = 0;

        // Prepare signer seeds
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            ctx.accounts.prediction_pool.authority.as_ref(),
            &ctx.accounts.prediction_pool.create_timestamp.to_le_bytes(),
            &[ctx.accounts.prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

        // Transfer tokens from pool to user (扣除手续费后的金额)
        let transfer_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.prediction_pool.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx, transfer_amount)?;
        
        // 如果有手续费且系统收费地址正确，将手续费从池子转账给系统收费地址
        if fee_amount > 0 {
            let transfer_fee_instruction = Transfer {
                from: ctx.accounts.pool_token_account.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: ctx.accounts.prediction_pool.to_account_info(),
            };

            let cpi_ctx_fee = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                transfer_fee_instruction,
                pool_signer,
            );

            token::transfer(cpi_ctx_fee, fee_amount)?;
        }

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:WINNINGS_CLAIMED:{}:{}:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.user.key(),
            winning_outcome,
            user_winning_shares,
            transfer_amount,
            fee_amount,
            Clock::get()?.unix_timestamp
        );

        // 发出事件
        emit!(WinningsClaimed {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            user: ctx.accounts.user.key(),
            winning_outcome,
            shares_amount: user_winning_shares,
            tokens_received: transfer_amount,
            fee_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn claim_unresolved(ctx: Context<ClaimUnresolved>, outcome_index: u8) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let user_position = &mut ctx.accounts.user_position;

        require!(
            prediction_pool.status != config::PoolStatus::Paused,
            ErrorCode::PoolSuspended
        );

        // Calculate user's winnings
        let user_shares = user_position.shares_per_outcome[outcome_index as usize];

        // If user has no shares in winning outcome, they get nothing
        if user_shares == 0 {
            msg!("User has no shares in specific outcome");
            return Err(ErrorCode::UserHasNoWinningShares.into());
        }

        // 获取所有结果的份额
        let outcome_shares: Vec<u64> = prediction_pool.outcomes.clone();
        
        // 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2 + ...)
        let mut sum_of_reciprocals = 0.0;
        for &share in outcome_shares.iter() {
            // 避免除以零
            if share == 0 {
                return err!(ErrorCode::InvalidSolutionRange);
            }
            sum_of_reciprocals += 1.0 / (share as f64);
        }
        
        // 避免除以零
        if sum_of_reciprocals == 0.0 {
            return err!(ErrorCode::InvalidSolutionRange);
        }
        
        let common_factor = 1.0 / sum_of_reciprocals;
        
        // 计算价格向量 [F/R0, F/R1, F/R2, ...]
        let price_vector: Vec<f64> = outcome_shares
            .iter()
            .map(|&share| common_factor / (share as f64))
            .collect();
        
        let outcome_price = price_vector[outcome_index as usize];
        let mut total_amount = ((outcome_price as f64) * (user_shares as f64)) as u64;
        
        total_amount = std::cmp::min(total_amount, ctx.accounts.pool_token_account.amount);

        require!(total_amount > 0, ErrorCode::InsufficientLiquidity);

        total_amount = std::cmp::min(total_amount, ctx.accounts.pool_token_account.amount);

        msg!(
            "Calculated unresolved: output total_amount: {}, user_shares: {}, price: {}",
            total_amount,
            user_shares,
            outcome_price,
        );

        // 计算手续费
        let fee_percentage = ctx.accounts.global_fee_config.claim_unresolved_fee_percentage as u64;
        let fee_amount = calculate_fee(total_amount, fee_percentage);
        let transfer_amount = total_amount.checked_sub(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // 更新总费用统计
        prediction_pool.total_fees_collected = prediction_pool.total_fees_collected.checked_add(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        user_position.claimed = true;
        user_position.shares_per_outcome[outcome_index as usize] = 0;

        // Prepare signer seeds
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            ctx.accounts.prediction_pool.authority.as_ref(),
            &ctx.accounts.prediction_pool.create_timestamp.to_le_bytes(),
            &[ctx.accounts.prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

        // Transfer tokens from pool to user (扣除手续费后的金额)
        let transfer_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: ctx.accounts.prediction_pool.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx, transfer_amount)?;
        
        // 如果有手续费且系统收费地址正确，将手续费从池子转账给系统收费地址
        if fee_amount > 0 {
            let transfer_fee_instruction = Transfer {
                from: ctx.accounts.pool_token_account.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: ctx.accounts.prediction_pool.to_account_info(),
            };

            let cpi_ctx_fee = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                transfer_fee_instruction,
                pool_signer,
            );

            token::transfer(cpi_ctx_fee, fee_amount)?;
        }

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:UNRESOLVED_CLAIMED:{}:{}:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.user.key(),
            outcome_index,
            user_shares,
            transfer_amount,
            fee_amount,
            Clock::get()?.unix_timestamp
        );

        // 发出事件
        emit!(UnresolvedClaimed {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            user: ctx.accounts.user.key(),
            winning_outcome:  outcome_index as i16,
            shares_amount: user_shares,
            tokens_received: transfer_amount,
            fee_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn resolve_pool(ctx: Context<ResolvePool>, winning_outcome: u8) -> Result<()> {
        // 获取账户信息
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let user_position = &mut ctx.accounts.user_position;
        
        // 验证结果索引是否有效
        require!(
            (winning_outcome as usize) < prediction_pool.outcomes.len(),
            ErrorCode::InvalidOutcomeIndex
        );
        
        // 验证是否已经超过deadline 24小时并且status=Active（流盘），如果是则由系统接管
        let current_time = Clock::get()?.unix_timestamp;
        let system_takeover = current_time >= prediction_pool.deadline + TIMELOCK_INTERVAL && prediction_pool.status == config::PoolStatus::Active;
        
        // 系统接管了则无法处理
        require!(!system_takeover, ErrorCode::SystemTakeover);
        
        // 获取winning outcome的shares
        let winning_shares = prediction_pool.outcomes[winning_outcome as usize];
        
        // 设置池子为已解决状态，并记录获胜结果
        prediction_pool.resolved = true;
        prediction_pool.status = config::PoolStatus::Resolved;
        prediction_pool.winning_outcome = winning_outcome as i16;
             
        // 更新用户头寸
        user_position.shares_per_outcome[winning_outcome as usize] = user_position.shares_per_outcome
            [winning_outcome as usize]
            .saturating_add(winning_shares);
        prediction_pool.outcomes[winning_outcome as usize] = 0; // 清空获胜outcome的shares
        
        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:POOL_RESOLVED:{}:{}:{}:{}:{}",
            prediction_pool.key(),
            ctx.accounts.oracle.key(),
            winning_outcome as i16,
            winning_shares,
            Clock::get()?.unix_timestamp
        );
        
        // 发出事件
        emit!(PoolResolved {
            prediction_pool: prediction_pool.key(),
            oracle: ctx.accounts.oracle.key(),
            winning_outcome: winning_outcome as i16,
            winning_shares,
            timestamp: Clock::get()?.unix_timestamp,
        });
        
        Ok(())
    }

    pub fn system_claim_unresolved(ctx: Context<SystemClaimUnresolved>) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let user = &ctx.accounts.authority;
        
        require!(!prediction_pool.admin_claimed, ErrorCode::AdminAlreadyClaimed);

        // 获取所有结果的份额
        let outcome_shares: Vec<u64> = prediction_pool.outcomes.clone();
        
        // 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2 + ...)
        let mut sum_of_reciprocals = 0.0;
        for &share in outcome_shares.iter() {
            // 避免除以零
            if share == 0 {
                return err!(ErrorCode::InvalidSolutionRange);
            }
            sum_of_reciprocals += 1.0 / (share as f64);
        }
        
        // 避免除以零
        if sum_of_reciprocals == 0.0 {
            return err!(ErrorCode::InvalidSolutionRange);
        }
        
        let common_factor = 1.0 / sum_of_reciprocals;
        
        // 计算价格向量 [F/R0, F/R1, F/R2, ...]
        let price_vector: Vec<f64> = outcome_shares
            .iter()
            .map(|&share| common_factor / (share as f64))
            .collect();
        let mut total_amount = 0.0;

        // 按照prediction pool的outcomes计算平台可以获得的collateral token数
        for (i, &share) in outcome_shares.iter().enumerate() {
            total_amount += (share as f64) * price_vector[i];
        }

        let transfer_amount = std::cmp::min(total_amount as u64, ctx.accounts.pool_token_account.amount);
        
        require!(transfer_amount > 0, ErrorCode::InsufficientLiquidity);

        // Prepare signer seeds
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            prediction_pool.authority.as_ref(),
            &prediction_pool.create_timestamp.to_le_bytes(),
            &[prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

        // Transfer tokens from pool to base_pool_receiver account
        let transfer_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.base_pool_receiver_token_account.to_account_info(),
            authority: prediction_pool.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx, transfer_amount)?;

        // 标记admin已领取
        prediction_pool.admin_claimed = true;

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:SYSTEM_UNRESOLVED_CLAIMED:{}:{}:{}:{}",
            prediction_pool.key(),
            user.key(),
            transfer_amount,
            Clock::get()?.unix_timestamp
        );

        // 发出事件
        emit!(SystemUnresolvedClaimed{
            prediction_pool: prediction_pool.key(),
            user: ctx.accounts.authority.key(),
            tokens_received: transfer_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn creator_claim_unresolved(ctx: Context<CreatorClaimUnresolved>) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        
        require!(
            prediction_pool.status != config::PoolStatus::Paused,
            ErrorCode::PoolSuspended
        );
        require!(!prediction_pool.admin_claimed, ErrorCode::AdminAlreadyClaimed);

        require!(prediction_pool.total_fees_collected == 0, ErrorCode::TotalFeesCollectedNotZero);

        let mut total_amount = prediction_pool.total_collateral_token_deposited;

        total_amount = std::cmp::min(total_amount, ctx.accounts.pool_token_account.amount);

        require!(total_amount > 0, ErrorCode::InsufficientLiquidity);

        // creator claim需要扣手续费
        let fee_percentage = ctx.accounts.global_fee_config.claim_unresolved_fee_percentage as u64;
        let fee_amount = calculate_fee(total_amount, fee_percentage);
        let transfer_amount = total_amount.checked_sub(fee_amount).ok_or(ErrorCode::ArithmeticError)?;

        // 更新总费用统计
        prediction_pool.total_fees_collected = prediction_pool.total_fees_collected.checked_add(fee_amount).ok_or(ErrorCode::ArithmeticError)?;
        // 清空总质押量
        prediction_pool.total_collateral_token_deposited = 0; 
        
        // Prepare signer seeds
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            prediction_pool.authority.as_ref(),
            &prediction_pool.create_timestamp.to_le_bytes(),
            &[prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

         // Transfer tokens from pool to user (扣除手续费后的金额)
        let transfer_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.user_token_account.to_account_info(),
            authority: prediction_pool.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx, transfer_amount)?;
        
        // 如果有手续费且系统收费地址正确，将手续费从池子转账给系统收费地址
        if fee_amount > 0 {
            let transfer_fee_instruction = Transfer {
                from: ctx.accounts.pool_token_account.to_account_info(),
                to: ctx.accounts.fee_receiver_token_account.to_account_info(),
                authority: prediction_pool.to_account_info(),
            };

            let cpi_ctx_fee = CpiContext::new_with_signer(
                ctx.accounts.token_program.to_account_info(),
                transfer_fee_instruction,
                pool_signer,
            );

            token::transfer(cpi_ctx_fee, fee_amount)?;
        }

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:CREATOR_UNRESOLVED_CLAIMED:{}:{}:{}:{}:{}",
            ctx.accounts.prediction_pool.key(),
            ctx.accounts.authority.key(),
            transfer_amount,
            fee_amount,
            Clock::get()?.unix_timestamp
        );

        // 发出事件
        emit!(CreatorUnresolvedClaimed {
            prediction_pool: ctx.accounts.prediction_pool.key(),
            user: ctx.accounts.authority.key(),
            tokens_received: transfer_amount,
            fee_amount,
            timestamp: Clock::get()?.unix_timestamp,
        });

        Ok(())
    }

    pub fn set_operator(ctx: Context<SetOperator>, new_operator: Pubkey) -> Result<()> {
        let operator = &mut ctx.accounts.operator;
        let authority = &ctx.accounts.authority;

        if authority.key() != admin::pubkey() && authority.key() != operator.address {
            return err!(ErrorCode::Unauthorized);
        }

        operator.address = new_operator;
        Ok(())
    }

    pub fn set_pool_status(ctx: Context<SetPoolStatus>, status: config::PoolStatus) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let account_info = prediction_pool.to_account_info();
        let expected_space = PredictionPool::calculate_space(prediction_pool.outcomes.len());

        require!(
            account_info.data_len() == expected_space,
            ErrorCode::PoolVersionMismatch
        );

        prediction_pool.status = status;
        Ok(())
    }

    pub fn update_deadline(ctx: Context<UpdateDeadline>, new_deadline: i64) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let account_info = prediction_pool.to_account_info();
        let expected_space = PredictionPool::calculate_space(prediction_pool.outcomes.len());

        require!(
            account_info.data_len() == expected_space,
            ErrorCode::PoolVersionMismatch
        );

        require!(
            new_deadline > prediction_pool.create_timestamp,
            ErrorCode::InvalidDeadline
        );

        prediction_pool.deadline = new_deadline;
        Ok(())
    }

    pub fn emergency_withdraw(ctx: Context<EmergencyWithdraw>) -> Result<()> {
        let prediction_pool = &mut ctx.accounts.prediction_pool;
        let user = &ctx.accounts.authority;
        
        let pool_balance = prediction_pool.total_collateral_token_deposited;
        let total_amount = std::cmp::min(pool_balance, ctx.accounts.pool_token_account.amount);
        // 系统claim不需要扣手续费
        let transfer_amount = total_amount as u64;

        // Prepare signer seeds
        let pool_signer_seeds = &[
            config::seeds::PREDICTION_POOL_SEED,
            prediction_pool.authority.as_ref(),
            &prediction_pool.create_timestamp.to_le_bytes(),
            &[prediction_pool.bump],
        ];
        let pool_signer = &[&pool_signer_seeds[..]];

        // Transfer tokens from pool to operator
        let transfer_instruction = Transfer {
            from: ctx.accounts.pool_token_account.to_account_info(),
            to: ctx.accounts.base_pool_receiver_token_account.to_account_info(),
            authority: prediction_pool.to_account_info(),
        };

        let cpi_ctx = CpiContext::new_with_signer(
            ctx.accounts.token_program.to_account_info(),
            transfer_instruction,
            pool_signer,
        );

        token::transfer(cpi_ctx, transfer_amount)?;

        // 标记admin已领取
        prediction_pool.admin_claimed = true;
        prediction_pool.total_collateral_token_deposited = 0;

        // 添加方便扫链程序识别的日志
        msg!(
            "EVENT:EMERGENCY_WITHDRAW:{}:{}:{}:{}",
            prediction_pool.key(),
            user.key(),
            transfer_amount,
            Clock::get()?.unix_timestamp
        );

        Ok(())
    }

    // 初始化全局费用配置
    pub fn initialize_global_fees(ctx: Context<InitializeGlobalFees>) -> Result<()> {
        let global_fee_config = &mut ctx.accounts.global_fee_config;
        
        global_fee_config.buy_fee_percentage = default_buy_fee_percentage();
        global_fee_config.sell_fee_percentage = default_sell_fee_percentage();
        global_fee_config.claim_fee_percentage = default_claim_fee_percentage();
        global_fee_config.claim_unresolved_fee_percentage = default_claim_unresolved_fee_percentage();
        
        let (_, bump) = Pubkey::find_program_address(
            &[b"global-fee-config"],
            ctx.program_id
        );
        global_fee_config.bump = bump;
        
        msg!("Global fee configuration initialized successfully");
        
        Ok(())
    }

    // 更新全局费用配置
    pub fn update_global_fees(
        ctx: Context<UpdateGlobalFees>,
        buy_fee_percentage: u16,
        sell_fee_percentage: u16,
        claim_fee_percentage: u16,
        claim_unresolved_fee_percentage: u16,
    ) -> Result<()> {
        let global_fee_config = &mut ctx.accounts.global_fee_config;
        
        // 验证费用百分比在合理范围内 (0-10000, 即0-100%)
        require!(buy_fee_percentage <= 10000, ErrorCode::InvalidFeePercentage);
        require!(sell_fee_percentage <= 10000, ErrorCode::InvalidFeePercentage);
        require!(claim_fee_percentage <= 10000, ErrorCode::InvalidFeePercentage);
        require!(claim_unresolved_fee_percentage <= 10000, ErrorCode::InvalidFeePercentage);
        
        global_fee_config.buy_fee_percentage = buy_fee_percentage;
        global_fee_config.sell_fee_percentage = sell_fee_percentage;
        global_fee_config.claim_fee_percentage = claim_fee_percentage;
        global_fee_config.claim_unresolved_fee_percentage = claim_unresolved_fee_percentage;
        
        msg!(
            "Global fee configuration updated: buy={}, sell={}, claim={}, claim_unresolved={}",
            buy_fee_percentage,
            sell_fee_percentage,
            claim_fee_percentage,
            claim_unresolved_fee_percentage
        );
        
        Ok(())
    }

}

#[derive(Accounts)]
pub struct Initialize<'info> {
    #[account(
        init,
        payer = initializer,
        space = 8 + 32,
        seeds = [config::seeds::OPERATOR_SEED],
        bump
    )]
    pub operator: Account<'info, Operator>,
    #[account(mut, constraint = initializer.key() == admin::deployer())]
    pub initializer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
#[instruction(
    outcomes: Vec<u64>,
    deadline: i64,
    create_timestamp: i64,
    initial_liquidity: u64
)]
pub struct CreatePredictionPool<'info> {
    #[account(mut)]
    pub authority: Signer<'info>,

    #[account(
        init,
        payer = authority,
        space = PredictionPool::calculate_space(outcomes.len()),
        seeds = [config::seeds::PREDICTION_POOL_SEED, authority.key().as_ref(), &create_timestamp.to_le_bytes()],
        bump
    )]
    pub prediction_pool: Account<'info, PredictionPool>,

    #[account(
        init,
        payer = authority,
        space = UserPosition::calculate_space(outcomes.len()),
        seeds = [config::seeds::USER_POSITION_SEED, prediction_pool.key().as_ref(), authority.key().as_ref()],
        bump
    )]
    pub user_position: Account<'info, UserPosition>,

    pub collateral_token_mint: Account<'info, Mint>,

    #[account(
        init,
        payer = authority,
        associated_token::mint = collateral_token_mint,
        associated_token::authority = prediction_pool
    )]
    pub pool_token_account: Account<'info, TokenAccount>,

    #[account(
        mut,
        associated_token::mint = collateral_token_mint,
        associated_token::authority = authority
    )]
    pub authority_token_account: Account<'info, TokenAccount>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub associated_token_program: Program<'info, AssociatedToken>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
#[instruction(outcome_index: u8, amount: u64, min_shares_out: u64)]
pub struct BuyShares<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(mut)]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = user_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = user_token_account.owner == user.key()
    )]
    pub user_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key(),
        constraint = pool_token_account.key() == prediction_pool.pool_token_account
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        init_if_needed,
        seeds = [config::seeds::USER_POSITION_SEED, prediction_pool.key().as_ref(), user.key().as_ref()],
        bump,
        payer = user,
        space = 8 + 32 + 32 + 4 + (prediction_pool.outcomes.len() * 8) + 1 + 1
    )]
    pub user_position: Box<Account<'info, UserPosition>>,
    
    /// 全局费用配置
    #[account(
        seeds = [config::global_fees::GlobalFeeConfig::SEED],
        bump = global_fee_config.bump
    )]
    pub global_fee_config: Account<'info, config::global_fees::GlobalFeeConfig>,

    /// 系统费用接收者的代币账户
    #[account(
        mut,
        constraint = fee_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = fee_receiver_token_account.owner == fee::fee_receiver()
    )]
    pub fee_receiver_token_account: Box<Account<'info, TokenAccount>>,

    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
#[instruction(outcome_index: u8, amount: u64, min_amount_out: u64)]
pub struct SellShares<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(mut)]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = user_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = user_token_account.owner == user.key()
    )]
    pub user_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key(),
        constraint = pool_token_account.key() == prediction_pool.pool_token_account
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [config::seeds::USER_POSITION_SEED, prediction_pool.key().as_ref(), user.key().as_ref()],
        bump = user_position.bump,
    )]
    pub user_position: Box<Account<'info, UserPosition>>,

    /// 系统费用接收者的代币账户
    #[account(
        mut,
        constraint = fee_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = fee_receiver_token_account.owner == fee::fee_receiver()
    )]
    pub fee_receiver_token_account: Box<Account<'info, TokenAccount>>,

    /// 全局费用配置
    #[account(
        seeds = [b"global-fee-config"],
        bump = global_fee_config.bump,
    )]
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct ResolvePool<'info> {
    #[account(signer)]
    pub authority: Signer<'info>,

    /// 预测池账户
    #[account(
        mut,
        constraint = !prediction_pool.resolved @ ErrorCode::PoolAlreadyResolved,
        constraint = prediction_pool.status != config::PoolStatus::Paused @ ErrorCode::PoolSuspended,
        constraint = authority.key() == prediction_pool.authority @ ErrorCode::InvalidAuthority,
        constraint = Clock::get().unwrap().unix_timestamp >= prediction_pool.deadline @ ErrorCode::DeadlineNotReached
    )]
    pub prediction_pool: Account<'info, PredictionPool>,

    #[account(
        mut,
        seeds = [config::seeds::USER_POSITION_SEED, prediction_pool.key().as_ref(), authority.key().as_ref()],
        bump,
    )]
    pub user_position: Box<Account<'info, UserPosition>>,
    
    /// 预言机程序账户
    pub oracle: UncheckedAccount<'info>,
}

#[derive(Accounts)]
pub struct ClaimWinnings<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        constraint = prediction_pool.resolved
    )]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = user_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = user_token_account.owner == user.key()
    )]
    pub user_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key(),
        constraint = pool_token_account.key() == prediction_pool.pool_token_account
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [config::seeds::USER_POSITION_SEED, prediction_pool.key().as_ref(), user.key().as_ref()],
        bump = user_position.bump,
    )]
    pub user_position: Box<Account<'info, UserPosition>>,

    /// 全局费用配置
    #[account(
        seeds = [config::global_fees::GlobalFeeConfig::SEED],
        bump = global_fee_config.bump,
    )]
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,

    /// 系统费用接收者的代币账户
    #[account(
        mut,
        constraint = fee_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = fee_receiver_token_account.owner == fee::fee_receiver()
    )]
    pub fee_receiver_token_account: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct ClaimUnresolved<'info> {
    #[account(mut)]
    pub user: Signer<'info>,

    #[account(
        mut,
        constraint = !prediction_pool.resolved,
        constraint = prediction_pool.status == config::PoolStatus::Active,
        constraint = Clock::get()?.unix_timestamp >= prediction_pool.deadline + TIMELOCK_INTERVAL,
    )]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = user_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = user_token_account.owner == user.key()
    )]
    pub user_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key()
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        seeds = [config::seeds::USER_POSITION_SEED, prediction_pool.key().as_ref(), user.key().as_ref()],
        bump = user_position.bump,
    )]
    pub user_position: Box<Account<'info, UserPosition>>,

    /// 全局费用配置
    #[account(
        seeds = [config::global_fees::GlobalFeeConfig::SEED],
        bump = global_fee_config.bump,
    )]
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,

    /// 系统费用接收者的代币账户
    #[account(
        mut,
        constraint = fee_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = fee_receiver_token_account.owner == fee::fee_receiver()
    )]
    pub fee_receiver_token_account: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct SystemClaimUnresolved<'info> {
    #[account(
        signer, 
        constraint = authority.key() == admin::pubkey()
    )]
    pub authority: Signer<'info>,

    #[account(
        mut,
        constraint = Clock::get()?.unix_timestamp >= prediction_pool.deadline + TIMELOCK_INTERVAL,
        constraint = !prediction_pool.resolved,
        constraint = prediction_pool.status == config::PoolStatus::Active,
    )]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key()
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = base_pool_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = base_pool_receiver_token_account.owner == fee::base_pool_receiver()
    )]
    pub base_pool_receiver_token_account: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct CreatorClaimUnresolved<'info> {
    #[account(
        signer, 
        constraint = prediction_pool.authority == authority.key()
    )]
    pub authority: Signer<'info>,

    #[account(
        mut,
        constraint = Clock::get()?.unix_timestamp >= prediction_pool.deadline,
        constraint = !prediction_pool.resolved,
        constraint = prediction_pool.status == config::PoolStatus::Active,
    )]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = user_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = user_token_account.owner == authority.key()
    )]
    pub user_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key()
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = fee_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = fee_receiver_token_account.owner == fee::fee_receiver()
    )]
    pub fee_receiver_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        seeds = [b"global-fee-config"],
        bump,
    )]
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,

    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
#[instruction(status: config::PoolStatus)]
pub struct SetPoolStatus<'info> {
    #[account(mut)]
    pub prediction_pool: Account<'info, PredictionPool>,
    #[account(
        seeds = [config::seeds::OPERATOR_SEED],
        bump,
        has_one = address
    )]
    pub operator: Account<'info, Operator>,
    pub address: Signer<'info>,
}

#[derive(Accounts)]
pub struct UpdateDeadline<'info> {
    #[account(mut)]
    pub prediction_pool: Account<'info, PredictionPool>,
    #[account(
        seeds = [config::seeds::OPERATOR_SEED],
        bump,
        has_one = address
    )]
    pub operator: Account<'info, Operator>,
    pub address: Signer<'info>,
}

#[derive(Accounts)]
pub struct EmergencyWithdraw<'info> {
    #[account(
        seeds = [config::seeds::OPERATOR_SEED],
        bump
    )]
    pub operator: Account<'info, Operator>,

    #[account(
        signer, 
        constraint = authority.key() == operator.address
    )]
    pub authority: Signer<'info>,

    #[account(
        mut,
        constraint = !prediction_pool.admin_claimed,
        constraint = prediction_pool.total_collateral_token_deposited > 0
    )]
    pub prediction_pool: Box<Account<'info, PredictionPool>>,

    #[account(
        mut,
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key()
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,

    #[account(
        mut,
        constraint = base_pool_receiver_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = base_pool_receiver_token_account.owner == fee::base_pool_receiver()
    )]
    pub base_pool_receiver_token_account: Box<Account<'info, TokenAccount>>,

    pub token_program: Program<'info, Token>,
}

#[account]
pub struct PredictionPool {
    pub authority: Pubkey,
    pub collateral_token_mint: Pubkey,
    pub pool_token_account: Pubkey,
    pub version: u8,
    pub total_collateral_token_deposited: u64, // Total collateral token deposited as initial liquidity
    pub k: u64, // k值：outcome_shares各元素取自然对数求和再除以数组长度，存储时乘以1e15取整，使用时除以1e15转回f64
    pub total_fees_collected: u64,
    pub resolved: bool,
    pub winning_outcome: i16, // -1 表示未解决, 
    pub admin_claimed: bool, // 管理员是否已领取未解决的资金
    pub create_timestamp: i64,
    pub deadline: i64,
    pub status: config::PoolStatus, // 使用枚举类型代替原始u8
    pub outcomes: Vec<u64>, // 当前池子内的shares向量
    pub total_shares: u64, // 相当于总发行量
    pub bump: u8,
}


#[account]
pub struct UserPosition {
    pub user: Pubkey,
    pub prediction_pool: Pubkey,
    pub shares_per_outcome: Vec<u64>,
    pub claimed: bool,
    pub bump: u8,
}

impl UserPosition {
    pub fn calculate_space(num_outcomes: usize) -> usize {
        8 + // discriminator
        32 + // user
        32 + // prediction_pool
        4 + // Vec length prefix
        (num_outcomes * 8 ) + // shares_per_outcome
        1 + // claimed
        1 // bump
    }
}

impl PredictionPool {
    pub fn calculate_space(num_outcomes: usize) -> usize {
        8 + // discriminator
        32 + // authority
        32 + // collateral_token_mint
        32 + // pool_token_account
        1 + // version
        8 + // deadline
        4 + // Vec length prefix for outcomes
        (num_outcomes * 8) + // outcomes (Vec<u64>)
        8 + // total_collateral_deposited
        8 + // total_shares (u64)
        8 + // k (u64)
        8 + // total_fees_collected
        1 + // resolved
        2 + // i16 for winning_outcome
        1 + // admin_claimed
        8 + // create_timestamp
        1 + // bump
        1 // status (PoolStatus enum)
    }
}



// 新增view函数的上下文
#[derive(Accounts)]
pub struct Calculate<'info> {
    pub prediction_pool: Box<Account<'info, PredictionPool>>,
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,
}

#[derive(Accounts)]
pub struct CalculateWithPoolToken<'info> {
    pub prediction_pool: Box<Account<'info, PredictionPool>>,
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,

    #[account(
        constraint = pool_token_account.mint == prediction_pool.collateral_token_mint,
        constraint = pool_token_account.owner == prediction_pool.key()
    )]
    pub pool_token_account: Box<Account<'info, TokenAccount>>,
}

#[event]
pub struct PredictionPoolCreated {
    pub prediction_pool: Pubkey,
    pub authority: Pubkey,
    pub timestamp: i64,
    pub bump: u8,
    pub initial_liquidity: u64,
    pub outcome_shares: Vec<u64>,
}

#[event]
pub struct SharesBought {
    pub prediction_pool: Pubkey,
    pub user: Pubkey,
    pub outcome_index: u8,
    pub amount: u64,
    pub shares_received: u64,
    pub fee_amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct SharesSold {
    pub prediction_pool: Pubkey,
    pub user: Pubkey,
    pub outcome_index: u8,
    pub shares_amount: u64,
    pub tokens_received: u64,
    pub fee_amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct PoolResolved {
    pub prediction_pool: Pubkey,
    pub oracle: Pubkey,
    pub winning_outcome: i16,
    pub winning_shares: u64,
    pub timestamp: i64,
}

#[event]
pub struct WinningsClaimed {
    pub prediction_pool: Pubkey,
    pub user: Pubkey,
    pub winning_outcome: i16,
    pub shares_amount: u64,
    pub tokens_received: u64,
    pub fee_amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct UnresolvedClaimed {
    pub prediction_pool: Pubkey,
    pub user: Pubkey,
    pub winning_outcome: i16,
    pub shares_amount: u64,
    pub tokens_received: u64,
    pub fee_amount: u64,
    pub timestamp: i64,
}

#[event]
pub struct SystemUnresolvedClaimed {
    pub prediction_pool: Pubkey,
    pub user: Pubkey,
    pub tokens_received: u64,
    pub timestamp: i64,
}

#[event]
pub struct CreatorUnresolvedClaimed {
    pub prediction_pool: Pubkey,
    pub user: Pubkey,
    pub tokens_received: u64,
    pub fee_amount: u64,
    pub timestamp: i64,
}

// 新增view函数的上下文
#[derive(Accounts)]
pub struct GetPriceVector<'info> {
    pub prediction_pool: Box<Account<'info, PredictionPool>>,
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,
}

// 初始化全局费用配置的上下文
#[derive(Accounts)]
pub struct InitializeGlobalFees<'info> {
    #[account(
        init,
        payer = authority,
        space = 8 + GlobalFeeConfig::calculate_space(),
        seeds = [b"global-fee-config"],
        bump
    )]
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,
    
    #[account(mut)]
    pub authority: Signer<'info>,
    
    pub system_program: Program<'info, System>,
}

// 更新全局费用配置的上下文
#[derive(Accounts)]
pub struct UpdateGlobalFees<'info> {
    #[account(
        mut,
        seeds = [b"global-fee-config"],
        bump = global_fee_config.bump,
    )]
    pub global_fee_config: Box<Account<'info, GlobalFeeConfig>>,
    
    #[account(
        signer, 
        constraint = authority.key() == admin::pubkey()
    )]
    pub authority: Signer<'info>,
}
