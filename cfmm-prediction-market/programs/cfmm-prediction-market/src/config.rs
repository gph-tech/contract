//! 配置模块，集中管理所有环境相关的常量

use anchor_lang::prelude::*;

// 时间锁周期 
pub const TIMELOCK_INTERVAL: i64 = 86400;

// 费用接收者配置
pub mod fee {
    use anchor_lang::prelude::*;

    // 硬编码费用接收者owner地址，只有这个钱包创建的账户才能作为手续费接收者
    pub fn get_fee_receiver_address() -> &'static str {
        if cfg!(feature = "mainnet") {
            "G2oyoaRBD8taMHpVePd3SSQVm1Df655rqfCQmRxmDHos"
        } else if cfg!(feature = "devnet") {
            "EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X"
        } else {
            // 默认返回devnet地址
            "EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X"
        }
    }

    // 硬编码底池接收者owner地址，只有这个钱包创建的账户才能作为底池接收者
    pub fn get_base_pool_receiver_address() -> &'static str {
        if cfg!(feature = "mainnet") {
            "6aMLS7jjv2HwPCNFBpxJM3anaWSGwc2Uu1GNCvpNqGm"
        } else if cfg!(feature = "devnet") {
            "EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X"
        } else {
            // 默认返回devnet地址
            "EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X"
        }
    }

    pub fn fee_receiver() -> Pubkey {
        Pubkey::try_from(get_fee_receiver_address()).expect("invalid fee receiver address")
    }

    pub fn base_pool_receiver() -> Pubkey {
        Pubkey::try_from(get_base_pool_receiver_address()).expect("invalid base pool receiver address")
    }
}

// 系统管理员相关
pub mod admin {
    use anchor_lang::prelude::*;

    // 硬编码admin地址，只有这个钱包才能调用系统resolve池子和claim for unresolved接口
    pub fn get_admin_address() -> &'static str {
        if cfg!(feature = "mainnet") {
            "BmgiY6S1rQd6TsWuqSfxidqheY4Z1RqSWUzq32kXw2Pn"
        } else if cfg!(feature = "devnet") {
            "EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X"
        } else {
            // 默认返回devnet地址
            "EfW6dqiJ3Y1WaM6ZGRJggw9sqcATBcAikttNtZ5w5C9X"
        }
    }

    pub fn get_deployer_address() -> &'static str {
        if cfg!(feature = "mainnet") {
            "fdi76AJ6bdLSqt3PbVvVcQ8hw9xYAvsXwYLGRLgGtgs"
        } else if cfg!(feature = "devnet") {
            "5XUVufhnrWqH6W7Fr4hqsK3mT98J1Rgqc1P7CEqAvifs"
        } else {
            "5XUVufhnrWqH6W7Fr4hqsK3mT98J1Rgqc1P7CEqAvifs"
        }
    }

    pub fn pubkey() -> Pubkey {
        Pubkey::try_from(get_admin_address()).expect("invalid admin address")
    }

    pub fn deployer() -> Pubkey {
        Pubkey::try_from(get_deployer_address()).expect("invalid deployer address")
    }
}

// PDA种子常量
pub mod seeds {
    pub const OPERATOR_SEED: &[u8] = b"operator";
    pub const PREDICTION_POOL_SEED: &[u8] = b"prediction-pool";
    pub const USER_POSITION_SEED: &[u8] = b"user-position";
}


// 池状态枚举定义
#[derive(AnchorSerialize, AnchorDeserialize, Clone, Copy, Debug, PartialEq)]
pub enum PoolStatus {
    Active = 0,      // 正常交易状态
    PreVerify = 1,   // 创建者已指定结果，但还未验证
    Resolved = 2,    // 已解决状态
    Paused = 31,     // 暂停状态
}

impl From<u8> for PoolStatus {
    fn from(value: u8) -> Self {
        match value {
            0 => PoolStatus::Active,
            1 => PoolStatus::PreVerify,
            2 => PoolStatus::Resolved,
            31 => PoolStatus::Paused,
            _ => PoolStatus::Active, // 默认返回Active
        }
    }
}

impl From<PoolStatus> for u8 {
    fn from(status: PoolStatus) -> u8 {
        status as u8
    }
}


// 全局费用配置
pub mod global_fees {
    use anchor_lang::prelude::*;

    #[account]
    pub struct GlobalFeeConfig {
        pub buy_fee_percentage: u16,
        pub sell_fee_percentage: u16,
        pub claim_fee_percentage: u16,
        pub claim_unresolved_fee_percentage: u16,
        pub bump: u8,
    }

    impl GlobalFeeConfig {
        pub const SEED: &'static [u8] = b"global-fee-config";
        
        pub fn calculate_space() -> usize {
            8 + // discriminator
            2 + // buy_fee_percentage (u16)
            2 + // sell_fee_percentage (u16)
            2 + // claim_fee_percentage (u16)
            2 + // claim_unresolved_fee_percentage (u16)
            1   // bump
        }
    }

    // 默认费用配置
    pub fn default_buy_fee_percentage() -> u16 {
        2000 // 2%
    }

    pub fn default_sell_fee_percentage() -> u16 {
        2000 // 2%
    }

    pub fn default_claim_fee_percentage() -> u16 {
        0 // 0%
    }

    pub fn default_claim_unresolved_fee_percentage() -> u16 {
        0 // 0%
    }
}
