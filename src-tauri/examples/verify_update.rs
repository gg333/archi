//! Release-time smoke test using the same signature format as the updater.
use archive_app_lib::update_bundle::verify_bundle;
use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use std::{env, fs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args().collect();
    let [_, archive, signature, key] = args.as_slice() else {
        return Err("Expected package, signature and public key paths".into());
    };
    let decode = |path: &str| -> Result<String, Box<dyn std::error::Error>> {
        Ok(String::from_utf8(
            STANDARD.decode(fs::read_to_string(path)?.trim())?,
        )?)
    };
    let key = PublicKey::decode(&decode(key)?)?;
    let signature = Signature::decode(&decode(signature)?)?;
    let mut bytes = fs::read(archive)?;
    key.verify(&bytes, &signature, true)?;
    verify_bundle(&bytes, env!("CARGO_PKG_VERSION"))?;
    bytes[0] ^= 1;
    assert!(
        key.verify(&bytes, &signature, true).is_err(),
        "Corrupt package accepted"
    );
    println!("Verified version, bundle identity, signature and tamper rejection.");
    Ok(())
}
