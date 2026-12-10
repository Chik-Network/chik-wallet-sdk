import test from "ava";

import {
  bytesEqual,
  Clvk,
  Coin,
  Constants,
  curryTreeHash,
  fromHex,
  HandleNftMetadata,
  NftMetadata,
  NftMint,
  PublicKey,
  Simulator,
  spendBundleCost,
  toHex,
} from "../index.js";

test("calculate coin id", (t) => {
  const coinId = new Coin(
    fromHex("4bf5122f344554c53bde2ebb8cd2b7e3d1600ad631c385a5d7cce23c7785459a"),
    fromHex("dbc1b4c900ffe48d575b5da5c638040125f65db0fe3e24494b76ea986457d986"),
    100n,
  ).coinId();

  t.true(
    bytesEqual(
      coinId,
      fromHex(
        "fd3e669c27be9d634fe79f1f7d7d8aaacc3597b855cffea1d708f4642f1d542a",
      ),
    ),
  );
});

test("byte equality", (t) => {
  const a = Uint8Array.from([1, 2, 3]);
  const b = Uint8Array.from([1, 2, 3]);

  t.true(bytesEqual(a, b));
  t.true(Buffer.from(a).equals(b));
});

test("byte inequality", (t) => {
  const a = Uint8Array.from([1, 2, 3]);
  const b = Uint8Array.from([1, 2, 4]);

  t.true(!bytesEqual(a, b));
  t.true(!Buffer.from(a).equals(b));
});

test("atom roundtrip", (t) => {
  const clvk = new Clvk();

  const expected = Uint8Array.from([1, 2, 3]);
  const atom = clvk.alloc(expected);

  t.true(bytesEqual(atom.toAtom()!, expected));
});

test("string roundtrip", (t) => {
  const clvk = new Clvk();

  const expected = "hello world";
  const atom = clvk.alloc(expected);
  t.is(atom.toString(), expected);
});

test("number roundtrip", (t) => {
  const clvk = new Clvk();

  for (const expected of [
    Number.MIN_SAFE_INTEGER,
    -1000,
    0,
    34,
    1000,
    Number.MAX_SAFE_INTEGER,
  ]) {
    const num = clvk.alloc(expected);
    t.is(num.toBoundCheckedNumber(), expected);
    t.is(num.toInt(), BigInt(expected));
  }
});

test("invalid number", (t) => {
  const clvk = new Clvk();

  for (const expected of [
    Number.MIN_SAFE_INTEGER - 1,
    Number.MAX_SAFE_INTEGER + 1,
    Infinity,
    -Infinity,
    NaN,
  ]) {
    t.throws(() => clvk.alloc(expected));
  }
});

test("bigint roundtrip", (t) => {
  const clvk = new Clvk();

  for (const expected of [
    0n,
    1n,
    420n,
    67108863n,
    -1n,
    -100n,
    -421489719874198729487129847n,
    4384723984791283749823764732649187498237483927482n,
  ]) {
    const num = clvk.alloc(expected);
    t.is(num.toInt(), expected);
  }
});

test("pair roundtrip", (t) => {
  const clvk = new Clvk();

  const ptr = clvk.pair(clvk.boundCheckedNumber(1), clvk.int(100n));
  const { first, rest } = ptr.toPair()!;

  t.is(first.toBoundCheckedNumber(), 1);
  t.is(rest.toInt(), 100n);
});

test("list roundtrip", (t) => {
  const clvk = new Clvk();

  const items = Array.from({ length: 10 }, (_, i) => i);
  const ptr = clvk.alloc(items);
  const list = ptr.toList()?.map((ptr) => ptr.toBoundCheckedNumber());

  t.deepEqual(list, items);
});

test("clvk value allocation", (t) => {
  const clvk = new Clvk();

  const shared = clvk.alloc(42);

  const manual = clvk.alloc([
    clvk.alloc(42),
    clvk.alloc("Hello, world!"),
    clvk.alloc(true),
    clvk.alloc(Uint8Array.from([1, 2, 3])),
    clvk.alloc([clvk.alloc(34)]),
    clvk.alloc(100n),
    shared,
  ]);

  const auto = clvk.alloc([
    42,
    "Hello, world!",
    true,
    Uint8Array.from([1, 2, 3]),
    [34],
    100n,
    shared,
  ]);

  t.true(bytesEqual(manual.treeHash(), auto.treeHash()));
});

test("public key roundtrip", (t) => {
  const clvk = new Clvk();

  const ptr = clvk.alloc(PublicKey.infinity());
  const pk = PublicKey.fromBytes(ptr.toAtom()!);

  t.true(bytesEqual(PublicKey.infinity().toBytes(), pk.toBytes()));
});

test("curry add function", (t) => {
  const clvk = new Clvk();

  const addMod = clvk.deserialize(fromHex("ff10ff02ff0580"));
  const addToTen = addMod.curry([clvk.alloc(10)]);
  const result = addToTen.run(clvk.alloc([5]), 10000000n, true);

  t.is(result.value.toBoundCheckedNumber(), 15);
  t.is(result.cost, 1082n);
});

test("curry roundtrip", (t) => {
  const clvk = new Clvk();

  const items = Array.from({ length: 10 }, (_, i) => i);
  const ptr = clvk.nil().curry(items.map((i) => clvk.alloc(i)));
  const uncurry = ptr.uncurry()!;
  const args = uncurry.args?.map((ptr) => ptr.toBoundCheckedNumber());

  t.true(bytesEqual(clvk.nil().treeHash(), uncurry.program.treeHash()));
  t.deepEqual(args, items);
});

