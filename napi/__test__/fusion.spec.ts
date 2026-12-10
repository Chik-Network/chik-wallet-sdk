import test from "ava";

import {
  AssetInfo,
  Clvk,
  Constants,
  Fusion,
  fusionHint,
  FusionDirection,
  FusionUnlock,
  Nft,
  NftAssetInfo,
  NftMint,
  NotarizedPayment,
  Offer,
  Payment,
  RequestedPayments,
  Signature,
  Simulator,
  SpendBundle,
} from "../index.js";

function mintNft(
  sim: Simulator,
  clvk: Clvk,
  owner: ReturnType<Simulator["bls"]>,
): Nft {
  const coin = sim.newCoin(owner.puzzleHash, 1n);

  const {
    nfts: [nft],
    parentConditions,
  } = clvk.mintNfts(coin.coinId(), [
    new NftMint(
      clvk.nil(),
      Constants.nftMetadataUpdaterDefaultHash(),
      owner.puzzleHash,
      owner.puzzleHash,
      300,
      null,
    ),
  ]);

  clvk.spendStandardCoin(
    coin,
    owner.pk,
    clvk.delegatedSpend(parentConditions),
  );
  sim.spendCoins(clvk.coinSpends(), [owner.sk]);

  return nft;
}

/// Launches a fusion and locks side A, which belongs to the house.
function setup(sim: Simulator, clvk: Clvk) {
  const house = sim.bls(0n);
  const user = sim.bls(0n);

  const nftA = mintNft(sim, clvk, house);
  const nftB = mintNft(sim, clvk, user);

  const coin = sim.newCoin(house.puzzleHash, 1n);
  const { fusion, parentConditions } = clvk.launchFusion(
    coin.coinId(),
    [nftA.info.launcherId],
    [nftB.info.launcherId],
  );

  clvk.spendStandardCoin(
    coin,
    house.pk,
    clvk.delegatedSpend(parentConditions),
  );

  const locked = clvk.spendNft(
    nftA,
    clvk.standardSpend(
      house.pk,
      clvk.delegatedSpend(fusion.lockNftConditions(clvk, nftA)),
    ),
  );

  sim.spendCoins(clvk.coinSpends(), [house.sk]);

  return { house, user, fusion, nftA, nftB, locked };
}

/// The assertions that make a spend depend on the NFT being paid to the recipient.
function paymentAssertions(
  clvk: Clvk,
  nft: Nft,
  nonce: Uint8Array,
  recipient: Uint8Array,
) {
  const launcherId = nft.info.launcherId;

  const requestedPayments = new RequestedPayments(clvk);
  requestedPayments.addNft(
    launcherId,
    new NotarizedPayment(nonce, [
      new Payment(recipient, 1n, clvk.list([clvk.atom(recipient)])),
    ]),
  );

  const assetInfo = new AssetInfo(clvk);
  assetInfo.insertNft(
    launcherId,
    new NftAssetInfo(
      nft.info.metadata,
      nft.info.metadataUpdaterPuzzleHash,
      nft.info.royaltyPuzzleHash,
      nft.info.royaltyBasisPoints,
    ),
  );

  return requestedPayments.assertions(assetInfo);
}

/// Sends the NFT to the settlement puzzle, with the conditions that assert the requested payments.
function lockSettlement(
  clvk: Clvk,
  owner: ReturnType<Simulator["bls"]>,
  nft: Nft,
  extraConditions: ReturnType<Clvk["nil"]>[] = [],
): Nft {
  return clvk.spendNft(
    nft,
    clvk.standardSpend(
      owner.pk,
      clvk.delegatedSpend([
        clvk.createCoin(Constants.settlementPaymentHash(), 1n),
        clvk.transferNft(null, [], null),
        ...extraConditions,
      ]),
    ),
  );
}

