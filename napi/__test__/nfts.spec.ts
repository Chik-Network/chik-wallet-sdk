import test from "ava";

import {
  Clvk,
  Coin,
  Constants,
  CreatedDid,
  NftMint,
  PublicKey,
  Simulator,
  standardPuzzleHash,
} from "../index.js";

test("mints and transfers an nft", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(2n);

  // Create a DID
  const { did, parentConditions: didParentConditions } = createDid(
    clvk,
    alice.coin.coinId(),
    alice.pk,
  );

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend(
      didParentConditions.concat([clvk.createCoin(alice.puzzleHash, 0n)]),
    ),
  );

  // Mint an NFT
  const mintCoin = new Coin(alice.coin.coinId(), alice.puzzleHash, 0n);

  const {
    nfts: [nft],
    parentConditions: mintParentConditions,
  } = clvk.mintNfts(mintCoin.coinId(), [
    new NftMint(
      clvk.nil(),
      Constants.nftMetadataUpdaterDefaultHash(),
      alice.puzzleHash,
      alice.puzzleHash,
      300,
      null,
    ),
  ]);

  clvk.spendStandardCoin(
    mintCoin,
    alice.pk,
    clvk.delegatedSpend(mintParentConditions),
  );

  // Assign the NFT to the DID by spending both
  clvk.spendNft(
    nft,
    clvk.standardSpend(
      alice.pk,
      clvk.delegatedSpend([
        clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
        clvk.transferNft(did.info.launcherId, [], did.info.innerPuzzleHash()),
      ]),
    ),
  );

  clvk.spendDid(
    did,
    clvk.standardSpend(
      alice.pk,
      clvk.delegatedSpend([
        clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
        clvk.createPuzzleAnnouncement(nft.info.launcherId),
      ]),
    ),
  );

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  t.true(true);
});

test("mints 5 nfts", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(6n);

  // Create a DID
  const { did, parentConditions: didParentConditions } = createDid(
    clvk,
    alice.coin.coinId(),
    alice.pk,
  );

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend(
      didParentConditions.concat([clvk.createCoin(alice.puzzleHash, 0n)]),
    ),
  );

  // Mint 5 NFTs
  const mintCoin = new Coin(alice.coin.coinId(), alice.puzzleHash, 0n);

  const { nfts, parentConditions: mintParentConditions } = clvk.mintNfts(
    mintCoin.coinId(),
    Array.from(
      { length: 5 },
      () =>
        new NftMint(
          clvk.nil(),
          Constants.nftMetadataUpdaterDefaultHash(),
          alice.puzzleHash,
          alice.puzzleHash,
          300,
          null,
        ),
    ),
  );

  clvk.spendStandardCoin(
    mintCoin,
    alice.pk,
    clvk.delegatedSpend(mintParentConditions),
  );

  // Transfer all of the NFTs to the same p2 puzzle hash
  for (const nft of nfts) {
    clvk.spendNft(
      nft,
      clvk.standardSpend(
        alice.pk,
        clvk.delegatedSpend([
          clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
        ]),
      ),
    );
  }

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  t.true(true);
});

function createDid(
  clvk: Clvk,
  parentCoinId: Buffer,
  pk: PublicKey,
): CreatedDid {
  const p2PuzzleHash = standardPuzzleHash(pk);
  const eveDid = clvk.createEveDid(parentCoinId, p2PuzzleHash);

  clvk.spendDid(
    eveDid.did,
    clvk.standardSpend(
      pk,
      clvk.delegatedSpend([
        clvk.createCoin(
          eveDid.did.info.innerPuzzleHash(),
          1n,
          clvk.alloc([p2PuzzleHash]),
        ),
      ]),
    ),
  );

  return new CreatedDid(
    eveDid.did.child(p2PuzzleHash, eveDid.did.info.metadata),
    eveDid.parentConditions,
  );
}
