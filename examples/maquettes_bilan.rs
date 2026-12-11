//! Maquettes de la 2e vague : bilan (sombre et clair). Voir examples/commun/maquettes.rs.
//! `cargo run --release --example maquettes_bilan --features "habillage testmode" -- tout C:\\Dev\\maquettes`
#![allow(dead_code, unused_imports)]
include!("commun/maquettes.rs");

fn catalogue() -> Vec<Maquette> {
    vec![]
}

fn main() {
    lancer(catalogue)
}
