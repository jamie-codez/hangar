#!/bin/sh
# Hangar on Windows: run inside a WSL2 distro, as root, from the directory that
# holds the Linux build (cargo xtask windows; x86-64, or arm64 with --arch arm64):
#   wsl -d Ubuntu -u root sh ./install.sh
# Containers run on WSL2's Linux kernel. The daemon serves its unix socket
# only; hangar-win.exe carries the Windows docker CLI's connections to it over
# `hangar bridge` (see ../windows/hangar.ps1). It is not served on TCP: WSL's
# localhost relay drops half-closes, which `docker run` needs.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
install -m 755 "$here/hangar" "$here/kiri-init" /usr/local/bin/
if [ -d /run/systemd/system ]; then
  cat > /etc/systemd/system/hangar.service <<UNIT
[Unit]
Description=Hangar container engine
After=network-online.target docker.service
[Service]
ExecStart=/usr/local/bin/hangar daemon
Environment=HOME=/var/lib/hangar-daemon
Delegate=yes
KillMode=mixed
Restart=on-failure
UMask=0027
[Install]
WantedBy=multi-user.target
UNIT
  systemctl daemon-reload
  systemctl enable hangar
  systemctl restart hangar
else
  # No systemd in this distro: start Hangar when WSL boots it.
  if ! grep -q 'hangar daemon' /etc/wsl.conf 2>/dev/null; then
    printf '\n[boot]\ncommand = HOME=/var/lib/hangar-daemon nohup /usr/local/bin/hangar daemon >/var/log/hangar.log 2>&1 &\n' >> /etc/wsl.conf
  fi
  pkill -f '/usr/local/bin/hangar daemon' 2>/dev/null || true
  HOME=/var/lib/hangar-daemon nohup /usr/local/bin/hangar daemon >/var/log/hangar.log 2>&1 &
fi
echo "Hangar runs in WSL on /var/lib/hangar-daemon/.hangar/run/docker.sock"
