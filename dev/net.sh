#!/bin/sh
# For dev/headless.sh (DINGEN_NET=dev/net.sh): the network goes away while
# the app runs and comes back, as wifi switched off and on. Gone means: no
# default route (gio's NetworkMonitor says so) and the server does not
# answer (its packets are dropped, so a try hangs as on a dead link).
# Times from the start of the app; set by DINGEN_NET_OFF / DINGEN_NET_ON.
off=${DINGEN_NET_OFF:-12}; on=${DINGEN_NET_ON:-40}
sleep "$off"
nft add table inet dgnet
nft add chain inet dgnet out '{ type filter hook output priority 0; }'
nft add rule inet dgnet out tcp dport 8183 drop
# DINGEN_NET_ROUTE=keep: the network stays (a link without internet), only
# the server does not answer.
[ "${DINGEN_NET_ROUTE:-}" = keep ] || ip route del default
echo "$(date +%T) network off"
sleep $((on - off))
[ "${DINGEN_NET_ROUTE:-}" = keep ] || ip route add default via 10.77.0.2 dev net0
nft delete table inet dgnet
echo "$(date +%T) network on"
