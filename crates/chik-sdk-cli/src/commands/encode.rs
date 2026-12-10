use anyhow::Result;
use chik_wallet_sdk::prelude::*;

use crate::args::EncodeCommand;

pub fn encode(args: &EncodeCommand) -> Result<()> {
    let data = parse_hex(&args.hex)?;
    let address = Bech32::new(data, args.prefix.clone()).encode()?;

    println!("{address}");

    Ok(())
}
