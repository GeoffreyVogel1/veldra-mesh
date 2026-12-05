/**
 * Publier dans la Boutique : un fond (image, GIF, vidéo), une scène animée
 * composée ici (scène intégrée, couleurs, vitesse), un plugin (archive
 * .zip, voir « Comment créer mon plugin »), ou la vitrine d'un logiciel
 * (fichier ou dossier de ce PC, partagé par le moteur torrent).
 * La vignette est fabriquée ici, dans un canvas.
 */
import { api } from '../api.js';
import { t } from '../i18n.js';
import { el, errorMessage, icon, setLoading, toast } from '../ui.js';
import { SCENE_NAMES, SPEED_MAX, SPEED_MIN, playScene, themeColors } from './boutique-scene.js';
import { readBase64, snapshot, sourcePreview, tilePreview } from './boutique-media.js';
import { tryPlugin } from './boutique-plugins.js';

const MAX_FOND = 25 * 1024 * 1024;
const MAX_SHOT = 2 * 1024 * 1024;
const MAX_SHOTS = 4;
const FOND_TYPES = { 'image/png': 'image', 'image/jpeg': 'image', 'image/webp': 'image', 'image/gif': 'gif', 'video/webm': 'video', 'video/mp4': 'video' };
const SHOT_TYPES = ['image/png', 'image/jpeg', 'image/webp'];
const PLATFORMS = ['windows', 'linux', 'macos', 'android', 'autre'];
const MAX_PLUGIN = 8 * 1024 * 1024;
/** Formes qu'une nouvelle version peut remplacer, par genre de publication. */
const REPLACES = { fond: ['image', 'gif', 'video', 'scene'], scene: ['scene'], logiciel: ['logiciel'], plugin: ['plugin'] };

