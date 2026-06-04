# 环境特定钱包配置说明

本项目支持为不同的环境（mainnet、devnet、localnet）配置不同的钱包文件，以便在不同环境中使用不同的部署账户。

## 配置方法

在 `Anchor.toml` 文件中，我们使用以下格式配置环境特定的钱包：

```toml
[provider]
cluster = "mainnet"  # 默认集群设置

[provider.mainnet]
wallet = "~/.config/solana/mainnet.json"  # mainnet环境使用的钱包

[provider.devnet]
wallet = "~/.config/solana/devnet.json"  # devnet环境使用的钱包

[provider.localnet]
wallet = "~/.config/solana/id.json"  # localnet环境使用的钱包
```

## 钱包文件准备

请确保在相应的路径下准备好对应环境的钱包文件：

1. 对于mainnet环境：`~/.config/solana/mainnet.json`
2. 对于devnet环境：`~/.config/solana/devnet.json`
3. 对于localnet环境：`~/.config/solana/id.json`

如果某个环境的钱包配置不存在，将使用默认的 `[provider]` 部分中指定的钱包。

## 使用方法

### 构建项目

使用以下命令构建项目，会自动选择对应环境的钱包：

```bash
# 根据Anchor.toml中的cluster设置自动选择环境
yarn build

# 强制使用mainnet环境
yarn build:mainnet

# 强制使用devnet环境
yarn build:devnet
```

### 验证构建

使用以下命令验证构建，会自动选择对应环境的钱包：

```bash
# 根据Anchor.toml中的cluster设置自动选择环境
yarn verify

# 强制验证mainnet环境
yarn verify:mainnet

# 强制验证devnet环境
yarn verify:devnet
```

## 注意事项

1. 确保各环境的钱包文件存在且有效
2. 如果使用自定义路径，请确保路径正确且有访问权限
3. 在切换环境时，建议使用特定的构建命令（如 `yarn build:devnet`）而不是修改 `Anchor.toml` 文件