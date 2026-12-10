use binky::Result;
use chik_protocol::Bytes32;
use chik_sdk_driver::{SplitterLayer, SplitterPayout};
use chik_sdk_types::puzzles::SplitterShare;
use clvk_utils::ToTreeHash;

use crate::{Clvk, Program, Spend};

#[derive(Clone)]
pub struct Splitter(pub(crate) SplitterLayer);

impl Splitter {
    pub fn new(shares: Vec<SplitterShare>) -> Result<Self> {
        Ok(Self(SplitterLayer::new(shares)?))
    }

    pub fn shares(&self) -> Result<Vec<SplitterShare>> {
        Ok(self.0.shares().to_vec())
    }

    pub fn total_shares(&self) -> Result<u64> {
        Ok(self.0.total_shares())
    }

    pub fn puzzle_hash(&self) -> Result<Bytes32> {
        Ok(self.0.tree_hash().into())
    }

    pub fn payouts(&self, amount: u64) -> Result<Vec<SplitterPayout>> {
        Ok(self.0.payouts(amount))
    }

    /// The coin announcement made when the coin with the given ID is split.
    pub fn announcement_id(coin_id: Bytes32) -> Result<Bytes32> {
        Ok(SplitterLayer::announcement_id(coin_id))
    }

    /// The spend of the splitter puzzle for a coin of the given amount, which can be used with
    /// either `spend_coin` or `spend_cats`.
    pub fn inner_spend(&self, clvk: Clvk, amount: u64) -> Result<Spend> {
        let mut ctx = clvk.0.lock().unwrap();
        let spend = self.0.inner_spend(&mut ctx, amount)?;

        Ok(Spend {
            puzzle: Program(clvk.0.clone(), spend.puzzle),
            solution: Program(clvk.0.clone(), spend.solution),
        })
    }
}
