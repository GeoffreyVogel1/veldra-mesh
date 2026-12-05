# Dépendances corrigées

`librqbit-tracker-comms` 9.1.0 (Apache-2.0, https://github.com/ikatson/rqbit) : le client tracker UDP retombe sur IPv4 si IPv6 est indisponible. Seul `src/tracker_comms_udp.rs` (fonction `UdpTrackerClient::new`) diffère de la version publiée.

`app/ui/js/vendor/d3-force.js` : d3-force 3.0.1 (ISC, https://github.com/d3/d3-force) avec d3-quadtree, d3-dispatch et d3-timer, assemblés tels quels en un module ES par esbuild. Sert à la page « Maillage ».
