import test from "ava";

import {
  Action,
  blsMemberHash,
  calculateVaultCoinMessage,
  Cat,
  Clvk,
  Coin,
  CoinSpend,
  fromHex,
  Id,
  MemberConfig,
  parseVaultTransaction,
  PartialOffer,
  PartialOfferAsset,
  PartialOfferBundle,
  PartialOfferInfo,
  PendingSpend,
  PublicKey,
  Reveals,
  SecretKey,
  Signature,
  Simulator,
  singletonMemberHash,
  Spend,
  SpendBundle,
  Spends,
  Vault,
  VaultTransaction,
} from "../index.js";

// The simulator validates signatures against testnet11's AGG_SIG_ME additional data.
const GENESIS_CHALLENGE = fromHex(
  "37a90eb5185a9c4439a91ddc98bbadce7b4feba060d50116a067de66bf236615",
);

const CONFIG = new MemberConfig().withTopLevel(true);

// The vault authorizes a coin spend by sending it the tree hash of its delegated puzzle, from its puzzle to the coin id.
const VAULT_MESSAGE_MODE = 23;

interface VaultSpend {
  delegatedSpend: Spend;
  coinSpends: CoinSpend[];
  spendBundle: SpendBundle;
}

// A vault with a BLS key, whose coins are at its first p2 puzzle hash.
class VaultWallet {
  sk: SecretKey;
  pk: PublicKey;
  vault: Vault;
  p2PuzzleHash: Uint8Array;

  constructor(sim: Simulator, clvk: Clvk, amount: bigint) {
    const pair = sim.bls(amount + 1n);
    this.sk = pair.sk;
    this.pk = pair.pk;

    const { vault, parentConditions } = clvk.mintVault(
      pair.coin.coinId(),
      blsMemberHash(CONFIG, pair.pk, false),
      clvk.nil(),
    );
    this.vault = vault;
    this.p2PuzzleHash = singletonMemberHash(
      CONFIG,
      vault.info.launcherId,
      false,
    );

    clvk.spendCoin(
      pair.coin,
      clvk.standardSpend(
        pair.pk,
        clvk.delegatedSpend([
          ...parentConditions,
          clvk.createCoin(this.p2PuzzleHash, amount, null),
        ]),
      ),
    );
    sim.spendCoins(clvk.coinSpends(), [pair.sk]);
  }

  xch(sim: Simulator): Coin[] {
    return sim.unspentCoins(this.p2PuzzleHash, false);
  }

  // The vault's own p2 spend of a coin, which receives the vault's message.
  p2Spend(clvk: Clvk, coin: Coin, delegatedSpend: Spend): Spend {
    const mips = clvk.mipsSpend(coin, delegatedSpend);
    mips.singletonMember(
      CONFIG,
      this.vault.info.launcherId,
      false,
      this.vault.info.custodyHash,
      this.vault.coin.amount,
    );
    return mips.spend(this.p2PuzzleHash);
  }

  // Spends the coins in the spends with the actions, authorizing each one with a message from the vault. A coin that
  // isn't at the vault's p2 puzzle hash is spent with `wrap`, around the vault's p2 spend.
  build(
    clvk: Clvk,
    spends: Spends,
    actions: Action[],
    wrap?: (spend: PendingSpend, p2Spend: Spend) => Spend,
  ): VaultSpend {
    const finished = spends.prepare(spends.apply(actions));

    const conditions = [
      clvk.createCoin(
        this.vault.info.custodyHash,
        this.vault.coin.amount,
        null,
      ),
      ...finished.unplacedConditions(),
    ];

    for (const spend of finished.pendingSpends()) {
      const coin = spend.coin();
      const delegatedSpend = clvk.delegatedSpend(spend.conditions());
      conditions.push(
        clvk.sendMessage(VAULT_MESSAGE_MODE, delegatedSpend.puzzle.treeHash(), [
          clvk.alloc(coin.coinId()),
        ]),
      );

      const p2Spend = this.p2Spend(clvk, coin, delegatedSpend);
      finished.insert(coin.coinId(), wrap ? wrap(spend, p2Spend) : p2Spend);
    }

    finished.spend();

    const delegatedSpend = clvk.delegatedSpend(conditions);
    const mips = clvk.mipsSpend(this.vault.coin, delegatedSpend);
    mips.blsMember(CONFIG, this.pk, false);
    mips.spendVault(this.vault);

    const coinSpends = clvk.coinSpends();
    const signature = this.sk.sign(
      calculateVaultCoinMessage(
        delegatedSpend.puzzle.treeHash(),
        this.vault.coin.coinId(),
        GENESIS_CHALLENGE,
      ),
    );

    this.vault = this.vault.child(
      this.vault.info.custodyHash,
      this.vault.coin.amount,
    );

    return {
      delegatedSpend,
      coinSpends,
      spendBundle: new SpendBundle(coinSpends, signature),
    };
  }

