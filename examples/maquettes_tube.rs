//! Maquettes de la 2e vague : tube (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_tube --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

fn catalogue() -> Vec<Maquette> {
    vec![]
}

fn main() {
    lancer(catalogue)
}
