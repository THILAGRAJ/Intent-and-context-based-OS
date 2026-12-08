#!/bin/sh
# Testing only. Opens a free public link to the phone page (port 6080 on this computer),
# checks that it answers like a browser would, and writes it to target/live/link.
# Free link services refuse or drop links now and then (Cloudflare's quick links are often
# refused to GitHub's computers, status 429), so try them in turn: Cloudflare, Pinggy,
# localhost.run. None needs an account. Run again to get a new link if one stops working.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
work=$root/target/live
# Run as the link programs' own user (start.sh makes it), which cannot read the hub's files.
bg() {
    name=$1
    shift
    setsid nohup sudo -u fabric-link -H "$@" >"$work/$name.log" 2>&1 </dev/null &
}
ssh_opts="-T -o StrictHostKeyChecking=accept-new -o ServerAliveInterval=30 -o ExitOnForwardFailure=yes"
for service in cloudflare pinggy localhost.run cloudflare pinggy; do
    sudo pkill -u fabric-link || true
    echo "Asking $service for a link"
    # shellcheck disable=SC2086
    case $service in
    cloudflare)
        bg tunnel cloudflared tunnel --no-autoupdate --url http://localhost:6080
        pattern='https://[a-z0-9-]+\.trycloudflare\.com' ;;
    pinggy)
        bg tunnel ssh $ssh_opts -p 443 -R0:localhost:6080 a.pinggy.io
        pattern='https://[a-z0-9.-]+\.pinggy\.(link|online|net|io)' ;;
    localhost.run)
        bg tunnel ssh $ssh_opts -R 80:localhost:6080 nokey@localhost.run
        pattern='https://[a-z0-9.-]+\.lhr\.life' ;;
    esac
    url=
    for _ in $(seq 30); do
        url=$(grep -oE "$pattern" "$work/tunnel.log" | tail -n 1 || true)
        [ -n "$url" ] && break
        sleep 2
    done
    if [ -z "$url" ]; then
        grep -v '^\s*$' "$work/tunnel.log" | grep -v '\[7m\|\[49m' | tail -n 5
        continue
    fi
    # A new link works only once it has spread: check it from here, as a browser would.
    page="$url/vnc.html?autoconnect=1&resize=scale"
    for _ in $(seq 24); do
        if curl -fs -m 10 -o /dev/null "$page"; then
            echo "$page" >"$work/link"
            echo "Link from $service: $page"
            exit 0
        fi
        sleep 5
    done
    echo "$url does not answer"
done
echo "::error::Could not get a public link; run the workflow again in a few minutes"
exit 1
