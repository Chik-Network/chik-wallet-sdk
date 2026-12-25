use chik_consensus::{
    consensus_constants::ConsensusConstants, flags::ConsensusFlags,
    spendbundle_validation::get_flags_for_height_and_constants,
};
use chik_rue_lir::DebugDialect;
use clvkr::{
    Allocator, ChikDialect, ClvkFlags, MEMPOOL_MODE, NodePtr, error::EvalErr, reduction::Reduction,
    run_program,
};

use crate::MAINNET_CONSTANTS;

/// Returns the flags consensus validates blocks with on the network described by `constants`
/// (such as [`MAINNET_CONSTANTS`]) at `height`, which is the previous transaction block height.
///
/// This is [`get_flags_for_height_and_constants`] from `chik-consensus`, which turns on each soft
/// and hard fork's rules from its activation height in `constants`. Use
/// [`to_clvk_flags`](ConsensusFlags::to_clvk_flags) for the flags that affect running CLVK, such
/// as with [`run_puzzle_with_flags`]. Neither includes [`MEMPOOL_MODE`].
///
/// `None` means `hard_fork2_height - 1`, the latest rules until hard fork 2 activates, which on
/// mainnet is soft forks 8 and 9. A network whose `hard_fork2_height` is `0`, such as a simulator
/// with hard fork 2 turned on, has no height before it, so `None` means the hard fork 2 rules
/// there, along with the soft fork rules that stay in force after it. Pass the height when it's
/// known.
///
/// Before hard fork 2, the CLVK flags on mainnet are `DISABLE_OP` (soft fork 8) and
/// `CANONICAL_INTS` and `LIMITS` (soft fork 9), which disable `modpow`, limit the size of some
/// operands, and require the `softfork` operator's arguments to be canonical. `keccak256` is only
/// available inside the softfork guard. Hard fork 2 replaces the operand limits with a new cost
/// model, and enables `keccak256` outside the guard and single-byte opcodes for the
/// `secp256k1_verify` and `secp256r1_verify` operators.
///
/// ## Hard fork 2
///
/// Until hard fork 2 has an activation height, [`MAINNET_CONSTANTS`] has a placeholder for it, so
/// the SDK runs puzzles with the rules from before it. Before it activates:
///
/// 1. Teach `SecpDialect` in `chik-sdk-signer` the single-byte `secp256k1_verify` (`64`) and
///    `secp256r1_verify` (`65`) opcodes, so that the secp signatures a puzzle requires are still
///    found when it uses them. It only recognizes the 4-byte opcodes of the softfork guard era
///    today.
/// 2. Set `hard_fork2_height` in [`MAINNET_CONSTANTS`] to the activation height.
/// 3. Make [`default_clvk_flags`] return the hard fork 2 flags once the fork has activated, so
///    that puzzles using the new operators parse, rather than running them as unknown operators.
///
/// ## Example
///
/// ```rust
/// # use chik_sdk_types::{MAINNET_CONSTANTS, consensus_flags};
/// # use clvkr::ClvkFlags;
/// let flags = consensus_flags(&MAINNET_CONSTANTS, None).to_clvk_flags();
/// assert!(flags.contains(ClvkFlags::DISABLE_OP | ClvkFlags::CANONICAL_INTS));
/// assert!(!flags.contains(ClvkFlags::ENABLE_KECCAK_OPS_OUTSIDE_GUARD));
///
/// // From hard fork 2, `keccak256` can be used outside of the softfork guard.
/// let height = MAINNET_CONSTANTS.hard_fork2_height;
/// let flags = consensus_flags(&MAINNET_CONSTANTS, Some(height)).to_clvk_flags();
/// assert!(flags.contains(ClvkFlags::ENABLE_KECCAK_OPS_OUTSIDE_GUARD));
/// ```
pub fn consensus_flags(constants: &ConsensusConstants, height: Option<u32>) -> ConsensusFlags {
    let height = height.unwrap_or_else(|| match constants.hard_fork2_height {
        0 => constants.soft_fork8_height.max(constants.soft_fork9_height),
        hard_fork2_height => hard_fork2_height - 1,
    });
    get_flags_for_height_and_constants(height, constants)
}

