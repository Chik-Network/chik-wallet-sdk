use chik_puzzle_types::offer::SettlementPaymentsSolution;
use chik_puzzles::SETTLEMENT_PAYMENT_HASH;
use chik_sdk_types::puzzles::SettlementPayment;
use clvk_traits::FromClvk;
use clvkr::{Allocator, NodePtr};

use crate::{DriverError, Layer, Puzzle, SpendContext};

/// The settlement [`Layer`] is the settlement payments puzzle, which is used to spend coins that
/// are part of an offer.
///
/// Anyone can spend a settlement coin. The solution is a list of notarized payments, and for each
/// one the puzzle creates the payment coins and a puzzle announcement of the payment's tree hash,
/// which the other side of the offer asserts. Unlike the other layers, it has no inner puzzle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettlementLayer;

impl Layer for SettlementLayer {
    type Solution = SettlementPaymentsSolution;

    fn construct_puzzle(&self, ctx: &mut SpendContext) -> Result<NodePtr, DriverError> {
        ctx.alloc_mod::<SettlementPayment>()
    }

    fn construct_solution(
        &self,
        ctx: &mut SpendContext,
        solution: Self::Solution,
    ) -> Result<NodePtr, DriverError> {
        ctx.alloc(&solution)
    }

    fn parse_puzzle(_allocator: &Allocator, puzzle: Puzzle) -> Result<Option<Self>, DriverError> {
        if puzzle.curried_puzzle_hash() != SETTLEMENT_PAYMENT_HASH.into() {
            return Ok(None);
        }
        Ok(Some(Self))
    }

    fn parse_solution(
        allocator: &Allocator,
        solution: NodePtr,
    ) -> Result<Self::Solution, DriverError> {
        Ok(FromClvk::from_clvk(allocator, solution)?)
    }
}
