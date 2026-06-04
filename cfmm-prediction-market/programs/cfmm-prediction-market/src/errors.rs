use anchor_lang::prelude::*;

#[error_code]
pub enum ErrorCode {
    #[msg("Invalid outcome index")]
    InvalidOutcomeIndex,

    #[msg("Invalid amount")]
    InvalidAmount,

    #[msg("Pool is already resolved")]
    PoolAlreadyResolved,

    #[msg("Pool is not resolved yet")]
    PoolNotResolved,

    #[msg("Pool is closed")]
    PoolClosed,

    #[msg("Insufficient shares")]
    InsufficientShares,

    #[msg("User has already claimed")]
    AlreadyClaimed,

    #[msg("User has no winning shares")]
    UserHasNoWinningShares,

    #[msg("At least two outcomes are required")]
    InsufficientOutcomes,

    #[msg("Fee percentage too high")]
    FeeTooHigh,

    #[msg("Invalid deadline")]
    InvalidDeadline,

    #[msg("Insufficient liquidity")]
    InsufficientLiquidity,

    #[msg("Slippage tolerance exceeded")]
    SlippageExceeded,

    #[msg("Invalid PDA provided for the prediction pool.")]
    InvalidPda,

    #[msg("Number of outcome shares must match number of outcome names if shares are provided.")]
    OutcomeSharesLengthMismatch,

    #[msg("Each provided outcome share value must be greater than zero if shares are specified.")]
    InvalidExplicitShareValue,

    #[msg("Total initial shares cannot be zero.")]
    ZeroTotalInitialShares,

    #[msg("Invalid outcome count")]
    InvalidOutcomeCount,

    #[msg("Invalid fee percentage")]
    InvalidFeePercentage,

    #[msg("Invalid initial liquidity")]
    InvalidInitialLiquidity,

    #[msg("Invalid oracle")]
    InvalidOracle,

    #[msg("Invalid authority")]
    InvalidAuthority,
    
    #[msg("Invalid outcome shares")]
    InvalidOutcomeShares,

    #[msg("Invalid outcome weight")]
    InvalidOutcomeWeight,

    #[msg("Calculation failed to converge within maximum iterations")]
    CalculationConvergenceFailed,

    #[msg("Solution result is out of valid range")]
    InvalidSolutionRange,

    #[msg("System took over the resolution process")]
    SystemTakeover,

    #[msg("Admin already claimed unresolved funds")]
    AdminAlreadyClaimed,

    #[msg("Unauthorized")]
    Unauthorized,

    #[msg("Pool version mismatch")]
    PoolVersionMismatch,

    #[msg("Total fees collected not zero")]
    TotalFeesCollectedNotZero,

    #[msg("Invalid resolution amount")]
    InvalidResolutionAmount,

    #[msg("Pool is currently suspended")]
    PoolSuspended,

    #[msg("Failed to deserialize the account")]
    AccountDidNotDeserialize,

    #[msg("Deadline not reached yet")]
    DeadlineNotReached,

    #[msg("An arithmetic operation failed.")]
    ArithmeticError,
}
