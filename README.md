# CFMM 预测市场

基于 CFMM (Constant Function Market Maker) 机制的预测市场智能合约，使用 Anchor 框架开发并部署在 Solana 区块链上。

## 特性

- 创建不同主题的预测市场
- 使用 CFMM 机制确保市场流动性
- 用户可以购买和出售份额
- 基于预测结果自动结算奖励
- 支持手续费收取，并自动转入指定收费地址

## 部署步骤

以下是从零开始部署 CFMM 预测市场合约的详细步骤。

### 前置条件

1. 确保已安装 Rust 和 Cargo：

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source $HOME/.cargo/env
rustup component add rustfmt
rustup component add clippy
```

2. 安装 Solana 工具链：

```bash
sh -c "$(curl -sSfL https://release.solana.com/v1.17.0/install)"
```

3. 安装 Anchor 框架：

```bash
npm install -g @coral-xyz/anchor-cli
```

4. 确保已设置 Solana 配置：

```bash
solana config set --url https://api.devnet.solana.com
```

### 构建项目

1. 克隆仓库（如果是从头开始）：

```bash
git clone git@github.com:gph-tech/foregate-cfmm-anchor.git
cd foregate-cfmm-anchor
```

2. 进入 cfmm-prediction-market 目录：

```bash
cd cfmm-prediction-market
```

3. 清理项目并更新依赖项：

```bash
cargo clean
cargo update
```

4. 获取程序 ID 并更新：

```bash
# 生成新的密钥对
solana-keygen new -o target/deploy/cfmm_prediction_market-keypair.json

# 获取program id 
solana address -k target/deploy/cfmm_prediction_market-keypair.json
```

5. 使用上一步得到的程序 ID 更新 `programs/cfmm-prediction-market/src/lib.rs` 中的 `declare_id!` 宏和 `Anchor.toml` 中的程序 ID 配置。

6. 构建项目：

```bash
anchor build
```


### 部署合约

1. 确保有足够的 SOL 用于部署：

```bash
solana balance
```

如果余额不足，可以获取测试网 SOL：
```bash
solana airdrop 2
```

2. 部署到 Solana Devnet：

```bash
solana program deploy ./target/deploy/cfmm_prediction_market.so --use-rpc --with-compute-unit-price 1000000 --use-quic
```

3. 更新 IDL：

```bash
anchor idl init --filepath target/idl/cfmm_prediction_market.json <PROGRAM_ID> --provider.cluster mainnet

# 检查idl
anchor idl fetch <PROGRAM_ID> --provider.cluster mainnet
```

4. 验证部署是否成功：

```bash
solana program show <PROGRAM_ID>
```
5. 升级合约：
```bash
# 构建 (以mainnet为例)
anchor build -- --features mainnet

# 或者设置环境变量
export RUSTFLAGS="--cfg mainnet"
anchor build

# 升级合约
anchor upgrade target/deploy/cfmm_prediction_market.so --program-id <PROGRAM_ID> -- --use-rpc --with-compute-unit-price 1000000 --use-quic

# 升级idl
anchor idl upgrade --filepath target/idl/cfmm_prediction_market.json <PROGRAM_ID> --provider.cluster mainnet
```

### 配置系统收费地址

合约已配置为将手续费转入指定的系统收费地址。目前，该地址设置为：

```
G2oyoaRBD8taMHpVePd3SSQVm1Df655rqfCQmRxmDHos
```

如需更改收费地址，请更新 `programs/cfmm-prediction-market/src/lib.rs` 文件中的 `FEE_RECEIVER_ADDRESS` 常量，然后重新构建和部署程序。

#### 收费地址账户设置

使用系统收费地址功能需要确保:

1. 收费地址有一个与预测市场相同代币的关联代币账户
2. 如果收费地址代币账户不存在，可以通过以下脚本创建：

```javascript
// 创建收费地址代币账户
const feeReceiverTokenAccount = await getAssociatedTokenAddress(
  tokenMint,        // 预测市场使用的代币铸造地址
  FEE_RECEIVER_ADDRESS,  // 系统收费地址
  true              // 允许PDA拥有的ATA
);

// 如果账户不存在，创建它
await getOrCreateAssociatedTokenAccount(
  connection,
  payerWallet,      // 支付SOL的钱包
  tokenMint,
  FEE_RECEIVER_ADDRESS,
  true
);
```

#### 客户端代码更新


1. 在 `buy_shares` 和 `sell_shares` 函数调用中添加收费地址代币账户参数:

```javascript
// buy_shares 指令账户列表示例
const accounts = [
  { pubkey: wallet.publicKey, isSigner: true, isWritable: true },
  { pubkey: predictionPool, isSigner: false, isWritable: true },
  { pubkey: userTokenAccount, isSigner: false, isWritable: true },
  { pubkey: poolTokenAccount, isSigner: false, isWritable: true },
  { pubkey: userPosition, isSigner: false, isWritable: true },
  { pubkey: feeReceiverTokenAccount, isSigner: false, isWritable: true }, // 新增
  { pubkey: SystemProgram.programId, isSigner: false, isWritable: false },
  { pubkey: TOKEN_PROGRAM_ID, isSigner: false, isWritable: false },
  { pubkey: SYSVAR_RENT_PUBKEY, isSigner: false, isWritable: false }
];
```

2. 确保在调用交易前，已经创建了收费地址的代币账户

### 测试合约

1. 运行单元测试：

```bash
anchor test
```

2. 使用 Typescript 客户端进行集成测试：

```bash
cd tests
npm install
npm test
```

## 使用指南

### 创建预测市场

要创建一个新的预测市场，您需要调用 `create_prediction_pool` 函数并指定：
- 可能的结果名称列表
- 手续费百分比
- 截止日期
- 初始流动性金额

### 购买份额

用户可以通过调用 `buy_shares` 函数购买特定结果的份额，需要指定：
- 选择的结果索引
- 投入的 USDC 金额
- 最小接受的份额数量（滑点保护）

### 出售份额

用户可以通过调用 `sell_shares` 函数出售已持有的份额，需要指定：
- 要出售的结果索引
- 出售的份额数量
- 最小接受的 USDC 返还金额（滑点保护）

### 解决预测市场

当预测结果确定后，预言机通过调用 `resolve_pool` 函数设置获胜结果。

### 领取奖励

持有获胜结果份额的用户可以通过调用 `claim_winnings` 函数领取奖励。

## 项目结构

```
cfmm-prediction-market/
├── Anchor.toml            # Anchor 配置文件
├── Cargo.toml             # Rust 依赖配置
├── programs/              # 合约源代码
│   └── cfmm-prediction-market/
│       ├── Cargo.toml    
│       └── src/
│           ├── errors.rs  # 错误码
│           ├── lib.rs     # 主合约逻辑
│           └── math.rs    # CFMM 计算函数
├── tests/                 # 测试脚本
└── app/                   # 前端应用（如有）
```