  parse(
    clvk: Clvk,
    spend: VaultSpend,
    info: PartialOfferInfo | null,
    coinSpends: CoinSpend[] = spend.coinSpends,
  ): VaultTransaction {
    const reveals = Reveals.fromCoinSpends(clvk, coinSpends);
    if (info) reveals.revealPartialOffer(info);
    return parseVaultTransaction(
      clvk,
      reveals,
      this.vault.info.launcherId,
      spend.delegatedSpend,
    );
  }
}

// The terms of an offer of 600 XCH for 300 of a CAT, with every optional term set.
function terms(makerPuzzleHash: Uint8Array): PartialOfferInfo {
  const info = PartialOfferInfo.fromAmounts(
    PartialOfferAsset.xch(),
    PartialOfferAsset.cat(fromHex("11".repeat(32)), fromHex("22".repeat(32))),
    makerPuzzleHash,
    600n,
    300n,
  );
  info.minRequestedAmount = 10n;
  info.requiredFee = 2n;
  info.expiration = 2000000000n;
  return info;
}

// Alice's vault locks 600 of its 1000 XCH in a partial offer.
function create(
  sim: Simulator,
  clvk: Clvk,
  alice: VaultWallet,
  info: PartialOfferInfo,
) {
  const spends = new Spends(clvk, alice.p2PuzzleHash);
  for (const coin of alice.xch(sim)) spends.addXch(coin);

  return alice.build(clvk, spends, [
    Action.send(Id.xch(), info.p2PuzzleHash(), 600n, info.creationMemos(clvk)),
  ]);
}

// The terms and amounts that a signer would show, which shouldn't depend on the order of anything revealed.
function summary(tx: VaultTransaction): string[] {
  const lines: string[] = [];

  for (const spend of tx.spends) {
    lines.push(
      `spend ${spend.asset.coin().amount} partial=${spend.partialOffer !== null}`,
    );
    for (const child of spend.children) {
      const partialOffer = child.transferType.asPartialOffer();
      lines.push(
        `child ${Buffer.from(child.memos.p2PuzzleHash).toString("hex")} ${child.asset.coin().amount} ${
          partialOffer
            ? Buffer.from(partialOffer.p2PuzzleHash()).toString("hex")
            : "-"
        }`,
      );
    }
  }

  for (const flow of tx.assetFlows) {
    lines.push(
      `flow ${flow.asset.isXch()} ${flow.inputAmount} ${flow.outputAmount} ${flow.receivedAmount} ${flow.paidAmount} ${flow.unaccountedAmount}`,
    );
  }

  lines.push(`fee ${tx.reservedFee}`);
  return lines.sort();
}

// Parses the transaction with the coin spends reversed, and the partial offer revealed after them.
function parseReversed(
  clvk: Clvk,
  launcherId: Uint8Array,
  spend: VaultSpend,
  info: PartialOfferInfo,
): VaultTransaction {
  const reveals = new Reveals(clvk);
  for (const coinSpend of [...spend.coinSpends].reverse()) {
    reveals.revealCoinSpend(coinSpend);
  }
  reveals.revealPartialOffer(info);
  return parseVaultTransaction(clvk, reveals, launcherId, spend.delegatedSpend);
}

