/**
 * Fonds d'écran du bureau : thèmes dessinés en CSS, fonds animés (canvas) et
 * image de l'utilisateur (valeur « image », gardée sous IMAGE_KEY).
 */
import { LIVE_WALLPAPERS } from './live-wallpaper.js';

export const STILL_WALLPAPERS = ['aurore', 'ocean', 'crepuscule', 'foret', 'nuit', 'grille'];
export const WALLPAPERS = [...STILL_WALLPAPERS, ...LIVE_WALLPAPERS];
export const IMAGE_KEY = 'home.wallpaper';

/**
 * Valeur de fond acceptée à la lecture de l'état. Une nouvelle source de
 * fonds (Boutique : « boutique:<id> ») se déclare ici et dans
 * `applyWallpaper` (home.js).
 */
export function isWallpaper(name) {
    return WALLPAPERS.includes(name) || name === 'image' || /^boutique:[0-9a-f]{32}$/.test(name ?? '');
}
