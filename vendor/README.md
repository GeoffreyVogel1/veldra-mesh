# Dépendances corrigées

`librqbit-tracker-comms` 9.1.0 (Apache-2.0, https://github.com/ikatson/rqbit) : le client tracker UDP retombe sur IPv4 si IPv6 est indisponible. Seul `src/tracker_comms_udp.rs` (fonction `UdpTrackerClient::new`) diffère de la version publiée, plus `set_http_client` dans `src/tracker_comms.rs` : sous Windows, le service impose aux trackers HTTP un client web qui part de l'adresse du VPN.

`librqbit-dualstack-sockets` 0.7.0 (Apache-2.0, https://github.com/ikatson/librqbit-dualstack-sockets) : `BindDevice` fonctionne aussi sous Windows (carte retrouvée par son nom, puis IP_UNICAST_IF / IPV6_UNICAST_IF), au lieu de `BindDeviceNotSupported`. Le DHT, les trackers UDP et les connexions aux pairs restent ainsi sur la carte du VPN. Seul `src/bind_device.rs` diffère, et `Cargo.toml` (dépendance windows-sys).

`app/ui/js/vendor/d3-force.js` : d3-force 3.0.1 (ISC, https://github.com/d3/d3-force) avec d3-quadtree, d3-dispatch et d3-timer, assemblés tels quels en un module ES par esbuild. Sert à la page « Maillage ».
