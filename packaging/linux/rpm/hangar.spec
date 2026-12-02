# Hangar on a Linux host as an RPM: `hangar` (engine + docker CLI, Compose,
# buildx) or `hangar-lite` (engine only), chosen by packaging/linux/build.sh
# through kiri_name and with_cli. Static (musl) binaries: no runtime
# dependencies, no debuginfo. With with_window, `hangar` also carries the
# window (hangar built against GTK 3 and WebKitGTK 4.1), which needs those.
%global debug_package %{nil}
%global __strip /bin/true
%global __brp_mangle_shebangs %{nil}

Name:           %{kiri_name}
Version:        %{kiri_version}
Release:        1%{?dist}
Summary:        Tiny, fast container runtime (Docker API)%{!?with_cli:, engine only}
License:        Apache-2.0
URL:            https://runkiri.com
Source0:        hangar
Source1:        kiri-init
Source2:        hangar.service
Source3:        LICENSE
Source4:        NOTICE
Source18:       dev.hangar.host-access.policy
Source20:       hangar-nm.conf
%if 0%{?with_cli}
Source5:        docker
Source6:        docker-compose
Source7:        docker-buildx
Source8:        docker-wrapper
Conflicts:      hangar-lite
%if 0%{?with_window}
Source9:        hangar-window
Source10:       hangar.desktop
Source11:       hangar-app-icon.svg
Source12:       hangar-app-icon-16.png
Source13:       hangar-app-icon-32.png
Source14:       hangar-app-icon-64.png
Source15:       hangar-app-icon-128.png
Source16:       hangar-app-icon-256.png
Source17:       hangar-app-icon-512.png
Source19:       dev.hangar.Hangar.metainfo.xml
Requires:       gtk3
Requires:       webkit2gtk4.1
# The window's setup checklist asks for the password through pkexec.
Recommends:     polkit
%endif
%else
Conflicts:      hangar
%endif
BuildArch:      %{kiri_arch}
# Static binaries: nothing to find by scanning them.
AutoReq:        no
Requires(pre):  shadow-utils
%if 0%{?with_cli}
Requires(post): %{_sbindir}/update-alternatives
Requires(preun): %{_sbindir}/update-alternatives
Requires(posttrans): %{_sbindir}/update-alternatives
%endif

%description
Hangar runs containers on this machine's kernel and speaks the Docker API on
/run/hangar/docker.sock for users in the hangar group (and at
/var/run/docker.sock while no Docker engine has it). No VM, no daemon other
than hangar itself. Members of the hangar group can run containers as root on
this machine; treat it like the docker group.
%if 0%{?with_cli}
This package brings the docker CLI, Compose and buildx with it, as Hangar.app
does on the Mac: `docker run` works right after installing. A docker CLI from
another package keeps precedence on PATH.
%if 0%{?with_window}
Hangar's window is in the app menu, or: hangar ui
%endif
%else
Engine only: point any docker CLI at it with
  docker context create hangar --docker host=unix:///run/hangar/docker.sock
%endif

%prep

%build

%install
install -D -m 755 %{SOURCE0} %{buildroot}%{_bindir}/hangar
install -D -m 755 %{SOURCE1} %{buildroot}%{_bindir}/kiri-init
install -D -m 644 %{SOURCE2} %{buildroot}%{_unitdir}/hangar.service
install -D -m 644 %{SOURCE3} %{buildroot}%{_licensedir}/%{name}/LICENSE
install -D -m 644 %{SOURCE4} %{buildroot}%{_licensedir}/%{name}/NOTICE
install -D -m 644 %{SOURCE18} %{buildroot}%{_datadir}/polkit-1/actions/dev.hangar.host-access.policy
install -D -m 644 %{SOURCE20} %{buildroot}%{_prefix}/lib/NetworkManager/conf.d/hangar.conf
%if 0%{?with_cli}
install -D -m 755 %{SOURCE5} %{buildroot}/usr/libexec/hangar/bin/docker
install -D -m 755 %{SOURCE8} %{buildroot}/usr/libexec/hangar/docker
install -D -m 755 %{SOURCE6} %{buildroot}/usr/libexec/hangar/cli-plugins/docker-compose
install -D -m 755 %{SOURCE7} %{buildroot}/usr/libexec/hangar/cli-plugins/docker-buildx
%endif
%if 0%{?with_window}
install -D -m 755 %{SOURCE9} %{buildroot}/usr/lib/hangar/hangar-window
install -D -m 644 %{SOURCE10} %{buildroot}%{_datadir}/applications/hangar.desktop
install -D -m 644 %{SOURCE19} %{buildroot}%{_datadir}/metainfo/dev.hangar.Hangar.metainfo.xml
install -D -m 644 %{SOURCE11} %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/hangar.svg
for s in 16 32 64 128 256 512; do
  install -D -m 644 %{_sourcedir}/hangar-app-icon-$s.png %{buildroot}%{_datadir}/icons/hicolor/${s}x${s}/apps/hangar.png
