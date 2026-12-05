/**
 * Guide du partage légal : licences libres, où trouver des œuvres que l'on
 * peut partager, et rappel de la responsabilité de chacun. Texte fixe,
 * traduit dans les fichiers de langue.
 */
import { t } from '../i18n.js';
import { el } from '../ui.js';

const LICENCES = ['domain', 'cc0', 'ccby', 'ccbysa', 'ccnc', 'free', 'art'];
const SOURCES = ['archive', 'commons', 'gutenberg', 'music', 'films', 'linux'];
const RULES = ['check', 'credit', 'nc', 'own', 'doubt'];

export function buildLegal(body) {
    let tab = 'licences';
    const root = el('div', { class: 'legal' });
    body.append(root);

    const list = (prefix, keys) => el('dl', { class: 'legal__list' }, ...keys.flatMap((k) => [
        el('dt', { text: t(`legal.${prefix}.${k}.name`) }),
        el('dd', { text: t(`legal.${prefix}.${k}.text`) }),
    ]));

    function draw() {
        const content = {
            licences: () => list('lic', LICENCES),
            sources: () => list('src', SOURCES),
            rules: () => el('div', {}, el('ol', { class: 'legal__rules' }, ...RULES.map((k) => el('li', { text: t(`legal.rule.${k}`) }))),
                el('p', { class: 'legal__note', text: t('legal.responsibility') })),
        }[tab]();
        root.replaceChildren(
            el('div', { class: 'cal-seg', role: 'tablist' }, ...['licences', 'sources', 'rules'].map((id) => el('button', {
                class: `cal-seg__btn${tab === id ? ' cal-seg__btn--on' : ''}`, type: 'button', role: 'tab',
                'aria-selected': String(tab === id), text: t(`legal.tab.${id}`), onclick: () => { tab = id; draw(); },
            }))),
            content,
            el('p', { class: 'widget__meta', text: t('legal.notAdvice') }));
    }
    draw();
    return null;
}
