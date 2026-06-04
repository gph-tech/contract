use anchor_lang::prelude::*;
use crate::errors::ErrorCode;

/// 权重基数，用于减轻精度损失
const WEIGHT_BASE: u64 = 100000;

/// 计算手续费
pub fn calculate_fee(amount: u64, fee_percentage: u64) -> u64 {
    ((amount as u128 * fee_percentage as u128) / WEIGHT_BASE as u128) as u64
}

/// 计算扣除手续费后的金额
pub fn calculate_amount_after_fee(amount: u64, fee_percentage: u64) -> Result<u64> {
    amount.checked_sub(calculate_fee(amount, fee_percentage))
        .ok_or_else(|| ErrorCode::ArithmeticError.into())
}

/// 基于CFMM算法计算购买shares数量
/// 算法：输入collateral token数量x，组成(x,x,x)，买第i个outcome时变为(s_i-y, s_1+x, s_2+x, ..., s_i+x, ..., s_n+x)
/// 其中y是要输出的第i个outcome的shares数量，通过几何平均数等于k值直接求解, 最后返回的是x+y, 具体参考文档。
pub fn calculate_cfmm_buy_shares(
    current_shares: &[u64],
    outcome_index: usize,
    token_amount: u64,
    k_value: u64,
) -> Result<u64> {
    // 将u64类型的k值除以1e15转回f64
    let k_float = k_value as f64 / 1_000_000_000_000_000.0;
    if outcome_index >= current_shares.len() {
        return err!(ErrorCode::InvalidOutcomeIndex);
    }

    if token_amount == 0 {
        return err!(ErrorCode::InvalidAmount);
    }

    let n = current_shares.len();
    let x = token_amount as f64;
    let s_i = current_shares[outcome_index] as f64;
    
    // 计算除了outcome_index对应的outcome以外的对数值之和
    let mut other_log_sum = 0.0;
    for (i, &share) in current_shares.iter().enumerate() {
        if i != outcome_index {
            let new_share = share as f64 + x;
            if new_share <= 0.0 {
                return err!(ErrorCode::InvalidSolutionRange);
            }
            other_log_sum += new_share.ln();
        }
    }
    
    // 根据公式求解：ln(s_i - y) = k_float * n - other_log_sum
    let target_ln = k_float * n as f64 - other_log_sum;
    
    // 计算 s_i - y = exp(target_ln)
    let target_value = target_ln.exp();
    
    // 求解 y = s_i - target_value
    let y = s_i - target_value;
    
    // 确保y是正数且不超过当前shares
    if y <= 0.0 || y > s_i {
        msg!("y: {}, s_i: {}", y, s_i);
        return err!(ErrorCode::InvalidSolutionRange);
    }

    msg!("Calculated cfmm buy shares: out shares {:?}, outcome_index: {}, token_amount: {}, k: {}", x + y, outcome_index, token_amount, k_float);
    
    Ok((x + y) as u64)
}

/// 使用割线法求解方程的根
/// 
/// 参数:
///   f: 闭包，代表要求解的一元多次方程
///   x0: 初始猜测值1
///   x1: 初始猜测值2
///   tol: 容差（当连续两次迭代结果之差小于此值时停止）
///   max_iter: 最大迭代次数
/// 
/// 返回:
///   Ok(根) 或 Err(错误信息)
fn secant_method<F>(
    f: F,
    mut x0: f64,
    mut x1: f64,
    tol: f64,
    max_iter: usize,
) -> Result<f64>
where
    F: Fn(f64) -> f64,
{
    // 检查初始值是否会导致除零错误
    if (f(x1) - f(x0)).abs() < f64::EPSILON {
        return err!(ErrorCode::InvalidSolutionRange);
    }

    let mut iter = 0;
    let mut x2;

    while iter < max_iter {
        // 计算新的近似值
        let fx1 = f(x1);
        let fx0 = f(x0);
        let denominator = fx1 - fx0;

        // 防止分母为零
        if denominator.abs() < f64::EPSILON {
            return err!(ErrorCode::InvalidSolutionRange);
        }

        x2 = x1 - fx1 * (x1 - x0) / denominator;

        msg!("Iteration {}: x0 = {}, x1 = {}, x2 = {}", iter, x0, x1, x2);

        // 检查收敛
        if (x2 - x1).abs() < tol {
            // 收敛，留下合约的msg
            msg!("Converged after {} iterations", iter);
            return Ok(x2);
        }

        // 更新点
        x0 = x1;
        x1 = x2;
        iter += 1;
    }

    err!(ErrorCode::CalculationConvergenceFailed)
}