test("fuses and defuses without an offer file", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const { user, fusion, nftB, locked } = setup(sim, clvk);

  t.deepEqual(locked.info.p2PuzzleHash, fusion.p2PuzzleHash());
  t.deepEqual(locked.info.currentOwner, null);

  // The launcher is hinted, and can be parsed to recover the fusion
  const launcherSpend = sim.coinSpend(fusion.launcherId)!;
  const parsedLauncher = Fusion.parseLauncher(
    launcherSpend.coin,
    clvk.deserialize(launcherSpend.solution),
  );
  t.deepEqual(parsedLauncher?.sideA, fusion.sideA);
  t.deepEqual(parsedLauncher?.sideB, fusion.sideB);
  t.deepEqual(parsedLauncher?.coin.coinId(), fusion.coin.coinId());
  t.deepEqual(
    sim.hintedCoins(fusionHint()).map((id) => Buffer.from(id)),
    [Buffer.from(fusion.launcherId)],
  );

  // Fuse side B into side A
  const nonce = new Uint8Array(32).fill(1);
  const settledB = lockSettlement(
    clvk,
    user,
    nftB,
    paymentAssertions(clvk, locked, nonce, user.puzzleHash),
  );
  const fused = fusion.swap(
    clvk,
    FusionDirection.Fuse,
    [settledB],
    [new FusionUnlock(locked, user.puzzleHash)],
    nonce,
  );
  sim.spendCoins(clvk.coinSpends(), [user.sk]);

  t.truthy(sim.coinState(fused.fusion.coin.coinId()));
  t.deepEqual(fused.unlocked[0].info.p2PuzzleHash, user.puzzleHash);
  t.deepEqual(fused.locked[0].info.p2PuzzleHash, fusion.p2PuzzleHash());
  t.truthy(sim.coinState(fused.unlocked[0].coin.coinId()));
  t.truthy(sim.coinState(fused.locked[0].coin.coinId()));

  const spend = sim.coinSpend(fusion.coin.coinId())!;
  const child = Fusion.parseChild(
    spend.coin,
    clvk.deserialize(spend.puzzleReveal),
    clvk.deserialize(spend.solution),
  );
  t.is(child?.direction, FusionDirection.Fuse);
  t.deepEqual(child?.fusion.coin.coinId(), fused.fusion.coin.coinId());

  // Defuse side A to get side B back
  const settledA = lockSettlement(
    clvk,
    user,
    fused.unlocked[0],
    paymentAssertions(clvk, fused.locked[0], nonce, user.puzzleHash),
  );
  const defused = fused.fusion.swap(
    clvk,
    FusionDirection.Defuse,
    [settledA],
    [new FusionUnlock(fused.locked[0], user.puzzleHash)],
    nonce,
  );
  sim.spendCoins(clvk.coinSpends(), [user.sk]);

  t.deepEqual(defused.unlocked[0].info.launcherId, nftB.info.launcherId);
  t.truthy(sim.coinState(defused.unlocked[0].coin.coinId()));
});

test("takes an offer of side B for side A", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const { user, fusion, nftA, nftB, locked } = setup(sim, clvk);

  const launcherId = locked.info.launcherId;
  const requestedPayments = new RequestedPayments(clvk);
  requestedPayments.addNft(
    launcherId,
    new NotarizedPayment(Offer.nonce([nftB.coin.coinId()]), [
      new Payment(
        user.puzzleHash,
        1n,
        clvk.list([clvk.atom(user.puzzleHash)]),
      ),
    ]),
  );

  const assetInfo = new AssetInfo(clvk);
  assetInfo.insertNft(
    launcherId,
    new NftAssetInfo(
      nftA.info.metadata,
      nftA.info.metadataUpdaterPuzzleHash,
      nftA.info.royaltyPuzzleHash,
      nftA.info.royaltyBasisPoints,
    ),
  );

  lockSettlement(clvk, user, nftB, requestedPayments.assertions(assetInfo));

  const offer = Offer.fromInputSpendBundle(
    clvk,
    new SpendBundle(clvk.coinSpends(), Signature.infinity()),
    requestedPayments,
    assetInfo,
  );

  const { fusion: next, unlocked } = fusion.takeOffer(offer, [locked]);

  sim.spendCoins(
    offer.take(new SpendBundle(clvk.coinSpends(), Signature.infinity()))
      .coinSpends,
    [user.sk],
  );

  t.truthy(sim.coinState(next.coin.coinId()));
  t.deepEqual(unlocked[0].info.p2PuzzleHash, user.puzzleHash);
  t.truthy(sim.coinState(unlocked[0].coin.coinId()));
});

test("rejects invalid fusions and swaps", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const { user, fusion, nftB, locked } = setup(sim, clvk);
  const launcherId = locked.info.launcherId;

  t.throws(() => clvk.launchFusion(fusion.launcherId, [], [launcherId]));
  t.throws(() => clvk.launchFusion(fusion.launcherId, [launcherId], []));
  t.throws(() =>
    clvk.launchFusion(fusion.launcherId, [launcherId], [launcherId]),
  );

  // The offered NFT must be in the settlement puzzle, and the other side must be locked
  t.throws(
    () =>
      fusion.swap(
        clvk,
        FusionDirection.Defuse,
        [locked],
        [new FusionUnlock(nftB, user.puzzleHash)],
        new Uint8Array(32),
      ),
    { message: /don't match the side/ },
  );

  // An unrelated NFT would be stuck if it was locked
  const other = mintNft(sim, clvk, user);
  t.throws(() => fusion.lockNftConditions(clvk, other));

  t.is(Constants.fusionSingletonHash().length, 32);
  t.is(Constants.p2FusionHash().length, 32);
});
