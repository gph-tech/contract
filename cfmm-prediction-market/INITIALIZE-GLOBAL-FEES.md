# 初始化全局费用配置

这个脚本用于初始化CFMM预测市场程序的全局费用配置账户。

## 使用方法

### 1. 直接运行
```bash
cd cfmm-prediction-market
npm run initialize-global-fees
```

### 2. 使用yarn
```bash
cd cfmm-prediction-market
yarn initialize-global-fees
```

### 3. 直接运行脚本
```bash
cd cfmm-prediction-market/tests
node initialize-global-fees.js
```

## 前提条件

1. **钱包配置**：确保在 `~/.config/solana/id.json` 路径有有效的Solana钱包
2. **网络连接**：脚本会自动尝试多个devnet RPC端点
3. **SOL余额**：钱包需要至少0.1 SOL用于支付交易费用

## 脚本功能

- 自动连接到可用的devnet RPC端点
- 计算并显示Global Fee Config PDA地址
- 发送初始化交易
- 保存交易历史到 `transaction_history.json`
- 包含重试机制和错误处理

## 输出示例

```
==================================
CFMM预测市场 - 初始化全局费用配置
计算单位价格: 1000000 micro-lamports
==================================

准备初始化全局费用配置...
钱包地址: <你的钱包地址>
程序ID: <程序ID>
尝试连接到RPC端点: https://api.devnet.solana.com
成功连接到RPC端点: https://api.devnet.solana.com
使用RPC端点: https://api.devnet.solana.com
钱包SOL余额: 2.5 SOL

Global Fee Config PDA: <PDA地址>

创建初始化全局费用配置指令...

发送交易...
初始化全局费用配置交易ID: <交易ID>
交易信息已保存到 transaction_history.json

全局费用配置初始化成功!
交易ID: <交易ID>
Global Fee Config PDA: <PDA地址>
```

## 故障排除

### 常见问题

1. **连接失败**
   - 检查网络连接
   - 尝试更换RPC端点
   - 确认devnet网络状态

2. **余额不足**
   - 从水龙头获取devnet SOL: `solana airdrop 2`

3. **PDA已存在**
   - 全局费用配置PDA只能初始化一次
   - 检查 `transaction_history.json` 查看之前的交易

### 查看交易历史

```bash
cat transaction_history.json
```

## 技术细节

- **PDA种子**: `['global_fee_config']`
- **指令标识符**: `initialize_global_fees` (8字节)
- **默认费用配置**:
  - 买入费率: 25基点 (0.25%)
  - 卖出费率: 25基点 (0.25%)
  - 领取奖励费率: 25基点 (0.25%)
  - 未解决池子领取费率: 25基点 (0.25%)

## 相关文件

- `tests/initialize-global-fees.js` - 主要脚本
- `package.json` - 包含npm脚本配置
- `config.js` - 程序ID配置
- `transaction_history.json` - 交易历史记录