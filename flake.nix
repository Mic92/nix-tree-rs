{
  description = "A Rust implementation of nix-tree";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
  };

  outputs = inputs@{ flake-parts, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [ "x86_64-linux" "aarch64-linux" "x86_64-darwin" "aarch64-darwin" ];

      perSystem = { config, self', inputs', pkgs, system, lib, ... }: {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "nix-tree";
          version = "0.1.0";

          src = ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = with pkgs; [
            pkg-config
          ];

          # TODO: we currently parese the hello derivation...
          doCheck = false;

          buildInputs = with pkgs; [
            # Add any system dependencies here if needed
          ];

          meta = with pkgs.lib; {
            description = "Interactive Nix dependency tree viewer";
            homepage = "https://github.com/utdemir/nix-tree";
            license = licenses.bsd3;
            maintainers = [ ];
          };
        };

        devShells.default = pkgs.mkShell {
          inputsFrom = [ config.packages.default ];

          packages = with pkgs; [
            rustc
            cargo
            clippy
            rustfmt
            rust-analyzer

            # Dev tools
            cargo-watch
            cargo-edit
          ];

          RUST_BACKTRACE = 1;
        };

        formatter = pkgs.treefmt.withConfig {
          runtimeInputs = [ pkgs.nixpkgs-fmt pkgs.rustfmt ];
          settings.formatter = {
            nixpkgs-fmt = {
              command = "nixpkgs-fmt";
              includes = [ "*.nix" ];
            };
            rustfmt = {
              command = "rustfmt";
              options = [ "--config" "skip_children=true" "--edition" "2024" ];
              includes = [ "*.rs" ];
            };
          };
        };

        checks =
          {
            package-default = self'.packages.default;
            devShell-default = self'.devShells.default;
            treefmt =
              pkgs.runCommand "treefmt-check"
                {
                  nativeBuildInputs = [
                    config.formatter
                    pkgs.git
                  ];
                }
                ''
                  cp -r ${inputs.self} source
                  chmod -R +w source
                  cd source
                  # treefmt lists the files to format through git
                  git init --quiet
                  git add .
                  treefmt --no-cache
                  git diff --exit-code
                  touch $out
                '';
          };
      };
    };
}
