use binky::Result;
use chik_protocol::Bytes32;
use chik_sdk_driver::{Bulletin, BulletinLayer};
use clvk_traits::ToClvk;
use clvk_utils::{ToTreeHash, TreeHash};

use crate::{Clvk, Program, Puzzle, Spend};

pub trait BulletinExt {
    fn conditions(&self, clvk: Clvk) -> Result<Vec<Program>>;
    fn spend(&self, spend: Spend) -> Result<()>;
}

impl BulletinExt for Bulletin {
    fn conditions(&self, clvk: Clvk) -> Result<Vec<Program>> {
        let mut ctx = clvk.0.lock().unwrap();

        let conditions = self.conditions(&mut ctx)?;

        let mut programs = Vec::new();

        for condition in conditions {
            let ptr = condition.to_clvk(&mut ctx)?;
            programs.push(Program(clvk.0.clone(), ptr));
        }

        Ok(programs)
    }

    fn spend(&self, spend: Spend) -> Result<()> {
        let mut ctx = spend.puzzle.0.lock().unwrap();

        self.spend(
            &mut ctx,
            chik_sdk_driver::Spend::new(spend.puzzle.1, spend.solution.1),
        )?;

        Ok(())
    }
}

#[derive(Clone)]
pub struct CreatedBulletin {
    pub bulletin: Bulletin,
    pub parent_conditions: Vec<Program>,
}

pub fn bulletin_puzzle_hash(hidden_puzzle_hash: Bytes32) -> Result<Bytes32> {
    Ok(BulletinLayer::new(TreeHash::from(hidden_puzzle_hash))
        .tree_hash()
        .into())
}

#[derive(Clone)]
pub struct ParsedBulletin {
    pub bulletin: Bulletin,
    pub p2_puzzle: Puzzle,
    pub p2_solution: Program,
}
