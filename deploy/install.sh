#!/usr/bin/env bash
# Deploy cc2-te-ui to an Elegoo Centauri Carbon 2 running OpenCentauri COSMOS.
#
# Usage:
#   ./deploy/install.sh <CC2_IP>              # build (if needed), install, and activate
#   ./deploy/install.sh <CC2_IP> --rollback   # switch back to grumpyscreen
set -euo pipefail

if [ $# -lt 1 ]; then
    echo "Usage: $0 <CC2_IP> [--rollback]" >&2
    exit 1
fi

CC2_IP="$1"
MODE="${2:-activate}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BIN="$ROOT/target/armv7-unknown-linux-musleabihf/release/cc2-te-ui"
INIT="$ROOT/deploy/tescreen.init"

if [ "$MODE" = "--rollback" ]; then
    echo "Rolling back $CC2_IP to grumpyscreen..."
    ssh "root@$CC2_IP" "sed -i 's/^screen_ui *=.*/screen_ui = grumpyscreen/' /etc/klipper/config/cosmos.conf && /etc/init.d/gui-switcher restart"
    exit 0
fi

if [ ! -f "$BIN" ]; then
    echo "Building static ARMv7 musl binary..."
    (cd "$ROOT" && cargo build --release --no-default-features --features fbdev --target armv7-unknown-linux-musleabihf)
fi

echo "Installing to root@$CC2_IP:/user-resource/cc2-te-ui/ ..."
ssh "root@$CC2_IP" "mkdir -p /user-resource/cc2-te-ui && if [ -f /etc/init.d/atomscreen ] && [ ! -f /etc/init.d/atomscreen.orig ]; then cp /etc/init.d/atomscreen /etc/init.d/atomscreen.orig; fi"
scp "$BIN" "root@$CC2_IP:/user-resource/cc2-te-ui/cc2-te-ui.new"
scp "$INIT" "root@$CC2_IP:/etc/init.d/atomscreen"
ssh "root@$CC2_IP" "mv /user-resource/cc2-te-ui/cc2-te-ui.new /user-resource/cc2-te-ui/cc2-te-ui && chmod +x /user-resource/cc2-te-ui/cc2-te-ui /etc/init.d/atomscreen && sed -i 's/^screen_ui *=.*/screen_ui = atomscreen/' /etc/klipper/config/cosmos.conf && /etc/init.d/gui-switcher restart"
echo "Done! Roll back anytime from SYS -> switch to grumpyscreen or '$0 $CC2_IP --rollback'."
