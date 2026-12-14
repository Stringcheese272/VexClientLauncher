//! Release tool (never shipped): makes the signing key and signs launcher builds for the updater.
//!
//!   vexrelease keygen                      -> release-key/private.key (keep secret) + release-key/public.key
//!   vexrelease sign <exe> <version> <url> [notes | @notes.md]  -> prints latest.json

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::path::Path;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    let s = s.trim();
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("release-key");
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let private = dir.join("private.key");
            if private.exists() {
                eprintln!("{} already exists; refusing to replace it (installed launchers trust its public key).", private.display());
                std::process::exit(1);
            }
            let mut seed = [0u8; 32];
            getrandom::getrandom(&mut seed).expect("random");
            let key = SigningKey::from_bytes(&seed);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(&private, hex(&seed)).unwrap();
            std::fs::write(dir.join("public.key"), hex(key.verifying_key().as_bytes())).unwrap();
            println!("Wrote {} and public.key", private.display());
        }
        Some("sign") if args.len() >= 4 => {
            let seed: [u8; 32] = unhex(&std::fs::read_to_string(dir.join("private.key")).expect("release-key/private.key"))
                .try_into()
                .expect("32-byte key");
            let key = SigningKey::from_bytes(&seed);
            let bytes = std::fs::read(&args[1]).expect("exe");
            let json = serde_json::json!({
                "version": args[2],
                "url": args[3],
                "sha256": hex(&Sha256::digest(&bytes)),
                "signature": hex(&key.sign(&bytes).to_bytes()),
                // patch notes: text, or @file to read them from a file (one change per line, "- " bullets)
                "notes": match args.get(4) {
                    Some(n) if n.starts_with('@') => std::fs::read_to_string(&n[1..]).expect("notes file").trim().to_string(),
                    Some(n) => n.clone(),
                    None => String::new(),
                },
            });
            println!("{}", serde_json::to_string_pretty(&json).unwrap());
        }
        _ => {
            eprintln!("usage: vexrelease keygen | vexrelease sign <exe> <version> <url> [notes]");
            std::process::exit(2);
        }
    }
}
