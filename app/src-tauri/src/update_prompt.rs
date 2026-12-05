//! Mise à jour en attente : une nouvelle version a été installée à côté de
//! la fenêtre (de pair à pair, ou par l'outil de développement), mais la
//! fenêtre tourne encore sur l'ancienne. L'interface demande alors s'il faut
//! redémarrer ; à la fermeture, la nouvelle version est prête pour la
//! prochaine ouverture et le service est relancé dessus.

use std::path::PathBuf;
use std::process::{Command, Stdio};

use serde_json::{json, Value};
use veldra_core::release;

use crate::commands::{blocking, CommandResult};

/// Numéro de la version installée sur le disque (`veldrad build-id`).
fn installed_build() -> Option<u64> {
    let exe = crate::service::service_exe()?;
    let out = Command::new(exe)
        .arg("build-id")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout).trim().parse().ok()
}

/// Vrai si une version plus récente que celle de la fenêtre est installée.
pub fn pending() -> bool {
    let current = release::current_build();
    current > 0 && installed_build().is_some_and(|b| b > current)
}

/// Exécutable de l'application installée (le chemin de la fenêtre en cours
/// peut désigner l'ancien fichier, déjà remplacé).
pub(crate) fn installed_app() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let name = if cfg!(windows) {
        "veldra.exe"
    } else {
        "veldra"
    };
    let path = dir.join(name);
    path.exists().then_some(path)
}

#[tauri::command]
pub async fn update_pending() -> CommandResult<Value> {
    blocking(|| {
        Ok(json!({
            "pending": pending(),
            "current": release::current_build(),
            "installed": installed_build(),
        }))
    })
    .await
}

/// Ferme la fenêtre et rouvre la nouvelle version.
#[tauri::command]
pub fn update_restart(app: tauri::AppHandle) -> CommandResult<()> {
    let exe = installed_app().ok_or("Nouvelle version introuvable.")?;
    restart_service_if_old();
    Command::new(exe)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Redémarrage impossible : {e}"))?;
    app.exit(0);
    Ok(())
}

/// Le service se relance seul après une mise à jour ; s'il tourne encore sur
/// une version plus ancienne que celle installée, on le relance ici.
pub fn restart_service_if_old() {
    let Some(installed) = installed_build() else {
        return;
    };
    let running = veldra_core::local_api::fetch_status()
        .ok()
        .map(|s| s.build)
        .unwrap_or(0);
    if running > 0 && running < installed {
        if let Ok(mut child) = crate::service::spawn("install") {
            let _ = child.wait();
        }
    }
}
