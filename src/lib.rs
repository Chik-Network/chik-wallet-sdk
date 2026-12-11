//! An unofficial SDK for building wallets and other applications on the
//! [Chik blockchain](https://chik.net).
//!
//! The SDK covers the full lifecycle of a transaction: building coin spends for the standard
//! puzzle, CATs, NFTs, DIDs, vaults, offers, and more, calculating and making the signatures
//! they need, testing them against a simulator, and submitting them to the network through a
//! full node peer or an RPC API. It is not a prebuilt wallet. For that, see
//! [Sage Wallet](https://github.com/Chik-Network/sage), which is built with this SDK.
//!
//! To learn more about developing on Chik and its coin set model, see
//! [xch.dev](https://xch.dev).
//!
//! # Crates
//!
//! This crate re-exports the crates that make up the SDK, so that they can be used through a
//! single dependency:
//!
//! | Module | Crate | Purpose |
//! | --- | --- | --- |
//! | [`driver`] | `chik-sdk-driver` | Building and parsing spends of puzzles, with [`SpendContext`](driver::SpendContext), layers such as [`StandardLayer`](driver::StandardLayer), and primitives such as [`Cat`](driver::Cat), [`Nft`](driver::Nft), [`Did`](driver::Did), and [`Offer`](driver::Offer). |
//! | [`types`] | `chik-sdk-types` | Conditions, puzzle argument and solution types, and consensus constants. |
//! | [`signer`] | `chik-sdk-signer` | Calculating the signatures a transaction needs with [`RequiredSignature`](signer::RequiredSignature). |
//! | [`test`](mod@test) | `chik-sdk-test` | An in-memory [`Simulator`](test::Simulator) for testing spends, and test key pairs. |
//! | [`client`] | `chik-sdk-client` | Connecting to full nodes with the wallet protocol through a [`Peer`](client::Peer). |
//! | [`coinset`] | `chik-sdk-coinset` | Calling the full node RPC API, such as [coinset.org](https://coinset.org), through [`ChikRpcClient`](coinset::ChikRpcClient). |
//! | [`daemon`] | `chik-sdk-daemon` | Connecting to the Chik daemon over its websocket. |
//! | [`utils`] | `chik-sdk-utils` | Addresses, coin selection, and hex parsing. |
//!
//! The lower level crates from Chik that the SDK is built on are re-exported as well:
//!
//! | Module | Crate | Purpose |
//! | --- | --- | --- |
//! | [`clvkr`] | `clvkr` | The CLVK runtime, including the [`Allocator`](clvkr::Allocator). |
//! | [`clvk_traits`] | `clvk-traits` | Converting Rust types to and from CLVK with [`ToClvk`](clvk_traits::ToClvk) and [`FromClvk`](clvk_traits::FromClvk). |
//! | [`clvk_utils`] | `clvk-utils` | Tree hashing and currying. |
//! | [`puzzles`] | `chik-puzzles` | The compiled bytecode and hashes of Chik's standard puzzles. |
//! | [`chik::protocol`] | `chik-protocol` | Core types such as [`Coin`](chik::protocol::Coin), [`CoinSpend`](chik::protocol::CoinSpend), and [`SpendBundle`](chik::protocol::SpendBundle), and the network protocol messages. |
//! | [`chik::bls`] | `chik-bls` | BLS keys and signatures. |
//! | [`chik::secp`] | `chik-secp` | secp256k1 and secp256r1 keys and signatures. |
//! | [`chik::puzzle_types`] | `chik-puzzle-types` | The curried arguments and solutions of Chik's standard puzzles. |
//! | [`chik::consensus`] | `chik-consensus` | Consensus constants and spend validation. |
//! | [`chik::traits`] | `chik-traits` | The [`Streamable`](chik::traits::Streamable) serialization format. |
//! | [`chik::sha2`] | `chik-sha2` | SHA-256 hashing. |
//! | [`chik::ssl`] | `chik-ssl` | TLS certificates for connecting to Chik services. |
//! | [`chik::serde`] | `chik-serde` | Serde helpers for Chik types. |
//!
//! # Prelude
//!
//! The [`prelude`] re-exports the most commonly used types and functions from all of these,
//! so most applications can start with:
//!
//! ```
//! use chik_wallet_sdk::prelude::*;
//! ```
//!
//! # Feature flags
//!
//! None of these are enabled by default.
//!
//! * `native-tls`: Enables connecting to peers, full node RPC servers, and the daemon using the
//!   platform's TLS library.
//! * `rustls`: The same as `native-tls`, but uses `rustls` instead.
//! * `chip-0008`: Enables the `SplitterLayer` from CHIP-0008, which divides a coin between the
//!   recipients of a fixed payout scheme.
//! * `chip-0021`: Enables NFT fusion from CHIP-0021, with the `Fusion` primitive, which swaps the
//!   NFTs on one side for the NFTs on the other.
//! * `chip-0035`: Enables the data layer store primitives from CHIP-0035, such as `Datastore`.
//! * `chip-0037`: Enables the `P2ControllerPuzzleLayer` and `P2Eip712MessageLayer` puzzle layers
//!   from CHIP-0037.
//! * `chip-0052`: Enables partial offers from CHIP-0052, such as `PartialOfferBundle`, which can
//!   be filled in parts at a fixed price.
//! * `pooling`: Enables plot NFTs for pooling, with the `PlotNft` primitive, which can self pool,
//!   join and leave pools, and claim pool rewards.
//! * `action-layer`: Enables the action layer and the primitives built on it, such as
//!   `RewardDistributor` and `CatalogRegistry`. This also enables `chip-0035`.
//! * `auction`: Enables English auctions for NFTs, with the `Auction` primitive. This also enables
//!   `action-layer`.
//! * `offer-compression`: Enables compressing and encoding offers as `offer1...` strings, with
//!   functions such as `encode_offer` and `decode_offer`. With `chip-0052`, this also encodes
//!   partial offers as `partial1...` strings.
//! * `peer-simulator`: Enables `PeerSimulator`, a local full node that a [`Peer`](client::Peer)
//!   can connect to in tests.
//!
//! # Quick start
//!
//! Send XCH from one key to another in the [`Simulator`](test::Simulator), signing the
//! transaction the same way you would for a real network:
//!
//! ```
//! use chik_wallet_sdk::chik::bls::sign;
//! use chik_wallet_sdk::prelude::*;
//!
//! let mut sim = Simulator::new();
//! let mut ctx = SpendContext::new();
//!
//! // Alice has a key with a coin worth 1,000 mojos, locked with the standard puzzle.
//! let alice = sim.bls(1_000);
//! let alice_p2 = StandardLayer::new(alice.pk);
//!
//! // Bob gave Alice his address.
//! let bob_address = Address::new(Bytes32::new([1; 32]), "txch".to_string()).encode()?;
//! let bob_puzzle_hash = Address::decode(&bob_address)?.expect_prefix("txch")?;
//!
//! // Send 300 mojos to Bob, pay a 50 mojo fee, and send the change back to Alice.
//! // The hints let wallets find the coins by puzzle hash.
//! let bob_hint = ctx.hint(bob_puzzle_hash)?;
//! let alice_hint = ctx.hint(alice.puzzle_hash)?;
//!
//! alice_p2.spend(
//!     &mut ctx,
//!     alice.coin,
//!     Conditions::new()
//!         .create_coin(bob_puzzle_hash, 300, bob_hint)
//!         .create_coin(alice.puzzle_hash, 650, alice_hint)
//!         .reserve_fee(50),
//! )?;
//!
//! let coin_spends = ctx.take();
//!
//! // Calculate the required signatures, and sign each of them with Alice's key.
//! let mut allocator = Allocator::new();
//! let constants = AggSigConstants::from(&*TESTNET11_CONSTANTS);
//! let required = RequiredSignature::from_coin_spends(&mut allocator, &coin_spends, &constants)?;
//!
//! let mut signature = Signature::default();
//!
//! for required in required {
//!     let RequiredSignature::Bls(required) = required else {
//!         unreachable!("the standard puzzle only uses BLS signatures");
//!     };
//!     assert_eq!(required.public_key, alice.pk);
//!     signature += &sign(&alice.sk, required.message());
//! }
//!
//! // On a real network, this spend bundle would be submitted to a peer or an RPC API.
//! sim.new_transaction(SpendBundle::new(coin_spends, signature))?;
//!
//! let bob_coins = sim.unspent_coins(bob_puzzle_hash, false);
//! assert_eq!(bob_coins.len(), 1);
//! assert_eq!(bob_coins[0].amount, 300);
//! # Ok::<(), anyhow::Error>(())
//! ```
//!
//! Issue a CAT, and let the simulator sign the transaction:
//!
//! ```
//! use chik_wallet_sdk::prelude::*;
//!
//! let mut sim = Simulator::new();
//! let mut ctx = SpendContext::new();
//!
//! let alice = sim.bls(1_000);
//! let alice_p2 = StandardLayer::new(alice.pk);
//!
//! // Issue 1,000 mojos of a new CAT to Alice. Its asset id is derived from Alice's coin id,
//! // so no more of it can ever be issued.
//! let hint = ctx.hint(alice.puzzle_hash)?;
//! let (issue_cat, cats) = Cat::single_issuance(
//!     &mut ctx,
//!     alice.coin.coin_id(),
//!     None,
//!     1_000,
//!     Conditions::new().create_coin(alice.puzzle_hash, 1_000, hint),
//! )?;
//! alice_p2.spend(&mut ctx, alice.coin, issue_cat)?;
//!
//! sim.spend_coins(ctx.take(), &[alice.sk])?;
//!
//! let cat = cats[0];
//! assert_eq!(cat.coin.amount, 1_000);
//! assert_eq!(cat.info.p2_puzzle_hash, alice.puzzle_hash);
//! assert!(sim.coin_state(cat.coin.coin_id()).is_some_and(|state| state.spent_height.is_none()));
//! # Ok::<(), anyhow::Error>(())
//! ```

