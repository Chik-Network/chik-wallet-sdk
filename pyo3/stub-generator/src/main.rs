use std::fs;

const STUBS: &str = binky_macro::binky_pyo3_stubs!("bindings.json");

fn main() {
    fs::write("pyo3/chik_wallet_sdk.pyi", STUBS).unwrap();
}
