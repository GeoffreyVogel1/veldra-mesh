//! Réglages > Affichage, « Vrai plein écran ».
//!
//! Option active : la fenêtre est en plein écran (barre des tâches du
//! système cachée) dès l'ouverture et dès qu'on coche l'option ; le bouton
//! Agrandir l'y remet après une sortie par Échap ou F11. Option coupée : la
//! fenêtre revient agrandie normalement, barre des tâches visible.
//!
//! Chaque changement d'état de la fenêtre déclenche des redimensionnements
//! en rafale : pendant `SETTLE_MS` après un changement voulu, ils sont
//! ignorés, sinon la fenêtre repartait d'elle-même en plein écran.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tauri::{Emitter, Manager};
use veldra_core::settings::Settings;

static ON: AtomicBool = AtomicBool::new(false);
/// Dernier changement d'état voulu (ms).
static CHANGED_AT: AtomicU64 = AtomicU64::new(0);
const SETTLE_MS: u64 = 1200;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn settling() -> bool {
    now_ms().saturating_sub(CHANGED_AT.load(Ordering::SeqCst)) < SETTLE_MS
}

/// Met la fenêtre en plein écran ou en fenêtre agrandie normale.
fn apply(window: &tauri::WebviewWindow, fullscreen: bool) {
    CHANGED_AT.store(now_ms(), Ordering::SeqCst);
    if fullscreen {
        // Passer par une fenêtre non agrandie : certains gestionnaires de
        // fenêtres (GNOME, KDE) gardent sinon la barre des tâches.
        let _ = window.unmaximize();
        let _ = window.set_fullscreen(true);
    } else {
        let _ = window.set_fullscreen(false);
        let _ = window.maximize();
    }
    let _ = window.emit("plein-ecran", fullscreen);
}

/// Relecture de l'état de la fenêtre, l'option active : certains
/// gestionnaires (Cinnamon sous X11) agrandissent sans envoyer de
/// redimensionnement exploitable.
const WATCH_EVERY: Duration = Duration::from_millis(700);

/// Au démarrage : option active, la fenêtre s'ouvre en plein écran.
pub fn init(app: &tauri::AppHandle) {
    let on = Settings::load().display.true_fullscreen;
    ON.store(on, Ordering::SeqCst);
    let watched = app.clone();
    let _ = std::thread::Builder::new()
        .name("plein-ecran".into())
        .spawn(move || loop {
            std::thread::sleep(WATCH_EVERY);
            if !ON.load(Ordering::SeqCst) || settling() {
                continue;
            }
            let Some(w) = watched.get_webview_window("main") else {
                continue;
            };
            if w.is_maximized().unwrap_or(false) && !w.is_fullscreen().unwrap_or(false) {
                apply(&w, true);
            }
        });
    if on {
        if let Some(window) = app.get_webview_window("main") {
            // Après l'affichage de la fenêtre, sinon le gestionnaire l'ignore.
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(400));
                apply(&window, true);
            });
        }
    }
}

/// Vérification d'après un redimensionnement déjà prévue.
static PENDING: AtomicBool = AtomicBool::new(false);
/// Le gestionnaire de fenêtres annonce la nouvelle taille avant l'état
/// « agrandie » : on relit l'état un peu après.
const CHECK_AFTER_MS: u64 = 300;

/// Bouton Agrandir avec l'option active : plein écran.
pub fn on_resized(window: &tauri::Window) {
    if !ON.load(Ordering::SeqCst) || window.label() != "main" || settling() {
        return;
    }
    if PENDING.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(w) = window.app_handle().get_webview_window("main") else {
        PENDING.store(false, Ordering::SeqCst);
        return;
    };
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(CHECK_AFTER_MS));
        PENDING.store(false, Ordering::SeqCst);
        if !ON.load(Ordering::SeqCst) || settling() {
            return;
        }
        let maximized = w.is_maximized().unwrap_or(false);
        let fullscreen = w.is_fullscreen().unwrap_or(false);
        if maximized && !fullscreen {
            apply(&w, true);
        }
    });
}

/// L'option vient de changer : la fenêtre suit tout de suite.
#[tauri::command]
pub fn fullscreen_mode(window: tauri::WebviewWindow, on: bool) {
    let was = ON.swap(on, Ordering::SeqCst);
    let fullscreen = window.is_fullscreen().unwrap_or(false);
    if on && !fullscreen {
        apply(&window, true);
    } else if !on && (was || fullscreen) {
        apply(&window, false);
    }
}

/// La page voit sa fenêtre agrandie (taille de l'écran moins la barre des
/// tâches) : avec l'option active, plein écran. Indépendant de l'état que
/// rapporte le gestionnaire de fenêtres, peu fiable sous Cinnamon.
#[tauri::command]
pub fn fullscreen_enter(window: tauri::WebviewWindow) {
    if ON.load(Ordering::SeqCst) && !settling() {
        apply(&window, true);
    }
}

/// Échap ou F11 : sortie du plein écran, fenêtre normale (non agrandie).
#[tauri::command]
pub fn fullscreen_leave(window: tauri::WebviewWindow) {
    if window.is_fullscreen().unwrap_or(false) {
        CHANGED_AT.store(now_ms(), Ordering::SeqCst);
        let _ = window.set_fullscreen(false);
        let _ = window.unmaximize();
        let _ = window.emit("plein-ecran", false);
    }
}
