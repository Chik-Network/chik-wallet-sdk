#![allow(unsafe_code)]
#![allow(clippy::too_many_arguments)]
#![allow(clippy::should_implement_trait)]
#![allow(clippy::inherent_to_string)]
#![allow(clippy::needless_pass_by_value)]
#![allow(clippy::result_large_err)]

use std::sync::Arc;

use binky::{FromRust, UniffiContext};

uniffi::setup_scaffolding!("chikwalletsdk");

#[cfg(not(feature = "blocking"))]
binky_macro::binky_uniffi!("bindings.json");

#[cfg(feature = "blocking")]
binky_macro::binky_uniffi_blocking!("bindings.json");

#[uniffi::export]
impl Clvk {
    /// Allocates a value as a CLVK program.
    pub fn alloc(&self, value: ClvkType) -> Result<Arc<Program>, ChikError> {
        let clvk = <Self as binky::UniffiObject>::read(self).clone();
        let program = alloc(&clvk, value)?;
        Ok(FromRust::from_rust(program, &UniffiContext)?)
    }
}

fn alloc(
    clvk: &chik_sdk_bindings::Clvk,
    value: ClvkType,
) -> binky::Result<chik_sdk_bindings::Program> {
    let value = match value.into_value() {
        Ok(value) => value,
        Err(ClvkType::Nil) => return clvk.nil(),
        Err(ClvkType::Bool { value }) => return clvk.bool(value),
        Err(ClvkType::Int { value }) => return clvk.int(value.parse()?),
        Err(ClvkType::Atom { value }) => return clvk.atom(value.into()),
        Err(ClvkType::Text { value }) => return clvk.string(value),
        Err(_) => unreachable!("all class variants are converted by `into_value`"),
    };

    Ok(match value {
        ClvkValue::Program(value) => value,
        ClvkValue::Pair(value) => clvk.pair(value.first, value.rest)?,
        ClvkValue::CurriedProgram(value) => value.program.curry(value.args.clone())?,
        ClvkValue::PublicKey(value) => clvk.atom(value.to_bytes().to_vec().into())?,
        ClvkValue::Signature(value) => clvk.atom(value.to_bytes().to_vec().into())?,
        ClvkValue::K1PublicKey(value) => clvk.atom(value.to_bytes()?.into())?,
        ClvkValue::K1Signature(value) => clvk.atom(value.to_bytes()?.into())?,
        ClvkValue::R1PublicKey(value) => clvk.atom(value.to_bytes()?.into())?,
        ClvkValue::R1Signature(value) => clvk.atom(value.to_bytes()?.into())?,
        ClvkValue::Remark(value) => clvk.remark(value.rest)?,
        ClvkValue::AggSigParent(value) => clvk.agg_sig_parent(value.public_key, value.message)?,
        ClvkValue::AggSigPuzzle(value) => clvk.agg_sig_puzzle(value.public_key, value.message)?,
        ClvkValue::AggSigAmount(value) => clvk.agg_sig_amount(value.public_key, value.message)?,
        ClvkValue::AggSigPuzzleAmount(value) => {
            clvk.agg_sig_puzzle_amount(value.public_key, value.message)?
        }
        ClvkValue::AggSigParentAmount(value) => {
            clvk.agg_sig_parent_amount(value.public_key, value.message)?
        }
        ClvkValue::AggSigParentPuzzle(value) => {
            clvk.agg_sig_parent_puzzle(value.public_key, value.message)?
        }
        ClvkValue::AggSigUnsafe(value) => clvk.agg_sig_unsafe(value.public_key, value.message)?,
        ClvkValue::AggSigMe(value) => clvk.agg_sig_me(value.public_key, value.message)?,
        ClvkValue::CreateCoin(value) => {
            clvk.create_coin(value.puzzle_hash, value.amount, value.memos)?
        }
        ClvkValue::ReserveFee(value) => clvk.reserve_fee(value.amount)?,
        ClvkValue::CreateCoinAnnouncement(value) => clvk.create_coin_announcement(value.message)?,
        ClvkValue::CreatePuzzleAnnouncement(value) => {
            clvk.create_puzzle_announcement(value.message)?
        }
        ClvkValue::AssertCoinAnnouncement(value) => {
            clvk.assert_coin_announcement(value.announcement_id)?
        }
        ClvkValue::AssertPuzzleAnnouncement(value) => {
            clvk.assert_puzzle_announcement(value.announcement_id)?
        }
        ClvkValue::AssertConcurrentSpend(value) => clvk.assert_concurrent_spend(value.coin_id)?,
        ClvkValue::AssertConcurrentPuzzle(value) => {
            clvk.assert_concurrent_puzzle(value.puzzle_hash)?
        }
        ClvkValue::AssertSecondsRelative(value) => clvk.assert_seconds_relative(value.seconds)?,
        ClvkValue::AssertSecondsAbsolute(value) => clvk.assert_seconds_absolute(value.seconds)?,
        ClvkValue::AssertHeightRelative(value) => clvk.assert_height_relative(value.height)?,
        ClvkValue::AssertHeightAbsolute(value) => clvk.assert_height_absolute(value.height)?,
        ClvkValue::AssertBeforeSecondsRelative(value) => {
            clvk.assert_before_seconds_relative(value.seconds)?
        }
        ClvkValue::AssertBeforeSecondsAbsolute(value) => {
            clvk.assert_before_seconds_absolute(value.seconds)?
        }
        ClvkValue::AssertBeforeHeightRelative(value) => {
            clvk.assert_before_height_relative(value.height)?
        }
        ClvkValue::AssertBeforeHeightAbsolute(value) => {
            clvk.assert_before_height_absolute(value.height)?
        }
        ClvkValue::AssertMyCoinId(value) => clvk.assert_my_coin_id(value.coin_id)?,
        ClvkValue::AssertMyParentId(value) => clvk.assert_my_parent_id(value.parent_id)?,
        ClvkValue::AssertMyPuzzleHash(value) => clvk.assert_my_puzzle_hash(value.puzzle_hash)?,
        ClvkValue::AssertMyAmount(value) => clvk.assert_my_amount(value.amount)?,
        ClvkValue::AssertMyBirthSeconds(value) => clvk.assert_my_birth_seconds(value.seconds)?,
        ClvkValue::AssertMyBirthHeight(value) => clvk.assert_my_birth_height(value.height)?,
        ClvkValue::AssertEphemeral(_value) => clvk.assert_ephemeral()?,
        ClvkValue::SendMessage(value) => {
            clvk.send_message(value.mode, value.message, value.data)?
        }
        ClvkValue::ReceiveMessage(value) => {
            clvk.receive_message(value.mode, value.message, value.data)?
        }
        ClvkValue::Softfork(value) => clvk.softfork(value.cost, value.rest)?,
        ClvkValue::MeltSingleton(value) => clvk.melt_singleton(value.puzzle_hash)?,
        ClvkValue::TransferNft(value) => clvk.transfer_nft(
            value.launcher_id,
            value.trade_prices.clone(),
            value.singleton_inner_puzzle_hash,
        )?,
        ClvkValue::RunCatTail(value) => clvk.run_cat_tail(
            value.puzzle_hash,
            value.program.clone(),
            value.solution.clone(),
        )?,
        ClvkValue::UpdateNftMetadata(value) => clvk.update_nft_metadata(
            value.updater_puzzle_reveal.clone(),
            value.updater_solution.clone(),
        )?,
        ClvkValue::UpdateDatastoreMerkleRoot(value) => {
            clvk.update_datastore_merkle_root(value.new_merkle_root, value.memos.clone())?
        }
        ClvkValue::NftMetadata(value) => clvk.nft_metadata(value.clone())?,
        ClvkValue::HandleNftMetadata(value) => clvk.handle_nft_metadata(value.clone())?,
        ClvkValue::MipsMemo(value) => clvk.mips_memo(value.clone())?,
        ClvkValue::InnerPuzzleMemo(value) => clvk.inner_puzzle_memo(value.clone())?,
        ClvkValue::RestrictionMemo(value) => clvk.restriction_memo(value.clone())?,
        ClvkValue::WrapperMemo(value) => clvk.wrapper_memo(value.clone())?,
        ClvkValue::Force1of2RestrictedVariableMemo(value) => {
            clvk.force_1_of_2_restricted_variable_memo(value.clone())?
        }
        ClvkValue::MemoKind(value) => clvk.memo_kind(value.clone())?,
        ClvkValue::MemberMemo(value) => clvk.member_memo(value.clone())?,
        ClvkValue::MofNMemo(value) => clvk.m_of_n_memo(value.clone())?,
        ClvkValue::OptionMetadata(value) => clvk.option_metadata(value)?,
        ClvkValue::NotarizedPayment(value) => clvk.notarized_payment(value.clone())?,
        ClvkValue::Payment(value) => clvk.payment(value.clone())?,
    })
}
