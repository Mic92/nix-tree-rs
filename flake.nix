{
  description = "A Rust implementation of nix-tree";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs = { self, nixpkgs }:
    let
      inherit (nixpkgs) lib;
      systems = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" ];
      forAllSystems = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});

      treefmtFor = pkgs: pkgs.treefmt.withConfig {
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
    in
    {
      packages = forAllSystems (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "nix-tree";
          version = "0.1.0";

          src = ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = with pkgs; [
            pkg-config
          ];

          # The tests build derivations and query the store, which the sandbox lacks.
          doCheck = false;

          meta = with pkgs.lib; {
            description = "Interactive Nix dependency tree viewer";
            homepage = "https://github.com/Mic92/nix-tree-rs";
            license = licenses.bsd3;
            maintainers = [ ];
          };
        };
      });

      devShells = forAllSystems (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.default ];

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
      });

      formatter = forAllSystems treefmtFor;

      checks = forAllSystems (pkgs:
        let
          inherit (pkgs.stdenv.hostPlatform) system;
        in
        {
          package-default = self.packages.${system}.default;
          devShell-default = self.devShells.${system}.default;
          treefmt = (treefmtFor pkgs).check self;
        });
    };
}
