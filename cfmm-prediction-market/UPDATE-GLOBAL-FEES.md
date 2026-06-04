# 更新全局费用配置脚本使用指南

## 概述

`update-global-fees.js` 是一个用于更新 CFMM 预测市场全局费用配置的脚本。该脚本调用 `update_global_fees` 指令来修改全局费用设置。

## 使用方法

### 基本用法

```bash
npm run update-global-fees
```

### 自定义费用参数

```bash
# 设置所有费用
npm run update-global-fees -- --buyFee 50 --sellFee 50 --claimFee 50 --claimUnresolvedFee 50

# 设置部分费用
npm run update-global-fees -- --buyFee 10 --sellFee 15

# 使用默认值（所有费用为25基点）
npm run update-global-fees
```

## 参数说明

| 参数 | 类型 | 默认值 | 范围 | 说明 |
|---|---|---|---|---|
| --buyFee | 整数 | 25 | 0-10000 | 买入手续费（基点，1基点=0.001%） |
| --sellFee | 整数 | 25 | 0-10000 | 卖出手续费（基点，1基点=0.001%） |
| --claimFee | 整数 | 25 | 0-10000 | 领取奖励手续费（基点，1基点=0.001%） |
| --claimUnresolvedFee | 整数 | 25 | 0-10000 | 未解决池子领取手续费（基点，1基点=0.001%） |

## 费用计算示例

- 25基点 = 0.25%
- 50基点 = 0.5%
- 100基点 = 1%
- 10000基点 = 10%（最大允许值）

## 前提条件

1. **钱包配置**: 确保 `~/.config/solana/id.json` 存在且包含有效的私钥
2. **SOL余额**: 钱包需要足够的SOL余额用于支付交易费用（建议至少0.1 SOL）
3. **权限要求**: 只有operator账户才能执行此操作
4. **网络**: 默认使用devnet，确保钱包已充值devnet SOL

## 脚本功能

1. **自动连接**: 尝试多个RPC端点，自动选择可用的连接
2. **余额检查**: 验证钱包余额是否充足
3. **PDA计算**: 自动计算global_fee_config和operator PDA地址
4. **权限验证**: 确保调用者有权限更新费用配置
5. **交易记录**: 自动保存交易信息到`transaction_history.json`
6. **错误重试**: 网络错误时自动重试，最多5次

## 输出示例

```
==================================
CFMM预测市场 - 更新全局费用配置
计算单位价格: 1000000 micro-lamports
==================================

钱包地址: 7xKXtg2CW87d97TXJSDpbD5jBkheTqA83TZRuJosgAsU
程序ID: 3qrW5DhhuVXjRoh1XRZxLxYpcCQveezYMVdPbYa8CmbA

费用配置:
买入费率: 50 基点 ( 0.50 %)
卖出费率: 50 基点 ( 0.50 %)
领取奖励费率: 50 基点 ( 0.50 %)
未解决池子领取费率: 50 基点 ( 0.50 %)

使用RPC端点: https://api.devnet.solana.com
钱包SOL余额: 2.5 SOL
Global Fee Config PDA: 8zXJ9L8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v
Operator PDA: 9mXJ9L8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v

创建更新全局费用配置指令...

发送交易...
更新全局费用配置交易ID: 5JqX4Qq8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v

全局费用配置更新成功!
交易ID: 5JqX4Qq8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v
Global Fee Config PDA: 8zXJ9L8vWz3YV8X9qYkZ3v8mX9L8vWz3YV8X9qYkZ3v
交易信息已保存到 transaction_history.json
```

## 故障排除

### 常见问题

1. **权限错误**: 确保钱包地址是operator账户
2. **余额不足**: 获取devnet SOL从 https://faucet.solana.com
3. **RPC连接失败**: 检查网络连接或更换RPC端点
4. **交易超时**: 增加计算单位价格或等待网络拥堵缓解

### 调试步骤

1. **检查钱包**:
   ```bash
   solana address
   solana balance --url devnet
   ```

2. **验证PDA**:
   ```bash
   solana address -k ~/.config/solana/id.json
   ```

3. **查看交易历史**:
   ```bash
   cat transaction_history.json
   ```

## 技术细节

### 指令数据格式

更新全局费用配置的指令数据包含:
- 8字节指令标识符
- 4个u16类型的费用参数（小端序）

### 账户结构

- **global_fee_config**: 存储全局费用配置的PDA账户
- **operator**: 验证权限的PDA账户
- **authority**: 执行交易的钱包账户

### 计算单位优化

- 计算单位价格: 1,000,000 micro-lamports
- 确保交易在网络拥堵时也能快速确认

## 相关文件

- `tests/update-global-fees.js`: 主要脚本文件
- `tests/config.js`: 程序ID配置
- `transaction_history.json`: 交易历史记录
- `~/.config/solana/id.json`: 钱包密钥文件

## 安全注意事项

1. **私钥保护**: 不要分享钱包私钥文件
2. **费用限制**: 确保费用设置在合理范围内
3. **测试环境**: 先在devnet测试，再考虑mainnet
4. **权限控制**: 只有授权账户才能执行费用更新

## 版本信息

- 脚本版本: 1.0.0
- 兼容Anchor版本: 0.29.0+
- 网络支持: devnet (可修改配置支持mainnet)

## 支持

如有问题，请检查:
1. 钱包配置是否正确
2. SOL余额是否充足
3. 网络连接是否稳定
4. 查看`transaction_history.json`获取详细错误信息