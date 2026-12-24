//! Rebuild stan when a rule file is added or removed; Cargo only notices edits to files it already knows.

fn main() {
    println!("cargo::rerun-if-changed=rules");
}