/// Returns the CLVK flags that [`run_puzzle`] and [`run_puzzle_with_cost`] use: the flags
/// consensus runs puzzles with on mainnet now, which are [`consensus_flags`] with
/// [`MAINNET_CONSTANTS`] and no height. They don't include [`MEMPOOL_MODE`].
pub fn default_clvk_flags() -> ClvkFlags {
    consensus_flags(&MAINNET_CONSTANTS, None).to_clvk_flags()
}

/// Runs a puzzle with a solution and returns the output, which is usually a list of conditions.
///
/// This uses the cost limit of a mainnet block ([`max_block_cost_clvk`]) and the
/// [`default_clvk_flags`] without mempool mode, so it runs a puzzle the way consensus would run it
/// in a mainnet block now. See [`run_puzzle_with_cost`] and [`run_puzzle_with_flags`] for more
/// control, and [`is_debug_dialect_enabled`] for which dialect is used.
///
/// [`max_block_cost_clvk`]:
/// chik_consensus::consensus_constants::ConsensusConstants::max_block_cost_clvk
///
/// ## Example
///
/// ```rust
/// # use chik_sdk_types::{Condition, Conditions, run_puzzle};
/// # use clvk_traits::{FromClvk, ToClvk, clvk_quote};
/// # use clvkr::{Allocator, NodePtr};
/// let mut allocator = Allocator::new();
///
/// // A quoted program returns its value without evaluating it.
/// let puzzle = clvk_quote!(Conditions::new().reserve_fee(100)).to_clvk(&mut allocator)?;
/// let output = run_puzzle(&mut allocator, puzzle, NodePtr::NIL)?;
///
/// let conditions = Vec::<Condition>::from_clvk(&allocator, output)?;
/// assert_eq!(conditions, vec![Condition::reserve_fee(100)]);
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn run_puzzle(
    allocator: &mut Allocator,
    puzzle: NodePtr,
    solution: NodePtr,
) -> Result<NodePtr, EvalErr> {
    Ok(run_puzzle_with_cost(
        allocator,
        puzzle,
        solution,
        MAINNET_CONSTANTS.max_block_cost_clvk,
        false,
    )?
    .1)
}

/// Runs a puzzle with a solution, a cost limit, and optionally in mempool mode, and returns the
/// cost along with the output.
///
/// A `max_cost` of `0` means there is no limit.
/// The puzzle runs with the [`default_clvk_flags`], which are the rules consensus runs puzzles
/// with on mainnet now, plus [`MEMPOOL_MODE`] if `mempool_mode` is `true`. Mempool mode is
/// stricter than block validation: it rejects unknown operators (which are otherwise allowed so
/// that new ones can be added in soft forks) and limits the heap size, among other limits. See
/// [`run_puzzle_with_flags`] to run with the rules of another network or height, and
/// [`is_debug_dialect_enabled`] for which dialect is used.
///
/// ## Example
///
/// ```rust
/// # use chik_sdk_types::run_puzzle_with_cost;
/// # use clvk_traits::{ToClvk, clvk_quote};
/// # use clvkr::{Allocator, NodePtr, reduction::Reduction};
/// let mut allocator = Allocator::new();
/// let puzzle = clvk_quote!(42).to_clvk(&mut allocator)?;
///
/// let Reduction(cost, output) =
///     run_puzzle_with_cost(&mut allocator, puzzle, NodePtr::NIL, 1_000_000, true)?;
/// assert!(cost > 0);
/// assert_eq!(allocator.small_number(output), Some(42));
///
/// // The puzzle fails if it costs more than the limit.
/// assert!(run_puzzle_with_cost(&mut allocator, puzzle, NodePtr::NIL, cost - 1, true).is_err());
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn run_puzzle_with_cost(
    allocator: &mut Allocator,
    puzzle: NodePtr,
    solution: NodePtr,
    max_cost: u64,
    mempool_mode: bool,
) -> Result<Reduction, EvalErr> {
    let mut flags = default_clvk_flags();

    if mempool_mode {
        flags |= MEMPOOL_MODE;
    }

    run_puzzle_with_flags(allocator, puzzle, solution, max_cost, flags)
}

