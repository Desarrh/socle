//! Coût du module de traduction, sans fenêtre : RAM des tables (mémoire privée avant / après
//! `init` avec une table d'app de 1 000 textes) et durée d'un `tr!` en français et en anglais.
//! `cargo run --release --example i18n_cout`

use socle::tr;
use std::hint::black_box;
use std::time::Instant;

fn prive() -> usize {
    use windows_sys::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    unsafe {
        let mut c: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        c.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        GetProcessMemoryInfo(GetCurrentProcess(), (&mut c as *mut PROCESS_MEMORY_COUNTERS_EX).cast(), c.cb);
        c.PrivateUsage
    }
}

fn ns(n: u32, f: impl Fn()) -> f64 {
    let t = Instant::now();
    for _ in 0..n {
        f();
    }
    t.elapsed().as_nanos() as f64 / n as f64
}

fn main() {
    // table d'app réaliste : 1 000 textes de 20 à 60 caractères
    let mut t = String::from("@nom = English\n");
    for i in 0..1000 {
        t.push_str(&format!("Texte d'interface numéro {i} avec des accents éèà = Interface text number {i} with some words\n"));
    }
    let table: &'static str = Box::leak(t.into_boxed_str());
    let avant = prive();
    socle::i18n::init(&[("en", table)], "fr");
    let apres = prive();
    println!("init : +{} Ko de mémoire privée (1 000 textes de l'app + ~90 du socle)", (apres as isize - avant as isize) / 1024);

    let n = 2_000_000;
    let fr = ns(n, || {
        black_box(tr!(black_box("Texte d'interface numéro 500 avec des accents éèà")));
    });
    socle::i18n::set("en");
    let en = ns(n, || {
        black_box(tr!(black_box("Texte d'interface numéro 500 avec des accents éèà")));
    });
    let absent = ns(n, || {
        black_box(tr!(black_box("Texte absent de la table, reste en français")));
    });
    let args = ns(n / 10, || {
        black_box(tr!("{n} fichier|{n} fichiers", n = black_box(42)));
    });
    println!("tr! français : {fr:.1} ns · anglais : {en:.1} ns · absent : {absent:.1} ns · avec argument et pluriel : {args:.0} ns");
    println!("soit {:.3} ms pour 1 000 textes traduits par image", en * 1000.0 / 1e6);
}
