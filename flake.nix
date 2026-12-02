{
  description = "Hangar container engine";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs systems;
      packages = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
          manifestVersion = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).workspace.package.version;
          hangar = pkgs.rustPlatform.buildRustPackage {
            pname = "hangar";
            version =
              if manifestVersion != "0.0.0" then manifestVersion
              else "0.0.0-${self.shortRev or self.dirtyShortRev or "dev"}";
            src = self;

            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "hangar" "-p" "kiri-init" ];
            cargoTestFlags = [ "-p" "hangar" "-p" "kiri-init" ];

            # Some unit tests inspect /home or require real root namespaces absent in the Nix build sandbox.
            doCheck = false;

            postInstall = ''
              install -Dm644 packaging/linux/dev.hangar.host-access.policy \
                "$out/share/polkit-1/actions/dev.hangar.host-access.policy"
            '';

            meta = {
              description = "Small, fast container runtime";
              homepage = "https://runkiri.com/";
              license = pkgs.lib.licenses.asl20;
              platforms = systems;
              mainProgram = "hangar";
            };
          };
        in
        {
          inherit hangar;
          default = hangar;
        });
    in
    {
      packages = packages;

      nixosModules.default = { config, lib, pkgs, ... }:
        let
          cfg = config.services.kiri;
        in
        {
          options.services.kiri = {
            enable = lib.mkEnableOption "the Hangar container engine";
            package = lib.mkOption {
              type = lib.types.package;
              default = self.packages.${pkgs.stdenv.hostPlatform.system}.hangar;
              defaultText = lib.literalExpression "inputs.kiri.packages.\${pkgs.stdenv.hostPlatform.system}.hangar";
              description = "The Hangar package to run and install.";
            };
          };

          config = lib.mkIf cfg.enable {
            environment.systemPackages = [ cfg.package ];
            users.groups.kiri = { };

            environment.etc."NetworkManager/conf.d/kiri.conf" = lib.mkIf config.networking.networkmanager.enable {
              source = ./packaging/linux/hangar-nm.conf;
            };

            systemd.services.kiri = {
              description = "Hangar container engine";
              documentation = [ "https://runkiri.com" ];
              wantedBy = [ "multi-user.target" ];
              wants = [ "network-online.target" ];
              after = [ "network-online.target" "docker.service" ];
              path = [ pkgs.nftables pkgs.iptables pkgs.coreutils ];
              serviceConfig = {
                ExecStart = "${cfg.package}/bin/hangar daemon";
                ExecStartPost = "-${pkgs.runtimeShell} -c '[ \"$(readlink /run/docker.sock)\" = /run/hangar/docker.sock ] || [ -e /run/docker.sock ] || [ -L /run/docker.sock ] || ln -s /run/hangar/docker.sock /run/docker.sock'";
                ExecStopPost = "-${pkgs.runtimeShell} -c '[ \"$(readlink /run/docker.sock)\" != /run/hangar/docker.sock ] || rm -f /run/docker.sock'";
                Environment = [
                  "HANGAR_SOCKET=/run/hangar/docker.sock"
                  "HANGAR_SOCKET_GROUP=hangar"
                  "HOME=/var/lib/hangar-daemon"
                ];
                Delegate = true;
                LimitNPROC = "infinity";
                LimitCORE = "infinity";
                TasksMax = "infinity";
                KillMode = "mixed";
                Restart = "on-failure";
                RuntimeDirectory = "hangar";
                RuntimeDirectoryMode = "0755";
                StateDirectory = "hangar-daemon";
                StateDirectoryMode = "0700";
                UMask = "0027";
              };
            };
          };
        };
    };
}
