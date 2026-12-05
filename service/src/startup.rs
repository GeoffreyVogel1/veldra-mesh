//! Démarrage surveillé : chaque étape est notée. Un démarrage qui n'a pas
//! abouti au bout de `LIMIT` est figé (une étape en attend une autre) : on
//! note l'étape dans le journal et le service s'arrête, puis repart
//! (systemd sous Linux, la fenêtre sous Windows). Un démarrage normal prend
//! quelques secondes.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(120);

static STEP: Mutex<&str> = Mutex::new("lancement");
static READY: AtomicBool = AtomicBool::new(false);

pub fn step(name: &'static str) {
    if let Ok(mut s) = STEP.lock() {
        *s = name;
    }
}

pub fn done() {
    READY.store(true, Ordering::SeqCst);
}

pub fn watchdog() {
    let _ = std::thread::Builder::new()
        .name("demarrage".into())
        .spawn(|| {
            std::thread::sleep(LIMIT);
            if !READY.load(Ordering::SeqCst) {
                let step = STEP.lock().map(|s| *s).unwrap_or("?");
                eprintln!(
                    "démarrage figé à l'étape « {step} » : le service s'arrête pour repartir"
                );
                std::process::exit(3);
            }
        });
}