test("clvk serialization", (t) => {
  const clvk = new Clvk();

  for (const [ptr, hex] of [
    [clvk.alloc(Uint8Array.from([1, 2, 3])), "83010203"],
    [clvk.alloc(420), "8201a4"],
    [clvk.alloc(100n), "64"],
    [
      clvk.pair(clvk.atom(Uint8Array.from([1, 2, 3])), clvk.int(100n)),
      "ff8301020364",
    ],
  ] as const) {
    const serialized = ptr.serialize();
    const deserialized = clvk.deserialize(serialized);

    t.true(bytesEqual(ptr.treeHash(), deserialized.treeHash()));
    t.is(hex as string, toHex(serialized));
  }
});

test("curry tree hash", (t) => {
  const clvk = new Clvk();

  const items = Array.from({ length: 10 }, (_, i) => i);
  const ptr = clvk.nil().curry(items.map((i) => clvk.alloc(i)));

  const treeHash = curryTreeHash(
    clvk.nil().treeHash(),
    items.map((i) => clvk.alloc(i).treeHash()),
  );
  const expected = ptr.treeHash();

  t.true(bytesEqual(treeHash, expected));
});

test("mint and spend nft", (t) => {
  const clvk = new Clvk();
  const simulator = new Simulator();
  const alice = simulator.bls(1n);

  const metadata = new NftMetadata(
    1n,
    1n,
    ["https://example.com"],
    null,
    ["https://example.com"],
    null,
    ["https://example.com"],
    null,
  );

  const result = clvk.mintNfts(alice.coin.coinId(), [
    new NftMint(
      clvk.nftMetadata(metadata),
      Constants.nftMetadataUpdaterDefaultHash(),
      alice.puzzleHash,
      alice.puzzleHash,
      300,
    ),
  ]);

  const spend = clvk.standardSpend(
    alice.pk,
    clvk.delegatedSpend(result.parentConditions),
  );

  clvk.spendCoin(alice.coin, spend);

  simulator.spendCoins(clvk.coinSpends(), [alice.sk]);

  const innerSpend = clvk.standardSpend(
    alice.pk,
    clvk.delegatedSpend([
      clvk.createCoin(alice.puzzleHash, 1n, clvk.alloc([alice.puzzleHash])),
    ]),
  );

  clvk.spendNft(result.nfts[0], innerSpend);

  const coinSpends = clvk.coinSpends();

  simulator.spendCoins(coinSpends, [alice.sk]);

  t.true(
    bytesEqual(
      clvk
        .nftMetadata(result.nfts[0].info.metadata.parseNftMetadata()!)
        .serialize(),
      result.nfts[0].info.metadata.serialize(),
    ),
  );

  t.is(spendBundleCost(coinSpends, true, 9_500_000), 61_437_425n);
  t.is(spendBundleCost(coinSpends, true), 66_418_338n);
});

test("create and parse condition", (t) => {
  const clvk = new Clvk();

  const puzzleHash = fromHex("ff".repeat(32));

  const condition = clvk.createCoin(puzzleHash, 1n, clvk.alloc([puzzleHash]));
  const parsed = condition.parseCreateCoin();

  t.true(parsed !== null && bytesEqual(parsed.puzzleHash, puzzleHash));
  t.true(parsed !== null && parsed.amount === 1n);

  t.deepEqual(
    parsed?.memos
      ?.toList()
      ?.map((memo) => memo.toAtom())
      .filter((memo) => memo !== null),
    [puzzleHash],
  );
});

test("handle nft metadata nil and populated encodings", (t) => {
  const clvk = new Clvk();

  const blank = new HandleNftMetadata(null, [], null, [], null, [], null);
  const blankProgram = clvk.handleNftMetadata(blank);
  t.is(toHex(blankProgram.serialize()), "80");
  t.deepEqual(blankProgram.parseHandleNftMetadata()?.displayName, null);
  t.deepEqual(blankProgram.parseHandleNftMetadata()?.imageUris, []);

  const imageHash = fromHex("11".repeat(32));
  const metadataHash = fromHex("22".repeat(32));
  const licenseHash = fromHex("33".repeat(32));
  const populated = new HandleNftMetadata(
    "alice",
    ["https://example.com/a.png"],
    imageHash,
    ["https://example.com/a.json"],
    metadataHash,
    ["https://example.com/license.txt"],
    licenseHash,
  );
  const populatedProgram = clvk.handleNftMetadata(populated);
  t.is(
    toHex(populatedProgram.serialize()),
    "ffff82646e85616c696365ffff75ff9968747470733a2f2f6578616d706c652e636f6d2f612e706e6780ffff68a01111111111111111111111111111111111111111111111111111111111111111ffff826d75ff9a68747470733a2f2f6578616d706c652e636f6d2f612e6a736f6e80ffff826d68a02222222222222222222222222222222222222222222222222222222222222222ffff826c75ff9f68747470733a2f2f6578616d706c652e636f6d2f6c6963656e73652e74787480ffff826c68a0333333333333333333333333333333333333333333333333333333333333333380",
  );

  const parsed = populatedProgram.parseHandleNftMetadata();
  t.is(parsed?.displayName, "alice");
  t.deepEqual(parsed?.imageUris, ["https://example.com/a.png"]);
  t.true(parsed !== null && bytesEqual(parsed.imageHash!, imageHash));
  t.deepEqual(parsed?.metadataUris, ["https://example.com/a.json"]);
  t.true(parsed !== null && bytesEqual(parsed.metadataHash!, metadataHash));
  t.deepEqual(parsed?.licenseUris, ["https://example.com/license.txt"]);
  t.true(parsed !== null && bytesEqual(parsed.licenseHash!, licenseHash));
});
