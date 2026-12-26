{
  description = "Rustshot: a code-first film studio library whose Cargo target emits MP4";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ rust-overlay.overlays.default ];
        };
        rust = pkgs.rust-bin.nightly."2026-12-26".default.override {
          extensions = [ "rust-src" "rustfmt" "clippy" ];
        };
        rustPlatform = pkgs.makeRustPlatform {
          cargo = rust;
          rustc = rust;
        };
      in
      {
        packages.default = rustPlatform.buildRustPackage {
          pname = "relay";
          version = "0.1.0";
          src = self;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper pkgs.ffmpeg ];
          buildInputs = [ pkgs.ffmpeg ];
          cargoBuildFlags = [ "-p" "relay" ];
          doCheck = false;
          postInstall = ''
            wrapProgram $out/bin/relay --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.ffmpeg ]}
          '';
        };

        devShells.default = pkgs.mkShell {
          packages = [
            rust
            pkgs.ffmpeg
            pkgs.pkg-config
            pkgs.python3
          ];
          RUST_SRC_PATH = "${rust}/lib/rustlib/src/rust/library";
        };

        formatter = pkgs.nixfmt-rfc-style;
      });
}
