import test from "ava";

import {
  Cat,
  CatInfo,
  CatSpend,
  Clvk,
  Coin,
  Constants,
  Program,
  Simulator,
} from "../index.js";

test("issues and spends a cat", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(1n);

  const tail = clvk.nil();
  const assetId = tail.treeHash();
  const catInfo = new CatInfo(assetId, null, alice.puzzleHash);

  // Issue a CAT
  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([clvk.createCoin(catInfo.puzzleHash(), 1n)]),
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
          clvk.runCatTail(null, tail, clvk.nil()),
        ]),
      ),
    ),
  ]);

  // Spend the CAT
  const cat = eve.child(alice.puzzleHash, 1n);

  clvk.spendCats([
    new CatSpend(
      cat,
      clvk.standardSpend(
        alice.pk,
        clvk.delegatedSpend([
          clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
        ]),
      ),
    ),
  ]);

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  t.true(true);
});

test("issues and melts a cat", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(1000n);

  const tail = clvk.nil();
  const assetId = tail.treeHash();
  const catInfo = new CatInfo(assetId, null, alice.puzzleHash);

  // Issue a CAT
  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([clvk.createCoin(catInfo.puzzleHash(), 1000n)]),
  );

  const eve = new Cat(
    new Coin(alice.coin.coinId(), catInfo.puzzleHash(), 1000n),
    null,
    catInfo,
  );

  const cats = clvk.spendCats([
    new CatSpend(
      eve,
      clvk.standardSpend(
        alice.pk,
        clvk.delegatedSpend([
          clvk.runCatTail(null, tail, clvk.nil()),
          clvk.createCoin(alice.puzzleHash, 300n),
          clvk.createCoin(alice.puzzleHash, 500n),
          clvk.createCoin(alice.puzzleHash, 200n),
        ]),
      ),
    ),
  ]);

  // Spend the CAT
  clvk.spendCats(
    cats.map((cat, i) => {
      const conditions: Program[] = [];

      if (i === 1) {
        conditions.push(clvk.runCatTail(null, tail, clvk.nil()));
      }

      return new CatSpend(
        cat,
        clvk.standardSpend(alice.pk, clvk.delegatedSpend(conditions)),
      );
    }),
  );

  sim.spendCoins(clvk.coinSpends(), [alice.sk]);

  t.true(true);
});

test("issues and spends a revocable cat", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(1n);
  const bob = sim.bls(1n);

  const tail = clvk.nil();
  const assetId = tail.treeHash();
  const catInfo = new CatInfo(assetId, bob.puzzleHash, alice.puzzleHash);

  // Issue a CAT
  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend([clvk.createCoin(catInfo.puzzleHash(), 1n)]),
  );

  const eve = new Cat(
    new Coin(alice.coin.coinId(), catInfo.puzzleHash(), 1n),
    null,
    catInfo,
  );

  // Spend the CAT
  clvk.spendCats([
    new CatSpend(
      eve,
      clvk.standardSpend(
        alice.pk,
        clvk.delegatedSpend([
          clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
          clvk.runCatTail(null, tail, clvk.nil()),
        ]),
      ),
    ),
  ]);

  // Revoke the CAT
  const cat = eve.child(alice.puzzleHash, 1n);

  const [output] = clvk.spendCats([
    CatSpend.revoke(
      cat,
      clvk.standardSpend(
        bob.pk,
        clvk.delegatedSpend([
          clvk.createCoin(bob.puzzleHash, 1n, clvk.alloc([bob.puzzleHash])),
        ]),
      ),
    ),
  ]);

  sim.spendCoins(clvk.coinSpends(), [alice.sk, bob.sk]);

  // No longer revocable
  t.is(output.info.hiddenPuzzleHash, null);
});

test("parses a cat puzzle", (t) => {
  const clvk = new Clvk();

  const settlementPuzzle = clvk.deserialize(Constants.settlementPayment());
  const catPuzzle = clvk.deserialize(Constants.catPuzzle());

  const assetId = Buffer.from("00".repeat(32), "hex");

  const puzzle = catPuzzle
    .curry([
      clvk.alloc(Constants.catPuzzleHash()),
      clvk.alloc(assetId),
      settlementPuzzle,
    ])
    .puzzle();

  const parsed = puzzle.parseCatInfo();
  if (!parsed?.p2Puzzle) throw new Error("Failed to parse cat");

  t.is(parsed.info.assetId.toString("hex"), assetId.toString("hex"));
  t.is(parsed.info.hiddenPuzzleHash, null);
  t.is(
    parsed.info.p2PuzzleHash.toString("hex"),
    Constants.settlementPaymentHash().toString("hex"),
  );
  t.is(
    parsed.p2Puzzle?.program.treeHash().toString("hex"),
    Constants.settlementPaymentHash().toString("hex"),
  );
});
