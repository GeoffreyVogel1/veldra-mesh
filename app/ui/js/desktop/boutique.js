/**
 * La Boutique du bureau : des fonds d'écran (fixes ou animés), des plugins
 * et une vitrine de logiciels, publiés par les autres utilisateurs et
 * signés par leur auteur. Un fond est une image, une vidéo ou les réglages
 * d'une scène intégrée ; un logiciel est seulement téléchargé, jamais
 * lancé. Un plugin tourne isolé (iframe sans accès au reste), avec les
 * permissions que l'utilisateur a acceptées (voir plugins/host.js).
 */
import { api } from '../api.js';
import { t } from '../i18n.js';
import { el, errorMessage, icon, prefs, toast } from '../ui.js';
import { SOFTWARE_OK_KEY, formBadge, isAnimated, softwareAccepted, stateLabel, thumb } from './boutique-common.js';
import { buildDetail } from './boutique-detail.js';
import { buildPublish } from './boutique-publish.js';
import { pluginsNote } from './boutique-plugins.js';
import { buildPluginGuide } from './plugin-guide.js';
import { APPS, OPTIONAL_APPS } from './apps.js';
import { installedApps } from './installed-apps.js';

const TABS = ['applis', 'fonds', 'plugins', 'logiciels', 'miens'];
const FILTERS = ['tous', 'fixes', 'animes'];
const POLL_MS = 2000;

