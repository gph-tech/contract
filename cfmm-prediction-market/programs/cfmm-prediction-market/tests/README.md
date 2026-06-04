# calculate_cfmm_sell_tokens 函数测试

这个目录包含了用于测试 `calculate_cfmm_sell_tokens` 函数的独立测试程序。

## 编译和运行

在此目录下执行以下命令来编译和运行测试：

```bash
# 进入测试目录
cd /Users/alex/projects/foregate-cfmm-anchor/cfmm-prediction-market/programs/cfmm-prediction-market/tests

# 编译测试程序
cargo build

# 运行测试程序
cargo run --bin test_calculate_cfmm_sell_tokens
```

## 测试用例说明

测试程序包含以下测试用例：

1. **基本测试**：测试在均匀份额分布情况下卖出份额的基本功能。
2. **不同的份额分布**：测试在不均匀份额分布情况下卖出不同结果的份额。
3. **边界情况**：测试各种边界情况，包括：
   - 卖出0份额
   - 卖出超过现有份额
   - 使用无效的结果索引

## 预期结果

- 基本测试和不同份额分布测试应该成功，并显示卖出份额可获得的USDC数量和单价。
- 边界情况测试应该返回适当的错误。