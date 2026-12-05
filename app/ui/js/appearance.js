/**
 * Applique les réglages d'apparence sur <html> : les jetons CSS font le reste
 * (tokens.css). « Système » suit le thème clair ou sombre du système.
 */
const dark = window.matchMedia('(prefers-color-scheme: dark)');
let current = null;

export function applyAppearance(appearance) {
    current = appearance;
    const root = document.documentElement;
    const theme = appearance.theme === 'systeme' ? (dark.matches ? 'sombre' : 'clair') : appearance.theme;
    root.dataset.theme = theme === 'clair' ? 'light' : 'dark';
    root.dataset.accent = appearance.accent;
    root.dataset.density = appearance.density;
    root.dataset.text = appearance.text_size;
    root.dataset.motion = appearance.animations ? 'on' : 'off';
}

dark.addEventListener('change', () => {
    if (current?.theme === 'systeme') applyAppearance(current);
});
