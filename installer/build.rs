//! The payloads that the installer carries: each file
//! `<variant>.tar.gz` of the directory `AILDB_PAYLOAD_DIR` is put into
//! the executable. Without the variable it carries none, as in a
//! test, and a payload is then named by `--payload`.

use std::fmt::Write;
use std::path::PathBuf;

/// The variants an installer can carry; the others are fetched.
const CARRIED: [&str; 3] = ["cpu", "vulkan", "metal"];

fn main() {
    println!("cargo:rerun-if-env-changed=AILDB_PAYLOAD_DIR");
    // what `payload::cuda` is compiled with
    for name in ["AILDB_CUDA_URL", "AILDB_CUDA_SHA256", "AILDB_CUDA_BYTES"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let mut source = String::from("pub static CARRIED: &[(&str, &[u8])] = &[\n");
    if let Some(dir) = std::env::var_os("AILDB_PAYLOAD_DIR").filter(|d| !d.is_empty()) {
        let dir = PathBuf::from(dir);
        for variant in CARRIED {
            let file = dir.join(format!("{variant}.tar.gz"));
            println!("cargo:rerun-if-changed={}", file.display());
            if let Ok(file) = file.canonicalize() {
                // a path is written as a string of Rust, with its
                // quotes and its backslashes escaped
                let _ = writeln!(source, "    ({variant:?}, include_bytes!({file:?})),");
            }
        }
    }
    source.push_str("];\n");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    std::fs::write(out.join("carried.rs"), source).expect("the directory of the build is written");
}
