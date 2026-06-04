# CFMM预测市场

## 环境配置与条件编译

本项目使用Rust的条件编译特性来管理不同环境（mainnet、devnet）下的配置常量，如程序ID、管理员地址和费用接收者地址等。

### 配置模块

所有环境相关的常量都集中在`src/config.rs`文件中管理，使用`#[cfg(feature = "...")]`属性进行条件编译。

### 构建命令

项目提供了以下构建命令：

1. 自动检测环境并构建（推荐）：
   ```bash
   yarn build
   ```
   此命令会根据`Anchor.toml`中的`provider.cluster`设置自动选择正确的环境特性。

2. 指定环境构建：
   ```bash
   # 构建mainnet版本
   yarn build:mainnet
   
   # 构建devnet版本
   yarn build:devnet
   ```

### 切换环境

要切换构建环境，可以修改`Anchor.toml`文件中的`provider.cluster`设置：

```toml
[provider]
cluster = "mainnet"  # 或 "devnet"
```

然后运行`yarn build`命令，系统会自动选择正确的环境特性。

### 添加新的环境常量

如需添加新的环境相关常量，请遵循以下步骤：

1. 在`src/config.rs`文件中添加新的常量，使用`#[cfg(feature = "...")]`属性区分不同环境。
2. 在`lib.rs`或其他需要使用该常量的文件中导入并使用。

### 验证构建环境

可以通过检查生成的程序ID来验证构建环境是否正确：

```bash
# 查看生成的程序ID
solana address -k target/deploy/cfmm_prediction_market-keypair.json
```

确保生成的程序ID与预期的环境（mainnet或devnet）相匹配。