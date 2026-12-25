#![allow(clippy::too_many_arguments)]

use binky::{FromRust, Pyo3Context};
use num_bigint::BigInt;
use pyo3::{
    exceptions::{PyTypeError, PyValueError},
    prelude::*,
    types::{PyList, PyNone, PyTuple},
};

binky_macro::binky_pyo3!("bindings.json");

#[pymethods]
impl Clvk {
    pub fn alloc(&self, value: Bound<'_, PyAny>) -> PyResult<Program> {
        Ok(Program::from_rust(alloc(&self.0, value, 0)?, &Pyo3Context)?)
    }
}

/// Limits how deeply nested lists and tuples can be, so that deep or cyclic
/// values result in an error rather than overflowing the stack.
const MAX_ALLOC_DEPTH: usize = 512;

fn alloc(
    clvk: &chik_sdk_bindings::Clvk,
    value: Bound<'_, PyAny>,
    depth: usize,
) -> PyResult<chik_sdk_bindings::Program> {
    if let Some(value) = extract_clvk_type(&value) {
        return Ok(match value {
            ClvkType::Program(value) => value.0,
            ClvkType::Pair(value) => clvk.pair(value.0.first, value.0.rest)?,
            ClvkType::CurriedProgram(value) => value.0.program.curry(value.0.args.clone())?,
            ClvkType::PublicKey(value) => clvk.atom(value.to_bytes()?.into())?,
            ClvkType::Signature(value) => clvk.atom(value.to_bytes()?.into())?,
            ClvkType::K1PublicKey(value) => clvk.atom(value.to_bytes()?.into())?,
            ClvkType::K1Signature(value) => clvk.atom(value.to_bytes()?.into())?,
            ClvkType::R1PublicKey(value) => clvk.atom(value.to_bytes()?.into())?,
            ClvkType::R1Signature(value) => clvk.atom(value.to_bytes()?.into())?,
            ClvkType::Remark(value) => clvk.remark(value.0.rest)?,
            ClvkType::AggSigParent(value) => {
                clvk.agg_sig_parent(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigPuzzle(value) => {
                clvk.agg_sig_puzzle(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigAmount(value) => {
                clvk.agg_sig_amount(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigPuzzleAmount(value) => {
                clvk.agg_sig_puzzle_amount(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigParentAmount(value) => {
                clvk.agg_sig_parent_amount(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigParentPuzzle(value) => {
                clvk.agg_sig_parent_puzzle(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigUnsafe(value) => {
                clvk.agg_sig_unsafe(value.0.public_key, value.0.message)?
            }
            ClvkType::AggSigMe(value) => clvk.agg_sig_me(value.0.public_key, value.0.message)?,
            ClvkType::CreateCoin(value) => {
                clvk.create_coin(value.0.puzzle_hash, value.0.amount, value.0.memos)?
            }
            ClvkType::ReserveFee(value) => clvk.reserve_fee(value.0.amount)?,
            ClvkType::CreateCoinAnnouncement(value) => {
                clvk.create_coin_announcement(value.0.message)?
            }
            ClvkType::CreatePuzzleAnnouncement(value) => {
                clvk.create_puzzle_announcement(value.0.message)?
            }
            ClvkType::AssertCoinAnnouncement(value) => {
                clvk.assert_coin_announcement(value.0.announcement_id)?
            }
            ClvkType::AssertPuzzleAnnouncement(value) => {
                clvk.assert_puzzle_announcement(value.0.announcement_id)?
            }
            ClvkType::AssertConcurrentSpend(value) => {
                clvk.assert_concurrent_spend(value.0.coin_id)?
            }
            ClvkType::AssertConcurrentPuzzle(value) => {
                clvk.assert_concurrent_puzzle(value.0.puzzle_hash)?
            }
            ClvkType::AssertSecondsRelative(value) => {
                clvk.assert_seconds_relative(value.0.seconds)?
            }
            ClvkType::AssertSecondsAbsolute(value) => {
                clvk.assert_seconds_absolute(value.0.seconds)?
            }
            ClvkType::AssertHeightRelative(value) => clvk.assert_height_relative(value.0.height)?,
            ClvkType::AssertHeightAbsolute(value) => clvk.assert_height_absolute(value.0.height)?,
            ClvkType::AssertBeforeSecondsRelative(value) => {
                clvk.assert_before_seconds_relative(value.0.seconds)?
            }
            ClvkType::AssertBeforeSecondsAbsolute(value) => {
                clvk.assert_before_seconds_absolute(value.0.seconds)?
            }
            ClvkType::AssertBeforeHeightRelative(value) => {
                clvk.assert_before_height_relative(value.0.height)?
            }
            ClvkType::AssertBeforeHeightAbsolute(value) => {
                clvk.assert_before_height_absolute(value.0.height)?
            }
            ClvkType::AssertMyCoinId(value) => clvk.assert_my_coin_id(value.0.coin_id)?,
            ClvkType::AssertMyParentId(value) => clvk.assert_my_parent_id(value.0.parent_id)?,
            ClvkType::AssertMyPuzzleHash(value) => {
                clvk.assert_my_puzzle_hash(value.0.puzzle_hash)?
            }
            ClvkType::AssertMyAmount(value) => clvk.assert_my_amount(value.0.amount)?,
            ClvkType::AssertMyBirthSeconds(value) => {
                clvk.assert_my_birth_seconds(value.0.seconds)?
            }
            ClvkType::AssertMyBirthHeight(value) => clvk.assert_my_birth_height(value.0.height)?,
            ClvkType::AssertEphemeral(_value) => clvk.assert_ephemeral()?,
            ClvkType::SendMessage(value) => {
                clvk.send_message(value.0.mode, value.0.message, value.0.data)?
            }
            ClvkType::ReceiveMessage(value) => {
                clvk.receive_message(value.0.mode, value.0.message, value.0.data)?
            }
            ClvkType::Softfork(value) => clvk.softfork(value.0.cost, value.0.rest)?,
            ClvkType::MeltSingleton(value) => clvk.melt_singleton(value.0.puzzle_hash)?,
            ClvkType::TransferNft(value) => clvk.transfer_nft(
                value.0.launcher_id,
                value.0.trade_prices.clone(),
                value.0.singleton_inner_puzzle_hash,
            )?,
            ClvkType::RunCatTail(value) => clvk.run_cat_tail(
                value.0.puzzle_hash,
                value.0.program.clone(),
                value.0.solution.clone(),
            )?,
            ClvkType::UpdateNftMetadata(value) => clvk.update_nft_metadata(
                value.0.updater_puzzle_reveal.clone(),
                value.0.updater_solution.clone(),
            )?,
            ClvkType::UpdateDatastoreMerkleRoot(value) => {
                clvk.update_datastore_merkle_root(value.0.new_merkle_root, value.0.memos.clone())?
            }
            ClvkType::NftMetadata(value) => clvk.nft_metadata(value.0.clone())?,
            ClvkType::HandleNftMetadata(value) => clvk.handle_nft_metadata(value.0.clone())?,
            ClvkType::MipsMemo(value) => clvk.mips_memo(value.0.clone())?,
            ClvkType::InnerPuzzleMemo(value) => clvk.inner_puzzle_memo(value.0.clone())?,
            ClvkType::RestrictionMemo(value) => clvk.restriction_memo(value.0.clone())?,
            ClvkType::WrapperMemo(value) => clvk.wrapper_memo(value.0.clone())?,
            ClvkType::Force1of2RestrictedVariableMemo(value) => {
                clvk.force_1_of_2_restricted_variable_memo(value.0.clone())?
            }
            ClvkType::MemoKind(value) => clvk.memo_kind(value.0.clone())?,
            ClvkType::MemberMemo(value) => clvk.member_memo(value.0.clone())?,
            ClvkType::MofNMemo(value) => clvk.m_of_n_memo(value.0.clone())?,
            ClvkType::OptionMetadata(value) => clvk.option_metadata(value.0)?,
            ClvkType::NotarizedPayment(value) => clvk.notarized_payment(value.0.clone())?,
            ClvkType::Payment(value) => clvk.payment(value.0.clone())?,
        });
    }

    if let Ok(_value) = value.cast::<PyNone>() {
        Ok(clvk.nil()?)
    } else if let Ok(value) = value.extract::<BigInt>() {
        Ok(clvk.int(value)?)
    } else if let Ok(value) = value.extract::<bool>() {
        Ok(clvk.bool(value)?)
    } else if let Ok(value) = value.extract::<String>() {
        Ok(clvk.string(value)?)
    } else if let Ok(value) = value.extract::<Vec<u8>>() {
        Ok(clvk.atom(value.into())?)
    } else if let Ok(value) = value.cast::<PyTuple>() {
        check_depth(depth)?;

        if value.len() != 2 {
            return PyResult::Err(PyErr::new::<PyTypeError, _>(
                "Expected a tuple with 2 items",
            ));
        }

        let first = alloc(clvk, value.get_item(0)?, depth + 1)?;
        let rest = alloc(clvk, value.get_item(1)?, depth + 1)?;

        Ok(clvk.pair(first, rest)?)
    } else if let Ok(value) = value.cast::<PyList>() {
        check_depth(depth)?;

        let mut list = Vec::new();

        for item in value.iter() {
            list.push(alloc(clvk, item, depth + 1)?);
        }

        Ok(clvk.list(list)?)
    } else {
        PyResult::Err(PyErr::new::<PyTypeError, _>("Unsupported CLVK value type"))
    }
}

fn check_depth(depth: usize) -> PyResult<()> {
    if depth >= MAX_ALLOC_DEPTH {
        return Err(PyErr::new::<PyValueError, _>(format!(
            "Nesting exceeds the maximum depth of {MAX_ALLOC_DEPTH}"
        )));
    }

    Ok(())
}
