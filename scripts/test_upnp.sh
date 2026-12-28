#!/usr/bin/env nix-shell
#!nix-shell -i bash -p curl python3 miniupnpc
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
TIMESTAMP="$(date +%Y-%m-%d_%H-%M-%S)"
LOG_FILE="$SCRIPT_DIR/test_upnp_${TIMESTAMP}.log"

exec > >(tee -a "$LOG_FILE") 2>&1
echo "Log file: $LOG_FILE"

ROUTER="${1:-192.168.16.1}"
echo "== Router: $ROUTER =="
echo
echo "== 1) SSDP M-SEARCH (IGD discovery, 3s) =="
python3 - <<'PY'
import socket, sys, time
msg = '\r\n'.join([
    'M-SEARCH * HTTP/1.1',
    'HOST: 239.255.255.250:1900',
    'MAN: "ssdp:discover"',
    'MX: 2',
    'ST: urn:schemas-upnp-org:device:InternetGatewayDevice:1',
    '', ''
]).encode()
s = socket.socket(socket.AF_INET, socket.SOCK_DGRAM, socket.IPPROTO_UDP)
s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
s.settimeout(3)
s.sendto(msg, ('239.255.255.250', 1900))
seen = set()
start = time.time()
while time.time() - start < 3:
    try:
        data, addr = s.recvfrom(65535)
    except socket.timeout:
        break
    key = (addr, data[:200])
    if key in seen:
        continue
    seen.add(key)
    print('--- response from', addr)
    print(data.decode(errors='replace')[:1200])
if not seen:
    print('No SSDP responses received.')
PY

echo
echo "== 2) Try common IGD description URLs on router =="
for url in \
  "http://$ROUTER:5000/rootDesc.xml" \
  "http://$ROUTER:1900/rootDesc.xml" \
  "http://$ROUTER:49152/rootDesc.xml" \
  "http://$ROUTER:5000/igd.xml" \
  "http://$ROUTER/upnp/devices.xml"; do
  echo "-- $url"
  curl -sS -m 2 -D- -o /tmp/upnp_body.txt "$url" | head -n 12 || true
  if [ -s /tmp/upnp_body.txt ]; then
    grep -iE 'InternetGatewayDevice|WANIPConnection|WANPPPConnection|controlURL|serviceType' /tmp/upnp_body.txt | head -n 10 || true
  fi
done

echo
echo "== 3) Multicast route =="
ip route get 239.255.255.250 2>/dev/null || true

echo
echo "== 4) miniupnpc (optional) =="
if command -v upnpc >/dev/null 2>&1; then
  upnpc -L || true
else
  echo "upnpc not installed (should be provided by nix-shell)"
fi
