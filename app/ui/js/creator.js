/**
 * « Un mot au créateur » : un message anonyme, avec jusqu'à trois images,
 * que seul le détenteur de la clé de mise à jour peut lire. Sur son PC, un
 * second bouton ouvre les lettres reçues.
 */
import { api } from './api.js';
import { prepare } from './attach.js';
import { t } from './i18n.js';
import { bindDialog, el, errorMessage, formatDate, toast } from './ui.js';

const MAX_IMAGES = 3;
const INBOX_EVERY = 5 * 60_000;

export function initCreator() {
    const dialog = document.getElementById('creator-dialog');
    const form = dialog.querySelector('[data-creator-form]');
    const list = dialog.querySelector('[data-creator-images]');
    const picker = dialog.querySelector('[data-creator-file]');
    const send = dialog.querySelector('[data-creator-send]');
    bindDialog(dialog);
    let images = [];

    const showImages = () => {
        list.replaceChildren(...images.map((img, i) => el('span', { class: 'creator__thumb' },
            el('img', { src: `data:${img.mime};base64,${img.data}`, alt: '' }),
            el('button', {
                class: 'icon-btn creator__remove', type: 'button', 'aria-label': t('attach.remove'), text: '×',
                onclick: () => { images.splice(i, 1); showImages(); },
            }))));
        picker.closest('label').hidden = images.length >= MAX_IMAGES;
    };

    document.querySelector('[data-creator-write]').addEventListener('click', () => {
        form.reset();
        images = [];
        showImages();
        dialog.showModal();
    });

    picker.addEventListener('change', async () => {
        for (const file of [...picker.files].slice(0, MAX_IMAGES - images.length)) {
            try {
                const ready = await prepare(file);
                if (ready.mime.startsWith('image/')) images.push(ready);
            } catch (err) {
                toast(errorMessage(err), 'error');
            }
        }
        picker.value = '';
        showImages();
    });

    form.addEventListener('submit', async (event) => {
        event.preventDefault();
        const text = form.elements.text.value.trim();
        if (!text && images.length === 0) {
            form.elements.text.focus();
            return;
        }
        send.disabled = true;
        try {
            await api.creatorWrite(text, images.map(({ name, mime, data }) => ({ name, mime, data })));
            dialog.close();
            toast(t('creator.sent'));
        } catch (err) {
            toast(errorMessage(err), 'error');
        } finally {
            send.disabled = false;
        }
    });

    initInbox();
}

/** Lettres reçues : visibles seulement là où se trouve la clé du créateur. */
function initInbox() {
    const button = document.querySelector('[data-creator-inbox]');
    const count = button.querySelector('[data-creator-count]');
    const dialog = document.getElementById('creator-inbox-dialog');
    const notes = dialog.querySelector('[data-creator-notes]');
    bindDialog(dialog);
    let last = [];

    async function refresh() {
        try {
            const inbox = await api.creatorInbox();
            button.hidden = !inbox.creator;
            last = inbox.notes ?? [];
            count.textContent = String(last.length);
            count.hidden = last.length === 0;
        } catch {
            /* service indisponible : nouvel essai au prochain tour */
        }
    }

    button.addEventListener('click', () => {
        notes.replaceChildren(...last.map(noteNode));
        dialog.querySelector('[data-creator-empty]').hidden = last.length > 0;
        dialog.showModal();
        refresh();
    });
    document.addEventListener('view:show', (e) => { if (e.detail === 'messages') refresh(); });
    setInterval(refresh, INBOX_EVERY);
    refresh();
}

function noteNode(note) {
    return el('li', { class: 'creator-note card' },
        el('p', { class: 'creator-note__meta muted', text: t('creator.meta', { date: formatDate(note.at), build: note.version || '?' }) }),
        note.text && el('p', { class: 'creator-note__text', text: note.text }),
        note.images?.length > 0 && el('div', { class: 'creator__images' }, note.images
            .filter((img) => img.data && /^image\/(webp|jpeg|png)$/.test(img.mime))
            .map((img) => el('a', { class: 'creator__thumb creator__thumb--big', href: `data:${img.mime};base64,${img.data}`, target: '_blank', rel: 'noopener' },
                el('img', { src: `data:${img.mime};base64,${img.data}`, alt: img.name })))));
}
