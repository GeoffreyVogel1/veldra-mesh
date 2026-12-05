/**
 * Messagerie : signe de vie envoyé au service chaque minute (« en ligne »),
 * puis le chat et les messages privés.
 */
import { api } from './api.js';
import { initChat } from './chat.js';
import { initCreator } from './creator.js';
import { initDirect } from './direct.js';
import { initOnline } from './online.js';

const HEARTBEAT_MS = 60_000;

export function initMessaging() {
    const direct = initDirect();
    const chat = initChat({ onWriteTo: (person) => direct.writeTo(person) });
    initOnline({ onWriteTo: (person) => direct.writeTo(person) });
    initCreator();
    let timer = null;

    const beat = () => api.messagingHeartbeat(true);

    return {
        async start() {
            let identity = null;
            try {
                identity = await beat();
            } catch {
                // Service pas encore prêt : on réessaie dans une minute.
            }
            timer = setInterval(async () => {
                try {
                    const fresh = await beat();
                    if (!identity) {
                        identity = fresh;
                        chat.start(identity);
                        direct.start(identity);
                    }
                } catch { /* idem */ }
            }, HEARTBEAT_MS);
            if (identity) {
                chat.start(identity);
                direct.start(identity);
            }
        },
        stop() {
            clearInterval(timer);
            chat.stop();
            direct.stop();
        },
    };
}
