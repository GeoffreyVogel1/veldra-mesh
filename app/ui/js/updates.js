/**
 * Mises à jour : source choisie (pair à pair, GitHub ou désactivées), état
 * de la version, recherche, et partie « Créateur »
 * (la clé du créateur rend ce PC capable de signer et diffuser les versions).
 * Un bandeau propose de redémarrer quand le service a déjà été mis à jour.
 */
import { api } from './api.js';
import { locale, t } from './i18n.js';
import { el, errorMessage, setLoading, toast } from './ui.js';

/** Taille des nouveautés d'une version, en octets (voir `release::MAX_NOTES`). */
const NOTES_MAX = 2000;

const POLL = 5 * 60_000;
/** Vérification d'une nouvelle version installée, et délai après « Plus tard ». */
const PENDING_EVERY = 60_000;
const SNOOZE = 15 * 60_000;

/**
 * Nouvelle version installée pendant que la fenêtre tourne : on demande s'il
 * faut redémarrer, et on redemande toutes les 15 minutes après « Plus tard ».
 * Le bandeau reste affiché entre-temps.
 */
function watchPending(banner, restart) {
    const dialog = document.getElementById('update-dialog');
    let snoozedUntil = 0;
    dialog.querySelector('[data-update-now]').addEventListener('click', restart);
    dialog.querySelector('[data-update-later]').addEventListener('click', () => {
        snoozedUntil = Date.now() + SNOOZE;
        dialog.close();
    });
    // Échap vaut « Plus tard ».
    dialog.addEventListener('cancel', () => { snoozedUntil = Date.now() + SNOOZE; });

    async function check() {
        let state;
        try {
            state = await api.updatePending();
        } catch {
            return;
        }
        banner.hidden = !state.pending;
        if (state.pending && Date.now() >= snoozedUntil && !dialog.open) dialog.showModal();
    }
    setInterval(check, PENDING_EVERY);
    setTimeout(check, 5_000);
}

