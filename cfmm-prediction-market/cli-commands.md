# Solana CLI 测试命令集

本文档提供了一系列可以直接复制粘贴执行的Solana CLI命令，用于测试CFMM预测市场程序的各个功能。

## 基础环境配置

检查当前配置和连接状态：
```sh
# 查看当前配置
solana config get

# 确保使用devnet
solana config set --url https://api.devnet.solana.com

# 检查钱包余额
solana balance

# 查看当前系统状态
solana validators
```

## 程序信息查询

查询已部署的程序信息：
```sh
# 查看程序基本信息
solana account 5AY83Tddtv7MX1atZMGJEjHaUANFNGBza8RQ6g6We4FE --url devnet

# 查看程序详细信息
solana program show 5AY83Tddtv7MX1atZMGJEjHaUANFNGBza8RQ6g6We4FE --url devnet

# 导出程序二进制文件(如需研究)
solana program dump 5AY83Tddtv7MX1atZMGJEjHaUANFNGBza8RQ6g6We4FE dump.so
```

## 创建并管理代币

创建测试代币进行交互：
```sh
# 创建新的SPL代币
TOKEN_MINT=$(spl-token create-token --url devnet | grep -oE '[1-9A-HJ-NP-Za-km-z]{32,44}')
echo "代币铸造地址: $TOKEN_MINT"

# 创建代币账户
TOKEN_ACCOUNT=$(spl-token create-account $TOKEN_MINT --url devnet | grep -oE '[1-9A-HJ-NP-Za-km-z]{32,44}')
echo "代币账户地址: $TOKEN_ACCOUNT"

# 铸造测试代币 (1000个，小数点后6位)
spl-token mint $TOKEN_MINT 1000 --url devnet

# 检查代币余额
spl-token balance $TOKEN_MINT --url devnet

# 查看代币信息
spl-token supply $TOKEN_MINT --url devnet
```

## 计算PDA地址

使用程序ID和相关种子计算PDA地址：
```sh
# 获取当前钱包地址
WALLET=$(solana address)
echo "钱包地址: $WALLET"

# 计算预言池PDA (使用预测模式打印，因无法直接通过CLI计算)
echo "预言池PDA地址应为 B63DYmxoTZAMf2cBH4TQ1DSmtqCQZYZaBs1pNmtem2rb"
echo "请确认该地址与程序中计算的PDA一致"

# 检查预言池账户是否存在
solana account B63DYmxoTZAMf2cBH4TQ1DSmtqCQZYZaBs1pNmtem2rb --url devnet
```

## 发送指令交易

使用`--compute-unit-price`参数发送交易，确保设定计算单位价格：

### 初始化程序

```sh
# 初始化程序 (使用base64编码的初始化指令)
solana transfer --fee-payer ~/.config/solana/id.json \
  --from ~/.config/solana/id.json \
  --to 5AY83Tddtv7MX1atZMGJEjHaUANFNGBza8RQ6g6We4FE \
  --amount 0 \
  --url devnet \
  --with-compute-unit-price 1000000 \
  --allow-unfunded-recipient

# 等待确认
sleep 2
```

### 使用Anchor工具创建交易

通过anchor CLI生成签名交易：

```sh
# 使用anchor build编译
anchor build

# 如果需要部署新版本程序
# anchor deploy --provider.cluster devnet

# 使用anchor run初始化程序和创建预言池
# 确保在Anchor.toml中添加了对应的脚本
# anchor run initialize -- --provider.cluster devnet --with-compute-unit-price 1000000
# anchor run create-pool -- --provider.cluster devnet --with-compute-unit-price 1000000
```

## 交互测试

买入和卖出份额的复合交易命令示例：

```sh
# 注意：这部分需要通过anchor测试或TypeScript进行
# 仅用于展示命令结构

# 1. 设置环境变量
export ANCHOR_PROVIDER_URL="https://api.devnet.solana.com"
export ANCHOR_WALLET=~/.config/solana/id.json

# 2. 执行买入份额测试
# anchor run buy-shares -- --outcome-index 0 --amount 100000000 --min-shares-out 90000000 --with-compute-unit-price 1000000

# 3. 执行卖出份额测试
# anchor run sell-shares -- --outcome-index 0 --amount 10000000 --min-amount-out 5000000 --with-compute-unit-price 1000000
```

