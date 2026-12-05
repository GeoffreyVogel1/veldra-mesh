/**
 * Applications facultatives du bureau (installées depuis la Boutique) :
 * lecture de la liste et demandes d'installation ou de retrait. Le bureau
 * (home.js) écoute `desktop:install-app` et `desktop:remove-app` (detail :
 * l'identifiant), met à jour son état puis émet `desktop:apps-changed`
 * (detail : la nouvelle liste). Les données des applications (notes,
 * événements…) ne sont jamais effacées au retrait.
 */
import { OPTIONAL_APPS } from './apps.js';
import { loadState } from './state.js';

export { OPTIONAL_APPS };

/** Identifiants des applications facultatives installées sur ce PC. */
export function installedApps() {
    return [...loadState().installedApps];
}

export function installApp(id) {
    document.dispatchEvent(new CustomEvent('desktop:install-app', { detail: id }));
}

export function removeApp(id) {
    document.dispatchEvent(new CustomEvent('desktop:remove-app', { detail: id }));
}