test("clear signs creating a partial offer", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = new VaultWallet(sim, clvk, 1000n);
  const info = terms(alice.p2PuzzleHash);
  const spend = create(sim, clvk, alice, info);
  const launcherId = alice.vault.info.launcherId;

  // Without the reveal, it's a send to an unknown puzzle hash.
  const unrevealed = alice.parse(clvk, spend, null);
  const sent = unrevealed.spends[0].children.find((child) =>
    child.memos.p2PuzzleHash.equals(info.p2PuzzleHash()),
  );
  t.true(sent?.transferType.isSent());

  const tx = alice.parse(clvk, spend, info);
  t.is(tx.spends.length, 1);

  const child = tx.spends[0].children.find((child) =>
    child.memos.p2PuzzleHash.equals(info.p2PuzzleHash()),
  );
  t.is(child?.asset.coin().amount, 600n);
  t.deepEqual(child?.asset.coin().puzzleHash, info.puzzleHash());

  const shown = child?.transferType.asPartialOffer();
  if (!shown) throw new Error("expected a partial offer");
  t.false(child?.transferType.isSent());
  t.true(shown.offeredAsset.isXch());
  t.deepEqual(shown.requestedAsset.assetId(), fromHex("11".repeat(32)));
  t.deepEqual(
    shown.requestedAsset.hiddenPuzzleHash(),
    fromHex("22".repeat(32)),
  );
  t.is(shown.price.pricePrecision, 2n);
  t.is(shown.price.precision, 1n);
  t.is(shown.requestedAmount(600n), 300n);
  t.is(shown.minRequestedAmount, 10n);
  t.is(shown.requiredFee, 2n);
  t.is(shown.expiration, 2000000000n);
  t.deepEqual(shown.makerPuzzleHash, alice.p2PuzzleHash);

  // The offered amount leaves the vault as an output, so nothing is unaccounted for.
  t.is(tx.assetFlows.length, 1);
  t.is(tx.assetFlows[0].inputAmount, 1000n);
  t.is(tx.assetFlows[0].outputAmount, 1000n);
  t.is(tx.assetFlows[0].unaccountedAmount, 0n);

  // The order of the coin spends and reveals doesn't matter.
  t.deepEqual(
    summary(parseReversed(clvk, launcherId, spend, info)),
    summary(tx),
  );

  t.notThrows(() => sim.newTransaction(spend.spendBundle));
});

test("rejects a partial offer whose maker isn't the vault", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = new VaultWallet(sim, clvk, 1000n);
  const bob = new VaultWallet(sim, clvk, 0n);
  const info = terms(bob.p2PuzzleHash);
  const spend = create(sim, clvk, alice, info);

  t.throws(() => alice.parse(clvk, spend, info), {
    message: /maker/,
  });

  // Terms that don't match the coin aren't used, so it's a plain send.
  const other = terms(alice.p2PuzzleHash);
  other.minRequestedAmount = 11n;
  const tx = alice.parse(clvk, spend, other);
  t.true(tx.spends[0].children.every((child) => child.transferType.isSent()));
});

test("clear signs cancelling a partial offer", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  const alice = new VaultWallet(sim, clvk, 1000n);
  const info = terms(alice.p2PuzzleHash);
  const created = create(sim, clvk, alice, info);
  sim.newTransaction(created.spendBundle);

  const parent = created.coinSpends.find((coinSpend) =>
    coinSpend.coin.puzzleHash.equals(alice.p2PuzzleHash),
  );
  if (!parent) throw new Error("missing the spend that created the offer");
  const coin = new Coin(parent.coin.coinId(), info.puzzleHash(), 600n);
  const partialOffer = new PartialOffer(coin, null, info);
  t.true(
    sim
      .unspentCoins(info.puzzleHash(), false)
      .some((c) => c.coinId().equals(coin.coinId())),
  );

  // The vault claws the coin back with the maker path, which is its own p2 spend.
  const spends = new Spends(clvk, alice.p2PuzzleHash);
  spends.addXch(coin);
  const spend = alice.build(
    clvk,
    spends,
    [Action.send(Id.xch(), alice.p2PuzzleHash, 600n)],
    (_, p2Spend) => partialOffer.clawBackSpend(p2Spend),
  );

  // Without the reveal, the vault authorizes the spend of a coin whose p2 puzzle isn't recognized.
  t.throws(() => alice.parse(clvk, spend, null));

  const tx = alice.parse(clvk, spend, info);
  t.is(tx.spends.length, 1);

  const [cancel] = tx.spends;
  t.deepEqual(cancel.asset.coin().coinId(), coin.coinId());
  t.deepEqual(cancel.partialOffer?.p2PuzzleHash(), info.p2PuzzleHash());
  t.truthy(cancel.custody.asP2Singleton());

  // The value returns to the vault.
  t.is(cancel.children.length, 1);
  t.true(cancel.children[0].transferType.isSent());
  t.deepEqual(cancel.children[0].memos.p2PuzzleHash, alice.p2PuzzleHash);
  t.is(cancel.children[0].asset.coin().amount, 600n);

  t.is(tx.assetFlows[0].inputAmount, 600n);
  t.is(tx.assetFlows[0].outputAmount, 600n);
  t.is(tx.assetFlows[0].unaccountedAmount, 0n);

  t.deepEqual(
    summary(parseReversed(clvk, alice.vault.info.launcherId, spend, info)),
    summary(tx),
  );

  t.notThrows(() => sim.newTransaction(spend.spendBundle));
});