export function initUpdates() {
    const box = document.querySelector('[data-updates]');
    const banner = document.querySelector('[data-update-banner]');
    const restart = () => api.updateRestart().catch((err) => toast(errorMessage(err), 'error'));
    document.querySelector('[data-update-restart]').addEventListener('click', restart);
    watchPending(banner, restart);
    document.addEventListener('view:show', (e) => { if (e.detail === 'reglages') refresh(); });

    async function refresh() {
        let status;
        try {
            status = await api.updateStatus();
        } catch {
            return;
        }
        render(status);
    }

    function render(s) {
        const source = s.source ?? 'pair';
        const latest = source === 'github' ? s.github : s.latest;
        box.replaceChildren(
            sourcePart(source),
            el('dl', { class: 'kv' },
                el('dt', { text: t('maj.current') }), el('dd', { text: versionLabel(s.build, s.commit) }),
                el('dt', { text: t(source === 'github' ? 'maj.latestGithub' : 'maj.latest') }), el('dd', { text: latest ? versionLabel(latest.build, latest.commit) : '—' }),
                latest?.notes ? el('dt', { text: t('maj.notes') }) : null,
                latest?.notes ? el('dd', { class: 'maj__latest-notes', text: latest.notes }) : null,
                el('dt', { text: t('maj.state') }), el('dd', { text: stateText(s) })),
            source === 'aucune' ? null : el('div', { class: 'row' }, button(t('maj.check'), async () => {
                await api.updateCheck();
                toast(t(source === 'github' ? 'maj.checkingGithub' : 'maj.checking'));
                setTimeout(refresh, 15_000);
            })),
            creatorPart(s));
    }

    /** Choix de la source : pair à pair (par défaut), GitHub ou désactivées. */
    function sourcePart(current) {
        const choices = ['pair', 'github', 'aucune'].map((value) => {
            const input = el('input', { type: 'radio', name: 'maj-source', value });
            input.checked = value === current;
            input.addEventListener('change', async () => {
                try {
                    render(await api.updateSetSource(value));
                    if (value !== 'aucune') setTimeout(refresh, 15_000);
                } catch (err) {
                    toast(errorMessage(err), 'error');
                    refresh();
                }
            });
            return el('label', {}, input, el('span', { text: t(`maj.src.${value}`) }));
        });
        return el('div', { class: 'maj__source' },
            el('div', { class: 'setting' },
                el('span', { class: 'setting__label', text: t('maj.source') }),
                el('div', { class: 'segmented setting__control', role: 'radiogroup', 'aria-label': t('maj.source') }, ...choices)),
            el('p', { class: 'section__text', text: t(`maj.srcHelp.${current}`) }));
    }

    function creatorPart(s) {
        const title = el('h3', { class: 'section__title maj__title', text: t('maj.creator') });
        if (!s.enabled) return el('div', { class: 'maj__creator' }, title, el('p', { class: 'section__text', text: t('maj.noKeyInCode') }));
        if (s.creator) {
            const notes = el('textarea', {
                class: 'input textarea maj__notes', rows: 12, maxlength: NOTES_MAX, spellcheck: 'true',
                placeholder: t('maj.notesPlaceholder'), 'aria-label': t('maj.notesTitle'),
            });
            const count = el('span', { class: 'field__help maj__count' });
            const showCount = () => { count.textContent = t('maj.notesCount', { n: new TextEncoder().encode(notes.value).length, max: NOTES_MAX }); };
            notes.addEventListener('input', showCount);
            api.updateNotes().then((r) => { notes.value = r.notes ?? ''; showCount(); }).catch(() => {});
            const publish = async () => {
                await api.updateSetNotes(notes.value);
                render(await api.updatePublish());
                toast(t('maj.published'));
            };
            return el('div', { class: 'maj__creator' }, title,
                el('p', { class: 'section__text maj__ok', text: t('maj.youAreCreator') }),
                el('label', { class: 'field' },
                    el('span', { class: 'field__label', text: t('maj.notesTitle') }),
                    el('span', { class: 'field__help', text: t('maj.notesHelp') }),
                    notes, count),
                el('div', { class: 'row' },
                    button(t('maj.publish'), publish),
                    button(t('maj.forget'), async () => { render(await api.updateForgetCreator()); })));
        }
        const input = el('input', { class: 'input', type: 'password', autocomplete: 'off', spellcheck: 'false', placeholder: t('maj.keyPlaceholder'), 'aria-label': t('maj.creator') });
        return el('div', { class: 'maj__creator' }, title,
            el('p', { class: 'section__text', text: t('maj.creatorHelp') }),
            el('div', { class: 'row' }, input, button(t('maj.iAmCreator'), async () => {
                const status = await api.updateSetCreator(input.value);
                input.value = '';
                toast(t('maj.recognized'));
                render(status);
            })));
    }

    return {
        start() {
            refresh();
            setInterval(refresh, POLL);
        },
    };
}

function button(label, action) {
    const b = el('button', { class: 'btn btn--ghost btn--sm', type: 'button', text: label });
    b.addEventListener('click', async () => {
        setLoading(b, true);
        try {
            await action();
        } catch (err) {
            toast(errorMessage(err), 'error');
        } finally {
            setLoading(b, false);
        }
    });
    return b;
}

function versionLabel(build, commit) {
    if (!build) return t('maj.devBuild');
    const date = new Date(build * 1000).toLocaleString(locale(), { dateStyle: 'medium', timeStyle: 'short' });
    return commit ? `${date} · ${commit.slice(0, 7)}` : date;
}

function stateText(s) {
    if (s.source === 'aucune') return t('maj.disabled');
    if (!s.enabled) return t('maj.off');
    if (s.state === 'erreur') return `${t('maj.error')} ${s.message}`;
    if (s.state === 'telechargement' || s.state === 'installee' || s.state === 'publiee') return s.message;
    if (!s.self_update && !s.creator) return t('maj.manual');
    return t('maj.upToDate');
}
