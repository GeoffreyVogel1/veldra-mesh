/**
 * Réglages › Catalogue : espace réservé aux fiches. Le curseur va de 400 Mo
 * jusqu'à ce que le disque permet (place libre moins 20 % du disque, calculé
 * par le service) ; il avance par paliers de plus en plus grands, pour rester
 * précis en bas comme en haut.
 */
import { t } from './i18n.js';
import { formatBytes } from './ui.js';

const MIN_MB = 400;
const STEPS = 1000;
const MB = 1024 ** 2;

export function bindCacheLimit(view, save) {
    const range = view.querySelector('[data-cache]');
    const value = view.querySelector('[data-cache-value]');
    const max = view.querySelector('[data-cache-max]');
    const state = { maxMb: 4000, limitMb: MIN_MB, used: null };

    const top = () => Math.max(state.maxMb, state.limitMb);
    const toMb = (pos) => Math.min(top(), Math.max(MIN_MB, rounded(MIN_MB * (top() / MIN_MB) ** (pos / STEPS))));
    const toPos = (mb) => (top() <= MIN_MB ? 0 : Math.round((Math.log(mb / MIN_MB) / Math.log(top() / MIN_MB)) * STEPS));

    function show(mb) {
        value.textContent = formatBytes(mb * MB);
        max.textContent = t('set.cacheMax', { min: formatBytes(MIN_MB * MB), max: formatBytes(state.maxMb * MB) });
        if (state.used === null) return;
        const limit = mb * MB;
        view.querySelector('[data-cache-bar]').value = Math.min(100, (state.used / limit) * 100);
        const used = t('set.cacheUsed', { used: formatBytes(state.used), total: formatBytes(limit) });
        view.querySelector('[data-cache-used]').textContent = state.used >= limit ? `${used} — ${t('set.cacheWarning')}` : used;
    }
    function place() {
        range.value = toPos(state.limitMb);
        show(state.limitMb);
    }

    range.min = '0';
    range.max = String(STEPS);
    range.step = '1';
    range.addEventListener('input', () => show(toMb(Number(range.value))));
    range.addEventListener('change', () => {
        state.limitMb = toMb(Number(range.value));
        save({ cache_limit_mb: state.limitMb });
    });

    return {
        fill(settings) {
            state.limitMb = settings.cache_limit_mb;
            place();
        },
        /** Place occupée et plafond permis par le disque, donnés par le service. */
        disk({ used_bytes: used, max_mb: maxMb }) {
            state.used = used ?? 0;
            if (maxMb) state.maxMb = maxMb;
            place();
        },
    };
}

/** Paliers ronds : 100 Mo jusqu'à 10 Go, 1 Go jusqu'à 100 Go, 10 Go au-delà. */
function rounded(mb) {
    const step = mb < 10 * 1024 ? 100 : mb < 100 * 1024 ? 1024 : 10 * 1024;
    return Math.round(mb / step) * step;
}
