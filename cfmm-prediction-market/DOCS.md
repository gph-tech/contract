# CFMM Prediction Market API 文档

本文档详细说明了 CFMM 预测市场智能合约的接口。该合约基于恒定函数做市商(CFMM)机制，使用几何平均数作为不变量，允许用户在多元预测市场上进行交易。

## CFMM算法原理

本合约采用基于几何平均数的CFMM算法，核心不变量为：

```
k = (s₁ × s₂ × ... × sₙ)^(1/n)
```

其中：
- `k` 是几何平均数常量
- `s₁, s₂, ..., sₙ` 是各个结果的份额数量
- `n` 是结果的总数

### 买入算法

当用户投入 `x` 数量的USDC购买第 `i` 个结果时：
1. 系统将 `x` 分配给所有结果：每个结果增加 `x` 份额(第`i`结果除外)
2. 从第 `i` 个结果中减去 `y` 份额作为用户获得的份额
3. 通过几何平均数不变量求解 `y`：
   ```
   ln(s₁ + x) + ln(s₂ + x) + ... + ln(sᵢ - y) + ... + ln(sₙ + x) = k × n
   ```

### 卖出算法

当用户卖出 `x` 份额的第 `i` 个结果时：
1. 第 `i` 个结果增加 `y` 数量的USDC（用户获得的金额）
2. 其他结果减去 `(x - y)` 份额
3. 通过割线法求解一元高次方程得到 `y`：
   ```
   ln(sᵢ + y) + Σ(ln(sⱼ - (x - y))) = k × n
   ```

程序ID: `CHU1ibK7pSZzgjmEVJVVux668AqB7kwYiABrnvTbse75`

## 目录

