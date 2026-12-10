use chik_puzzle_types::{EveProof, Proof};
use chik_sdk_types::Conditions;
use clvk_traits::ToClvk;
use clvk_utils::TreeHash;
use clvkr::Allocator;

use crate::{DriverError, Launcher, SpendContext, VaultInfo};

use super::Vault;

impl Launcher {
    /// Spends this launcher to create an eve [`Vault`] with the given custody hash.
    ///
    /// The `memos` are stored as the launcher solution's key value list. Returns the conditions that
    /// the launcher's parent must output, and the unspent eve [`Vault`].
    pub fn mint_vault<M>(
        self,
        ctx: &mut SpendContext,
        custody_hash: TreeHash,
        memos: M,
    ) -> Result<(Conditions, Vault), DriverError>
    where
        M: ToClvk<Allocator>,
    {
        let launcher_coin = self.coin();
        let (conditions, coin) = self.spend(ctx, custody_hash.into(), memos)?;
        let vault = Vault::new(
            coin,
            Proof::Eve(EveProof {
                parent_parent_coin_info: launcher_coin.parent_coin_info,
                parent_amount: launcher_coin.amount,
            }),
            VaultInfo::new(launcher_coin.coin_id(), custody_hash),
        );
        Ok((conditions, vault))
    }
}
