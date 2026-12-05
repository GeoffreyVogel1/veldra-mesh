/**
 * Met en place les plugins installés : leur page dans le menu de gauche,
 * leur appli sur l'accueil, leurs couleurs. Relu au démarrage et quand la
 * Boutique émet `plugins:reload` (installation, désinstallation, essai).
 */
import { api } from '../api.js';
import { t } from '../i18n.js';
import { el, icon } from '../ui.js';
import { registerPluginApps } from '../desktop/apps.js';
import { broadcast, pluginFrame } from './host.js';
import { dropOthers, restoreTheme } from './theme.js';

const SECTIONS = { discover: 'chaines', files: 'telechargements', community: 'messages' };
let mounted = [];

export const viewName = (id) => `plugin-${id}`;

/** Plugins installés tels que le menu et l'accueil les montrent. */
export function installedPlugins() {
    return mounted;
}

export async function initPlugins() {
    document.addEventListener('plugins:reload', () => { load().catch(() => {}); });
    document.addEventListener('view:show', (e) => showPage(e.detail));
    // Thème clair ou sombre changé : les plugins affichés sont prévenus.
    new MutationObserver(() => {
        broadcast('theme', { theme: document.documentElement.dataset.theme === 'light' ? 'light' : 'dark' });
    }).observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] });
    await load().catch(() => { /* service pas prêt : la Boutique relancera */ });
}

async function load() {
    const list = await api.pluginsList();
    const plugins = list.map((p) => ({ ...p, permissions: p.permissions ?? [] }));
    const changed = JSON.stringify(plugins) !== JSON.stringify(mounted);
    if (!changed) return;
    unmount();
    mounted = plugins;
    plugins.forEach((p) => {
        restoreTheme(p);
        if (p.menu) mountMenu(p);
    });
    dropOthers(plugins.map((p) => p.id));
    registerPluginApps(plugins.filter((p) => p.home));
    document.dispatchEvent(new CustomEvent('plugins:changed', { detail: plugins }));
    // La page affichée était celle d'un plugin retiré : retour à l'accueil.
    const current = location.hash.slice(1);
    if (current.startsWith('plugin-') && !plugins.some((p) => viewName(p.id) === current)) location.hash = 'accueil';
    else if (current.startsWith('plugin-')) showPage(current);
}

function unmount() {
    document.querySelectorAll('[data-plugin-link], [data-plugin-view]').forEach((n) => n.remove());
}

function mountMenu(p) {
    const name = viewName(p.id);
    const after = document.querySelector(`.sidebar__link[data-view-link="${SECTIONS[p.menu.section] ?? 'telechargements'}"]`);
    const link = el('a', { class: 'sidebar__link', href: `#${name}`, dataset: { viewLink: name, pluginLink: p.id }, title: p.menu.title },
        icon('package'), el('span', { class: 'sidebar__text', text: p.menu.title }));
    // Après les autres plugins de la même rubrique.
    let anchor = after;
    while (anchor?.nextElementSibling?.dataset.pluginLink) anchor = anchor.nextElementSibling;
    anchor?.after(link);
    const view = el('section', { class: 'view view--plugin', hidden: true, dataset: { view: name, pluginView: p.id } },
        el('div', { class: 'view-head' },
            el('div', {},
                el('h1', { class: 'view-head__title', text: p.menu.title }),
                el('p', { class: 'view-head__sub', text: p.test ? t('plugins.testBadge') : t('plugins.by', { name: p.publisher_name || '?', version: p.version }) }))),
        el('div', { class: 'plugin-page', dataset: { pluginPage: '' } }));
    document.getElementById('content').append(view);
}

/** L'iframe d'une page n'est créée qu'à sa première ouverture. */
function showPage(name) {
    if (!name?.startsWith('plugin-')) return;
    const view = document.querySelector(`[data-view="${name}"]`);
    const p = mounted.find((x) => viewName(x.id) === name);
    const holder = view?.querySelector('[data-plugin-page]');
    if (!p || !holder || holder.firstChild) return;
    holder.append(pluginFrame(p, p.menu.page ?? p.entry, 'menu'));
}