#![cfg_attr(not(test), warn(missing_docs))]

pub mod prelude;

/// Connecting to full nodes using the wallet protocol. Re-export of `chik-sdk-client`.
pub use chik_sdk_client as client;
/// A client for the full node RPC API, such as coinset.org. Re-export of `chik-sdk-coinset`.
pub use chik_sdk_coinset as coinset;
/// A websocket client for the Chik daemon. Re-export of `chik-sdk-daemon`.
pub use chik_sdk_daemon as daemon;
/// Building and parsing spends of Chik puzzles. Re-export of `chik-sdk-driver`.
pub use chik_sdk_driver as driver;
/// Calculating the signatures required by coin spends. Re-export of `chik-sdk-signer`.
pub use chik_sdk_signer as signer;
/// A blockchain simulator and helpers for testing spends. Re-export of `chik-sdk-test`.
pub use chik_sdk_test as test;
/// Conditions, puzzle types, and consensus constants. Re-export of `chik-sdk-types`.
pub use chik_sdk_types as types;
/// Addresses, coin selection, and hex parsing. Re-export of `chik-sdk-utils`.
pub use chik_sdk_utils as utils;

/// The compiled bytecode and tree hashes of Chik's standard puzzles. Re-export of
/// `chik-puzzles`.
pub use chik_puzzles as puzzles;
/// Converting Rust types to and from CLVK. Re-export of `clvk-traits`.
pub use clvk_traits;
/// Tree hashing and currying of CLVK programs. Re-export of `clvk-utils`.
pub use clvk_utils;
/// The CLVK runtime. Re-export of `clvkr`.
pub use clvkr;

/// Re-exports of the crates from Chik's `chik_rs` repository that the SDK is built on.
pub mod chik {
    /// BLS keys and signatures. Re-export of `chik-bls`.
    pub use chik_bls as bls;
    /// Consensus constants and spend validation. Re-export of `chik-consensus`.
    pub use chik_consensus as consensus;
    /// Core blockchain types and network protocol messages. Re-export of `chik-protocol`.
    pub use chik_protocol as protocol;
    /// Curried arguments and solutions of Chik's standard puzzles. Re-export of
    /// `chik-puzzle-types`.
    pub use chik_puzzle_types as puzzle_types;
    /// secp256k1 and secp256r1 keys and signatures. Re-export of `chik-secp`.
    pub use chik_secp as secp;
    /// Serde helpers for Chik types. Re-export of `chik-serde`.
    pub use chik_serde as serde;
    /// SHA-256 hashing. Re-export of `chik-sha2`.
    pub use chik_sha2 as sha2;
    /// TLS certificates for connecting to Chik services. Re-export of `chik-ssl`.
    pub use chik_ssl as ssl;
    /// The `Streamable` serialization format. Re-export of `chik-traits`.
    pub use chik_traits as traits;
}
