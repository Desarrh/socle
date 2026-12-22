//! Arrêt ou redémarrage de Windows, fermeture de session : l'appli enregistre et remet en état
//! avant que Windows ne la tue.
//!
//! Windows prévient les fenêtres par `WM_QUERYENDSESSION` (« d'accord pour s'arrêter ? ») puis
//! `WM_ENDSESSION` (« c'est parti ») ; winit ne transmet ni l'un ni l'autre, et une appli cachée
//! près de l'horloge n'en saurait rien. Une petite fenêtre jamais montrée, sur son propre fil,
//! les reçoit : elle appelle `quitter` et retient Windows le temps que l'appli se ferme.
//!
//! [`crate::copper::ecouter`] le fait déjà avec sa propre fermeture : rien à ajouter dans une appli
//! qui l'appelle. [`en_cours`] permet de sauter une question (« quitter quand même ? »).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, WM_ENDSESSION, WM_QUERYENDSESSION, WNDCLASSW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

/// Windows tue une appli muette après 5 s.
const DELAI: Duration = Duration::from_millis(4500);

static EN_COURS: AtomicBool = AtomicBool::new(false);
static DEJA: AtomicBool = AtomicBool::new(false);

/// Windows s'arrête, ou la session se ferme : ne plus rien demander, enregistrer et quitter.
pub fn en_cours() -> bool {
    EN_COURS.load(Ordering::SeqCst)
}

/// Au démarrage : `quitter` est appelée (sur un autre fil) quand Windows s'arrête. Comme pour
/// Copper, elle demande à l'appli de se fermer ; l'appli a alors 4,5 s pour enregistrer, remettre
/// en état et terminer son processus. Le premier appel compte, les suivants sont sans effet.
pub fn ecouter(quitter: impl Fn() + Send + 'static) {
    if !DEJA.swap(true, Ordering::SeqCst) {
        lancer(Box::new(quitter), DELAI, None);
    }
}

struct Ecoute {
    quitter: Box<dyn Fn() + Send>,
    delai: Duration,
}

thread_local! {
    static ECOUTE: std::cell::RefCell<Option<Ecoute>> = const { std::cell::RefCell::new(None) };
}

fn lancer(quitter: Box<dyn Fn() + Send>, delai: Duration, pret: Option<Sender<isize>>) {
    let _ = std::thread::Builder::new().name("socle-arret".into()).spawn(move || {
        ECOUTE.with(|e| *e.borrow_mut() = Some(Ecoute { quitter, delai }));
        let classe: Vec<u16> = "Socle.Arret\0".encode_utf16().collect();
        unsafe {
            let mut c: WNDCLASSW = std::mem::zeroed();
            c.lpfnWndProc = Some(proc);
            c.lpszClassName = classe.as_ptr();
            RegisterClassW(&c); // déjà connue : sans effet
            // fenêtre ordinaire jamais affichée : les fenêtres « message seul » ne sont pas prévenues
            let null = std::ptr::null_mut();
            let h = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, classe.as_ptr(), std::ptr::null(), WS_POPUP, 0, 0, 0, 0, null, null, null, std::ptr::null());
            if let Some(p) = pret {
                let _ = p.send(h as isize);
            }
            let mut m = std::mem::zeroed();
            while !h.is_null() && GetMessageW(&mut m, null, 0, 0) > 0 {
                DispatchMessageW(&m);
            }
        }
    });
}

unsafe extern "system" fn proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        // d'accord ; rien n'est fait ici, une autre appli peut encore annuler l'arrêt
        WM_QUERYENDSESSION => 1,
        WM_ENDSESSION if w != 0 => {
            EN_COURS.store(true, Ordering::SeqCst);
            ECOUTE.with(|e| {
                if let Some(e) = &*e.borrow() {
                    let fin = Instant::now() + e.delai;
                    (e.quitter)();
                    // la fin du processus coupe cette attente ; Windows continue dès le retour
                    std::thread::sleep(fin.saturating_duration_since(Instant::now()));
                }
            });
            0
        }
        _ => unsafe { DefWindowProcW(h, msg, w, l) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, atomic::AtomicU32, mpsc::channel};
    use windows_sys::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SendMessageW};

    /// Tasks S3, Control D5 : prévenue à l'arrêt, pas à une simple question ni à un arrêt annulé.
    /// Les messages ne sont envoyés qu'à la fenêtre cachée de l'essai.
    #[test]
    fn previent_a_l_arret() {
        let n = Arc::new(AtomicU32::new(0));
        let (tx, rx) = channel();
        let n2 = n.clone();
        lancer(Box::new(move || _ = n2.fetch_add(1, Ordering::SeqCst)), Duration::from_millis(150), Some(tx));
        let h = rx.recv_timeout(Duration::from_secs(10)).unwrap() as HWND;
        assert!(!h.is_null());
        let envoyer = |m, w| unsafe { SendMessageW(h, m, w, 0) };
        assert_eq!(unsafe { IsWindowVisible(h) }, 0);
        assert_eq!(envoyer(WM_QUERYENDSESSION, 0), 1, "l'appli ne bloque pas l'arrêt");
        assert_eq!(envoyer(WM_ENDSESSION, 0), 0, "arrêt annulé");
        assert!(n.load(Ordering::SeqCst) == 0 && !en_cours());
        let t = Instant::now();
        envoyer(WM_ENDSESSION, 1);
        assert_eq!(n.load(Ordering::SeqCst), 1);
        assert!(en_cours() && t.elapsed() >= Duration::from_millis(140), "Windows est retenu le temps de fermer");
    }
}