/// Runs a puzzle with a solution, a cost limit, and the given CLVK flags, and returns the cost
/// along with the output.
///
/// Use [`consensus_flags`] for the flags of a network at a given height, and add
/// [`MEMPOOL_MODE`] for the mempool's stricter rules. A `max_cost` of `0` means there is no limit.
/// See [`is_debug_dialect_enabled`] for which dialect is used.
///
/// ## Example
///
/// ```rust
/// # use chik_sdk_types::{MAINNET_CONSTANTS, consensus_flags, run_puzzle_with_flags};
/// # use clvkr::{Allocator, NodePtr, serde::node_from_bytes};
/// # use hex_literal::hex;
/// let mut allocator = Allocator::new();
///
/// // `(keccak256 (q . "foobar"))`, which uses `keccak256` outside of the softfork guard.
/// let puzzle = node_from_bytes(&mut allocator, &hex!("ff3effff0186666f6f62617280"))?;
///
/// // Before hard fork 2, the operator is unknown outside the guard, so it returns nil.
/// let flags = consensus_flags(&MAINNET_CONSTANTS, None).to_clvk_flags();
/// let output = run_puzzle_with_flags(&mut allocator, puzzle, NodePtr::NIL, 0, flags)?.1;
/// assert_eq!(allocator.atom_len(output), 0);
///
/// // After hard fork 2, it returns the hash.
/// let height = MAINNET_CONSTANTS.hard_fork2_height;
/// let flags = consensus_flags(&MAINNET_CONSTANTS, Some(height)).to_clvk_flags();
/// let output = run_puzzle_with_flags(&mut allocator, puzzle, NodePtr::NIL, 0, flags)?.1;
/// assert_eq!(allocator.atom_len(output), 32);
/// # Ok::<(), anyhow::Error>(())
/// ```
pub fn run_puzzle_with_flags(
    allocator: &mut Allocator,
    puzzle: NodePtr,
    solution: NodePtr,
    max_cost: u64,
    flags: ClvkFlags,
) -> Result<Reduction, EvalErr> {
    if is_debug_dialect_enabled() {
        run_program(
            allocator,
            &DebugDialect::new(flags, true),
            puzzle,
            solution,
            max_cost,
        )
    } else {
        run_program(
            allocator,
            &ChikDialect::new(flags),
            puzzle,
            solution,
            max_cost,
        )
    }
}

