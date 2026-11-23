//! Every image the window scan found with DCL switched on (research/06-diagnostics/dcl-research/
//! scan.tsv: class "yes" and a handshake or a CART-mode start-up; 57 images in 27 strategies)
//! talks to the CART model. The 56 handshake images answer Echo Module ID with 0x01 and, after
//! Go CART, send CART frames at the rate their Go CART constant selects (CCR 0x93 = 19200,
//! 0x92 = 9600), numbered 0-F with valid parity. CZAJL/DZA1 sends CART frames at 2400 from
//! start-up without any handshake.
mod dcl_common;

use dcl_common::*;
use eec_emu::dcl::Dcl;

#[derive(Debug)]
enum Expect {
    Handshake { baud: u32 },
    CartAtStartup,
}

/// The DCL-on rows of scan.tsv, by image path under `research/09-calibrations/`: the scan's
/// paths are catalog paths of its day (under `roms/public/`), mapped by `roms/MOVED.tsv`.
fn catalogue() -> Vec<(String, Expect)> {
    let moved = moved();
    let text = std::fs::read_to_string(research().join("scan.tsv")).expect("scan.tsv");
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap().split('\t').collect();
    let col = |name: &str| head.iter().position(|&h| h == name).unwrap_or_else(|| panic!("column {name}"));
    let (path, class, init, hs) = (col("path"), col("class"), col("ccr_init_idle"), col("handshake"));
    let mut v = Vec::new();
    for l in lines {
        let f: Vec<&str> = l.split('\t').collect();
        if f[class] != "yes" {
            continue;
        }
        let e = if f[hs].contains("UTB@") {
            // The Go CART value is the CCR write after the reply: "2205ms:CCR@xxxx=93".
            let go = f[hs].split(',').find(|x| x.starts_with("2205ms:CCR@")).expect("Go CART write");
            let baud = match &go[go.len() - 2..] {
                "93" => 19200,
                "92" => 9600,
                other => panic!("{}: Go CART value {other}", f[path]),
            };
            Expect::Handshake { baud }
        } else if f[init].ends_with("=90") {
            Expect::CartAtStartup
        } else {
            continue; // DC/LUX0: switched off (dcl_strategies.rs)
        };
        v.push((moved.get(&format!("public/{}", f[path])).cloned().unwrap_or_else(|| f[path].to_string()), e));
    }
    v
}

/// Run one image; `Err` says why it failed.
fn check(path: &str, e: &Expect) -> Result<(), String> {
    let mut cpu = machine(path).ok_or("corpus absent")?;
    let mut d = Dcl::new();
    boot(&mut cpu, &mut d, 2.0);
    let baud = match *e {
        Expect::Handshake { baud } => {
            let id = d.echo_module_id(&mut cpu).map_err(|x| format!("Echo Module ID: {x}"))?;
            if id != 0x01 {
                return Err(format!("Echo Module ID answered {id:02x}"));
            }
            let got = d.go_cart(&mut cpu).map_err(|x| format!("Go CART: {x}"))?;
            if got != baud {
                return Err(format!("CART at {got} baud, expected {baud}"));
            }
            baud
        }
        Expect::CartAtStartup => {
            if cpu.bus.cart().unwrap().stats.bytes_sent != 0 {
                return Err("sent UART characters".into());
            }
            d.detect_baud(&mut cpu).map_err(|x| format!("no frames: {x}"))?
        }
    };
    let c = cpu.bus.cart().unwrap();
    if c.uart_mode() || c.baud() != baud {
        return Err(format!("CART not in CART mode at {baud}: CCR {:02x}", c.ccr()));
    }
    // One full block: frame numbers 0-F in order, every IW0 with valid parity.
    let b = d.run_blocks(&mut cpu, vec![eec_emu::dcl::Plan::silent()]).map_err(|x| format!("blocks: {x}"))?;
    let ids: Vec<Option<u8>> = b[0].frames.iter().map(|f| f.id).collect();
    if ids != (0..16).map(Some).collect::<Vec<_>>() {
        return Err(format!("frame numbers {ids:?}"));
    }
    if matches!(e, Expect::CartAtStartup) && baud != 2400 {
        return Err(format!("started at {baud}"));
    }
    Ok(())
}

#[test]
fn every_dcl_on_image_talks_to_the_cart() {
    if !corpus().is_dir() {
        return;
    }
    let cat = catalogue();
    let handshake = cat.iter().filter(|(_, e)| matches!(e, Expect::Handshake { .. })).count();
    let startup: Vec<&str> = cat.iter().filter(|(_, e)| matches!(e, Expect::CartAtStartup)).map(|(p, _)| p.as_str()).collect();
    assert_eq!((cat.len(), handshake), (57, 56), "the scan's DCL-on images");
    assert_eq!(startup, ["CZAJL/roms/DZA1.bin"]);
    let at19200 = cat.iter().filter(|(_, e)| matches!(e, Expect::Handshake { baud: 19200 })).count();
    assert_eq!(at19200, 34, "the 81C62 (19200) group");

    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let chunk = cat.len().div_ceil(threads);
    let failures: Vec<String> = std::thread::scope(|s| {
        let handles: Vec<_> = cat
            .chunks(chunk)
            .map(|part| s.spawn(move || part.iter().filter_map(|(p, e)| check(p, e).err().map(|why| format!("{p}: {why}"))).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(failures.is_empty(), "{} of {} images fail:\n{}", failures.len(), cat.len(), failures.join("\n"));
}