/** Remplit la fenêtre `body` de la Boutique. */
export function buildBoutique(body) {
    const st = { tab: 'applis', filter: 'tous', q: '', items: [], loading: false };
    let poll = 0;
    let searchTimer = 0;
    const content = el('div', { class: 'boutique__content' });
    const tabs = el('div', { class: 'os-segment boutique__tabs', role: 'tablist' });
    const search = el('input', {
        class: 'input boutique__search', type: 'search',
        placeholder: t('boutique.search'), 'aria-label': t('boutique.search'),
    });
    search.addEventListener('input', () => {
        clearTimeout(searchTimer);
        searchTimer = setTimeout(() => { st.q = search.value.trim(); load(); }, 300);
    });
    const publish = el('button', { class: 'btn btn--primary btn--sm', type: 'button', onclick: () => openPublish() },
        icon('plus', 'icon--sm'), t('boutique.publish'));
    const guide = el('button', { class: 'btn btn--ghost btn--sm', type: 'button', onclick: () => openGuide() },
        icon('info', 'icon--sm'), t('plugins.guide.button'));

    body.classList.add('boutique');
    body.replaceChildren(el('header', { class: 'boutique__bar' }, tabs, search, publish, guide), content);
    drawTabs();
    load();
    const onApps = () => {
        if (!body.isConnected) document.removeEventListener('desktop:apps-changed', onApps);
        else if (st.tab === 'applis') load();
    };
    document.addEventListener('desktop:apps-changed', onApps);

    function drawTabs() {
        tabs.replaceChildren(...TABS.map((tab) => el('button', {
            class: 'os-segment__btn', type: 'button', role: 'tab',
            'aria-selected': String(st.tab === tab), 'aria-pressed': String(st.tab === tab), text: t(`boutique.tab.${tab}`),
            onclick: () => { st.tab = tab; st.filter = 'tous'; drawTabs(); load(); },
        })));
        search.hidden = st.tab === 'miens' || st.tab === 'applis';
    }

    async function load() {
        clearTimeout(poll);
        if (st.tab === 'applis') {
            content.replaceChildren(appsList());
            return;
        }
        if (st.tab === 'logiciels' && !softwareAccepted()) {
            content.replaceChildren(softwareGate());
            return;
        }
        if (!st.items.length) content.replaceChildren(el('p', { class: 'boutique__empty', text: t('boutique.loading') }));
        try {
            st.items = await fetchItems();
        } catch (err) {
            content.replaceChildren(el('p', { class: 'boutique__empty', text: errorMessage(err) }));
            return;
        }
        drawList();
        // Un téléchargement en cours : la liste se met à jour tant que la fenêtre est ouverte.
        if (st.items.some((i) => i.etat === 'telechargement') && body.isConnected) poll = setTimeout(load, POLL_MS);
    }

    async function fetchItems() {
        const q = st.q || null;
        if (st.tab === 'fonds') return (await api.boutiqueList(null, q)).filter((i) => !i.hidden);
        if (st.tab === 'logiciels') return (await api.boutiqueList('logiciel', q)).filter((i) => !i.hidden);
        if (st.tab === 'plugins') {
            const list = await api.boutiqueList('plugin', q);
            // Un plugin installé ou retiré : le menu et l'accueil suivent.
            document.dispatchEvent(new CustomEvent('plugins:reload'));
            return list.filter((i) => !i.hidden);
        }
        const [fonds, soft, plugins] = await Promise.all([
            api.boutiqueList(null, null), api.boutiqueList('logiciel', null), api.boutiqueList('plugin', null)]);
        return [...fonds, ...soft, ...plugins].filter((i) => i.mine);
    }

    function drawList() {
        const shown = st.items.filter((i) => st.tab !== 'fonds' || st.filter === 'tous'
            || (st.filter === 'animes') === isAnimated(i.form));
        const head = st.tab === 'fonds' ? filters() : st.tab === 'logiciels' ? softwareNote() : st.tab === 'plugins' ? pluginsNote() : null;
        const empty = el('p', { class: 'boutique__empty', text: t(st.tab === 'miens' ? 'boutique.emptyMine' : 'boutique.empty') });
        content.replaceChildren(...[head,
            shown.length ? el('div', { class: `boutique__grid${st.tab === 'logiciels' ? ' boutique__grid--soft' : ''}` }, shown.map(card)) : empty]
            .filter(Boolean));
    }

    function filters() {
        return el('div', { class: 'boutique__filters' }, FILTERS.map((f) => el('button', {
            class: 'chip chip--sm', type: 'button', 'aria-pressed': String(st.filter === f), text: t(`boutique.filter.${f}`),
            onclick: () => { st.filter = f; drawList(); },
        })));
    }

    function softwareNote() {
        return el('p', { class: 'boutique__warn boutique__warn--small' }, icon('shield', 'icon--sm'), t('boutique.soft.reminder'));
    }

    function card(item) {
        const label = stateLabel(item);
        return el('button', { class: 'boutique-card', type: 'button', onclick: () => openDetail(item) },
            el('span', { class: 'boutique-card__art' }, thumb(item), formBadge(item.form)),
            el('span', { class: 'boutique-card__text' },
                el('strong', { class: 'boutique-card__name', text: item.name }),
                el('span', { class: 'boutique-card__by', text: t('boutique.by', { name: item.publisher_name }) }),
                label && el('span', { class: `boutique-card__state boutique-card__state--${item.etat}`, text: label })));
    }

    /** Applis de Veldra Mesh à mettre sur le bureau : rien n'est téléchargé. */
    function appsList() {
        const have = installedApps();
        return el('div', { class: 'boutique__apps' }, OPTIONAL_APPS.map((id) => {
            const def = APPS.find((a) => a.id === id);
            const on = have.includes(id);
            return el('div', { class: 'boutique-app' },
                el('span', { class: 'boutique-app__icon' }, icon(def?.icon ?? 'grid')),
                el('span', { class: 'boutique-card__text' },
                    el('strong', { class: 'boutique-card__name', text: t(`home.w.${id}`) }),
                    el('span', { class: 'boutique-card__by', text: t(`boutique.app.${id}`) })),
                el('button', {
                    class: `btn btn--sm ${on ? 'btn--ghost' : 'btn--primary'}`, type: 'button', text: t(on ? 'boutique.removeApp' : 'boutique.install'),
                    onclick: () => document.dispatchEvent(new CustomEvent(on ? 'desktop:remove-app' : 'desktop:install-app', { detail: id })),
                }));
        }));
    }

    function softwareGate() {
        const check = el('input', { type: 'checkbox' });
        const go = el('button', { class: 'btn btn--primary', type: 'button', disabled: true, text: t('boutique.soft.enter'), onclick: () => {
            prefs.set(SOFTWARE_OK_KEY, '1');
            load();
        } });
        check.addEventListener('change', () => { go.disabled = !check.checked; });
        return el('section', { class: 'boutique__gate' },
            icon('shield', 'boutique__gate-icon'),
            el('h3', { text: t('boutique.soft.title') }),
            el('p', { class: 'boutique__warn', text: t('boutique.soft.warning') }),
            el('ul', { class: 'boutique__gate-list' },
                ['shown', 'never', 'yours'].map((k) => el('li', { text: t(`boutique.soft.point.${k}`) }))),
            el('label', { class: 'boutique__gate-check' }, check, el('span', { text: t('boutique.soft.accept') })),
            go);
    }

    function openDetail(item) {
        clearTimeout(poll);
        buildDetail(content, item, { back: () => load(), changed: () => load() });
    }

    function openGuide() {
        clearTimeout(poll);
        buildPluginGuide(content, { back: () => load() });
    }

    function openPublish() {
        clearTimeout(poll);
        buildPublish(content, {
            software: softwareAccepted(),
            mine: st.items.filter((i) => i.mine),
            done: (item) => {
                toast(t('boutique.published', { name: item.name }));
                st.tab = 'miens';
                drawTabs();
                load();
            },
            cancel: () => load(),
        }).catch((err) => toast(errorMessage(err), 'error'));
    }
}