done
%endif

%pre
getent group hangar >/dev/null || groupadd --system hangar
exit 0

%post
# Images and containers: root and the hangar group, 0710 (packaging/README.md).
install -d -m 0710 -o root -g hangar /var/lib/hangar
# NetworkManager reads conf.d when it starts or is told to: without this,
# hangar.conf there would wait for the next boot. Guarded so installroots and
# containers without a live NetworkManager don't block on D-Bus.
if [ -d /run/systemd/system ] && systemctl is-active -q NetworkManager.service; then
  nmcli general reload conf >/dev/null 2>&1 || :
fi
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || :
  # Not started or enabled: it starts when someone sets Hangar up (the window's
  # Allow access, or `hangar host-access`). An upgrade ($1 >= 2) restarts a
  # running engine on the new binary, as the Mac and Windows apps do after
  # an update; its containers stop, and those with a restart policy start again.
  if [ "$1" -ge 2 ] && systemctl is-active -q hangar.service; then
    echo "Hangar is upgraded: restarting the engine on the new version."
    systemctl try-restart hangar.service || echo "  The engine didn't restart: sudo systemctl restart hangar"
  fi
fi
# A `hangar` before /usr/bin on PATH runs instead of this package's.
for d in /usr/local/sbin /usr/local/bin; do
  if [ -e "$d/hangar" ] && [ "$(readlink -f "$d/hangar")" != /usr/bin/hangar ]; then
    echo "Warning: $d/hangar comes before /usr/bin/hangar on PATH, so it runs instead of this Hangar."
    echo "  If it's an older Hangar, remove it:  sudo rm $d/hangar"
  fi
