use chik_protocol::{Bytes32, CoinSpend};
use chik_rue_lir::DebugDialect;
use chik_sdk_types::{Condition, default_clvk_flags, is_debug_dialect_enabled, tree_hash_ptr};
use clvk_traits::{FromClvk, ToClvk};
use clvkr::{Allocator, ChikDialect, dialect::Dialect, run_program};
use tracing::debug;

use crate::{
    AggSigConstants, RequiredBlsSignature, RequiredSecpSignature, SecpDialect, SignerError,
};

/// The maximum cost allowed when running a puzzle to calculate required signatures.
const MAX_COST: u64 = 11_000_000_000;

/// A signature that must be provided for a coin spend to be valid.
///
/// See the [crate-level documentation](crate) for an example that signs a spend.
#[derive(Debug, Clone)]
pub enum RequiredSignature {
    /// A BLS signature requested by an `AGG_SIG_*` condition, which is aggregated into the
    /// spend bundle's aggregated signature.
    Bls(RequiredBlsSignature),
    /// A secp signature checked by a `secp256k1_verify` or `secp256r1_verify` operator in the
    /// puzzle, which goes in the solution instead.
    Secp(RequiredSecpSignature),
}

impl RequiredSignature {
    /// Calculates the required signatures for a coin spend by running its puzzle with its
    /// solution.
    ///
    /// The BLS signatures come from the `AGG_SIG_*` conditions in the output, in order,
    /// followed by any secp signatures that were checked while the puzzle ran (see
    /// [`SecpDialect`](crate::SecpDialect)). Each condition is checked as described in
    /// [`RequiredBlsSignature::try_from_condition`], and conditions with the infinity public
    /// key are rejected with [`SignerError::InfinityPublicKey`].
    ///
    /// The puzzle reveal must hash to the coin's puzzle hash, otherwise
    /// [`SignerError::PuzzleHashMismatch`] is returned. This prevents a malicious
    /// spend from using a fake puzzle to request a signature that is valid for the real coin.
    ///
    /// # Example
    ///
    /// Sign a coin whose puzzle checks a secp256k1 signature passed in as its solution:
    ///
    /// ```
    /// use chik_protocol::{Bytes, Bytes32, Coin, CoinSpend, Program};
    /// use chik_sdk_signer::{AggSigConstants, RequiredSignature, SecpPublicKey};
    /// use chik_sdk_types::{TESTNET11_CONSTANTS, run_puzzle, tree_hash_ptr};
    /// use chik_secp::K1SecretKey;
    /// use clvk_traits::{FromClvk, ToClvk, clvk_list, clvk_quote};
    /// use clvkr::Allocator;
    ///
    /// let mut allocator = Allocator::new();
    /// let secret_key = K1SecretKey::from_bytes(&[1; 32])?;
    /// let message_hash = Bytes32::new([42; 32]);
    ///
    /// // (secp256k1_verify (q . public_key) (q . message_hash) 1), where 1 is the solution
    /// let secp256k1_verify = Bytes::new(vec![0x13, 0xd6, 0x1f, 0x00]);
    /// let puzzle = clvk_list!(
    ///     secp256k1_verify,
    ///     clvk_quote!(secret_key.public_key()),
    ///     clvk_quote!(message_hash),
    ///     1
    /// )
    /// .to_clvk(&mut allocator)?;
    /// let puzzle_reveal = Program::from_clvk(&allocator, puzzle)?;
    /// let puzzle_hash = tree_hash_ptr(&allocator, puzzle).into();
    /// let coin = Coin::new(Bytes32::new([0; 32]), puzzle_hash, 1);
    ///
    /// // Use a placeholder signature in the solution while calculating what to sign.
    /// let placeholder = Bytes::new(vec![0; 64]).to_clvk(&mut allocator)?;
    /// let coin_spend = CoinSpend::new(coin, puzzle_reveal, Program::from_clvk(&allocator, placeholder)?);
    ///
    /// let constants = AggSigConstants::from(&*TESTNET11_CONSTANTS);
    /// let required = RequiredSignature::from_coin_spend(&mut allocator, &coin_spend, &constants)?;
    ///
    /// let [RequiredSignature::Secp(required)] = required.as_slice() else {
    ///     panic!("expected a single secp signature");
    /// };
    /// assert_eq!(required.public_key, SecpPublicKey::K1(secret_key.public_key()));
    ///
    /// // Sign the hash and put the signature in the solution in place of the placeholder.
    /// let signature = secret_key.sign_prehashed(&required.message_hash)?;
    /// let solution = signature.to_clvk(&mut allocator)?;
    ///
    /// // The placeholder fails the signature check, but the real signature passes.
    /// assert!(run_puzzle(&mut allocator, puzzle, placeholder).is_err());
    /// assert!(run_puzzle(&mut allocator, puzzle, solution).is_ok());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn from_coin_spend(
        allocator: &mut Allocator,
        coin_spend: &CoinSpend,
        constants: &AggSigConstants,
    ) -> Result<Vec<Self>, SignerError> {
        if is_debug_dialect_enabled() {
            let dialect = DebugDialect::new(default_clvk_flags(), false);

            let result =
                Self::from_coin_spend_with_dialect(allocator, coin_spend, constants, &dialect);

            if result.is_err() {
                let coin_id = coin_spend.coin.coin_id();
                for item in dialect.log() {
                    debug!(%coin_id, srcloc = %item.srcloc, "{}", item.message);
                }
            }

            result
        } else {
            Self::from_coin_spend_with_dialect(
                allocator,
                coin_spend,
                constants,
                &ChikDialect::new(default_clvk_flags()),
            )
        }
    }

    fn from_coin_spend_with_dialect<D: Dialect>(
        allocator: &mut Allocator,
        coin_spend: &CoinSpend,
        constants: &AggSigConstants,
        dialect: &D,
    ) -> Result<Vec<Self>, SignerError> {
        let puzzle = coin_spend.puzzle_reveal.to_clvk(allocator)?;

        let puzzle_hash = Bytes32::from(tree_hash_ptr(allocator, puzzle));
        if puzzle_hash != coin_spend.coin.puzzle_hash {
            return Err(SignerError::PuzzleHashMismatch {
                expected: coin_spend.coin.puzzle_hash,
                found: puzzle_hash,
            });
        }

        let solution = coin_spend.solution.to_clvk(allocator)?;
        let dialect = SecpDialect::new(dialect);
        let output = run_program(allocator, &dialect, puzzle, solution, MAX_COST)?.1;
        let conditions = Vec::<Condition>::from_clvk(allocator, output)?;

        let mut result = Vec::new();

        for condition in conditions {
            let Some(agg_sig) = condition.into_agg_sig() else {
                continue;
            };

            if agg_sig.public_key.is_inf() {
                return Err(SignerError::InfinityPublicKey);
            }

            result.push(Self::Bls(RequiredBlsSignature::try_from_condition(
                &coin_spend.coin,
                agg_sig,
                constants,
            )?));
        }

        for item in dialect.collect() {
            result.push(Self::Secp(item));
        }

        Ok(result)
    }

    /// Calculates the required signatures for every coin spend in a transaction, in order.
    ///
    /// Aggregating signatures for all of the [`RequiredSignature::Bls`] items gives the
    /// aggregated signature for the spend bundle. Any [`RequiredSignature::Secp`] items must
    /// be signed separately and placed in the solutions instead.
    ///
    /// See [`RequiredSignature::from_coin_spend`] for the errors that can occur.
    pub fn from_coin_spends(
        allocator: &mut Allocator,
        coin_spends: &[CoinSpend],
        constants: &AggSigConstants,
    ) -> Result<Vec<Self>, SignerError> {
        let mut required_signatures = Vec::new();
        for coin_spend in coin_spends {
            required_signatures.extend(Self::from_coin_spend(allocator, coin_spend, constants)?);
        }
        Ok(required_signatures)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use chik_bls::{PublicKey, SecretKey, master_to_wallet_unhardened};
    use chik_protocol::{Bytes, Coin, Program};
    use chik_puzzle_types::DeriveSynthetic;
    use chik_sdk_types::{
        MAINNET_CONSTANTS,
        conditions::{AggSig, AggSigKind},
        consensus_flags,
    };
    use chik_secp::K1SecretKey;
    use clvk_traits::{clvk_list, clvk_quote};
    use clvk_utils::tree_hash;
    use clvkr::NodePtr;
    use hex_literal::hex;

    use crate::SecpPublicKey;

    const AGG_SIG_UNSAFE: u8 = 49;
    const AGG_SIG_ME: u8 = 50;
    const CREATE_COIN: u8 = 51;

    fn constants() -> AggSigConstants {
        AggSigConstants::from(&*MAINNET_CONSTANTS)
    }

    fn public_key() -> PublicKey {
        SecretKey::from_seed(&[7; 32]).public_key()
    }

    fn coin_spend(a: &Allocator, puzzle: NodePtr) -> CoinSpend {
        let puzzle_hash = tree_hash(a, puzzle).into();
        CoinSpend::new(
            Coin::new(Bytes32::from([1; 32]), puzzle_hash, 1),
            Program::from_clvk(a, puzzle).unwrap(),
            Program::default(),
        )
    }

    /// Runs the coin spend with both the debug dialect and release dialect,
    /// and checks that they agree.
    fn required(
        a: &mut Allocator,
        coin_spend: &CoinSpend,
    ) -> Result<Vec<RequiredSignature>, SignerError> {
        let release = RequiredSignature::from_coin_spend_with_dialect(
            a,
            coin_spend,
            &constants(),
            &ChikDialect::new(default_clvk_flags()),
        );
        let debug = RequiredSignature::from_coin_spend(a, coin_spend, &constants());
        assert_eq!(summarize(&release), summarize(&debug));
        debug
    }

    fn summarize(
        result: &Result<Vec<RequiredSignature>, SignerError>,
    ) -> Result<Vec<String>, String> {
        match result {
            Ok(required) => Ok(required
                .iter()
                .map(|item| match item {
                    RequiredSignature::Bls(bls) => {
                        format!("{:?} {}", bls.public_key, hex::encode(bls.message()))
                    }
                    RequiredSignature::Secp(secp) => {
                        format!("{:?} {}", secp.public_key, hex::encode(secp.message_hash))
                    }
                })
                .collect()),
            Err(error) => Err(error.to_string()),
        }
    }

    fn bls(required: &[RequiredSignature]) -> Vec<&RequiredBlsSignature> {
        required
            .iter()
            .filter_map(|item| match item {
                RequiredSignature::Bls(bls) => Some(bls),
                RequiredSignature::Secp(_) => None,
            })
            .collect()
    }

    fn quoted_conditions<T: ToClvk<Allocator>>(a: &mut Allocator, conditions: T) -> NodePtr {
        clvk_quote!(conditions).to_clvk(a).unwrap()
    }

    #[test]
    fn test_agg_sig_me_for_matching_puzzle() {
        let mut a = Allocator::new();
        let message = Bytes::from(vec![1, 2, 3]);
        let puzzle = quoted_conditions(
            &mut a,
            [clvk_list!(AGG_SIG_ME, public_key(), message.clone())],
        );
        let coin_spend = coin_spend(&a, puzzle);

        let required = required(&mut a, &coin_spend).unwrap();
        let bls = bls(&required);
        assert_eq!(required.len(), 1);
        assert_eq!(bls[0].public_key, public_key());
        assert_eq!(bls[0].raw_message, message);
        assert_eq!(bls[0].appended_info, coin_spend.coin.coin_id().to_vec());
        assert_eq!(bls[0].domain_string, Some(constants().me()));
    }

    #[test]
    fn test_ignores_non_agg_sig_conditions() {
        let mut a = Allocator::new();
        let puzzle = quoted_conditions(
            &mut a,
            (
                clvk_list!(CREATE_COIN, Bytes32::from([3; 32]), 1),
                (
                    clvk_list!(AGG_SIG_UNSAFE, public_key(), Bytes::from(vec![4])),
                    (),
                ),
            ),
        );
        let coin_spend = coin_spend(&a, puzzle);

        let required = required(&mut a, &coin_spend).unwrap();
        assert_eq!(required.len(), 1);
        assert_eq!(bls(&required)[0].message(), vec![4]);
    }

    #[test]
    fn test_rejects_fake_puzzle_reveal() {
        let mut a = Allocator::new();

        // The real coin is locked by a different puzzle
        let real_puzzle = quoted_conditions(&mut a, ());
        let real_coin = coin_spend(&a, real_puzzle).coin;

        // A fake puzzle requests an AGG_SIG_ME that would be valid for the real coin
        let fake_puzzle = quoted_conditions(
            &mut a,
            [clvk_list!(AGG_SIG_ME, public_key(), Bytes::from(vec![1]))],
        );
        let mut coin_spend = coin_spend(&a, fake_puzzle);
        let fake_puzzle_hash = coin_spend.coin.puzzle_hash;
        coin_spend.coin = real_coin;

        let result = required(&mut a, &coin_spend);
        assert!(matches!(
            result,
            Err(SignerError::PuzzleHashMismatch { expected, found })
                if expected == real_coin.puzzle_hash && found == fake_puzzle_hash
        ));
    }

    #[test]
    fn test_rejects_fake_puzzle_reveal_in_bundle() {
        let mut a = Allocator::new();
        let puzzle = quoted_conditions(
            &mut a,
            [clvk_list!(AGG_SIG_ME, public_key(), Bytes::from(vec![1]))],
        );
        let valid = coin_spend(&a, puzzle);
        let mut invalid = valid.clone();
        invalid.coin.puzzle_hash = Bytes32::from([0; 32]);

        assert_eq!(
            RequiredSignature::from_coin_spends(&mut a, std::slice::from_ref(&valid), &constants())
                .unwrap()
                .len(),
            1
        );
        assert!(matches!(
            RequiredSignature::from_coin_spends(&mut a, &[valid, invalid], &constants()),
            Err(SignerError::PuzzleHashMismatch { .. })
        ));
    }

    #[test]
    fn test_rejects_infinity_public_key() {
        let mut a = Allocator::new();
        let puzzle = quoted_conditions(
            &mut a,
            [clvk_list!(
                AGG_SIG_ME,
                PublicKey::default(),
                Bytes::from(vec![1])
            )],
        );
        let coin_spend = coin_spend(&a, puzzle);
        assert!(matches!(
            required(&mut a, &coin_spend),
            Err(SignerError::InfinityPublicKey)
        ));
    }

    #[test]
    fn test_rejects_unsafe_message_with_additional_data() {
        let mut a = Allocator::new();

        // An AGG_SIG_UNSAFE that's equivalent to an AGG_SIG_ME on another coin
        let mut message = vec![1, 2, 3];
        message.extend([5; 32]);
        message.extend(constants().me().to_bytes());

        let puzzle = quoted_conditions(
            &mut a,
            [clvk_list!(
                AGG_SIG_UNSAFE,
                public_key(),
                Bytes::from(message)
            )],
        );
        let coin_spend = coin_spend(&a, puzzle);
        assert!(matches!(
            required(&mut a, &coin_spend),
            Err(SignerError::UnsafeMessageHasAdditionalData)
        ));
    }

    #[test]
    fn test_rejects_long_message() {
        let mut a = Allocator::new();
        let puzzle = quoted_conditions(
            &mut a,
            [clvk_list!(
                AGG_SIG_ME,
                public_key(),
                Bytes::from(vec![0; 1025])
            )],
        );
        let coin_spend = coin_spend(&a, puzzle);
        assert!(matches!(
            required(&mut a, &coin_spend),
            Err(SignerError::AggSigMessageTooLong(1025))
        ));
    }

    /// `keccak256` is only available outside of the softfork guard from hard fork 2, so the
    /// message it computes isn't the one signed before then.
    #[test]
    fn test_keccak_outside_guard() {
        let mut a = Allocator::new();

        // (c (c (q . 50) (c (q . pk) (c (keccak256 (q . "abc")) ()))) ())
        let puzzle = clvk_list!(
            4,
            clvk_list!(
                4,
                clvk_quote!(AGG_SIG_ME),
                clvk_list!(
                    4,
                    clvk_quote!(public_key()),
                    clvk_list!(
                        4,
                        clvk_list!(62, clvk_quote!(Bytes::from(b"abc".to_vec()))),
                        ()
                    )
                )
            ),
            ()
        )
        .to_clvk(&mut a)
        .unwrap();
        let coin_spend = coin_spend(&a, puzzle);

        let keccak_abc = hex!("4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45");

        // Before hard fork 2, the operator is unknown outside the guard and returns nil.
        let required = required(&mut a, &coin_spend).unwrap();
        assert!(bls(&required)[0].raw_message.is_empty());

        let flags = consensus_flags(
            &MAINNET_CONSTANTS,
            Some(MAINNET_CONSTANTS.hard_fork2_height),
        )
        .to_clvk_flags();
        let required = RequiredSignature::from_coin_spend_with_dialect(
            &mut a,
            &coin_spend,
            &constants(),
            &ChikDialect::new(flags),
        )
        .unwrap();
        assert_eq!(bls(&required)[0].raw_message.as_ref(), keccak_abc);
    }

    fn secp_puzzle(a: &mut Allocator, message_hash: [u8; 32]) -> (NodePtr, SecpPublicKey) {
        let public_key = K1SecretKey::from_bytes(&[3; 32]).unwrap().public_key();
        let verify = clvk_list!(
            Bytes::from(vec![0x13, 0xd6, 0x1f, 0x00]),
            clvk_quote!(public_key),
            clvk_quote!(Bytes32::from(message_hash)),
            clvk_quote!(Bytes::from(vec![0; 64]))
        );
        // (i (secp256k1_verify ...) (q . ()) (q . ()))
        let puzzle = clvk_list!(3, verify, clvk_quote!(()), clvk_quote!(()))
            .to_clvk(a)
            .unwrap();
        (puzzle, SecpPublicKey::K1(public_key))
    }

    #[test]
    fn test_secp_signature_collected() {
        let mut a = Allocator::new();
        let (puzzle, public_key) = secp_puzzle(&mut a, [42; 32]);
        let coin_spend = coin_spend(&a, puzzle);

        let required = required(&mut a, &coin_spend).unwrap();
        assert_eq!(required.len(), 1);
        let RequiredSignature::Secp(secp) = required[0] else {
            panic!("expected a secp signature");
        };
        assert_eq!(secp.public_key, public_key);
        assert_eq!(secp.message_hash, [42; 32]);
    }

    #[test]
    fn test_secp_rejects_fake_puzzle_reveal() {
        let mut a = Allocator::new();

        // A fake puzzle can't request a secp signature over an arbitrary hash for a real coin
        let (real_puzzle, _) = secp_puzzle(&mut a, [1; 32]);
        let real_coin = coin_spend(&a, real_puzzle).coin;
        let (fake_puzzle, _) = secp_puzzle(&mut a, [2; 32]);
        let mut coin_spend = coin_spend(&a, fake_puzzle);
        coin_spend.coin = real_coin;

        assert!(matches!(
            required(&mut a, &coin_spend),
            Err(SignerError::PuzzleHashMismatch { .. })
        ));
    }

    #[test]
    fn test_messages() {
        let coin = Coin::new(Bytes32::from([1; 32]), Bytes32::from([2; 32]), 3);

        let root_sk = SecretKey::from_bytes(&hex!(
            "1b72f8ed55860ea5441729c8e36ce1d6f4c8be9bbcf658502a7a0169f55638b9"
        ))
        .unwrap();
        let public_key = master_to_wallet_unhardened(&root_sk.public_key(), 0).derive_synthetic();

        let message: Bytes = vec![1, 2, 3].into();

        macro_rules! condition {
            ($variant:ident) => {
                AggSig {
                    kind: AggSigKind::$variant,
                    public_key: public_key.clone(),
                    message: message.clone(),
                }
            };
        }

        // The additional data below is derived from Chik's `agg_sig_me`, as
        // sha256(agg_sig_me || opcode), so it changes with the network.
        let cases = vec![
            (
                condition!(Me),
                hex::encode(coin.coin_id()),
                Some(hex::encode(MAINNET_CONSTANTS.agg_sig_me_additional_data)),
            ),
            (condition!(Unsafe), String::new(), None),
            (
                condition!(Parent),
                "0101010101010101010101010101010101010101010101010101010101010101".to_string(),
                Some(
                    "b40b4987855d2e1f58dfebd7c051a7b26dbc3271b4d2c373dfe269405d3acb28".to_string(),
                ),
            ),
            (
                condition!(Puzzle),
                "0202020202020202020202020202020202020202020202020202020202020202".to_string(),
                Some(
                    "e5292be0bccf780890ac29dba649ddf0eb51d1e6abcf176420d52edbed93a63a".to_string(),
                ),
            ),
            (
                condition!(ParentPuzzle),
                "0101010101010101010101010101010101010101010101010101010101010101\
0202020202020202020202020202020202020202020202020202020202020202"
                    .to_string(),
                Some(
                    "cf0f5f05a4cfb22ad7af51aa0de936af79375d41a62a89ef417290cc44a6a781".to_string(),
                ),
            ),
            (
                condition!(Amount),
                "03".to_string(),
                Some(
                    "0c7bfa4d7810561c3a63f0b9a101318572f8387c868379506fe447fff21ec5ce".to_string(),
                ),
            ),
            (
                condition!(PuzzleAmount),
                "020202020202020202020202020202020202020202020202020202020202020203".to_string(),
                Some(
                    "723223694461c96764541c6a435768ad956f5e9313bac800dab46dc24b300ac7".to_string(),
                ),
            ),
            (
                condition!(ParentAmount),
                "010101010101010101010101010101010101010101010101010101010101010103".to_string(),
                Some(
                    "e5d5ae41ef3027e34fe5ca74e9a5a409d95157d60eb806e0954189a5d791ee03".to_string(),
                ),
            ),
        ];

        let constants = AggSigConstants::from(&*MAINNET_CONSTANTS);

        for (condition, appended_info, domain_string) in cases {
            let required = RequiredBlsSignature::from_condition(&coin, condition, &constants);

            assert_eq!(required.public_key, public_key);
            assert_eq!(required.raw_message, message);
            assert_eq!(hex::encode(&required.appended_info), appended_info);
            assert_eq!(required.domain_string.map(hex::encode), domain_string);

            let mut message = Vec::<u8>::new();
            message.extend(required.raw_message.as_ref());
            message.extend(&required.appended_info);
            if let Some(domain_string) = required.domain_string {
                message.extend(domain_string.to_bytes());
            }

            assert_eq!(hex::encode(message), hex::encode(required.message()));
        }
    }
}
