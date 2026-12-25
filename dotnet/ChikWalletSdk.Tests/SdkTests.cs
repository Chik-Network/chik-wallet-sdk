using ChikWalletSdk;
using Xunit;

namespace ChikWalletSdk.Tests;

public class SdkTests
{
    [Fact]
    public void CoinId()
    {
        using var coin = new Coin(
            Convert.FromHexString("4bf5122f344554c53bde2ebb8cd2b7e3d1600ad631c385a5d7cce23c7785459a"),
            Convert.FromHexString("dbc1b4c900ffe48d575b5da5c638040125f65db0fe3e24494b76ea986457d986"),
            100
        );

        Assert.Equal(
            Convert.FromHexString("fd3e669c27be9d634fe79f1f7d7d8aaacc3597b855cffea1d708f4642f1d542a"),
            coin.CoinId()
        );
    }

    [Fact]
    public void SettersMutateInPlace()
    {
        using var coin = new Coin(new byte[32], new byte[32], 100);
        using var clone = coin.Clone();

        coin.SetAmount(ulong.MaxValue);

        Assert.Equal(ulong.MaxValue, coin.Amount());
        Assert.Equal(100UL, clone.Amount());
    }

    [Fact]
    public void WrongLengthThrows()
    {
        var error = Assert.ThrowsAny<ChikException>(() => new Coin(new byte[31], new byte[32], 100));
        Assert.Contains("expected 32 bytes, found 31", error.Message);
    }

    [Fact]
    public void SingleU64Constructor()
    {
        using var clvk = new Clvk();
        using var condition = new ReserveFee(100);

        Assert.Equal(100UL, condition.Amount());
        Assert.Equal(clvk.ReserveFee(100).TreeHash(), clvk.Alloc(new ClvkType.ReserveFee(condition)).TreeHash());
    }

    [Fact]
    public void BigIntRoundtrip()
    {
        using var clvk = new Clvk();

        foreach (var expected in new[] { "0", "-1", "-421489719874198729487129847", "4384723984791283749823764732649187498237483927482" })
        {
            Assert.Equal(expected, clvk.Int(expected).ToInt());
        }
    }

    [Fact]
    public void ClvkValueAllocation()
    {
        using var clvk = new Clvk();
        using var pk = PublicKey.Infinity();

        var cases = new (ClvkType Value, Program Expected)[]
        {
            (new ClvkType.Nil(), clvk.Nil()),
            (new ClvkType.Bool(true), clvk.Bool(true)),
            (new ClvkType.Int("-42"), clvk.Int("-42")),
            (new ClvkType.Atom([1, 2, 3]), clvk.Atom([1, 2, 3])),
            (new ClvkType.Text("Hello, world!"), clvk.String("Hello, world!")),
            (new ClvkType.PublicKey(pk), clvk.Atom(pk.ToBytes())),
        };

        foreach (var (value, expected) in cases)
        {
            Assert.Equal(expected.TreeHash(), clvk.Alloc(value).TreeHash());
        }
    }

    [Fact]
    public void CurryAddFunction()
    {
        using var clvk = new Clvk();

        var addMod = clvk.Deserialize(Convert.FromHexString("ff10ff02ff0580"));
        var addToTen = addMod.Curry([clvk.Int("10")]);
        using var output = addToTen.Run(clvk.List([clvk.Int("5")]), 10_000_000, true, ConsensusConstants.Mainnet(), null);

        Assert.Equal("15", output.Value().ToInt());
        Assert.Equal(1082UL, output.Cost());
    }

    [Fact]
    public void StaticMethods()
    {
        using var clvk = new Clvk();

        var program = clvk.Deserialize(Sdk.ConstantsP2DelegatedPuzzleOrHiddenPuzzle());

        Assert.Equal(Sdk.ConstantsP2DelegatedPuzzleOrHiddenPuzzleHash(), program.TreeHash());
    }

    [Fact]
    public void SimulatorTransaction()
    {
        using var sim = new Simulator();
        using var clvk = new Clvk();
        using var alice = sim.Bls(1000);

        var spend = clvk.DelegatedSpend([
            clvk.CreateCoin(alice.PuzzleHash(), 900, null),
            clvk.ReserveFee(100),
        ]);

        clvk.SpendStandardCoin(alice.Coin(), alice.Pk(), spend);
        sim.SpendCoins(clvk.CoinSpends(), [alice.Sk()]);

        var coins = sim.UnspentCoins(alice.PuzzleHash(), false);
        Assert.Single(coins);
        Assert.Equal(900UL, coins[0].Amount());
    }

    [Fact]
    public async Task RpcAgainstFullNodeSimulator()
    {
        using var sim = new FullNodeSimulator();
        using var server = await sim.StartServer();

        try
        {
            using var rpc = new RpcClient(server.Url());
            using var info = await rpc.GetNetworkInfo();

            Assert.True(info.Success());
            Assert.Equal("simulator0", info.NetworkName());
        }
        finally
        {
            server.Close();
        }
    }
}
