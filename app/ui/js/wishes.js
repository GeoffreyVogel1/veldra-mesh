/**
 * Catalogue › Demandes : les films et séries que les utilisateurs aimeraient
 * trouver. On en demande un en le cherchant sur TMDB (avec sa propre clé) ;
 * la demande, signée, passe d'un Veldra à l'autre. « Moi aussi » s'ajoute à
 * une demande, « Je l'ai » ouvre l'ajout d'un partage déjà rempli. Dès que
 * l'œuvre arrive au catalogue, la demande passe en « Disponible » et le
 * demandeur reçoit une notification sur l'accueil.
 */
import { api } from './api.js';
import { t } from './i18n.js';
import { bindDialog, debounce, el, errorMessage, icon, toast } from './ui.js';
import { hexCover, openFiche } from './desktop/covers.js';

const REFRESH_MS = 60_000;

export function initWishes() {
    const view = document.querySelector('[data-view="demandes"]');
    const list = view.querySelector('[data-wish-list]');
    const tabs = view.querySelector('[data-wish-tabs]');
    const dialog = document.getElementById('wish-dialog');
    const search = dialog.querySelector('[data-wish-search]');
    const found = dialog.querySelector('[data-wish-found]');
    bindDialog(dialog);
    let entries = [];
    let tab = 'toutes';
    let timer = null;

    const category = (kind) => (kind === 'tv' ? 'serie' : 'film');
    const label = (e) => (e.year ? `${e.title} (${e.year})` : e.title);

    async function pseudo() {
        const state = await api.authState().catch(() => ({}));
        return state.session?.pseudo ?? '';
    }

    async function ask(kind, tmdb) {
        try {
            entries = await api.wishAdd(kind, tmdb, await pseudo());
            render();
            toast(t('wish.sent'));
            return true;
        } catch (err) {
            toast(errorMessage(err), 'error');
            return false;
        }
    }

    /** « Je l'ai » : l'ajout d'un partage, déjà rempli. */
    function have(e) {
        location.hash = 'partages';
        document.dispatchEvent(new CustomEvent('share:prefill', {
            detail: { category: category(e.kind), title: label(e) },
        }));
    }

    function card(e) {
        const count = e.by.length;
        return el('article', { class: `wish${e.available ? ' wish--available' : ''}` },
            hexCover(e.poster_hex, category(e.kind), e.title, 'wish__cover'),
            el('div', { class: 'wish__body' },
                el('strong', { class: 'wish__title', text: label(e) }),
                el('span', { class: 'wish__meta', text: [t(`category.${category(e.kind)}`), t(count > 1 ? 'wish.countMany' : 'wish.countOne', { n: count })].join(' · ') }),
                el('span', { class: 'wish__by', text: e.by.slice(0, 4).join(', ') + (count > 4 ? '…' : '') }),
                el('div', { class: 'wish__actions' },
                    e.available
                        ? el('button', { class: 'btn btn--primary btn--sm', type: 'button', onclick: () => openFiche(e.available) },
                            icon('download', 'icon--sm'), t('wish.open'))
                        : [
                            !e.mine && el('button', { class: 'btn btn--ghost btn--sm', type: 'button', text: t('wish.metoo'), onclick: () => ask(e.kind, e.tmdb) }),
                            el('button', { class: 'btn btn--ghost btn--sm', type: 'button', text: t('wish.have'), onclick: () => have(e) }),
                        ],
                    e.mine && el('button', {
                        class: 'icon-btn', type: 'button', title: t('wish.withdraw'), 'aria-label': t('wish.withdraw'),
                        onclick: async () => {
                            try {
                                await api.wishWithdraw(e.work);
                                await refresh();
                            } catch (err) {
                                toast(errorMessage(err), 'error');
                            }
                        },
                    }, icon('trash', 'icon--sm')))),
            e.available && el('span', { class: 'badge badge--success wish__ribbon', text: t('wish.available') }),
            e.mine && !e.available && el('span', { class: 'badge wish__ribbon', text: t('wish.mine') }));
    }

    function render() {
        const shown = entries.filter((e) => (tab === 'miennes' ? e.mine : tab === 'disponibles' ? e.available : true));
        list.replaceChildren(...shown.map(card));
        view.querySelector('[data-wish-empty]').hidden = shown.length > 0;
        const ready = entries.filter((e) => e.mine && e.available).length;
        const badge = document.querySelector('[data-wish-badge]');
        badge.textContent = String(ready);
        badge.hidden = ready === 0;
    }

    async function refresh() {
        clearTimeout(timer);
        try {
            entries = await api.wishes();
            render();
        } catch (err) {
            toast(errorMessage(err), 'error');
        }
        if (!view.hidden) timer = setTimeout(refresh, REFRESH_MS);
    }

    tabs.addEventListener('click', (event) => {
        const chip = event.target.closest('[data-tab]');
        if (!chip) return;
        tab = chip.dataset.tab;
        tabs.querySelectorAll('[data-tab]').forEach((c) => c.setAttribute('aria-pressed', String(c === chip)));
        render();
    });

    view.querySelector('[data-wish-new]').addEventListener('click', () => {
        search.value = '';
        found.replaceChildren();
        dialog.showModal();
        search.focus();
    });

    search.addEventListener('input', debounce(async () => {
        const q = search.value.trim();
        if (q.length < 2) {
            found.replaceChildren();
            return;
        }
        try {
            const results = await api.wishesSearch(q);
            if (search.value.trim() !== q) return;
            found.replaceChildren(...(results.length ? results.map((r) => el('li', { class: 'wish-found__item' },
                hexCover(r.poster_hex, category(r.kind), r.title, 'wish-found__cover'),
                el('div', { class: 'wish-found__text' },
                    el('strong', { text: label(r) }),
                    el('span', { class: 'wish__meta', text: t(`category.${category(r.kind)}`) }),
                    r.overview && el('p', { class: 'wish-found__overview', text: r.overview })),
                el('button', {
                    class: 'btn btn--primary btn--sm', type: 'button', text: t('wish.ask'),
                    onclick: async () => { if (await ask(r.kind, r.tmdb)) dialog.close(); },
                }))) : [el('li', { class: 'field__help', text: t('wish.noResult') })]));
        } catch (err) {
            found.replaceChildren(el('li', { class: 'field__error', text: errorMessage(err) }));
        }
    }, 400));

    document.addEventListener('view:show', (event) => {
        if (event.detail === 'demandes') refresh();
        else clearTimeout(timer);
    });
    // Le badge du menu se met à jour même sans ouvrir la page.
    api.wishes().then((list) => { entries = list; render(); }).catch(() => { /* service pas encore prêt */ });
}