- [交易指令](#交易指令)
  - [initialize](#initialize)
  - [create_prediction_pool](#create_prediction_pool)
  - [buy_shares](#buy_shares)
  - [sell_shares](#sell_shares)
  - [sell_shares_v2](#sell_shares_v2)
  - [resolve_pool](#resolve_pool)
  - [claim_winnings](#claim_winnings)
  - [update_deadline](#update_deadline)
  - [set_pool_status](#set_pool_status)
  - [system_resolve_pool](#system_resolve_pool)
  - [claim_unresolved](#claim_unresolved)
  - [system_claim_unresolved](#system_claim_unresolved)
  - [creator_claim_unresolved](#creator_claim_unresolved)
  - [update_global_fees](#update_global_fees)
- [只读函数](#只读函数)
  - [get_price_vector](#get_price_vector)
  - [calculate_shares_for_cost](#calculate_shares_for_cost)
  - [calculate_sell_return](#calculate_sell_return)
- [账户结构](#账户结构)
  - [PredictionPool](#predictionpool)
  - [UserPosition](#userposition)
  - [GlobalFeeConfig](#globalfeeconfig)
  - [Operator](#operator)
- [账户上下文结构](#账户上下文结构)
  - [InitializeGlobalFees](#initializeglobalfees)
  - [UpdateGlobalFees](#updateglobalfees)
  - [CreatePredictionPool](#createpredictionpool)
  - [BuyShares](#buyshares)
  - [SellShares](#sellshares)
  - [ResolvePool](#resolvepool)
  - [ClaimWinnings](#claimwinnings)
  - [ClaimUnresolved](#claimunresolved)
  - [SystemClaimUnresolved](#systemclaimunresolved)
  - [CreatorClaimUnresolved](#creatorclaimunresolved)
  - [SetPoolStatus](#setpoolstatus)
  - [UpdateDeadline](#updatedeadline)
  - [GetPriceVector](#getpricevector)
  - [Calculate](#calculate)
  - [CalculateWithPoolToken](#calculatewithpooltoken)
- [系统费用地址](#系统费用地址)
- [错误码](#错误码)
- [事件](#事件)

## 交易指令

交易指令是修改链上状态的函数，需要支付gas费。

### initialize

初始化智能合约。

**参数**：
无

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|---------|
| initializer | 初始化者账户 | ✅ | ✅ |
| system_program | 系统程序 | ❌ | ❌ |

**返回值**：
成功时返回 `Ok(())`。

---

### create_prediction_pool

创建新的预测池，初始化CFMM状态并设置基本参数。

**参数**：

| 名称 | 类型 | 描述 |
**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|---------|
| authority | 预测池创建者 | ✅ | ✅ |
| prediction_pool | 预测池账户（自动初始化） | ✅ | ❌ |
| user_position | 创建者在池中的头寸账户（自动初始化） | ✅ | ❌ |
| collateral_token_mint | 抵押代币铸币账户（如USDC） | ❌ | ❌ |
| pool_token_account | 池的代币账户（自动创建ATA） | ✅ | ❌ |
| authority_token_account | 创建者的代币账户（必须已存在且有余额） | ✅ | ❌ |
| system_program | 系统程序 | ❌ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |
| associated_token_program | 关联代币程序 | ❌ | ❌ |
| rent | 租金系统变量 | ❌ | ❌ |

**PDA生成**：
- **预测池PDA**：使用种子 `[b"prediction-pool", authority.key(), &create_timestamp.to_le_bytes()]`
- **用户头寸PDA**：使用种子 `[b"user-position", prediction_pool.key(), authority.key()]`

**初始化逻辑**：
1. 创建并初始化预测池账户，设置基本参数
2. 创建池子代币账户（ATA）
3. 初始化创建者的用户头寸账户
4. 设置每个结果的初始份额为`initial_liquidity`
5. 计算并设置CFMM的k值

**验证条件**：
- `deadline` 必须大于 `create_timestamp`
- `outcomes` 数组不能为空
- `initial_liquidity` 必须大于0

**返回值**：
成功时返回 `Ok(())`，并发出 `PredictionPoolCreated` 事件。

**事件数据**：
- prediction_pool: 新创建的预测池地址
- authority: 创建者地址
- timestamp: 创建时间
- bump: PDA的bump值
- initial_liquidity: 初始流动性
- outcome_shares: 各结果的初始份额数组

---

### buy_shares

购买预测份额。使用CFMM算法计算份额分配。

**算法流程**：
1. 将用户支付的USDC数量 `x` 分配给所有结果（每个结果增加 `x` 份额）
2. 使用 `calculate_cfmm_buy_shares` 函数计算用户应获得的份额数量 `y`
3. 从目标结果中减去 `y` 份额给用户
4. 保持几何平均数不变量：`k = (s₁ × s₂ × ... × sₙ)^(1/n)`

**参数**：

| 名称 | 类型 | 描述 |
|------|------|------|
| outcome_index | u8 | 要购买的结果索引 |
| amount | u64 | 要支付的代币数量 |
| min_shares_out | u64 | 最小接收份额（滑点保护） |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| user | 用户账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 用户的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| user_position | 用户在池中的头寸账户（如果不存在则初始化） | ✅ | ❌ |
| fee_receiver_token_account | 系统费用接收者的代币账户 | ✅ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |
| system_program | 系统程序 | ❌ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**返回值**：
成功时返回 `Ok(())`。

**注意**：
如果`user_position`账户不存在，会自动初始化该账户（使用`init_if_needed`宏）。如果账户已存在但`user`字段为默认值（全零），会初始化账户的各个字段，包括`user`、`prediction_pool`、`shares_per_outcome`、`claimed`和`bump`。

---

### sell_shares

出售预测份额。使用CFMM算法和割线法计算返还金额。

**算法流程**：
1. 用户卖出 `x` 份额的第 `i` 个结果
2. 使用 `calculate_cfmm_sell_tokens` 函数通过割线法求解方程得到返还的USDC数量 `y`
3. 第 `i` 个结果增加 `y` 数量，其他结果减去 `(x - y)` 份额
4. 保持几何平均数不变量：`k = (s₁ × s₂ × ... × sₙ)^(1/n)`
5. 扣除手续费后转账给用户

**参数**：

| 名称 | 类型 | 描述 |
|------|------|------|
| outcome_index | u8 | 要出售的结果索引 |
| amount | u64 | 要出售的份额数量 |
| min_amount_out | u64 | 最小接收代币数量（滑点保护） |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|---------|
| user | 用户账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 用户的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| user_position | 用户在池中的头寸账户 | ✅ | ❌ |
| fee_receiver_token_account | 系统费用接收者的代币账户 | ✅ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**PDA签名**：
在卖出份额时，预测池PDA使用以下种子进行签名：
```
["prediction-pool", prediction_pool.authority, prediction_pool.create_timestamp, prediction_pool.bump]
```

**返回值**：
成功时返回 `Ok(())`。

---

### sell_shares_v2

出售预测份额的升级版本。支持多元选项池（n≥3）的卖出操作，允许指定resolution_amount参数。

**算法流程**：
1. 与sell_shares类似，但增加了resolution_amount参数验证
2. 对于多元选项池（n≥3），需要验证resolution_amount在合理范围内
3. 使用相同的CFMM卖出算法和割线法求解
4. 保持几何平均数不变量

**参数**：

| 名称 | 类型 | 描述 |
|------|------|------|
| outcome_index | u8 | 要出售的结果索引 |
| amount | u64 | 要出售的份额数量 |
| min_amount_out | u64 | 最小接收代币数量（滑点保护） |
| resolution_amount | u64 | 仅限于多元选项使用（n≥3时） |

**验证条件**：
- 对于n≥3的池子，resolution_amount必须大于0且不超过池子的总抵押代币存款

**账户**：
与sell_shares函数完全相同。

**返回值**：
成功时返回 `Ok(())`。

---

### resolve_pool

由预言机或池子创建者解析预测池结果。

**权限控制**：
- 在截止时间后24小时内，只有池子的`authority`可以调用。
- 超过24小时后，系统管理员地址(`admin::pubkey()`)可以调用，以防止池子被卡住。


**参数**：

| 名称 | 类型 | 描述 |
|------|------|--------|
| winning_outcome | u8 | 实际发生的结果索引 |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| authority | 权限账户（预言机或系统管理员） | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_position | 用户在池中的头寸账户 | ✅ | ❌ |
| oracle | 预言机程序账户 | ❌ | ❌ |

**PDA生成**：
用户头寸PDA使用以下种子生成：
```
["user-position", prediction_pool.key(), authority.key()]
```

**注意**：
在初始化新的用户头寸时，程序会通过`Pubkey::find_program_address`函数计算正确的bump值，而不是从`ctx.bumps`中获取。

**返回值**：
成功时返回 `Ok(())`。

---

### update_deadline

更新指定预测池的截止时间参数。

**权限控制**：
- 只允许系统operator调用，通过UpdateDeadline结构体验证权限。

**验证条件**：
- 新截止时间必须大于池子的创建时间戳。
- 账户空间验证确保版本兼容性。

**参数**：

| 名称 | 类型 | 描述 |
|------|------|--------|
| new_deadline | i64 | 新的截止时间，Unix时间戳 |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| prediction_pool | 预测池账户 | ✅ | ❌ |
| operator | operator账户 | ❌ | ❌ |
| address | operator签名者账户 | ✅ | ✅ |

**PDA验证**：
operator账户PDA使用种子 `["operator"]` 验证。

**返回值**：
成功时返回 `Ok(())`。

---

### set_pool_status

设置预测池的状态参数。

**权限控制**：
- 只允许系统operator调用，通过SetPoolStatus结构体验证权限。

**验证条件**：
- 状态值必须在有效范围内（0-31）。
- 账户空间验证确保版本兼容性。

**参数**：

| 名称 | 类型 | 描述 |
|------|------|--------|
| new_status | u8 | 新的状态值（0-31） |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| prediction_pool | 预测池账户 | ✅ | ❌ |
| operator | operator账户 | ❌ | ❌ |
| address | operator签名者账户 | ✅ | ✅ |

**PDA验证**：
operator账户PDA使用种子 `["operator"]` 验证。

**状态说明**：
- 0: 活跃状态，允许所有操作
- 31: 暂停状态，阻止买入、卖出、结算等操作

**返回值**：
成功时返回 `Ok(())`。

---

### system_resolve_pool

由系统管理员在特定条件下解析预测池结果。

**条件**：
- 必须在池子截止时间后至少24小时（86400秒）才能调用。
- 调用者必须是系统管理员。

**参数**：

| 名称 | 类型 | 描述 |
|------|------|--------|
| winning_outcome | u8 | 实际发生的结果索引 |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| authority | 系统管理员账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 系统管理员的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| user_position | 系统管理员在池中的头寸账户 | ✅ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**PDA生成**：
用户头寸PDA使用以下种子生成：
```
["user-position", prediction_pool.key(), authority.key()]
```

**注意**：
在初始化新的用户头寸时，程序会通过`Pubkey::find_program_address`函数计算正确的bump值，而不是从`ctx.bumps`中获取。

**返回值**：
成功时返回 `Ok(())`。

---

### system_resolve_pool

由系统管理员在特定条件下解析预测池结果。

**条件**：
- 必须在池子截止时间后至少24小时（86400秒）才能调用。
- 调用者必须是系统管理员。

**参数**：

| 名称 | 类型 | 描述 |
|------|------|--------|
| winning_outcome | u8 | 实际发生的结果索引 |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| authority | 系统管理员账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 系统管理员的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| user_position | 系统管理员在池中的头寸账户 | ✅ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**返回值**：
成功时返回 `Ok(())`。

---

### claim_winnings

领取预测奖励。从奖励中收取1%的系统费用，与买入和卖出操作一致。

**参数**：
无

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|---------|
| user | 用户账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 用户的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| user_position | 用户在池中的头寸账户 | ✅ | ❌ |
| fee_receiver_token_account | 系统费用接收者的代币账户 | ✅ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**PDA签名**：
在领取奖励时，预测池PDA使用以下种子进行签名：
```
["prediction-pool", prediction_pool.authority, prediction_pool.create_timestamp, prediction_pool.bump]
```

**返回值**：
成功时返回 `Ok(())`。

---

### claim_unresolved

由用户在预测池截止时间后且未解析的情况下，根据持有的特定结果份额领取相应的代币。此操作适用于流盘（无明确结果）的预测池，用户可以根据CFMM价格算法计算其份额对应的价值。

**权限控制**:
- 任何持有预测池份额的用户都可以调用。
- 必须在池子截止时间后且超过24小时（TIMELOCK_INTERVAL）才能调用。
- 池子必须未被解析（resolved=false）且状态为0（正常）。

**算法流程**:
1. 验证时间条件和池子状态
2. 验证用户是否持有指定结果的份额
3. 基于CFMM算法计算用户份额对应的价格向量
4. 根据价格向量计算用户应得的代币数量
5. 扣除相应的手续费（与claim_winnings相同费率）
6. 将扣除手续费后的代币转账给用户
7. 清空用户在指定结果上的份额

**价格计算**:
使用CFMM价格算法：
```
// 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2 + ...)
let common_factor = 1.0 / sum_of_reciprocals;
// 计算价格向量 [F/R0, F/R1, F/R2, ...]
let price_vector = outcomes.map(|r| common_factor / r);
// 用户获得的代币 = user_shares * price_vector[outcome_index] * total_pool_balance
```

**参数**:

| 名称 | 类型 | 描述 |
|------|------|--------|
| outcome_index | u8 | 要领取的结果索引 |

**账户**:

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| user | 用户账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 用户的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| user_position | 用户在池中的头寸账户 | ✅ | ❌ |
| fee_receiver_token_account | 系统费用接收者的代币账户 | ✅ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**验证条件**:
- 当前时间必须 >= 截止时间 + 24小时（TIMELOCK_INTERVAL）
- 池子必须未被解析（resolved=false）
- 池子状态必须为0（正常）
- 用户必须持有指定结果的份额（>0）
- 池子中必须有足够的流动性

**手续费**:
根据 `global_fee_config.claim_unresolved_fee_percentage` 扣除手续费，手续费转账给系统费用接收地址。

**返回值**:
成功时返回 `Ok(())`。

**事件**:
成功执行后发出 `UnresolvedClaimed` 事件，包含用户领取的份额数量、获得的代币数量和支付的手续费。

**注意事项**:
- 此函数仅适用于未解析的预测池
- 用户只能针对自己持有的特定结果份额进行领取
- 领取后，用户在指定结果上的份额将被清零
- 如果用户没有指定结果的份额，会返回 `UserHasNoWinningShares` 错误

---

### system_claim_unresolved

由系统管理员在预测池截止时间后24小时领取未解析池子的全部资金。此操作适用于流盘（无明确结果）的预测池。

**权限控制**：
- 只允许系统管理员（admin::pubkey()）调用。
- 必须在池子截止时间后至少24小时才能调用。
- 池子必须未被解析（resolved=false）且状态为0（正常）。

**算法流程**：
1. 验证系统管理员权限和时间条件
2. 计算池子中所有结果份额的价格向量
3. 基于价格向量计算系统可获得的全部抵押代币数量
4. 将池子中的全部代币转移到系统底池接收地址
5. 标记admin_claimed为true，清空总质押量

**参数**：
无

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| authority | 系统管理员账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| base_pool_receiver_token_account | 系统底池接收者的代币账户 | ✅ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**验证条件**：
- 调用者必须是系统管理员地址
- 当前时间必须 >= 截止时间 + 24小时
- 池子必须未被解析
- 池子状态必须为0（正常）
- 管理员未领取过未解决资金

**返回值**：
成功时返回 `Ok(())`。

**事件**：
成功执行后发出 `SystemUnresolvedClaimed` 事件。

---

### creator_claim_unresolved

由预测池创建者在预测池截止时间后领取未解析池子的全部资金，扣除相应手续费后转账给创建者。

**权限控制**：
- 只允许预测池的创建者（authority）调用。
- 必须在池子截止时间后才能调用。
- 池子必须未被解析（resolved=false）且状态为0（正常）。

**算法流程**：
1. 验证创建者权限和时间条件
2. 计算池子中的总抵押代币数量
3. 根据全局费用配置扣除未解决领取手续费
4. 将扣除手续费后的代币转账给创建者
5. 将手续费转账给系统费用接收地址
6. 标记admin_claimed为true，清空总质押量

**参数**：
无

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| authority | 预测池创建者账户 | ✅ | ✅ |
| prediction_pool | 预测池账户 | ✅ | ❌ |
| user_token_account | 创建者的代币账户 | ✅ | ❌ |
| pool_token_account | 池的代币账户 | ✅ | ❌ |
| fee_receiver_token_account | 系统费用接收者的代币账户 | ✅ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |
| token_program | 代币程序 | ❌ | ❌ |

**验证条件**：
- 调用者必须是池子创建者
- 当前时间必须 >= 截止时间
- 池子必须未被解析
- 池子状态必须为0（正常）
- 管理员未领取过未解决资金
- 总费用收集必须为零
- 池子中必须有足够的流动性

**手续费**：
根据 `global_fee_config.claim_unresolved_fee_percentage` 扣除手续费，手续费转账给系统费用接收地址。

**返回值**：
成功时返回 `Ok(())`。

**事件**：
成功执行后发出 `CreatorUnresolvedClaimed` 事件。

---

### update_global_fees

由系统管理员更新全局费用配置，包括买入、卖出、领取奖励和未解决池子领取的手续费率。

**权限控制**：
- 只允许系统管理员调用。
- 调用者地址必须与系统管理员地址匹配（`admin::pubkey()`）。

**算法流程**：
1. 验证调用者是否为系统管理员
2. 验证提供的费用百分比是否在有效范围内（0-10000基点，即0-10%）
3. 更新全局费用配置中的各项费率
4. 保存更新后的配置到全局费用配置账户

**参数**：

| 名称 | 类型 | 描述 |
|------|------|--------|
| buy_fee_percentage | u16 | 买入费率，以基点表示（1基点=0.001%） |
| sell_fee_percentage | u16 | 卖出费率，以基点表示（1基点=0.001%） |
| claim_fee_percentage | u16 | 领取奖励费率，以基点表示（1基点=0.001%） |
| claim_unresolved_fee_percentage | u16 | 未解决池子领取费率，以基点表示（1基点=0.001%） |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| global_fee_config | 全局费用配置账户 | ✅ | ❌ |
| authority | 系统管理员签名者账户 | ❌ | ✅ |

**验证条件**：
- 调用者地址必须与系统管理员地址匹配
- 所有费用百分比必须在0-10000基点范围内（0-10%）
- 全局费用配置账户必须已存在（已初始化）

**返回值**：
成功时返回 `Ok(())`。

**事件**：
成功执行后发出 `GlobalFeesUpdated` 事件，包含更新前后的费用配置信息。

**注意事项**：
- 费用百分比以基点表示，1基点=0.001%，最大允许值为10000基点（10%）
- 更新后立即生效，影响所有后续交易
- 建议设置合理的费率以避免过高的交易成本
- 只有系统管理员有权更新费用配置

**使用示例**：
```bash
# 更新所有费用为0.5%
npm run update-global-fees -- --buyFee 50 --sellFee 50 --claimFee 50 --claimUnresolvedFee 50

# 仅更新买入和卖出费用
npm run update-global-fees -- --buyFee 25 --sellFee 25
```

---

## 只读函数

只读函数不修改链上状态，可以在客户端调用，不需要支付gas费。所有计算函数都基于CFMM算法的几何平均数不变量。

### calculate_shares_for_cost

计算特定代币数量可以购买的份额数量。直接使用CFMM买入算法计算。

**算法**：使用 `calculate_cfmm_buy_shares` 函数，基于几何平均数不变量直接求解：
```
ln(s₁ + x) + ln(s₂ + x) + ... + ln(sᵢ - y) + ... + ln(sₙ + x) = k × n
```
其中 `x` 是输入的USDC数量，`y` 是计算得出的份额数量。

**参数**：

| 名称 | 类型 | 描述 |
|------|------|------|
| outcome_index | u8 | 要购买的结果索引 |
| token_amount | u64 | 要支付的代币数量 |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|---------|
| prediction_pool | 预测池账户 | ❌ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |

**返回值**：
成功时返回 `Option<u64>`（扣除手续费后的份额数量）。如果不能计算则返回 `None`。

---

### calculate_sell_return

计算出售特定份额可以获得的代币数量。使用CFMM卖出算法和割线法求解。

**算法**：使用 `calculate_cfmm_sell_tokens` 函数，通过割线法求解一元高次方程：
```
ln(sᵢ + y) + Σ(ln(sⱼ - (x - y))) = k × n
```
其中 `x` 是要卖出的份额数量，`y` 是计算得出的USDC数量。

**参数**：

| 名称 | 类型 | 描述 |
|------|------|------|
| outcome_index | u8 | 要出售的结果索引 |
| shares_amount | u64 | 要出售的份额数量 |

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| prediction_pool | 预测池账户 | ❌ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |
| pool_token_account | 池的代币账户 | ❌ | ❌ |

**返回值**：
成功时返回 `Option<u64>`（扣除手续费后的USDC金额）。如果不能计算则返回 `None`。

**注意**：此函数不再需要依赖池中的代币余额，因为新算法直接基于几何平均数计算。

---

### get_price_vector

计算并返回池子中各个outcome的价格向量。

**算法**：基于份额的倒数计算价格向量：
1. 假设outcomes的shares数组为[R0, R1, R2]
2. 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2)
3. 价格向量为[F/R0, F/R1, F/R2]

**参数**：
无

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| prediction_pool | 预测池账户 | ❌ | ❌ |
| global_fee_config | 全局费用配置账户 | ❌ | ❌ |

**返回值**：
成功时返回 `Vec<f64>`（各个outcome的价格向量）。价格向量中的所有值总和为1.0。

**注意**：
价格向量反映了市场对各个outcome发生概率的预期。例如，价格向量[0.7, 0.3]表示市场预期第一个outcome发生的概率为70%，第二个outcome发生的概率为30%。

---

### get_price_vector

计算并返回池子中各个outcome的价格向量。

**算法**：基于份额的倒数计算价格向量：
1. 假设outcomes的shares数组为[R0, R1, R2]
2. 计算共同因子F = 1/(1/R0 + 1/R1 + 1/R2)
3. 价格向量为[F/R0, F/R1, F/R2]

**参数**：
无

**账户**：

| 名称 | 描述 | 可变性 | 签名者 |
|------|---------|----------|--------|
| prediction_pool | 预测池账户 | ❌ | ❌ |

**返回值**：
成功时返回 `Vec<f64>`（各个outcome的价格向量）。价格向量中的所有值总和为1.0。

**注意**：
价格向量反映了市场对各个outcome发生概率的预期。例如，价格向量[0.7, 0.3]表示市场预期第一个outcome发生的概率为70%，第二个outcome发生的概率为30%。

---

## 账户结构

### PredictionPool

预测池账户，存储CFMM预测市场的核心状态信息。

**字段说明**：

| 字段名 | 类型 | 描述 |
|--------|------|--------|
| `authority` | Pubkey | 预测池创建者地址 |
| `collateral_token_mint` | Pubkey | 抵押代币铸币账户地址（如USDC） |
| `pool_token_account` | Pubkey | 池的代币账户地址 |
| `version` | u8 | 合约版本号 |
| `deadline` | i64 | 预测截止时间，Unix时间戳 |
| `outcomes` | Vec<u64> | 各结果的当前份额数组 |
| `total_collateral_token_deposited` | u64 | 总抵押代币存款量（初始流动性） |
| `k` | u64 | CFMM不变量k值（各结果份额取自然对数求和再除以结果数，存储时乘以1e15取整） |
| `total_fees_collected` | u64 | 累计收取的手续费总额 |
| `resolved` | bool | 是否已解析 |
| `winning_outcome` | i16 | 获胜结果索引（-1表示未解决） |
| `admin_claimed` | bool | 管理员是否已领取未解决的资金 |
| `create_timestamp` | i64 | 创建时间戳，用于PDA种子 |
| `status` | u8 | 池子状态：0-正常，1-creator已指定outcome但还在verify之前，2-正常resolved，31-暂停 |
| `total_shares` | u64 | 相当于总发行量，每个outcome份额一致 |
| `bump` | u8 | PDA的bump值 |

**PDA生成**：
使用种子 `["prediction-pool", authority.key(), &create_timestamp.to_le_bytes()]` 生成唯一的PDA地址。

**账户空间计算**：
```rust
pub fn calculate_space(num_outcomes: usize) -> usize {
    8 + // discriminator
    32 + // authority
    32 + // collateral_token_mint
    32 + // pool_token_account
    1 + // version
    8 + // deadline
    4 + // Vec长度前缀
    (num_outcomes * 8) + // outcomes (Vec<u64>)
    8 + // total_collateral_deposited
    8 + // total_shares (u64)
    8 + // k (u64)
    8 + // total_fees_collected
    1 + // resolved
    2 + // i16 for winning_outcome
    1 + // admin_claimed
    8 + // create_timestamp
    1 + // bump
    1 // status
}
```

---

### UserPosition

用户在预测池中的头寸账户结构。

| 字段 | 类型 | 描述 |
|------|------|---------|
| user | Pubkey | 用户的公钥 |
| prediction_pool | Pubkey | 关联的预测池公钥 |
| shares_per_outcome | Vec<u64> | 用户在每个结果上持有的份额 |
| claimed | bool | 用户是否已领取奖励 |
| bump | u8 | PDA的bump值 |

**PDA生成**：
使用种子 `["user-position", prediction_pool.key(), user.key()]` 生成唯一的PDA地址。

**账户空间计算**：
```rust
pub fn calculate_space(num_outcomes: usize) -> usize {
    8 + // discriminator
    32 + // user
    32 + // prediction_pool
    4 + // Vec长度前缀
    (num_outcomes * 8) + // shares_per_outcome
    1 + // claimed
    1 // bump
}
```

---

### InitializeGlobalFees
初始化全局费用配置的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| global_fee_config | Account<GlobalFeeConfig> | 全局费用配置账户 |
| authority | Signer | 调用者签名者账户 |
| system_program | Program<System> | 系统程序 |

### UpdateGlobalFees

更新全局费用配置的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| global_fee_config | Account<GlobalFeeConfig> | 全局费用配置账户 |
| authority | Signer | 调用者签名者账户 |

### CreatePredictionPool

创建预测池的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| authority | Signer | 预测池创建者签名者账户 |
| prediction_pool | Account<PredictionPool> | 预测池账户（将初始化） |
| user_position | Account<UserPosition> | 创建者在池中的头寸账户（将初始化） |
| collateral_token_mint | Account<Mint> | 抵押代币的铸币账户 |
| pool_token_account | Account<TokenAccount> | 池的代币账户（将初始化） |
| authority_token_account | Account<TokenAccount> | 创建者的代币账户 |
| system_program | Program<System> | 系统程序 |
| token_program | Program<Token> | 代币程序 |
| associated_token_program | Program<AssociatedToken> | 关联代币程序 |
| rent | Sysvar<Rent> | 租金系统变量 |
| operator | Account<Operator> | operator账户 |
| address | Signer | operator签名者账户 |

### GetPriceVector

获取价格向量的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| prediction_pool | Account<PredictionPool> | 预测池账户 |

---

### ClaimUnresolved

用户在预测池截止时间后且未解析的情况下，根据持有的特定结果份额领取相应代币的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| user | Signer | 用户签名者账户 |
| prediction_pool | Account<PredictionPool> | 预测池账户 |
| user_token_account | Account<TokenAccount> | 用户的代币账户 |
| pool_token_account | Account<TokenAccount> | 池的代币账户 |
| user_position | Account<UserPosition> | 用户在池中的头寸账户 |
| fee_receiver_token_account | Account<TokenAccount> | 系统费用接收者的代币账户 |
| global_fee_config | Account<GlobalFeeConfig> | 全局费用配置账户 |
| token_program | Program<Token> | 代币程序 |

---

### SystemClaimUnresolved

系统管理员领取未解析预测池资金的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| authority | Signer | 系统管理员签名者账户 |
| prediction_pool | Account<PredictionPool> | 预测池账户 |
| pool_token_account | Account<TokenAccount> | 池的代币账户 |
| base_pool_receiver_token_account | Account<TokenAccount> | 系统底池接收者的代币账户 |
| token_program | Program<Token> | 代币程序 |

### CreatorClaimUnresolved

预测池创建者领取未解析预测池资金的账户上下文结构。

| 字段 | 类型 | 描述 |
|------|------|--------|
| authority | Signer | 预测池创建者签名者账户 |
| prediction_pool | Account<PredictionPool> | 预测池账户 |
| user_token_account | Account<TokenAccount> | 创建者的代币账户 |
| pool_token_account | Account<TokenAccount> | 池的代币账户 |
| fee_receiver_token_account | Account<TokenAccount> | 系统费用接收者的代币账户 |
| global_fee_config | Account<GlobalFeeConfig> | 全局费用配置账户 |
| token_program | Program<Token> | 代币程序 |

---

### GlobalFeeConfig

全局费用配置账户结构。

| 字段 | 类型 | 描述 |
|------|------|---------|
| buy_fee_percentage | u16 | 买入费率百分比，以基点表示（1基点 = 0.001%） |
| sell_fee_percentage | u16 | 卖出费率百分比，以基点表示（1基点 = 0.001%） |
| claim_fee_percentage | u16 | 领取奖励费率百分比，以基点表示（1基点 = 0.001%） |
| claim_unresolved_fee_percentage | u16 | 未解决池子领取费率百分比，以基点表示（1基点 = 0.001%） |
| bump | u8 | PDA的bump值 |

### Operator

operator账户结构。

| 字段 | 类型 | 描述 |
|------|------|---------|
| address | Pubkey | operator地址 |
| bump | u8 | PDA的bump值 |

#### PDA生成方式

Operator账户的PDA通过以下种子生成：
- 种子：`["operator"]`
- 程序ID：当前程序ID

#### 账户空间计算

```rust
pub const OPERATOR_SIZE: usize = 8 + 32 + 1; // 8字节鉴别器 + 32字节地址 + 1字节bump
```

---

## 系统费用地址

系统已配置了固定的费用接收者地址和底池接收者地址。

### 费用接收者地址

用于收取交易手续费。当用户进行买入、卖出或领取操作时，一部分费用会被发送到此地址的代币账户中。

当前费用接收者地址为：
```
// 主网
G2oyoaRBD8taMHpVePd3SSQVm1Df655rqfCQmRxmDHos

// 开发网
EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X
```

### 底池接收者地址

用于接收系统管理员领取未解析预测池资金的地址。

当前底池接收者地址为：
```
// 主网
6aMLS7jjv2HwPCNFBpxJM3anaWSGwc2Uu1GNCvpNqGm

// 开发网
EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X
```

在客户端代码中，需要确保为这些地址创建了对应的关联代币账户，并在交易中提供这些账户。

---

## 错误码

| 错误码 | 消息 | 描述 |
|--------|------|---------|
| InvalidOutcomeIndex | "Invalid outcome index" | 提供的结果索引无效 |
| InvalidAmount | "Invalid amount" | 提供的数量无效（例如为零） |
| PoolAlreadyResolved | "Pool is already resolved" | 预测池已经解析结果 |
| PoolNotResolved | "Pool is not resolved yet" | 预测池尚未解析结果 |
| PoolClosed | "Pool is closed" | 预测池已关闭（超过截止时间） |
| PoolSuspended | "Pool is suspended" | 预测池已暂停（状态为31） |
| InsufficientShares | "Insufficient shares" | 用户没有足够的份额 |
| AlreadyClaimed | "User has already claimed" | 用户已经领取过奖励 |
| UserHasNoWinningShares | "User has no winning shares" | 用户没有获胜结果的份额 |
| InsufficientOutcomes | "At least two outcomes are required" | 预测池至少需要两个结果 |
| FeeTooHigh | "Fee percentage too high" | 提供的费率百分比过高 |
| InvalidDeadline | "Invalid deadline" | 提供的截止时间无效 |
| InsufficientLiquidity | "Insufficient liquidity" | 池中没有足够的流动性 |
| SlippageExceeded | "Slippage tolerance exceeded" | 滑点超出用户设置的容忍度 |
| InvalidPda | "Invalid PDA provided for the prediction pool." | PDA验证失败 |
| OutcomeSharesLengthMismatch | "Number of outcome shares must match number of outcome names if shares are provided." | 如果提供了份额，outcome shares的数量必须与outcome名称数量匹配 |
| InvalidExplicitShareValue | "Each provided outcome share value must be greater than zero if shares are specified." | 如果指定了份额，每个提供的outcome share值必须大于零 |
| ZeroTotalInitialShares | "Total initial shares cannot be zero." | 初始份额总数不能为零 |
| InvalidOutcomeCount | "Invalid outcome count" | 结果数量无效 |
| InvalidInitialLiquidity | "Invalid initial liquidity" | 提供的初始流动性无效 |
| InvalidOracle | "Invalid oracle" | 预言机验证失败 |
| InvalidAuthority | "Invalid authority" | 提供的权限账户无效 |
| InvalidOutcomeShares | "Invalid outcome shares" | 提供的outcome shares数量无效或与outcome数量不匹配 |
| InvalidOutcomeWeight | "Invalid outcome weight" | 无效的结果权重 |
| CalculationConvergenceFailed | "Calculation failed to converge within maximum iterations" | 计算未能在最大迭代次数内收敛 |
| InvalidSolutionRange | "Solution result is out of valid range" | 解决方案结果超出有效范围 |
| SystemTakeover | "System took over the resolution process" | 系统已接管解析过程 |
| AdminAlreadyClaimed | "Admin already claimed unresolved funds" | 管理员已领取未解析资金 |
| Unauthorized | "Unauthorized" | 未授权访问 |
| PoolVersionMismatch | "Pool version mismatch" | 池版本不匹配 |
| TotalFeesCollectedNotZero | "Total fees collected not zero" | 总费用收集不为零 |
| InvalidResolutionAmount | "Invalid resolution amount" | 无效的解析金额 |
| InvalidFeePercentage | "Invalid fee percentage" | 提供的费率百分比无效 |
---

## 事件

合约会在特定操作时发出事件，可用于客户端跟踪状态变化。

### PredictionPoolCreated

在创建预测池时发出。

| 字段 | 类型 | 描述 |
|------|------|----------|
| prediction_pool | Pubkey | 预测池的公钥 |
| authority | Pubkey | 创建者的公钥 |
| timestamp | i64 | 创建时间戳 |
| bump | u8 | 预测池PDA的bump值 |
| initial_liquidity | u64 | 初始流动性金额 |
| outcome_shares | Vec<u64> | 各结果的初始份额 |

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:POOL_CREATED:{predictionPool}:{authority}:{createTimestamp}:{bump}:{initialLiquidity}:{outcomeShares}
```

注意：outcome_shares在日志中以冒号分隔的字符串形式展示，例如 `1000:1000:1000`。

---

### SharesBought

在购买份额时发出。

| 字段 | 类型 | 描述 |
|------|------|---------|
| prediction_pool | Pubkey | 预测池的公钥 |
| user | Pubkey | 用户的公钥 |
| outcome_index | u8 | 购买的结果索引 |
| amount | u64 | 支付的代币数量 |
| shares_received | u64 | 获得的份额数量 |
| fee_amount | u64 | 支付的手续费数量 |
| timestamp | i64 | 交易时间戳 |

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:SHARES_BOUGHT:{predictionPool}:{user}:{outcomeIndex}:{amount}:{sharesReceived}:{feeAmount}:{timestamp}
```

---

### SharesSold

在卖出份额时发出。

| 字段 | 类型 | 描述 |
|------|------|---------|
| prediction_pool | Pubkey | 预测池的公钥 |
| user | Pubkey | 用户的公钥 |
| outcome_index | u8 | 卖出的结果索引 |
| shares_amount | u64 | 卖出的份额数量 |
| tokens_received | u64 | 获得的代币数量 |
| fee_amount | u64 | 支付的手续费数量 |
| timestamp | i64 | 交易时间戳 |

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:SHARES_SOLD:{predictionPool}:{user}:{outcomeIndex}:{amount}:{amountAfterFee}:{feeAmount}:{timestamp}
```

注意：在日志中，`amount`表示卖出的份额数量，`amountAfterFee`表示扣除手续费后获得的代币数量。

---

### PoolResolved

在解析预测池结果时发出。

| 字段 | 类型 | 描述 |
|------|------|--------|
| prediction_pool | Pubkey | 预测池的公钥 |
| oracle | Pubkey | 预言机的公钥 |
| winning_outcome | u8 | 获胜结果的索引 |
| winning_shares | u64 | 获胜结果的份额数量 |
| timestamp | i64 | 解析时间戳 |

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:POOL_RESOLVED:{predictionPool}:{oracle}:{winningOutcome}:{winningShares}:{timestamp}
```

**注意**：
在解析池子时，程序会将获胜结果的份额转移到解析者的用户头寸中，并清空池子中获胜结果的份额。

---

### GlobalFeesUpdated

在更新全局费用配置时发出。

| 字段 | 类型 | 描述 |
|------|------|--------|
| operator | Pubkey | 操作员的公钥 |
| old_creator_fee | u16 | 旧的创建者费用百分比（基点） |
| old_protocol_fee | u16 | 旧的协议费用百分比（基点） |
| old_system_fee | u16 | 旧的系统费用百分比（基点） |
| new_creator_fee | u16 | 新的创建者费用百分比（基点） |
| new_protocol_fee | u16 | 新的协议费用百分比（基点） |
| new_system_fee | u16 | 新的系统费用百分比（基点） |
| timestamp | i64 | 更新时间戳 |

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:GLOBAL_FEES_UPDATED:{operator}:{oldCreatorFee}:{oldProtocolFee}:{oldSystemFee}:{newCreatorFee}:{newProtocolFee}:{newSystemFee}:{timestamp}
```

**注意**：
所有费用值都以基点（basis points）表示，其中1基点 = 0.01%。

---

### WinningsClaimed

在领取奖励时发出。

| 字段 | 类型 | 描述 |
|------|------|---------|
| prediction_pool | Pubkey | 预测池的公钥 |
| user | Pubkey | 用户的公钥 |
| winning_outcome | u8 | 获胜结果的索引 |
| shares_amount | u64 | 持有的获胜份额数量 |
| tokens_received | u64 | 获得的代币数量(扣除手续费后) |
| fee_amount | u64 | 支付的手续费数量 |
| timestamp | i64 | 领取时间戳 | 

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:WINNINGS_CLAIMED:{predictionPool}:{user}:{winningOutcome}:{userWinningShares}:{transferAmount}:{feeAmount}:{timestamp}
```

注意：在日志中，`userWinningShares`表示用户持有的获胜份额数量，`transferAmount`表示扣除手续费后用户获得的代币数量。

---

### UnresolvedClaimed

在用户领取未解析预测池的份额时发出。

| 字段 | 类型 | 描述 |
|------|------|--------|
| prediction_pool | Pubkey | 预测池的公钥 |
| user | Pubkey | 用户的公钥 |
| winning_outcome | u8 | 获胜结果的索引 |
| shares_amount | u64 | 持有的份额数量 |
| tokens_received | u64 | 获得的代币数量(扣除手续费后) |
| fee_amount | u64 | 支付的手续费数量 |
| timestamp | i64 | 领取时间戳 | 

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:UNRESOLVED_CLAIMED:{predictionPool}:{user}:{winningOutcome}:{sharesAmount}:{tokensReceived}:{feeAmount}:{timestamp}
```

---

### SystemUnresolvedClaimed

在系统管理员领取未解析预测池的资金时发出。

| 字段 | 类型 | 描述 |
|------|------|--------|
| prediction_pool | Pubkey | 预测池的公钥 |
| user | Pubkey | 管理员的公钥 |
| tokens_received | u64 | 获得的代币数量 |
| timestamp | i64 | 领取时间戳 | 

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:SYSTEM_UNRESOLVED_CLAIMED:{predictionPool}:{user}:{transferAmount}:{timestamp}
```

---

### CreatorUnresolvedClaimed

在池子创建者领取未解析预测池的资金时发出。

| 字段 | 类型 | 描述 |
|------|------|--------|
| prediction_pool | Pubkey | 预测池的公钥 |
| user | Pubkey | 创建者的公钥 |
| tokens_received | u64 | 获得的代币数量(扣除手续费后) |
| fee_amount | u64 | 支付的手续费数量 |
| timestamp | i64 | 领取时间戳 | 

**日志格式**：
为方便链下程序索引，函数还会发出以下格式的日志信息：
```
EVENT:CREATOR_UNRESOLVED_CLAIMED:{predictionPool}:{user}:{transferAmount}:{feeAmount}:{timestamp}
