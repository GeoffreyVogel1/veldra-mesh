/**
 * Réglages › VPN : import du fichier WireGuard d'un fournisseur (tunnel
 * pour Veldra Mesh seul), ou choix de la carte d'un VPN déjà lancé. Sans
 * VPN, un avertissement rappelle que l'IP publique est visible ; avec un
 * VPN, le service coupe son trafic dès que le tunnel tombe.
 */
import { api } from './api.js';
import { t } from './i18n.js';
import { el, errorMessage, toast } from './ui.js';

const ON_WINDOWS = /Windows/.test(navigator.userAgent);

export function initVpn() {
    const section = document.getElementById('s-vpn');
    const form = section.querySelector('[data-vpn-form]');
    const select = form.querySelector('[data-vpn-select]');

    async function refresh() {
        let vpn;
        try {
            vpn = await api.vpnStatus();
        } catch (err) {
            toast(errorMessage(err), 'error');
            return;
        }
        const names = vpn.cards.map((c) => c.name);
        const options = [new Option(t('vpn.none'), '')];
        for (const card of vpn.cards) {
            options.push(new Option(card.vpn ? `${card.name} · ${t('vpn.tag')}` : card.name, card.name));
        }
        // Carte choisie mais absente (VPN coupé) : gardée dans la liste.
        if (vpn.interface && !names.includes(vpn.interface)) {
            options.push(new Option(`${vpn.interface} · ${t('vpn.missing')}`, vpn.interface));
        }
        select.replaceChildren(...options);
        select.value = vpn.interface;
        section.querySelector('[data-vpn-warning]').hidden = vpn.state !== 'aucun';
        section.querySelector('[data-vpn-on]').hidden = vpn.state !== 'actif';
        section.querySelector('[data-vpn-cut]').hidden = vpn.state !== 'coupe';
        section.querySelector('[data-vpn-on-title]').textContent = t('vpn.onTitle', { name: vpn.interface });
        section.querySelector('[data-vpn-cut-title]').textContent = t('vpn.cutTitle', { name: vpn.interface });
        drawTunnels(vpn);
    }

    const list = section.querySelector('[data-vpn-wg-list]');
    const importButton = section.querySelector('[data-vpn-wg-import]');

    function drawTunnels(vpn) {
        importButton.disabled = !vpn.wireguard;
        // Windows : WireGuard pour Windows fait le tunnel ; absent, on
        // renvoie vers sa page officielle (jamais installé par Veldra).
        section.querySelector('[data-vpn-wg-missing]').hidden = !vpn.wireguard_missing;
        section.querySelector('[data-vpn-wg-windows]').hidden = !(vpn.wireguard && ON_WINDOWS);
        section.querySelector('[data-vpn-wg-unsupported]').hidden = vpn.wireguard || vpn.wireguard_missing;
        const tunnels = vpn.tunnels ?? [];
        if (!tunnels.length) {
            list.replaceChildren(el('li', { class: 'field__help', text: t('vpn.wgEmpty') }));
            return;
        }
        list.replaceChildren(...tunnels.map((tunnel) => {
            const used = tunnel.interface === vpn.interface;
            const remove = el('button', { class: 'btn btn--ghost btn--sm', type: 'button', text: t('vpn.wgRemove') });
            remove.addEventListener('click', async () => {
                // Deux clics : le premier demande confirmation.
                if (!remove.dataset.armed) {
                    remove.dataset.armed = '1';
                    remove.textContent = t('vpn.wgConfirm');
                    return;
                }
                try {
                    await api.vpnWireguardRemove(tunnel.interface);
                    if (used) await choose('');
                    toast(t('vpn.wgRemoved'));
                    await refresh();
                } catch (err) {
                    toast(errorMessage(err), 'error');
                }
            });
            return el('li', { class: `vpn-wg__item${used ? ' vpn-wg__item--used' : ''}` },
                el('span', { class: 'vpn-wg__name', text: tunnel.interface }),
                el('span', { class: 'vpn-wg__meta', text: `${tunnel.endpoint} · ${t(tunnel.active ? 'vpn.wgActive' : 'vpn.wgIdle')}` }),
                used
                    ? el('span', { class: 'badge', text: t('vpn.wgUsed') })
                    : el('button', { class: 'btn btn--primary btn--sm', type: 'button', text: t('vpn.wgUse'), onclick: () => apply(tunnel.interface) }),
                remove);
        }));
    }

    /** Enregistre la carte (ou le tunnel) choisie et relance le service. */
    async function choose(name) {
        const current = await api.settings();
        const saved = await api.saveSettings({ ...current, network: { ...current.network, vpn_interface: name } });
        document.dispatchEvent(new CustomEvent('settings:changed', { detail: saved }));
        await api.restartService();
    }

    async function apply(name) {
        try {
            await choose(name);
            toast(t('vpn.applied'));
            await refresh();
        } catch (err) {
            toast(errorMessage(err), 'error');
        }
    }

    importButton.addEventListener('click', async () => {
        importButton.disabled = true;
        try {
            const path = await api.pickFile();
            if (!path) return;
            const tunnel = await api.vpnWireguardImport(path);
            await choose(tunnel.interface);
            toast(t('vpn.wgImported', { name: tunnel.interface }));
            await refresh();
        } catch (err) {
            toast(errorMessage(err), 'error');
        } finally {
            importButton.disabled = false;
        }
    });

    section.querySelector('[data-vpn-wg-download]').addEventListener('click', async () => {
        try {
            await api.openWireguardDownload();
        } catch (err) {
            toast(errorMessage(err), 'error');
        }
    });

    form.addEventListener('submit', async (event) => {
        event.preventDefault();
        const button = form.querySelector('[data-vpn-save]');
        button.disabled = true;
        try {
            await choose(select.value);
            toast(t('vpn.applied'));
            await refresh();
        } catch (err) {
            toast(errorMessage(err), 'error');
        } finally {
            button.disabled = false;
        }
    });
    form.querySelector('[data-vpn-refresh]').addEventListener('click', refresh);
    document.addEventListener('settings:shown', (event) => { if (event.detail === 's-vpn') refresh(); });
}