/** Remplace `root` par le formulaire de publication. */
export async function buildPublish(root, { software, mine, done, cancel }) {
    const kinds = software ? ['fond', 'scene', 'plugin', 'logiciel'] : ['fond', 'scene', 'plugin'];
    let kind = 'fond';
    let stop = () => {};
    const leave = () => { stop(); cancel(); };

    const name = el('input', { class: 'input', maxlength: '60', required: true });
    const desc = el('textarea', { class: 'input boutique-pub__desc', rows: '3' });
    const tags = el('input', { class: 'input', placeholder: t('boutique.pub.tagsHint') });
    const replace = el('select', { class: 'input' });
    const extra = el('div', { class: 'boutique-pub__extra' });
    const send = el('button', { class: 'btn btn--primary', type: 'submit' }, icon('upload', 'icon--sm'), t('boutique.pub.send'));
    const kindBar = el('div', { class: 'os-segment' });
    let collect = async () => ({});

    const form = el('form', { class: 'boutique-pub', novalidate: true },
        el('button', { class: 'btn btn--ghost btn--sm boutique-detail__back', type: 'button', onclick: leave }, icon('chevron', 'icon--sm'), t('boutique.back')),
        el('h3', { text: t('boutique.pub.title') }),
        kindBar,
        extra,
        field(t('boutique.pub.name'), name),
        field(t('boutique.pub.desc'), desc),
        field(t('boutique.pub.tags'), tags),
        field(t('boutique.pub.replace'), replace),
        el('p', { class: 'boutique-pub__note', text: t('boutique.pub.note') }),
        el('div', { class: 'boutique-detail__actions' }, send,
            el('button', { class: 'btn btn--ghost', type: 'button', text: t('boutique.cancel'), onclick: leave })));
    form.addEventListener('submit', submit);
    root.replaceChildren(form);
    pick('fond');

    function pick(next) {
        stop();
        stop = () => {};
        kind = next;
        kindBar.replaceChildren(...kinds.map((k) => el('button', {
            class: 'os-segment__btn', type: 'button', 'aria-pressed': String(k === kind), text: t(`boutique.pub.kind.${k}`), onclick: () => pick(k),
        })));
        const same = mine.filter((i) => REPLACES[kind].includes(i.form));
        replace.replaceChildren(el('option', { value: '', text: t('boutique.pub.new') }),
            ...same.map((i) => el('option', { value: i.id, text: t('boutique.pub.newVersion', { name: i.name }) })));
        if (kind === 'fond') fondFields();
        else if (kind === 'scene') sceneFields();
        else if (kind === 'plugin') pluginFields();
        else softwareFields();
    }

    function fondFields() {
        const input = el('input', { class: 'os-file', type: 'file', accept: Object.keys(FOND_TYPES).join(',') });
        const stage = el('div', { class: 'boutique-pub__stage', text: t('boutique.pub.dropHint') });
        let file = null;
        input.addEventListener('change', () => {
            file = input.files?.[0] ?? null;
            if (!file) return;
            if (!FOND_TYPES[file.type]) { toast(t('boutique.pub.badType'), 'error'); file = null; return; }
            if (file.size > MAX_FOND) { toast(t('boutique.pub.tooBig', { max: '25 Mo' }), 'error'); file = null; return; }
            if (!name.value) name.value = file.name.replace(/\.[^.]+$/, '').slice(0, 60);
            stage.replaceChildren(file.type.startsWith('video/')
                ? el('video', { class: 'boutique-detail__media', src: URL.createObjectURL(file), muted: true, loop: true, autoplay: true, playsinline: true })
                : el('img', { class: 'boutique-detail__media', src: URL.createObjectURL(file), alt: '' }));
            stage.firstChild.muted = true;
        });
        extra.replaceChildren(stage, el('label', { class: 'btn btn--ghost' }, icon('folder', 'icon--sm'), t('boutique.pub.chooseFile'), input));
        collect = async () => {
            if (!file) throw new Error(t('boutique.pub.needFile'));
            return {
                form: FOND_TYPES[file.type], mime: file.type,
                preview_b64: await sourcePreview(stage.firstChild),
                package_b64: await readBase64(file),
            };
        };
    }

    function sceneFields() {
        const canvas = el('canvas', { class: 'boutique-detail__media', 'aria-hidden': 'true' });
        const stage = el('div', { class: 'boutique-pub__stage' }, canvas);
        const probe = document.querySelector('[data-os]') ?? document.documentElement;
        const spec = { scene: SCENE_NAMES[0], colors: themeColors(SCENE_NAMES[0], probe), speed: 1 };
        const scene = el('select', { class: 'input' }, SCENE_NAMES.map((s) => el('option', { value: s, text: t(`home.wp.${s}`) })));
        const colors = el('div', { class: 'boutique-pub__colors' });
        const speed = el('input', { type: 'range', min: String(SPEED_MIN), max: String(SPEED_MAX), step: '0.05', value: '1' });
        const drawColors = () => colors.replaceChildren(...spec.colors.map((c, i) => {
            const input = el('input', { class: 'boutique-pub__color', type: 'color', value: c, title: t(`boutique.pub.color.${i}`), 'aria-label': t(`boutique.pub.color.${i}`) });
            input.addEventListener('input', () => { spec.colors[i] = input.value; player.update(spec); });
            return input;
        }));
        extra.replaceChildren(stage, field(t('boutique.pub.scene'), scene), field(t('boutique.pub.colors'), colors), field(t('boutique.pub.speed'), speed));
        const player = playScene(canvas, spec, () => canvas.isConnected);
        stop = player.stop;
        drawColors();
        scene.addEventListener('change', () => {
            spec.scene = scene.value;
            spec.colors = themeColors(scene.value, probe);
            drawColors();
            player.update(spec);
        });
        speed.addEventListener('input', () => { spec.speed = Number(speed.value); player.update(spec); });
        collect = async () => ({
            form: 'scene', mime: 'application/json',
            preview_b64: snapshot(canvas),
            package_b64: btoa(JSON.stringify(spec)),
        });
    }

    function pluginFields() {
        const input = el('input', { class: 'os-file', type: 'file', accept: '.zip,application/zip' });
        const shown = el('span', { class: 'boutique-pub__path', text: t('plugins.pub.noZip') });
        const cover = el('input', { class: 'os-file', type: 'file', accept: SHOT_TYPES.join(',') });
        const coverName = el('span', { class: 'boutique-pub__path', text: t('plugins.pub.noCover') });
        let file = null;
        input.addEventListener('change', () => {
            file = input.files?.[0] ?? null;
            if (file && file.size > MAX_PLUGIN) { toast(t('boutique.pub.tooBig', { max: '8 Mo' }), 'error'); file = null; }
            shown.textContent = file?.name ?? t('plugins.pub.noZip');
            if (file && !name.value) name.value = file.name.replace(/\.zip$/i, '').slice(0, 60);
        });
        cover.addEventListener('change', () => { coverName.textContent = cover.files?.[0]?.name ?? t('plugins.pub.noCover'); });
        const test = el('button', { class: 'btn btn--ghost btn--sm', type: 'button', onclick: () => {
            if (!file) { toast(t('plugins.pub.needZip'), 'error'); return; }
            tryPlugin(file);
        } }, icon('play', 'icon--sm'), t('plugins.pub.try'));
        extra.replaceChildren(
            el('p', { class: 'boutique__warn boutique__warn--small' }, icon('info', 'icon--sm'), t('plugins.pub.note')),
            el('div', { class: 'boutique-pub__row' },
                el('label', { class: 'btn btn--ghost btn--sm' }, icon('package', 'icon--sm'), t('plugins.pub.chooseZip'), input), shown, test),
            field(t('plugins.pub.cover'), el('div', { class: 'boutique-pub__row' },
                el('label', { class: 'btn btn--ghost btn--sm' }, icon('plus', 'icon--sm'), t('plugins.pub.chooseCover'), cover), coverName)));
        collect = async () => {
            if (!file) throw new Error(t('plugins.pub.needZip'));
            const image = cover.files?.[0];
            if (image && (!SHOT_TYPES.includes(image.type) || image.size > MAX_SHOT)) throw new Error(t('boutique.pub.badShot'));
            return {
                form: 'plugin', mime: 'application/zip',
                package_b64: await readBase64(file),
                preview_b64: image ? await sourcePreview(await imageOf(image)) : tilePreview(name.value, root),
            };
        };
    }

    function softwareFields() {
        let path = '';
        const shown = el('span', { class: 'boutique-pub__path', text: t('boutique.pub.noPath') });
        const choose = (folder) => async () => {
            try {
                const chosen = await (folder ? api.pickFolder() : api.pickFile());
                if (chosen) { path = chosen; shown.textContent = chosen; if (!name.value) name.value = chosen.split(/[\\/]/).pop().slice(0, 60); }
            } catch (err) { toast(errorMessage(err), 'error'); }
        };
        const version = el('input', { class: 'input', maxlength: '32', placeholder: '1.0.0' });
        const platforms = PLATFORMS.map((p) => el('input', { type: 'checkbox', value: p }));
        const shots = el('input', { class: 'os-file', type: 'file', accept: SHOT_TYPES.join(','), multiple: true });
        const shotList = el('span', { class: 'boutique-pub__path', text: t('boutique.pub.noShots') });
        shots.addEventListener('change', () => { shotList.textContent = [...shots.files].slice(0, MAX_SHOTS).map((f) => f.name).join(', ') || t('boutique.pub.noShots'); });
        extra.replaceChildren(
            el('p', { class: 'boutique__warn boutique__warn--small' }, icon('shield', 'icon--sm'), t('boutique.pub.softNote')),
            el('div', { class: 'boutique-pub__row' },
                el('button', { class: 'btn btn--ghost btn--sm', type: 'button', onclick: choose(false) }, icon('package', 'icon--sm'), t('boutique.pub.chooseSoftFile')),
                el('button', { class: 'btn btn--ghost btn--sm', type: 'button', onclick: choose(true) }, icon('folder', 'icon--sm'), t('boutique.pub.chooseSoftFolder')),
                shown),
            field(t('boutique.pub.softVersion'), version),
            field(t('boutique.pub.platforms'), el('div', { class: 'boutique-pub__checks' },
                platforms.map((box) => el('label', {}, box, el('span', { text: t(`boutique.platform.${box.value}`) }))))),
            field(t('boutique.pub.shots'), el('div', { class: 'boutique-pub__row' },
                el('label', { class: 'btn btn--ghost btn--sm' }, icon('plus', 'icon--sm'), t('boutique.pub.addShots'), shots), shotList)));
        collect = async () => {
            if (!path) throw new Error(t('boutique.pub.needPath'));
            const files = [...shots.files].slice(0, MAX_SHOTS);
            if (files.some((f) => !SHOT_TYPES.includes(f.type) || f.size > MAX_SHOT)) throw new Error(t('boutique.pub.badShot'));
            return {
                form: 'logiciel', path,
                software_version: version.value.trim(),
                platforms: platforms.filter((b) => b.checked).map((b) => b.value),
                screenshots_b64: await Promise.all(files.map(readBase64)),
                preview_b64: files.length ? await sourcePreview(await imageOf(files[0])) : tilePreview(name.value, root),
            };
        };
    }

    async function submit(event) {
        event.preventDefault();
        if (!name.value.trim()) { name.focus(); toast(t('boutique.pub.needName'), 'error'); return; }
        setLoading(send, true);
        try {
            const payload = {
                ...(await collect()),
                id: replace.value || null,
                name: name.value.trim(),
                description: desc.value.trim(),
                tags: tags.value.split(',').map((s) => s.trim()).filter(Boolean).slice(0, 5),
                publisher_name: (await api.accountInfo().catch(() => null))?.pseudo ?? null,
            };
            const item = await api.boutiquePublish(payload);
            stop();
            done(item);
        } catch (err) {
            toast(errorMessage(err instanceof Error ? err.message : err), 'error');
        } finally {
            setLoading(send, false);
        }
    }
}

function field(label, control) {
    return el('label', { class: 'field' }, el('span', { class: 'field__label', text: label }), control);
}

function imageOf(file) {
    return new Promise((resolve, reject) => {
        const img = new Image();
        img.onload = () => resolve(img);
        img.onerror = reject;
        img.src = URL.createObjectURL(file);
    });
}
