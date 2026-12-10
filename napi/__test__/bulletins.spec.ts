import test from "ava";
import { BulletinMessage, bulletinPuzzleHash, Clvk, Simulator } from "../index.js";

test("issues and spends a cat", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = sim.bls(0n);

  const created = clvk.createBulletin(alice.coin.coinId(), alice.puzzleHash, [
    new BulletinMessage(
      "animals/rabbit/vienna-blue",
      "The Vienna Blue rabbit breed originally comes from Austria.",
    ),
  ]);

  clvk.spendStandardCoin(
    alice.coin,
    alice.pk,
    clvk.delegatedSpend(created.parentConditions),
  );

  const bulletinSpend = clvk.standardSpend(
    alice.pk,
    clvk.delegatedSpend(created.bulletin.conditions(clvk)),
  );

  created.bulletin.spend(bulletinSpend);

  const coinSpends = clvk.coinSpends();

  sim.spendCoins(coinSpends, [alice.sk]);

  const coinSpend = coinSpends.find((spend) =>
    spend.coin.coinId().equals(created.bulletin.coin.coinId()),
  );
  if (!coinSpend) {
    throw new Error("Coin spend not found");
  }

  const puzzle = clvk.deserialize(coinSpend.puzzleReveal).puzzle();
  const solution = clvk.deserialize(coinSpend.solution);

  const parsed = puzzle.parseBulletin(coinSpend.coin, solution);
  if (!parsed) {
    throw new Error("Bulletin not found");
  }

  const { bulletin } = parsed;

  t.is(bulletin.messages.length, created.bulletin.messages.length);

  for (let i = 0; i < bulletin.messages.length; i++) {
    t.is(bulletin.messages[i].topic, created.bulletin.messages[i].topic);
    t.is(bulletin.messages[i].content, created.bulletin.messages[i].content);
  }

  t.is(
    bulletin.coin.coinId().toString("hex"),
    created.bulletin.coin.coinId().toString("hex"),
  );

  t.is(
    bulletin.hiddenPuzzleHash.toString("hex"),
    created.bulletin.hiddenPuzzleHash.toString("hex"),
  );

  t.is(
    bulletin.coin.puzzleHash.toString("hex"),
    bulletinPuzzleHash(bulletin.hiddenPuzzleHash).toString("hex"),
  );
});
