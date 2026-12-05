/**
 * Réglages > Affichage : « Vrai plein écran ». Option active, la fenêtre est
 * en plein écran (barre des tâches du système cachée) dès l'ouverture et dès
 * qu'on coche ; le bouton Agrandir l'y remet ; Échap ou F11 en sortent.
 * Cocher ou décocher enregistre le réglage, applique l'état de la fenêtre,
 * puis recharge toute la fenêtre pour qu'elle se redessine à sa taille.
 */
import { api, onAppEvent } from './api.js';
import { t } from './i18n.js';
import { toast } from './ui.js';

const RELOAD_AFTER_MS = 600;
const RESIZE_CHECK_MS = 250;
/** Marge en pixels (bordures du gestionnaire de fenêtres). */
const SLACK = 8;
/**
 * Barre de titre ajoutée par le gestionnaire de fenêtres (32 px sous
 * Cinnamon) : la page ne la voit pas, ni dans innerHeight ni dans outerHeight.
 */
const TITLE_BAR = 64;

function maximizedNotFullscreen() {
    const { availWidth, availHeight, width, height } = window.screen;
    const w = Math.max(window.innerWidth, window.outerWidth);
    const h = Math.max(window.innerHeight, window.outerHeight);
    const fillsWork = w >= availWidth - SLACK && h >= availHeight - TITLE_BAR;
    const fillsScreen = w >= width - SLACK && h >= height - SLACK;
    return fillsWork && !fillsScreen;
}

export function initDisplay(view, save) {
    const box = view.querySelector('[data-true-fullscreen]');
    let on = false;
    let saved = false;

    box.addEventListener('change', async () => {
        const wanted = box.checked;
        // La fenêtre suit tout de suite ; l'enregistrement (service parfois
        // occupé) se fait ensuite, puis la fenêtre est rechargée.
        on = wanted;
        api.fullscreenMode(wanted).catch(() => {});
        box.disabled = true;
        saved = false;
        await save({ display: { true_fullscreen: wanted } });
        if (!saved) {
            // Réglage refusé : la fenêtre reprend l'état enregistré.
            on = !wanted;
            box.checked = on;
            box.disabled = false;
            api.fullscreenMode(on).catch(() => {});
            return;
        }
        setTimeout(() => location.reload(), RELOAD_AFTER_MS);
    });

    document.addEventListener('settings:changed', (event) => {
        const next = Boolean(event.detail?.display?.true_fullscreen);
        box.checked = next;
        box.disabled = false;
        saved = true;
        if (next !== on) {
            on = next;
            api.fullscreenMode(on).catch(() => {});
        }
    });

    document.addEventListener('keydown', (event) => {
        if (!on || (event.key !== 'Escape' && event.key !== 'F11')) return;
        // Échap ferme d'abord une fenêtre de dialogue ouverte.
        if (event.key === 'Escape' && document.querySelector('dialog[open]')) return;
        api.fullscreenLeave().catch(() => {});
    });

    // Bouton Agrandir du système : la fenêtre prend toute la place hors
    // barre des tâches, sans être en plein écran.
    let check = null;
    window.addEventListener('resize', () => {
        if (!on) return;
        clearTimeout(check);
        check = setTimeout(() => {
            if (maximizedNotFullscreen()) api.fullscreenEnter().catch(() => {});
        }, RESIZE_CHECK_MS);
    });

    onAppEvent('plein-ecran', (entered) => {
        if (entered) toast(t('set.fullscreenHint'));
    });
}
