/**
 * Réglages › Serveur : formulaire de connexion SSH (adresse, port,
 * identifiant, mot de passe ou clé). Les secrets ne sont jamais relus par
 * l'interface : le service les range dans le trousseau du système.
 */
import { api } from '../api.js';
import { t } from '../i18n.js';
import { el, errorMessage, icon, setLoading, toast } from '../ui.js';

/** Un champ : libellé au-dessus, aide en dessous. */
export function field(label, input, help) {
    return el('label', { class: 'field' },
        el('span', { class: 'field__label', text: label }), input,
        help && el('span', { class: 'field__help', text: help }));
}

export function connectionForm({ onConnected, onForgotten }) {
    const host = el('input', { class: 'input', name: 'host', autocomplete: 'off', spellcheck: 'false', placeholder: '192.168.1.50' });
    const port = el('input', { class: 'input', name: 'port', type: 'number', min: '1', max: '65535', value: '22', inputmode: 'numeric' });
    const user = el('input', { class: 'input', name: 'username', autocomplete: 'off', spellcheck: 'false' });
    const password = el('input', { class: 'input', name: 'password', type: 'password', autocomplete: 'new-password' });
    const key = el('textarea', { class: 'input srv-key', name: 'key', rows: '4', spellcheck: 'false', placeholder: '-----BEGIN OPENSSH PRIVATE KEY-----' });
    const passphrase = el('input', { class: 'input', name: 'passphrase', type: 'password', autocomplete: 'new-password' });
    const file = el('input', { type: 'file', class: 'srv-file', 'aria-hidden': 'true', tabindex: '-1' });
    const method = (value, label) => el('label', {},
        el('input', { type: 'radio', name: 'auth', value }), el('span', { text: label }));
    const methods = el('div', { class: 'segmented' }, method('password', t('srv.password')), method('key', t('srv.key')));
    const passwordBox = el('div', { class: 'srv-auth' }, field(t('srv.password'), password));
    const keyBox = el('div', { class: 'srv-auth' },
        field(t('srv.keyLabel'), key),
        el('div', { class: 'row' },
            el('button', { class: 'btn btn--ghost btn--sm', type: 'button', onclick: () => file.click() }, icon('key', 'icon--sm'), el('span', { text: t('srv.keyFile') }))),
        field(t('srv.passphrase'), passphrase));
    const submit = el('button', { class: 'btn btn--primary btn--sm', type: 'submit' }, el('span', { text: t('srv.connect') }));
    const forget = el('button', { class: 'btn btn--ghost btn--sm', type: 'button', hidden: true, text: t('srv.forget') });
    const form = el('form', { class: 'section__group form', novalidate: true },
        el('h3', { class: 'section__group-title', text: t('srv.connection') }),
        el('div', { class: 'form form--inline' },
            el('div', { class: 'form__wide' }, field(t('srv.host'), host)), field(t('srv.port'), port), field(t('srv.user'), user)),
        el('div', { class: 'setting' },
            el('span', { class: 'setting__label', text: t('srv.method') }),
            el('div', { class: 'setting__control' }, methods)),
        passwordBox, keyBox,
        el('p', { class: 'field__help', text: t('srv.secretHelp') }),
        el('div', { class: 'row' }, submit, forget), file);

    let saved = { configured: false };
    const auth = () => form.elements.auth.value || 'password';
    const showMethod = () => {
        passwordBox.hidden = auth() !== 'password';
        keyBox.hidden = auth() !== 'key';
    };
    methods.addEventListener('change', showMethod);

    file.addEventListener('change', async () => {
        const chosen = file.files?.[0];
        if (!chosen || chosen.size > 16 * 1024) return;
        key.value = await chosen.text();
        file.value = '';
    });

    form.addEventListener('submit', async (event) => {
        event.preventDefault();
        if (!host.value.trim() || !user.value.trim()) {
            toast(t('srv.hostFirst'), 'error');
            return;
        }
        const secret = auth() === 'password' ? password.value : key.value.trim();
        const sameAuth = saved.configured && saved.auth === auth() && saved.has_secret;
        if (!secret && !sameAuth) {
            toast(t('srv.secretFirst'), 'error');
            return;
        }
        setLoading(submit, true);
        try {
            saved = await api.serveurSave({
                host: host.value.trim(),
                port: Number.parseInt(port.value, 10) || 22,
                username: user.value.trim(),
                auth: auth(),
                password: auth() === 'password' ? password.value || null : null,
                key: auth() === 'key' ? key.value.trim() || null : null,
                passphrase: auth() === 'key' && key.value.trim() ? passphrase.value : null,
            });
            password.value = '';
            key.value = '';
            passphrase.value = '';
            fill(saved);
            const test = await api.serveurTest();
            toast(t('srv.connected', { host: saved.host }));
            onConnected(test);
        } catch (err) {
            toast(errorMessage(err), 'error');
            onConnected(null, errorMessage(err));
        } finally {
            setLoading(submit, false);
        }
    });

    forget.addEventListener('click', async () => {
        try {
            saved = await api.serveurForget();
            fill(saved);
            toast(t('srv.forgotten'));
            onForgotten();
        } catch (err) {
            toast(errorMessage(err), 'error');
        }
    });

    function fill(config) {
        saved = config;
        if (config.configured) {
            host.value = config.host;
            port.value = String(config.port);
            user.value = config.username;
        }
        form.elements.auth.value = config.configured ? config.auth : 'password';
        password.placeholder = config.configured && config.has_secret && config.auth === 'password' ? t('srv.passwordKeep') : '';
        key.placeholder = config.configured && config.has_secret && config.auth === 'key' ? t('srv.keyKeep') : '-----BEGIN OPENSSH PRIVATE KEY-----';
        forget.hidden = !config.configured;
        showMethod();
    }

    fill(saved);
    return { form, fill };
}
