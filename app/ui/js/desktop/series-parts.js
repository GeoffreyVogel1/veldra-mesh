/**
 * Petits morceaux communs au mur et à la fiche du Suivi de séries : dates
 * de diffusion, état de la série, progression de la collection.
 */
import { locale, t } from '../i18n.js';
import { el } from '../ui.js';

const DAY = 86_400_000;

/** Jours entre aujourd'hui et une date « AAAA-MM-JJ » (négatif si passée). */
export function daysUntil(date) {
    const [y, m, d] = String(date).split('-').map(Number);
    if (!y || !m || !d) return Number.NaN;
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    return Math.round((new Date(y, m - 1, d) - today) / DAY);
}

export function formatAirDate(date) {
    const [y, m, d] = String(date).split('-').map(Number);
    if (!y || !m || !d) return '';
    return new Intl.DateTimeFormat(locale(), { weekday: 'short', day: 'numeric', month: 'short', year: y === new Date().getFullYear() ? undefined : 'numeric' })
        .format(new Date(y, m - 1, d));
}

export function episodeCode(a) {
    return `S${String(a.season).padStart(2, '0')}E${String(a.episode).padStart(2, '0')}`;
}

/** « S04E01 · dans 3 jours » ou « S03E07 · ven. 5 oct. ». */
export function airLabel(a) {
    const days = daysUntil(a.date);
    let when = formatAirDate(a.date);
    if (days === 0) when = t('series.today');
    else if (days === 1) when = t('series.tomorrow');
    else if (days > 1 && days <= 14) when = t('series.inDays', { n: days });
    return when ? `${episodeCode(a)} · ${when}` : episodeCode(a);
}

export function statusBadge(show) {
    if (!show?.status) return null;
    return el('span', { class: `badge sw-status sw-status--${show.status}`, text: t(`series.status.${show.status}`) });
}

/** Épisodes possédés sur le total connu, d'après le rapport des saisons. */
export function progressOf(report) {
    let have = 0; let total = 0;
    for (const s of report?.seasons ?? []) {
        have += s.have.length;
        total += s.total;
    }
    return { have, total, pct: total ? Math.round((have / total) * 100) : 0 };
}
