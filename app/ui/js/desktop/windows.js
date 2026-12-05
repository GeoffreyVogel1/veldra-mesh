/**
 * Gestionnaire de fenêtres du bureau : ouverture, premier plan, déplacement
 * par la barre de titre, redimensionnement par le coin, réduction dans la
 * barre des tâches, plein écran. Position et taille sont rendues à `onChange`
 * pour être gardées entre deux lancements.
 */
import { t } from '../i18n.js';
import { el, icon } from '../ui.js';

const MIN_W = 240;
const MIN_H = 140;
const CASCADE = 28;

export function createWindowManager(layer, { onChange, onFocus }) {
    const open = new Map();
    let top = 10;

    function bounds() {
        return layer.getBoundingClientRect();
    }

    /** Garde la fenêtre (au moins sa barre de titre) dans le bureau. */
    function clamp(state) {
        const b = bounds();
        state.w = Math.max(MIN_W, Math.min(state.w, b.width));
        state.h = Math.max(MIN_H, Math.min(state.h, b.height));
        state.x = Math.max(0, Math.min(state.x, b.width - state.w));
        state.y = Math.max(0, Math.min(state.y, b.height - 40));
    }

    function place(win) {
        const { node, state } = win;
        clamp(state);
        node.style.setProperty('--win-x', `${state.x}px`);
        node.style.setProperty('--win-y', `${state.y}px`);
        node.style.setProperty('--win-w', `${state.w}px`);
        node.style.setProperty('--win-h', `${state.h}px`);
        node.style.setProperty('--win-z', String(state.z));
        node.classList.toggle('os-win--max', Boolean(state.max));
        node.hidden = Boolean(state.min);
    }

    function focus(id) {
        const win = open.get(id);
        if (!win) return;
        top += 1;
        win.state.z = top;
        win.state.min = false;
        open.forEach((w) => w.node.classList.toggle('os-win--active', w === win));
        place(win);
        onFocus(id);
        onChange();
    }

    function drag(win, handle, apply) {
        handle.addEventListener('pointerdown', (event) => {
            if (event.button !== 0 || event.target.closest('button') || win.state.max) return;
            event.preventDefault();
            focus(win.id);
            const start = { px: event.clientX, py: event.clientY, ...win.state };
            win.node.classList.add('os-win--moving');
            handle.setPointerCapture(event.pointerId);
            const move = (e) => {
                apply(win.state, start, e.clientX - start.px, e.clientY - start.py);
                place(win);
            };
            const up = () => {
                win.node.classList.remove('os-win--moving');
                handle.removeEventListener('pointermove', move);
                handle.removeEventListener('pointerup', up);
                handle.removeEventListener('pointercancel', up);
                onChange();
            };
            handle.addEventListener('pointermove', move);
            handle.addEventListener('pointerup', up);
            handle.addEventListener('pointercancel', up);
        });
    }

    function button(name, label, action) {
        return el('button', { class: `os-win__btn os-win__btn--${name}`, type: 'button', title: label, 'aria-label': label, onclick: action });
    }

    return {
        /** Ouvre (ou ramène au premier plan) ; `fill` remplit le corps. */
        open(id, { title, iconName, state, size, fill }) {
            if (open.has(id)) {
                focus(id);
                return open.get(id).body;
            }
            const n = open.size;
            const win = {
                id,
                state: state ?? { x: 40 + n * CASCADE, y: 30 + n * CASCADE, w: size[0], h: size[1], z: 0 },
                body: el('div', { class: 'os-win__body' }),
            };
            const bar = el('header', { class: 'os-win__bar' },
                icon(iconName, 'icon--sm os-win__icon'),
                el('h2', { class: 'os-win__title', text: title }),
                button('min', t('home.minimize'), () => this.minimize(id)),
                button('max', t('home.maximize'), () => this.toggleMax(id)),
                button('close', t('home.close'), () => this.close(id)));
            bar.addEventListener('dblclick', (e) => { if (!e.target.closest('button')) this.toggleMax(id); });
            const grip = el('span', { class: 'os-win__resize', 'aria-hidden': 'true' });
            win.node = el('section', { class: 'os-win', role: 'dialog', 'aria-label': title, dataset: { app: id } }, bar, win.body, grip);
            win.node.addEventListener('pointerdown', () => { if (win.state.z !== top) focus(id); });
            drag(win, bar, (s, from, dx, dy) => { s.x = from.x + dx; s.y = from.y + dy; });
            drag(win, grip, (s, from, dx, dy) => { s.w = from.w + dx; s.h = from.h + dy; });
            open.set(id, win);
            layer.append(win.node);
            fill(win.body);
            focus(id);
            return win.body;
        },

        close(id) {
            const win = open.get(id);
            if (!win) return;
            win.node.remove();
            open.delete(id);
            onFocus(null);
            onChange();
        },

        minimize(id) {
            const win = open.get(id);
            if (!win) return;
            win.state.min = true;
            place(win);
            onFocus(null);
            onChange();
        },

        toggleMax(id) {
            const win = open.get(id);
            if (!win) return;
            win.state.max = !win.state.max;
            place(win);
            onChange();
        },

        /** Clic dans la barre des tâches : réduit la fenêtre active, sinon l'affiche. */
        toggle(id) {
            const win = open.get(id);
            if (!win) return;
            if (!win.state.min && win.state.z === top) this.minimize(id);
            else focus(id);
        },

        closeAll() {
            [...open.keys()].forEach((id) => { open.get(id).node.remove(); open.delete(id); });
        },

        /** Le bureau a changé de taille : chaque fenêtre y reste. */
        relayout() {
            open.forEach(place);
        },

        isActive(id) {
            const win = open.get(id);
            return Boolean(win && !win.state.min && win.state.z === top);
        },

        visible(id) {
            const win = open.get(id);
            return Boolean(win && !win.state.min);
        },

        ids() {
            return [...open.keys()];
        },

        /** État à garder : { id: {x, y, w, h, min, max, z} }, par ordre d'ouverture. */
        snapshot() {
            return Object.fromEntries([...open].map(([id, w]) => [id, { ...w.state }]));
        },

        raiseTo(z) {
            top = Math.max(top, z);
        },
    };
}