## 查询状态

查询程序账户和状态：

```sh
# 列出所有由程序创建的账户
PROGRAM_ACCOUNTS=$(solana program show --programs --output json 5AY83Tddtv7MX1atZMGJEjHaUANFNGBza8RQ6g6We4FE --url devnet)
echo $PROGRAM_ACCOUNTS

# 检查单个账户数据 (替换为实际PDA地址)
POOL_ACCOUNT="B63DYmxoTZAMf2cBH4TQ1DSmtqCQZYZaBs1pNmtem2rb"
solana account $POOL_ACCOUNT --url devnet

# 查看交易历史
solana confirm -v YOUR_TRANSACTION_SIGNATURE
```

## 测试用例脚本

您可以将上述命令组合成一个完整的测试脚本：

```sh
#!/bin/bash

# 设置变量
PROGRAM_ID="5AY83Tddtv7MX1atZMGJEjHaUANFNGBza8RQ6g6We4FE"
URL="devnet"
CU_PRICE="1000000"  # 计算单位价格

# 设置颜色
GREEN='\033[0;32m'
RED='\033[0;31m'
YELLOW='\033[0;33m'
NC='\033[0m' # No Color

echo -e "${GREEN}CFMM预测市场测试脚本${NC}"
echo "使用程序ID: $PROGRAM_ID"

# 检查环境
echo -e "\n${GREEN}[1] 检查环境${NC}"
solana config set --url https://api.$URL.solana.com
WALLET=$(solana address)
BALANCE=$(solana balance)
echo "钱包地址: $WALLET"
echo "SOL余额: $BALANCE"

# 创建代币
echo -e "\n${GREEN}[2] 创建测试代币${NC}"
TOKEN_MINT=$(spl-token create-token --url $URL | grep -oE '[1-9A-HJ-NP-Za-km-z]{32,44}' || echo "创建失败")

if [ "$TOKEN_MINT" == "创建失败" ]; then
  echo -e "${RED}代币创建失败，请确保有足够SOL并检查网络连接${NC}"
  exit 1
fi

echo "代币铸造地址: $TOKEN_MINT"

# 创建代币账户
echo -e "\n${GREEN}[3] 创建代币账户${NC}"
TOKEN_ACCOUNT=$(spl-token create-account $TOKEN_MINT --url $URL | grep -oE '[1-9A-HJ-NP-Za-km-z]{32,44}' || echo "创建失败")

if [ "$TOKEN_ACCOUNT" == "创建失败" ]; then
  echo -e "${RED}代币账户创建失败${NC}"
  exit 1
fi

echo "代币账户地址: $TOKEN_ACCOUNT"

# 铸造代币
echo -e "\n${GREEN}[4] 铸造测试代币${NC}"
spl-token mint $TOKEN_MINT 1000 --url $URL
echo "已铸造1000个代币"

# 计算PDA地址
echo -e "\n${GREEN}[5] 计算PDA地址${NC}"
echo "预言池PDA应为 B63DYmxoTZAMf2cBH4TQ1DSmtqCQZYZaBs1pNmtem2rb"

# 发送初始化交易
echo -e "\n${GREEN}[6] 初始化程序${NC}"
INIT_TX=$(solana transfer --fee-payer ~/.config/solana/id.json \
  --from ~/.config/solana/id.json \
  --to $PROGRAM_ID \
  --amount 0 \
  --url $URL \
  --with-compute-unit-price $CU_PRICE \
  --allow-unfunded-recipient)

echo "初始化交易ID: $INIT_TX"
echo "等待交易确认..."
sleep 2

# 查询程序状态
echo -e "\n${GREEN}[7] 查询程序创建的账户${NC}"
echo "使用以下命令查询程序创建的账户:"
echo "solana program show --programs --output json $PROGRAM_ID --url $URL"

echo -e "\n${YELLOW}测试脚本执行完成. 要执行后续交互操作，请使用Anchor或自定义JavaScript脚本${NC}"
```

## 常见问题排查

1. 如果遇到超时错误，尝试增加超时等待时间或重试。
2. 网络连接问题时可尝试其他RPC端点。
3. 确保每个交易都添加了`--with-compute-unit-price`参数。
4. 如果交易失败，使用`solana confirm -v YOUR_TX_SIGNATURE`查看详细错误信息。 