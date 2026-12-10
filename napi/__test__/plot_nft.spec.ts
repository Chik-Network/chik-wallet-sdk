import test from "ava";

import {
  BlsPair,
  Clvk,
  Coin,
  Constants,
  PlotNft,
  PoolSingletonState,
  PoolState,
  Simulator,
  defaultP2SingletonDelay,
  poolProtocolVersion,
  poolRewardParentId,
  poolRewardPrefix,
  standardPuzzleHash,
  toHex,
} from "../index.js";

// The simulator validates spends with the testnet11 constants
const GENESIS_CHALLENGE = Buffer.from(
  "37a90eb5185a9c4439a91ddc98bbadce7b4feba060d50116a067de66bf236615",
  "hex",
);

const REWARD = 1750000000000n;
const DELAY = 604800n;

function launch(sim: Simulator, clvk: Clvk, state: PoolState) {
  const alice = sim.bls(1n);
  const mint = clvk.mintPlotNft(
    alice.coin.coinId(),
    state,
    DELAY,
    alice.puzzleHash,
    GENESIS_CHALLENGE,
  );

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend(mint.parentConditions),
  );

  const coinSpends = clvk.coinSpends();
  const launcherSpend = coinSpends.find(
    (coinSpend) =>
      toHex(coinSpend.coin.puzzleHash) ===
      toHex(Constants.singletonLauncherHash()),
  )!;

  sim.spendCoins(coinSpends, [alice.sk]);

  return {
    plotNft: mint.plotNft,
    launcherSpend,
    delayedPuzzleHash: alice.puzzleHash,
  };
}

function reward(sim: Simulator, plotNft: PlotNft, height: number) {
  const coin = new Coin(
    poolRewardParentId(GENESIS_CHALLENGE, height),
    plotNft.info.p2PuzzleHash(),
    REWARD,
  );
  sim.insertCoin(coin);
  return coin;
}

test("full plot NFT lifecycle", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const owner = BlsPair.fromSeed(1n);
  const selfTarget = standardPuzzleHash(owner.pk);
  const poolTarget = standardPuzzleHash(BlsPair.fromSeed(2n).pk);

  const { plotNft: launched, launcherSpend } = launch(
    sim,
    clvk,
    PoolState.selfPooling(selfTarget, owner.pk),
  );

  t.is(launched.info.poolState.state, PoolSingletonState.SelfPooling);
  t.true(launched.info.poolState.isWaitingRoom());
  t.is(toHex(launched.coin.puzzleHash), toHex(launched.info.puzzleHash()));

  const parsed = PlotNft.parseLauncher(
    launcherSpend.coin,
    clvk.deserialize(launcherSpend.solution),
    GENESIS_CHALLENGE,
  );
  t.is(toHex(parsed!.coin.coinId()), toHex(launched.coin.coinId()));

  // Claiming while self pooling
  const selfReward = reward(sim, launched, 100);
  const claim = launched.claimRewards(clvk, [selfReward]);
  sim.spendCoins(clvk.coinSpends(), []);
  t.truthy(
    sim.coinState(
      new Coin(launched.coin.coinId(), selfTarget, REWARD).coinId(),
    ),
  );

  // Joining a pool
  const url = "https://pool.example.com";
  const pooling = claim.plotNft.joinPool(clvk, poolTarget, url, 5);
  sim.spendCoins(clvk.coinSpends(), [owner.sk]);
  t.is(pooling.info.poolState.state, PoolSingletonState.FarmingToPool);
  t.is(pooling.info.poolState.poolUrl, url);
  t.is(
    toHex(pooling.info.p2PuzzleHash()),
    toHex(launched.info.p2PuzzleHash()),
  );

  // Rewards go to the pool now
  const poolClaim = pooling.claimRewards(clvk, [reward(sim, pooling, 101)]);
  sim.spendCoins(clvk.coinSpends(), []);
  t.truthy(
    sim.coinState(
      new Coin(pooling.coin.coinId(), poolTarget, REWARD).coinId(),
    ),
  );

  // Syncing from the spend gives the same plot NFT
  const leaving = poolClaim.plotNft.leavePool(clvk);
  const leaveSpends = clvk.coinSpends();
  sim.spendCoins(leaveSpends, [owner.sk]);
  t.is(leaving.info.poolState.state, PoolSingletonState.LeavingPool);

  const synced = poolClaim.plotNft.parseChild(
    clvk.deserialize(leaveSpends[0].solution),
  );
  t.is(toHex(synced!.coin.coinId()), toHex(leaving.coin.coinId()));
  t.is(synced!.info.poolState.poolUrl, url);

  // The waiting room lock is enforced
  leaving.selfPool(clvk, selfTarget);
  t.throws(() => sim.spendCoins(clvk.coinSpends(), [owner.sk]));

  for (let i = 0; i < 5; i++) {
    sim.createBlock();
  }

  const done = leaving.selfPool(clvk, selfTarget);
  sim.spendCoins(clvk.coinSpends(), [owner.sk]);
  t.is(done.info.poolState.state, PoolSingletonState.SelfPooling);
  t.truthy(sim.coinState(done.coin.coinId()));
});

test("rejects invalid plot NFT operations", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const owner = BlsPair.fromSeed(1n);
  const target = standardPuzzleHash(owner.pk);

  const { plotNft } = launch(
    sim,
    clvk,
    PoolState.selfPooling(target, owner.pk),
  );

  t.throws(() => plotNft.leavePool(clvk));
  t.throws(() => plotNft.selfPool(clvk, target));
  t.throws(() => plotNft.joinPool(clvk, target, "https://a.b", 4));
  t.throws(() => plotNft.claimRewards(clvk, []));
  t.throws(() =>
    plotNft.claimRewards(clvk, [
      new Coin(Buffer.alloc(32, 1), plotNft.info.p2PuzzleHash(), REWARD),
    ]),
  );

  t.is(Constants.poolMemberInnerpuzzleHash().length, 32);
});

test("plot NFT constants", (t) => {
  t.is(poolProtocolVersion(), 1);
  t.is(defaultP2SingletonDelay(), DELAY);

  // The parent of a reward is the prefix with the height in the low bytes
  const prefix = poolRewardPrefix(GENESIS_CHALLENGE);
  t.is(toHex(prefix.slice(0, 16)), toHex(GENESIS_CHALLENGE.subarray(0, 16)));
  t.is(toHex(prefix.slice(16)), "00".repeat(16));
  t.is(
    toHex(poolRewardParentId(GENESIS_CHALLENGE, 0)),
    toHex(prefix),
  );
});

test("delayed claim", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const owner = BlsPair.fromSeed(1n);

  const { plotNft, delayedPuzzleHash } = launch(
    sim,
    clvk,
    PoolState.selfPooling(standardPuzzleHash(owner.pk), owner.pk),
  );

  const coin = sim.newCoin(plotNft.info.p2PuzzleHash(), 1234n);
  sim.createBlock();

  plotNft.info.claimDelayed(clvk, coin);
  t.throws(() => sim.spendCoins(clvk.coinSpends(), []));

  sim.passTime(DELAY);
  const swept = plotNft.info.claimDelayed(clvk, coin);
  sim.spendCoins(clvk.coinSpends(), []);

  t.is(toHex(swept.puzzleHash), toHex(delayedPuzzleHash));
  t.truthy(sim.coinState(swept.coinId()));
});
