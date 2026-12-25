//! Writes the TypeScript types. With `--check`, fails when the file is outdated.

use std::{error::Error, fs, path::Path};

const TARGET: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/mobile/src/lib/ipc/bindings.ts");

fn main() -> Result<(), Box<dyn Error>> {
    let expected = fitness_contracts::typescript::bindings();
    if std::env::args().any(|a| a == "--check") {
        if fs::read_to_string(TARGET).unwrap_or_default() != expected {
            return Err("TypeScript types are outdated. Run `pnpm types`.".into());
        }
        return Ok(());
    }
    if let Some(dir) = Path::new(TARGET).parent() {
        fs::create_dir_all(dir)?;
    }
    Ok(fs::write(TARGET, expected)?)
}