/// 计算卖出份额时可以获得的collateral token数量
/// 当current_shares长度等于2时，使用一元二次方程求根公式
/// 当current_shares长度大于2时，使用CFMM算法和割线法求解
/// 
/// 参数:
///   current_shares: 当前各outcome的份额数组
///   outcome_index: 要卖出的outcome索引
///   shares_to_sell: 要卖出的份额数量
///   k_value: 池子的k值
/// 
/// 返回:
///   可以获得的collateral token数量
pub fn calculate_cfmm_sell_tokens(
    current_shares: &[u64],
    outcome_index: usize,
    shares_to_sell: u64,
    k_value: u64,
) -> Result<u64> {
    // 将u64类型的k值除以1e15转回f64
    let k_float = k_value as f64 / 1_000_000_000_000_000.0;
    if outcome_index >= current_shares.len() {
        return err!(ErrorCode::InvalidOutcomeIndex);
    }

    if shares_to_sell == 0 {
        return err!(ErrorCode::InvalidAmount);
    }

    let n = current_shares.len();
    let x = shares_to_sell as f64;
    let s_i = current_shares[outcome_index] as f64;
    
    // 当current_shares长度等于2时，使用一元二次方程求根公式
    if n == 2 {
        // 假设两个outcome分别为s_i和s_j
        // 方程为：ln(s_i + y) + ln(s_j - (x - y)) = k_value * 2
        // 可以转化为：(s_i + y) * (s_j - (x - y)) = exp(k_value * 2)
        // 展开得：s_i*s_j - s_i*(x-y) + y*s_j - y*(x-y) = exp(k_value * 2)
        // 即：s_i*s_j - s_i*x + s_i*y + y*s_j - y*x + y*y = exp(k_value * 2)
        // 整理得：y^2 + (s_i + s_j - x)*y + (s_i*s_j - s_i*x - exp(k_value * 2)) = 0
        
        let j = if outcome_index == 0 { 1 } else { 0 }; // 另一个outcome的索引
        let s_j = current_shares[j] as f64;
        let target_product = (k_float * 2.0).exp(); // exp(k_float * 2)
        
        // 一元二次方程系数
        let a = 1.0; // y^2的系数
        let b = s_i + s_j - x; // y的系数
        let c = s_i * s_j - s_i * x - target_product; // 常数项
        
        // 计算判别式
        let discriminant = b * b - 4.0 * a * c;
        
        if discriminant < 0.0 {
            return err!(ErrorCode::InvalidSolutionRange);
        }
        
        // 计算两个根
        let y1 = (-b + discriminant.sqrt()) / (2.0 * a);
        // let y2 = (-b - discriminant.sqrt()) / (2.0 * a); // y2必然小于0，舍弃掉
        
        msg!("Quadratic equation roots: y1 = {}", y1);
        
        // 选择大于0且小于等于x的解
        let y = if y1 > 0.0 && y1 <= x {
            y1
        } else {
            return err!(ErrorCode::InvalidSolutionRange);
        };
        
        // 验证解是否满足约束条件
        let new_s_i = s_i + y;
        let new_s_j = s_j - (x - y);
        
        if new_s_i <= 0.0 || new_s_j <= 0.0 {
            return err!(ErrorCode::InvalidSolutionRange);
        }
        
        msg!("Calculated cfmm sell shares using quadratic formula: out collateral token {:?}, outcome_index: {}, shares_to_sell: {}, k: {}", y, outcome_index, shares_to_sell, k_float);
        return Ok(shares_to_sell - y as u64);
    }
    
    // 当current_shares长度大于2时，使用割线法求解
    // 定义要求解的方程 f(y) = 0
    // 其中 y 是要获得的collateral token数量
    // 方程为：ln(s_i + y) + Σ(ln(s_j - (x - y))) = k_value * n
    let equation = |y: f64| -> f64 {
        let mut sum = 0.0;
        
        // 第i个outcome的新份额：s_i + y
        let new_s_i = s_i + y;
        if new_s_i <= 0.0 {
            return f64::INFINITY; // 无效状态
        }
        sum += new_s_i.ln();
        
        // 其他outcome的新份额：s_j - (x - y)
        for (j, &share) in current_shares.iter().enumerate() {
            if j != outcome_index {
                let new_s_j = share as f64 - (x - y);
                if new_s_j <= 0.0 {
                    return f64::INFINITY; // 无效状态
                }
                sum += new_s_j.ln();
            }
        }
        msg!("s_i: {}, x: {}, y: {}, sum: {:?}, k_float: {:?}", s_i, x, y, sum, k_float);

        // 返回方程左边减去右边的值
        sum - k_float * n as f64
    };
    
    // 设置初始猜测值
    // y的范围应该在 [0, x] 之间，因为获得的collateral token不能超过卖出的份额价值
    let x0 = 0.0001; // 接近0但不为0
    let x1 = x * 0.9999; // 接近x但小于x
    
    // 使用割线法求解
    let tolerance = 0.0001;
    let max_iterations = 200;
    
    match secant_method(equation, x0, x1, tolerance, max_iterations) {
        Ok(y) => {
            // 确保结果在合理范围内
            if y >= 0.0 && y <= x {
                msg!("Calculated cfmm sell shares: out collateral token {:?}, outcome_index: {}, shares_to_sell: {}, k: {}", y, outcome_index, shares_to_sell, k_float);
                Ok(shares_to_sell - y as u64)
            } else {
                err!(ErrorCode::InvalidSolutionRange)
            }
        }
        Err(_) => err!(ErrorCode::CalculationConvergenceFailed),
    }
}

/// 计算用户应得的奖励代币数量
pub fn calculate_winnings(
    user_winning_shares: u64,
    total_winning_shares: u64,
    pool_balance: u64,
) -> u64 {
    if total_winning_shares == 0 {
        return 0;
    }
    ((user_winning_shares as u128 * pool_balance as u128) / total_winning_shares as u128) as u64
}

// 这里实现计算K值的函数
pub fn calculate_new_k(x: u64, y: u64, index: usize, mut pool_shares: Vec<u64>) -> Result<u64> {
    // 打印一下输入参数
    msg!("calculate_new_k: x = {}, y = {}, index = {}, pool_shares = {:?}", x, y, index, pool_shares);

    for (i, share) in pool_shares.iter_mut().enumerate() {
        if i == index as usize {
            *share = share.checked_add(y).ok_or(ErrorCode::ArithmeticError)?;
        } else {
            *share = share.checked_add(y).and_then(|s| s.checked_sub(x)).ok_or(ErrorCode::ArithmeticError)?;
        }
    }
    let ln_sum: f64 = pool_shares.iter()
        .map(|&share| (share as f64).ln())
        .sum();
    let k_float = ln_sum / pool_shares.len() as f64;
    // 将f64类型的k_value乘以1e15并取整后存储为u64
    Ok((k_float * 1_000_000_000_000_000.0).round() as u64)
}