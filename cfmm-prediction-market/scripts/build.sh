#!/bin/bash

# 自动化构建脚本，根据命令名称或Anchor.toml中的provider.cluster设置选择正确的环境特性

# 获取当前目录
CURRENT_DIR=$(pwd)
ANCHOR_TOML="$CURRENT_DIR/Anchor.toml"

# 检查Anchor.toml文件是否存在
if [ ! -f "$ANCHOR_TOML" ]; then
    echo "错误: 在当前目录下找不到Anchor.toml文件"
    exit 1
fi

# 检查是否通过特定命令调用（通过npm/yarn脚本名称判断）
if [[ "$0" == *"node"* && "$1" == *"build:mainnet"* ]] || [[ "$npm_lifecycle_event" == "build:mainnet" ]]; then
    CLUSTER="mainnet"
    echo "通过build:mainnet命令调用，强制使用mainnet环境"
elif [[ "$0" == *"node"* && "$1" == *"build:testnet"* ]] || [[ "$npm_lifecycle_event" == "build:testnet" ]]; then
    CLUSTER="testnet"
    echo "通过build:testnet命令调用，强制使用testnet环境"
elif [[ "$0" == *"node"* && "$1" == *"build:devnet"* ]] || [[ "$npm_lifecycle_event" == "build:devnet" ]]; then
    CLUSTER="devnet"
    echo "通过build:devnet命令调用，强制使用devnet环境"
else
    # 从Anchor.toml中提取cluster设置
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
echo "使用集群: $CLUSTER"

# 根据cluster设置选择正确的特性
case "$CLUSTER" in
    "mainnet")
        FEATURE="mainnet"
        ;;
    "testnet")
        # 对于testnet环境，我们使用mainnet配置
        FEATURE="mainnet"
        ;;
    "devnet")
        FEATURE="devnet"
        ;;
    "localnet")
        # 对于localnet，我们使用devnet配置
        FEATURE="devnet"
        ;;
    *)
        echo "警告: 未知的集群 '$CLUSTER'，默认使用mainnet"
        FEATURE="mainnet"
        ;;
esac

echo "使用特性: $FEATURE"

# 检查是否存在对应环境的keypair文件
KEYPAIR_DIR="$CURRENT_DIR/target/deploy"
KEYPAIR_FILE="$KEYPAIR_DIR/cfmm_prediction_market-keypair.json"

# 对于testnet环境，使用特定的keypair文件
if [ "$CLUSTER" = "testnet" ]; then
    ENV_KEYPAIR_FILE="$KEYPAIR_DIR/cfmm_prediction_market-keypair.json-testnet"
else
    ENV_KEYPAIR_FILE="$KEYPAIR_DIR/cfmm_prediction_market-keypair.json-$FEATURE"
fi

# 确保target/deploy目录存在
mkdir -p "$KEYPAIR_DIR"

# 如果存在对应环境的keypair文件，则复制到默认位置
if [ -f "$ENV_KEYPAIR_FILE" ]; then
    echo "使用 $FEATURE 环境的keypair文件"
    cp "$ENV_KEYPAIR_FILE" "$KEYPAIR_FILE"
fi

# 根据当前环境修改lib.rs文件中的程序ID
LIB_RS_FILE="$CURRENT_DIR/programs/cfmm-prediction-market/src/lib.rs"

# 备份原始文件
cp "$LIB_RS_FILE" "${LIB_RS_FILE}.bak"

# 根据环境设置正确的程序ID
if [ "$CLUSTER" = "testnet" ]; then
    PROGRAM_ID="BAVbwU5n3cgRuutnqYkZ6SV1qzjmpDdnHKamE8fohWkb"
elif [ "$FEATURE" = "mainnet" ]; then
    PROGRAM_ID="7AiSdyHXzVtTjp5ejbiPhM94pccKB5GBfe5GSGct6oux"
else
    PROGRAM_ID="3qrW5DhhuVXjRoh1XRZxLxYpcCQveezYMVdPbYa8CmbA"
fi

# 使用sed替换程序ID
sed -i "" "s/declare_id!(\"[^\"]*\")/declare_id!(\"$PROGRAM_ID\")/" "$LIB_RS_FILE"

echo "已将程序ID设置为: $PROGRAM_ID"

# 运行anchor build命令，并传递正确的特性和钱包路径
# 运行anchor build命令，并传递正确的特性和钱包路径
# 对于所有环境，直接使用对应的特性进行构建
echo "使用 $FEATURE 特性进行构建"

# 确保使用有效的集群名称
if [ "$CLUSTER" = "testnet" ]; then
    # 对于testnet环境，使用testnet作为集群名称
    ANCHOR_CLUSTER="testnet"
else
    ANCHOR_CLUSTER="$CLUSTER"
fi

# 使用环境变量设置集群
ANCHOR_PROVIDER_CLUSTER="$ANCHOR_CLUSTER" ANCHOR_CLI_CLUSTER="$ANCHOR_CLUSTER" anchor build --provider.wallet "$WALLET" -- --features "$FEATURE"

# 恢复原始文件
mv "${LIB_RS_FILE}.bak" "$LIB_RS_FILE"

# 输出构建完成信息
echo "构建完成，使用 $FEATURE 环境配置"