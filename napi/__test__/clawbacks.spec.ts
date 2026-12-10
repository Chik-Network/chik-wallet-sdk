import test from "ava";

import {
  BlsPair,
  ClawbackV2,
  Clvk,
  Coin,
  Simulator,
  standardPuzzleHash,
} from "../index.js";

test("test clawback v2 (sender spend)", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(1n);
  const bob = BlsPair.fromSeed(42n);
  const bobPuzzleHash = standardPuzzleHash(bob.pk);

  const clawback = new ClawbackV2(
    alice.puzzleHash,
    bobPuzzleHash,
    5n,
    1n,
    false,
  );

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([
      clvk.createCoin(
        clawback.puzzleHash(),
        1n,
        clvk.alloc([clawback.memo(clvk)]),
      ),
    ]),
  );

  const clawbackCoin = new Coin(alice.coin.coinId(), clawback.puzzleHash(), 1n);

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  const clawbackSpend = clawback.senderSpend(
    clvk.standardSpend(
      alice.pk,
      clvk.delegatedSpend([clvk.createCoin(alice.puzzleHash, 1n)]),
    ),
  );
  clvk.spendCoin(clawbackCoin, clawbackSpend);

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  t.true(true);
});

test("test clawback v2 (receiver spend)", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(1n);
  const bob = BlsPair.fromSeed(42n);
  const bobPuzzleHash = standardPuzzleHash(bob.pk);

  const clawback = new ClawbackV2(
    alice.puzzleHash,
    bobPuzzleHash,
    5n,
    1n,
    false,
  );

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([
      clvk.createCoin(
        clawback.puzzleHash(),
        1n,
        clvk.alloc([clawback.memo(clvk)]),
      ),
    ]),
  );

  const clawbackCoin = new Coin(alice.coin.coinId(), clawback.puzzleHash(), 1n);

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);
  sim.passTime(10n);

  const clawbackSpend = clawback.receiverSpend(
    clvk.standardSpend(
      bob.pk,
      clvk.delegatedSpend([clvk.createCoin(bobPuzzleHash, 1n)]),
    ),
  );
  clvk.spendCoin(clawbackCoin, clawbackSpend);

  sim.spendCoins(clvk.coinSpends(), [bob.sk]);

  t.true(true);
});

test("test clawback v2 (push through)", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(1n);
  const bob = BlsPair.fromSeed(42n);
  const bobPuzzleHash = standardPuzzleHash(bob.pk);

  const clawback = new ClawbackV2(
    alice.puzzleHash,
    bobPuzzleHash,
    5n,
    1n,
    false,
  );

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([
      clvk.createCoin(
        clawback.puzzleHash(),
        1n,
        clvk.alloc([clawback.memo(clvk)]),
      ),
    ]),
  );

  const clawbackCoin = new Coin(alice.coin.coinId(), clawback.puzzleHash(), 1n);

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);
  sim.passTime(10n);

  const clawbackSpend = clawback.pushThroughSpend(clvk);
  clvk.spendCoin(clawbackCoin, clawbackSpend);

  sim.spendCoins(clvk.coinSpends(), []);

  t.true(true);
});