done
%if 0%{?with_cli}
# Only a /usr/bin/docker that is absent or already an alternatives link; a
# real file, or a symlink another package or the administrator put there, is
# left alone: Hangar's CLI must not take over someone else's docker.
free=1
if [ -e /usr/bin/docker ] || [ -L /usr/bin/docker ]; then
  case "$(readlink /usr/bin/docker 2>/dev/null)" in /etc/alternatives/*) ;; *) free=0 ;; esac
fi
if [ "$free" = 1 ]; then
  %{_sbindir}/update-alternatives --install /usr/bin/docker docker /usr/libexec/hangar/docker 10 || :
  echo "Hangar is installed with its own docker CLI (docker, docker compose, docker buildx)."
else
  echo "Hangar is installed; /usr/bin/docker belongs to something else and stays. Hangar's CLI: /usr/libexec/hangar/docker"
fi
%else
echo "Hangar is installed (engine only). Point a docker CLI at it:"
echo "  docker context create hangar --docker host=unix:///run/hangar/docker.sock && docker context use hangar"
%endif
echo "To use it without sudo:  sudo hangar host-access \$USER   (or open Hangar, which sets it up)"
echo "Members of the hangar group can run containers as root on this machine; treat it like the docker group."
echo "While no Docker engine has /var/run/docker.sock, it leads to Hangar too (for Testcontainers, docker-py and other tools that ignore docker contexts)."
exit 0

%preun
if [ "$1" -eq 0 ]; then
  if [ -d /run/systemd/system ]; then
    systemctl disable --now hangar.service >/dev/null 2>&1 || :
  fi
  # Everything else it runs: a window or hangar command still open.
  for sig in TERM KILL; do
    pkill -$sig -f '^/usr/lib/hangar/hangar-window( |$)' >/dev/null 2>&1 || :
    pkill -$sig -f '^(/usr)?/bin/hangar( |$)' >/dev/null 2>&1 || :
    [ "$sig" = KILL ] || sleep 1
  done
%if 0%{?with_cli}
  %{_sbindir}/update-alternatives --remove docker /usr/libexec/hangar/docker || :
  for p in docker-compose docker-buildx; do
    %{_sbindir}/update-alternatives --remove $p /usr/libexec/hangar/cli-plugins/$p || :
  done
%endif
fi
exit 0

%if 0%{?with_cli}
%posttrans
# Compose and buildx into /usr/lib/docker/cli-plugins where the slot is free
# and Docker's own copy isn't in another of the CLI's plugin folders; else
# Hangar's link goes and Docker's copy is used. In %posttrans because an
# upgrade from a Hangar that put real files there erases them only after %post;
# again whenever another package changes Docker's plugin folders.
mkdir -p /usr/lib/docker/cli-plugins
for p in docker-compose docker-buildx; do
  l=/usr/lib/docker/cli-plugins/$p
  theirs=
  for d in /usr/local/lib/docker/cli-plugins /usr/local/libexec/docker/cli-plugins /usr/libexec/docker/cli-plugins; do
    [ -e $d/$p ] && theirs=1
  done
  if [ -z "$theirs" ] && { [ ! -e $l ] && [ ! -L $l ] || readlink $l 2>/dev/null | grep -q '^/etc/alternatives/'; }; then
    %{_sbindir}/update-alternatives --install $l $p /usr/libexec/hangar/cli-plugins/$p 10 || :
  elif %{_sbindir}/update-alternatives --display $p 2>/dev/null | grep -q "^/usr/libexec/hangar/cli-plugins/$p "; then
    %{_sbindir}/update-alternatives --remove $p /usr/libexec/hangar/cli-plugins/$p || :
  fi
done
exit 0

%filetriggerin -- /usr/lib/docker/cli-plugins /usr/libexec/docker/cli-plugins /usr/local/lib/docker/cli-plugins /usr/local/libexec/docker/cli-plugins
mkdir -p /usr/lib/docker/cli-plugins
for p in docker-compose docker-buildx; do
  l=/usr/lib/docker/cli-plugins/$p
  theirs=
  for d in /usr/local/lib/docker/cli-plugins /usr/local/libexec/docker/cli-plugins /usr/libexec/docker/cli-plugins; do
    [ -e $d/$p ] && theirs=1
  done
  if [ -z "$theirs" ] && { [ ! -e $l ] && [ ! -L $l ] || readlink $l 2>/dev/null | grep -q '^/etc/alternatives/'; }; then
    %{_sbindir}/update-alternatives --install $l $p /usr/libexec/hangar/cli-plugins/$p 10 || :
  elif %{_sbindir}/update-alternatives --display $p 2>/dev/null | grep -q "^/usr/libexec/hangar/cli-plugins/$p "; then
    %{_sbindir}/update-alternatives --remove $p /usr/libexec/hangar/cli-plugins/$p || :
  fi
done
exit 0

%filetriggerpostun -- /usr/lib/docker/cli-plugins /usr/libexec/docker/cli-plugins /usr/local/lib/docker/cli-plugins /usr/local/libexec/docker/cli-plugins
mkdir -p /usr/lib/docker/cli-plugins
for p in docker-compose docker-buildx; do
  l=/usr/lib/docker/cli-plugins/$p
  theirs=
  for d in /usr/local/lib/docker/cli-plugins /usr/local/libexec/docker/cli-plugins /usr/libexec/docker/cli-plugins; do
    [ -e $d/$p ] && theirs=1
  done
  if [ -z "$theirs" ] && { [ ! -e $l ] && [ ! -L $l ] || readlink $l 2>/dev/null | grep -q '^/etc/alternatives/'; }; then
    %{_sbindir}/update-alternatives --install $l $p /usr/libexec/hangar/cli-plugins/$p 10 || :
  elif %{_sbindir}/update-alternatives --display $p 2>/dev/null | grep -q "^/usr/libexec/hangar/cli-plugins/$p "; then
    %{_sbindir}/update-alternatives --remove $p /usr/libexec/hangar/cli-plugins/$p || :
  fi
done
exit 0
%endif

%postun
if [ -d /run/systemd/system ]; then
  systemctl daemon-reload >/dev/null 2>&1 || :
fi
# On removal, NetworkManager forgets hangar.conf now rather than at the next boot.
if [ "$1" -eq 0 ]; then
  if [ -d /run/systemd/system ] && systemctl is-active -q NetworkManager.service; then
    nmcli general reload conf >/dev/null 2>&1 || :
  fi
fi
if [ "$1" -eq 0 ]; then
  echo "Hangar is removed; its images, containers and volumes stay in /var/lib/hangar"
fi
exit 0

%files
%license %{_licensedir}/%{name}/LICENSE
%license %{_licensedir}/%{name}/NOTICE
%{_bindir}/hangar
%{_bindir}/kiri-init
%{_unitdir}/hangar.service
%{_datadir}/polkit-1/actions/dev.hangar.host-access.policy
%{_prefix}/lib/NetworkManager/conf.d/hangar.conf
%if 0%{?with_cli}
%dir /usr/libexec/hangar
%dir /usr/libexec/hangar/bin
/usr/libexec/hangar/bin/docker
/usr/libexec/hangar/docker
%dir /usr/libexec/hangar/cli-plugins
/usr/libexec/hangar/cli-plugins/docker-compose
/usr/libexec/hangar/cli-plugins/docker-buildx
%endif
%if 0%{?with_window}
%dir /usr/lib/hangar
/usr/lib/hangar/hangar-window
%{_datadir}/applications/hangar.desktop
%{_datadir}/icons/hicolor/*/apps/hangar.*
%{_datadir}/metainfo/dev.hangar.Hangar.metainfo.xml
%endif

%changelog
* Sun Oct 25 2026 Hangar <hangar@canestack.com> - %{kiri_version}-1
- Packaged from the static Linux build