test("clear signs taking a partial offer", (t) => {
  const sim = new Simulator();
  const clvk = new Clvk();

  // Alice issues 100 of a CAT, and offers it for 50 XCH.
  const alice = sim.bls(100n);
  const issue = new Spends(clvk, alice.puzzleHash);
  issue.addXch(alice.coin);
  const issued = issue.prepare(
    issue.apply([Action.singleIssueCat(null, 100n)]),
  );
  for (const spend of issued.pendingSpends()) {
    issued.insert(
      spend.coin().coinId(),
      clvk.standardSpend(alice.pk, clvk.delegatedSpend(spend.conditions())),
    );
  }
  const outputs = issued.spend();
  sim.spendCoins(clvk.coinSpends(), [alice.sk]);
  const cat: Cat = outputs.cat(outputs.cats()[0])[0];
  const assetId = cat.info.assetId;

  const info = PartialOfferInfo.fromAmounts(
    PartialOfferAsset.cat(assetId),
    PartialOfferAsset.xch(),
    alice.puzzleHash,
    100n,
    50n,
  );
  info.requiredFee = 1n;

  const make = new Spends(clvk, alice.puzzleHash);
  make.addCat(cat);
  const made = make.prepare(
    make.apply([
      Action.send(
        Id.existing(assetId),
        info.p2PuzzleHash(),
        100n,
        info.creationMemos(clvk),
      ),
    ]),
  );
  for (const spend of made.pendingSpends()) {
    made.insert(
      spend.coin().coinId(),
      clvk.standardSpend(alice.pk, clvk.delegatedSpend(spend.conditions())),
    );
  }
  made.spend();
  const makerCoinSpends = clvk.coinSpends();
  const bundle = PartialOfferBundle.fromMakerSpendBundle(
    clvk,
    new SpendBundle(makerCoinSpends, Signature.infinity()),
    info,
  );
  sim.spendCoins(makerCoinSpends, [alice.sk]);

  // Bob's vault pays 20 XCH (and the required fee) for 40 of the CAT.
  const bob = new VaultWallet(sim, clvk, 100n);
  // The maker's spends are already on chain, so the offer is filled from the coin.
  const fill = PartialOfferBundle.fromCoin(clvk, bundle.partialOffer()).fill(
    20n,
  );
  t.is(fill.offeredAmount, 40n);

  const spends = new Spends(clvk, bob.p2PuzzleHash);
  spends.addOfferedCoins(fill.offer);
  for (const coin of bob.xch(sim)) spends.addXch(coin);
  const spend = bob.build(clvk, spends, fill.actions());
  const taken = fill.offer.take(spend.spendBundle);

  // Revealing the fill and the partial offer as well doesn't change what's shown.
  const summaries = [
    bob.parse(clvk, spend, null),
    bob.parse(clvk, spend, info, taken.coinSpends),
    parseReversed(
      clvk,
      bob.vault.info.launcherId,
      { ...spend, coinSpends: taken.coinSpends },
      info,
    ),
  ].map(summary);
  t.deepEqual(summaries[1], summaries[0]);
  t.deepEqual(summaries[2], summaries[0]);

  const tx = bob.parse(clvk, spend, info, taken.coinSpends);

  // The partial offer coin is spent by anyone through the fill path, so the vault doesn't verify it.
  t.true(tx.spends.every((s) => s.partialOffer === null));

  // The vault receives 40 of the CAT, and pays 20 XCH to the maker.
  const received = tx.receivedPayments.filter((p) => !p.asset.isXch());
  t.is(received.length, 1);
  t.is(received[0].payment.amount, 40n);

  const paid = tx.externalPayments.filter((p) => p.asset.isXch());
  t.is(paid.length, 1);
  t.is(paid[0].payment.amount, 20n);
  t.deepEqual(paid[0].payment.puzzleHash, alice.puzzleHash);

  // The required fee is reserved by the fill path, which the maker path could replace, so the vault's XCH that pays it
  // is unaccounted for.
  const xch = tx.assetFlows.find((flow) => flow.asset.isXch());
  t.is(xch?.paidAmount, 20n);
  t.is(xch?.unaccountedAmount, 1n);
  t.is(tx.reservedFee, 0n);

  t.notThrows(() => sim.newTransaction(taken));
});
