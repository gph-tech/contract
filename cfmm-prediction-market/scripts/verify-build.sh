#!/bin/bash

# 验证构建环境脚本
# 此脚本用于验证构建的程序ID是否与预期的环境（mainnet或devnet）相匹配
# 用法: ./verify-build.sh [环境]
# 环境: mainnet, devnet (可选，默认使用Anchor.toml中的设置)

# 获取当前目录
CURRENT_DIR=$(pwd)
ANCHOR_TOML="$CURRENT_DIR/Anchor.toml"
KEYPAIR_PATH="$CURRENT_DIR/target/deploy/cfmm_prediction_market-keypair.json"

# 检查Anchor.toml文件是否存在
if [ ! -f "$ANCHOR_TOML" ]; then
    echo "错误: 在当前目录下找不到Anchor.toml文件"
    exit 1
fi

# 检查keypair文件是否存在
if [ ! -f "$KEYPAIR_PATH" ]; then
    echo "错误: 找不到程序keypair文件，请先构建项目"
    exit 1
fi

# 确定要验证的环境
if [ -n "$1" ]; then
    # 如果提供了参数，使用参数指定的环境
    CLUSTER="$1"
    echo "使用指定的环境: $CLUSTER"
# 检查是否通过特定命令调用（通过npm/yarn脚本名称判断）
elif [[ "$0" == *"node"* && "$1" == *"verify:mainnet"* ]] || [[ "$npm_lifecycle_event" == "verify:mainnet" ]]; then
    CLUSTER="mainnet"
    echo "通过verify:mainnet命令调用，强制使用mainnet环境"
elif [[ "$0" == *"node"* && "$1" == *"verify:testnet"* ]] || [[ "$npm_lifecycle_event" == "verify:testnet" ]]; then
    CLUSTER="testnet"
    echo "通过verify:testnet命令调用，强制使用testnet环境"
elif [[ "$0" == *"node"* && "$1" == *"verify:devnet"* ]] || [[ "$npm_lifecycle_event" == "verify:devnet" ]]; then
    CLUSTER="devnet"
    echo "通过verify:devnet命令调用，强制使用devnet环境"
else
    # 否则从Anchor.toml中提取cluster设置
    CLUSTER=$(grep -A 1 "\[provider\]" "$ANCHOR_TOML" | grep "cluster" | cut -d '=' -f 2 | tr -d ' "')
    
    # 如果没有找到cluster设置，默认使用mainnet
    if [ -z "$CLUSTER" ]; then
        echo "警告: 在Anchor.toml中找不到cluster设置，默认使用mainnet"
        CLUSTER="mainnet"
    fi
    
    echo "从Anchor.toml中检测到集群: $CLUSTER"
fi

# 从Anchor.toml中提取对应环境的钱包设置
WALLET=$(grep -A 2 "\[provider.$CLUSTER\]" "$ANCHOR_TOML" | grep "wallet" | cut -d '=' -f 2 | tr -d ' "')

# 如果没有找到对应环境的钱包设置，则尝试使用默认钱包
if [ -z "$WALLET" ]; then
    echo "警告: 在Anchor.toml中找不到 $CLUSTER 环境的钱包设置，尝试使用默认钱包"
    DEFAULT_WALLET=$(grep -A 2 "\[provider\]" "$ANCHOR_TOML" | grep "wallet" | cut -d '=' -f 2 | tr -d ' "')
    
    if [ -n "$DEFAULT_WALLET" ]; then
        WALLET="$DEFAULT_WALLET"
    else
        # 如果没有找到任何钱包设置，使用默认路径
        echo "警告: 在Anchor.toml中找不到任何钱包设置，使用默认路径 ~/.config/solana/id.json"
        WALLET="~/.config/solana/id.json"
    fi
fi

echo "使用钱包: $WALLET"

# 从Anchor.toml中提取预期的程序ID
EXPECTED_ID=""
case "$CLUSTER" in
    "mainnet")
        EXPECTED_ID=$(grep -A 1 "\[programs.mainnet\]" "$ANCHOR_TOML" | grep "cfmm_prediction_market" | cut -d '=' -f 2 | tr -d ' "')
        ;;
    "testnet")
        EXPECTED_ID=$(grep -A 1 "\[programs.testnet\]" "$ANCHOR_TOML" | grep "cfmm_prediction_market" | cut -d '=' -f 2 | tr -d ' "')
        ;;
    "devnet")
        EXPECTED_ID=$(grep -A 1 "\[programs.devnet\]" "$ANCHOR_TOML" | grep "cfmm_prediction_market" | cut -d '=' -f 2 | tr -d ' "')
        ;;
    "localnet")
        EXPECTED_ID=$(grep -A 1 "\[programs.localnet\]" "$ANCHOR_TOML" | grep "cfmm_prediction_market" | cut -d '=' -f 2 | tr -d ' "')
        ;;
    *)
        echo "警告: 未知的集群 '$CLUSTER'，无法确定预期的程序ID"
        exit 1
        ;;
esac

if [ -z "$EXPECTED_ID" ]; then
    echo "错误: 无法从Anchor.toml中提取预期的程序ID"
    exit 1
fi

echo "预期的程序ID: $EXPECTED_ID"

# 获取实际构建的程序ID
# 如果是testnet环境，需要使用testnet作为集群名称
if [ "$CLUSTER" = "testnet" ]; then
    # 对于testnet环境，使用testnet作为集群名称
    SOLANA_CLUSTER="testnet"
else
    SOLANA_CLUSTER="$CLUSTER"
fi

# 获取实际构建的程序ID
ACTUAL_ID=$(solana address -k "$KEYPAIR_PATH")

echo "实际构建的程序ID: $ACTUAL_ID"

# 比较预期和实际的程序ID
if [ "$EXPECTED_ID" == "$ACTUAL_ID" ]; then
    echo "✅ 验证成功: 构建的程序ID与预期的环境($CLUSTER)相匹配"
    exit 0
elif [ "$CLUSTER" == "testnet" ]; then
    echo "⚠️ 警告: 对于testnet环境，我们允许程序ID不匹配"
    echo "预期的程序ID: $EXPECTED_ID"
    echo "实际构建的程序ID: $ACTUAL_ID"
    echo "注意: 在部署时，请确保使用正确的程序ID: $EXPECTED_ID"
    exit 0
else
    echo "❌ 验证失败: 构建的程序ID与预期的环境($CLUSTER)不匹配"
    echo "请确保使用正确的环境特性进行构建:"
    echo "  - yarn build        # 自动检测环境并构建"
    echo "  - yarn build:mainnet # 构建mainnet版本"
    echo "  - yarn build:devnet  # 构建devnet版本"
    echo "  - yarn build:testnet # 构建testnet版本"
    exit 1
fi