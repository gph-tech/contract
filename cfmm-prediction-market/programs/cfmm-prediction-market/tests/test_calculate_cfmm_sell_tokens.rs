// 导入实际的CFMM数学函数
use cfmm_prediction_market::math::calculate_cfmm_sell_tokens;

fn main() {
    println!("测试 calculate_cfmm_sell_tokens 函数");
    println!("----------------------------------------");
    
    // 测试用例1：基本测试
    test_basic_case();
    
    // 测试用例2：不同的份额分布
    test_different_shares_distribution();
    
    // 测试用例3：边界情况
    test_edge_cases();
    
    println!("\n所有测试完成！");
}

fn test_basic_case() {
    println!("\n测试用例1：基本测试");
    
    // 设置测试参数
    let outcome_shares = vec![100, 100, 100]; // 三个结果，每个都有100份额
    let outcome_index = 1; // 卖出第二个结果的份额
    let shares_to_sell = 10; // 卖出10份额
    
    // 计算k值 - 几何平均数的对数，转换为u64格式（乘以1e15）
    let k_value = ((100.0_f64.ln() + 100.0_f64.ln() + 100.0_f64.ln()) / 3.0 * 1_000_000_000_000_000.0).round() as u64;
    
    // 调用实际的CFMM函数
    match calculate_cfmm_sell_tokens(&outcome_shares, outcome_index, shares_to_sell, k_value) {
        Ok(usdc_amount) => {
            println!("成功：卖出 {} 份额可获得 {} USDC", shares_to_sell, usdc_amount);
            println!("卖出价格：{:.6} USDC/份额", usdc_amount as f64 / shares_to_sell as f64);
        },
        Err(err) => {
            println!("错误：{:?}", err);
        }
    }
}

fn test_different_shares_distribution() {
    println!("\n测试用例2：不同的份额分布");
    
    // 设置测试参数 - 不均匀的份额分布
    let outcome_shares = vec![200, 100, 150]; // 三个结果，份额不同
    let k_value = ((200.0_f64.ln() + 100.0_f64.ln() + 150.0_f64.ln()) / 3.0 * 1_000_000_000_000_000.0).round() as u64;
    
    // 测试卖出每个结果的份额
    for (i, &share) in outcome_shares.iter().enumerate() {
        let shares_to_sell = share / 10; // 卖出每个结果10%的份额
        
        println!("\n卖出结果 {} 的 {} 份额:", i, shares_to_sell);
        match calculate_cfmm_sell_tokens(&outcome_shares, i, shares_to_sell, k_value) {
            Ok(usdc_amount) => {
                println!("成功：卖出 {} 份额可获得 {} USDC", shares_to_sell, usdc_amount);
                println!("卖出价格：{:.6} USDC/份额", usdc_amount as f64 / shares_to_sell as f64);
            },
            Err(err) => {
                println!("错误：{:?}", err);
            }
        }
    }
}

fn test_edge_cases() {
    println!("\n测试用例3：边界情况");
    
    // 测试用例3.1：卖出0份额
    println!("\n测试卖出0份额:");
    let outcome_shares = vec![100, 100, 100];
    let k_value = ((100.0_f64.ln() + 100.0_f64.ln() + 100.0_f64.ln()) / 3.0 * 1_000_000_000_000_000.0).round() as u64;
    
    match calculate_cfmm_sell_tokens(&outcome_shares, 0, 0, k_value) {
        Ok(usdc_amount) => {
            println!("成功：卖出 0 份额可获得 {} USDC", usdc_amount);
        },
        Err(err) => {
            println!("错误：{:?}", err);
        }
    }
    
    // 测试用例3.2：卖出超过现有份额
    println!("\n测试卖出超过现有份额:");
    match calculate_cfmm_sell_tokens(&outcome_shares, 0, 101, k_value) {
        Ok(usdc_amount) => {
            println!("成功：卖出 101 份额可获得 {} USDC", usdc_amount);
        },
        Err(err) => {
            println!("错误：{:?}", err);
        }
    }
    
    // 测试用例3.3：无效的结果索引
    println!("\n测试无效的结果索引:");
    match calculate_cfmm_sell_tokens(&outcome_shares, 3, 10, k_value) {
        Ok(usdc_amount) => {
            println!("成功：卖出 10 份额可获得 {} USDC", usdc_amount);
        },
        Err(err) => {
            println!("错误：{:?}", err);
        }
    }
}