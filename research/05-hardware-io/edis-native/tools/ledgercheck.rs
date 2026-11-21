// Loads a ledger directory with the emulator's loader and prints the refusals or each ledger's
// capabilities: ledgercheck <dir>
use eec_emu::ledger::Registry;
fn main() {
    let d = std::env::args().nth(1).unwrap();
    match Registry::load_dir(std::path::Path::new(&d)) {
        Ok(r) => {
            for l in &r.ledgers {
                println!("{} {} capabilities {:?}", l.strategy, l.source, l.profile.capabilities.iter().map(|c| c.name()).collect::<Vec<_>>());
            }
        }
        Err(rs) => {
            for r in rs {
                println!("REFUSED: {r}");
            }
            std::process::exit(1);
        }
    }
}
