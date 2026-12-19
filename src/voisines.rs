//! Retrouver les autres applis de la suite sans chemin écrit en dur : elles sont cherchées à partir
//! de l'exe en cours, donc déplacer le dossier qui les contient ne casse rien.

use std::path::{Path, PathBuf};

/// Dossier qui contient ceux des applis, quand l'exe est dans `<racine>\<appli>\dist\` ou sous
/// `<racine>\<appli>\target\`. `None` pour une appli installée ailleurs.
pub fn racine() -> Option<PathBuf> {
    racine_de(&std::env::current_exe().ok()?)
}

fn racine_de(exe: &Path) -> Option<PathBuf> {
    let d = exe.ancestors().skip(1).find(|d| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("dist") || n.eq_ignore_ascii_case("target")))?;
    Some(d.parent()?.parent()?.to_path_buf())
}

/// Exe d'une appli voisine. `dossiers` : ses dossiers de projet possibles (« lecteur-universel ») ;
/// `noms` : ses exe possibles, le nom public d'abord (« Viewer.exe »). Cherchée à côté de l'exe en
/// cours, dans [`racine`], puis dans l'installation faite par Copper (`…\Copper\Viewer\Viewer.exe`).
pub fn trouver(dossiers: &[&str], noms: &[&str]) -> Option<PathBuf> {
    let copper = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join("Programs").join("Copper"));
    trouver_depuis(&std::env::current_exe().ok()?, copper.as_deref(), dossiers, noms)
}

fn trouver_depuis(exe: &Path, copper: Option<&Path>, dossiers: &[&str], noms: &[&str]) -> Option<PathBuf> {
    let ici = exe.parent()?;
    let public = noms.first()?.trim_end_matches(".exe");
    let mut d = vec![ici.to_path_buf()];
    if let Some(r) = racine_de(exe) {
        d.extend(dossiers.iter().map(|x| r.join(x).join("dist")));
        d.extend(dossiers.iter().map(|x| r.join(x).join("target").join("release")));
    }
    d.extend(ici.parent().map(|p| p.join(public)));
    d.extend(copper.map(|c| c.join(public)));
    d.iter().flat_map(|d| noms.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voisines_suivent_le_dossier() {
        let t = std::env::temp_dir().join(format!("socle-voisines-{}", std::process::id()));
        let pose = |p: &str| {
            let p = t.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(&p, b"").unwrap();
            p
        };
        let noms = ["Viewer.exe", "lecteur-universel.exe"];
        let v = |exe: &Path, copper: &str| trouver_depuis(exe, Some(&t.join(copper)), &["lecteur-universel"], &noms);
        // dossier de projets, où qu'il soit
        let files = pose(r"a\explorateur\dist\Files.exe");
        assert_eq!(racine_de(&files), Some(t.join("a")));
        assert_eq!(v(&files, "rien"), None);
        let ancien = pose(r"a\lecteur-universel\dist\lecteur-universel.exe");
        assert_eq!(v(&files, "rien"), Some(ancien));
        let viewer = pose(r"a\lecteur-universel\dist\Viewer.exe");
        assert_eq!(v(&files, "rien"), Some(viewer.clone()), "le nom public d'abord");
        assert_eq!(v(&t.join(r"a\explorateur\target\debug\deps\files.exe"), "rien"), Some(viewer));
        // installation faite par Copper, vue d'une voisine puis d'ailleurs
        let installe = pose(r"Copper\Viewer\Viewer.exe");
        assert_eq!(racine_de(&t.join(r"Copper\Files\Files.exe")), None);
        assert_eq!(v(&t.join(r"Copper\Files\Files.exe"), "rien"), Some(installe.clone()));
        assert_eq!(v(&t.join(r"ailleurs\x\Files.exe"), "Copper"), Some(installe));
        let _ = std::fs::remove_dir_all(&t);
    }
}