/// Returns whether [`run_puzzle`] and [`run_puzzle_with_cost`] use the debug dialect.
///
/// The debug dialect behaves like the normal Chik dialect, except that it also implements the
/// debug print operator emitted by Rue's `debug` statements, which prints the value to stderr.
///
/// It's enabled when this crate is compiled with debug assertions (such as in the default `dev`
/// profile), or when the `DEBUG_CLVK` environment variable is set to `true`, `yes`, or `1`
/// (case-insensitive) at compile time. The variable is read with [`option_env!`], so setting it
/// when the program runs has no effect.
pub fn is_debug_dialect_enabled() -> bool {
    if cfg!(debug_assertions) || cfg!(test) {
        return true;
    }

    match option_env!("DEBUG_CLVK") {
        Some(value) => {
            // Convert the value to lowercase for case-insensitive comparison
            let lowercased_value = value.to_lowercase();
            // Consider "true", "yes", "1" as enabled
            lowercased_value == "true" || lowercased_value == "yes" || lowercased_value == "1"
        }
        None => {
            // Environment variable is not set, so it's not "enabled"
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use chik_consensus::consensus_constants::TEST_CONSTANTS;
    use chiklisp::classic::clvk_tools::binutils::assemble;

    use crate::TESTNET11_CONSTANTS;

    use super::*;

    /// Runs the program with the flags, and checks that the release dialect agrees with the
    /// debug dialect that tests use.
    fn run(source: &str, flags: ClvkFlags) -> Result<NodePtr, EvalErr> {
        let mut allocator = Allocator::new();
        let puzzle = assemble(&mut allocator, source).expect("valid program");
        let result = run_puzzle_with_flags(&mut allocator, puzzle, NodePtr::NIL, 0, flags);
        let release = run_program(
            &mut allocator,
            &ChikDialect::new(flags),
            puzzle,
            NodePtr::NIL,
            0,
        );
        assert_eq!(
            result.as_ref().map(|r| r.0).ok(),
            release.as_ref().map(|r| r.0).ok(),
            "the debug and release dialects disagree"
        );
        result.map(|r| r.1)
    }

    fn run_default(source: &str) -> Result<NodePtr, EvalErr> {
        let mut allocator = Allocator::new();
        let puzzle = assemble(&mut allocator, source).expect("valid program");
        let output = run_puzzle(&mut allocator, puzzle, NodePtr::NIL);
        assert_eq!(output.is_ok(), run(source, default_clvk_flags()).is_ok());
        output
    }

    /// Wraps `program` in the softfork guard with the given extension and cost arguments.
    fn softfork(cost: &str, extension: &str, program: &str) -> String {
        format!("(softfork (q . {cost}) (q . {extension}) (q . {program}) (q . ()))")
    }

    /// The cost argument `softfork` needs for `program`, which must be the exact cost of running
    /// it inside the guard: its own cost (with `keccak256` available), plus the `softfork`
    /// operator's cost of 140.
    fn softfork_cost(program: &str) -> u64 {
        let mut allocator = Allocator::new();
        let puzzle = assemble(&mut allocator, program).expect("valid program");
        let flags = default_clvk_flags() | ClvkFlags::ENABLE_KECCAK_OPS_OUTSIDE_GUARD;
        let cost = run_puzzle_with_flags(&mut allocator, puzzle, NodePtr::NIL, 0, flags)
            .expect("program runs")
            .0;
        cost + 140
    }

    fn hard_fork2_flags() -> ClvkFlags {
        consensus_flags(
            &MAINNET_CONSTANTS,
            Some(MAINNET_CONSTANTS.hard_fork2_height),
        )
        .to_clvk_flags()
    }

    #[test]
    fn test_default_flags_match_mainnet_before_hard_fork2() {
        assert_eq!(
            default_clvk_flags(),
            ClvkFlags::DISABLE_OP | ClvkFlags::CANONICAL_INTS | ClvkFlags::LIMITS
        );
        // Before soft fork 8, none of these rules applied.
        assert_eq!(
            consensus_flags(&MAINNET_CONSTANTS, Some(8_654_999)).to_clvk_flags(),
            ClvkFlags::empty()
        );
    }

    #[test]
    fn test_hard_fork2_at_genesis() {
        let mut constants = TESTNET11_CONSTANTS.clone();
        constants.hard_fork2_height = 0;

        // These match mainnet's rules once hard fork 2 has activated, including the soft fork 9
        // rules that stay in force.
        let height = MAINNET_CONSTANTS.hard_fork2_height;
        assert_eq!(
            consensus_flags(&constants, None),
            consensus_flags(&MAINNET_CONSTANTS, Some(height))
        );

        let flags = consensus_flags(&constants, None);
        assert!(flags.contains(ConsensusFlags::ENABLE_KECCAK_OPS_OUTSIDE_GUARD));
        assert!(flags.contains(ConsensusFlags::CANONICAL_INTS));
        assert!(!flags.contains(ConsensusFlags::DISABLE_OP));
    }

    /// Networks with placeholder fork heights, such as `TEST_CONSTANTS` in `chik-consensus` (where
    /// soft fork 9 and hard fork 2 are both `u32::MAX`), don't get hard fork 2 rules by default.
    #[test]
    fn test_placeholder_fork_heights() {
        let flags = consensus_flags(&TEST_CONSTANTS, None);
        assert!(!flags.contains(ConsensusFlags::ENABLE_KECCAK_OPS_OUTSIDE_GUARD));
        assert!(flags.contains(ConsensusFlags::DISABLE_OP));
    }

    /// `keccak256` outside of the softfork guard is an unknown operator before hard fork 2, so a
    /// puzzle that checks its result fails, and mempool mode rejects it outright.
    #[test]
    fn test_keccak_outside_guard() {
        let program = r#"(a (i (= (62 (q . "foobar")) (q . 0x38d18acb67d25c8bb9942764b62f18e17054f66a817bd4295423adf9ed98873e)) (q . 1) (q x)) ())"#;

        assert!(run_default(program).is_err());
        assert!(run(program, default_clvk_flags() | MEMPOOL_MODE).is_err());
        assert!(run(program, hard_fork2_flags()).is_ok());
        assert!(run(program, hard_fork2_flags() | MEMPOOL_MODE).is_ok());

        // Inside the softfork guard (extension 1), it's available before hard fork 2.
        let cost = softfork_cost(program).to_string();
        let guarded = softfork(&cost, "1", program);
        assert!(run_default(&guarded).is_ok());
        assert!(run(&guarded, default_clvk_flags() | MEMPOOL_MODE).is_ok());
    }

    /// `DISABLE_OP` (soft fork 8) disables `modpow` until hard fork 2's cost model bounds it.
    #[test]
    fn test_disabled_operator() {
        let program = "(modpow (q . 2) (q . 10) (q . 1000))";

        assert!(run_default(program).is_err());
        assert!(run(program, ClvkFlags::empty()).is_ok());
        assert!(run(program, hard_fork2_flags()).is_ok());
    }

    /// `CANONICAL_INTS` (soft fork 9) rejects the `softfork` operator's cost and extension
    /// arguments if they have redundant leading zeros. A non-canonical cost fails the puzzle.
    /// Outside of mempool mode, a non-canonical extension makes the `softfork` call a no-op, as an
    /// unknown extension would, so the guarded program isn't run.
    #[test]
    fn test_non_canonical_int() {
        let program = "(q . 0)";
        let cost = softfork_cost(program);

        let mut allocator = Allocator::new();
        let cost_atom = allocator.new_number(cost.into()).expect("number");
        let padded = format!("0x00{}", hex::encode(allocator.atom(cost_atom)));

        let canonical = softfork(&cost.to_string(), "1", program);
        let padded_cost = softfork(&padded, "1", program);

        assert!(run_default(&canonical).is_ok());
        assert!(run_default(&padded_cost).is_err());
        assert!(run(&padded_cost, ClvkFlags::empty()).is_ok());

        // The guarded program raises, so it fails whenever it runs.
        let padded_extension = softfork(&cost.to_string(), "0x0001", "(x)");

        assert!(run_default(&padded_extension).is_ok());
        assert!(run(&padded_extension, default_clvk_flags() | MEMPOOL_MODE).is_err());
        assert!(run(&padded_extension, ClvkFlags::empty()).is_err());
    }

    /// `LIMITS` (soft fork 9) limits the size of operands to operators such as `/`.
    #[test]
    fn test_operand_limits() {
        let program = format!("(/ (q . 0x01{}) (q . 3))", "00".repeat(1024));

        assert!(run_default(&program).is_err());
        assert!(run(&program, ClvkFlags::empty()).is_ok());
        assert!(run(&program, hard_fork2_flags()).is_ok());
    }
}
