import test from "ava";

import {
  Cat,
  CatInfo,
  CatSpend,
  Clvk,
  Coin,
  Constants,
  NotarizedPayment,
  OptionContract,
  OptionInfo,
  OptionMetadata,
  OptionType,
  OptionUnderlying,
  Payment,
  Proof,
  Simulator,
  Spend,
} from "../index.js";

test("mints and spends an option", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(2n);

  const tail = clvk.nil();
  const assetId = tail.treeHash();
  const catInfo = new CatInfo(assetId, null, alice.puzzleHash);

  // Issue a CAT and create a launcher
  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([
      clvk.createCoin(catInfo.puzzleHash(), 1n),
      clvk.createCoin(Constants.singletonLauncherHash(), 0n),
      clvk.createCoin(alice.puzzleHash, 0n),
    ]),
  );

  const eve = new Cat(
    new Coin(alice.coin.coinId(), catInfo.puzzleHash(), 1n),
    null,
    catInfo,
  );

  clvk.spendCats([
    new CatSpend(
      eve,
      clvk.standardSpend(
        alice.pk,
        clvk.delegatedSpend([
          clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
          clvk.runCatTail(tail, clvk.nil()),
        ]),
      ),
    ),
  ]);

  // Lock the CAT as the underlying coin
  const launcher = new Coin(
    alice.coin.coinId(),
    Constants.singletonLauncherHash(),
    0n,
  );

  const underlying = new OptionUnderlying(
    launcher.coinId(),
    alice.puzzleHash,
    10n,
    1n,
    OptionType.xch(1n),
  );

  const cat = eve.child(alice.puzzleHash, 1n);

  clvk.spendCats([
    new CatSpend(
      cat,
      clvk.standardSpend(
        alice.pk,
        clvk.delegatedSpend([clvk.createCoin(underlying.puzzleHash(), 1n)]),
      ),
    ),
  ]);

  const underlyingCat = cat.child(underlying.puzzleHash(), 1n);

  // Spend the launcher
  const optionInfo = new OptionInfo(
    launcher.coinId(),
    underlyingCat.coin.coinId(),
    underlying.delegatedPuzzleHash(),
    alice.puzzleHash,
  );

  clvk.spendCoin(
    launcher,
    new Spend(
      clvk.singletonLauncher(),
      clvk.alloc([
        optionInfo.puzzleHash(),
        1n,
        new OptionMetadata(underlying.seconds, underlying.strikeType),
      ]),
    ),
  );

  const eveOption = new OptionContract(
    new Coin(launcher.coinId(), optionInfo.puzzleHash(), 1n),
    new Proof(launcher.parentCoinInfo, null, launcher.amount),
    optionInfo,
  );

  const option = clvk.spendOption(
    eveOption,
    clvk.standardSpend(
      alice.pk,
      clvk.delegatedSpend([
        clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
      ]),
    ),
  );

  if (!option) throw new Error("Option not found");

  // Exercise the option using the mojo from melting
  const childCoin = new Coin(alice.coin.coinId(), alice.puzzleHash, 0n);

  const melted = clvk.spendOption(
    option,
    clvk.standardSpend(
      alice.pk,
      clvk.delegatedSpend([
        clvk.meltSingleton(),
        clvk.sendMessage(23, underlying.delegatedPuzzleHash(), [
          clvk.alloc(underlyingCat.coin.coinId()),
        ]),
      ]),
    ),
  );

  t.is(melted, null);

  clvk.spendStandardCoin(
    childCoin,
    alice.pk,
    clvk.delegatedSpend([
      clvk.createCoin(Constants.settlementPaymentHash(), 0n),
    ]),
  );

  const settlementCoin = new Coin(
    childCoin.coinId(),
    Constants.settlementPaymentHash(),
    0n,
  );

  clvk.spendSettlementCoin(settlementCoin, [
    new NotarizedPayment(option.info.launcherId, [
      new Payment(underlying.creatorPuzzleHash, 1n),
    ]),
  ]);

  clvk.spendCats([
    new CatSpend(
      underlyingCat,
      underlying.exerciseSpend(
        clvk,
        option.info.innerPuzzleHash(),
        option.coin.amount,
      ),
    ),
  ]);

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  t.true(true);
});
