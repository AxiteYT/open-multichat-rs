{ pkgs ? import <nixpkgs> {} }:

let
  overrides = builtins.fromTOML (builtins.readFile ./rust-toolchain.toml);
  rustChannel = overrides.toolchain.channel or "stable";

  pkgsCrossMingw = import pkgs.path {
    crossSystem = { config = "x86_64-w64-mingw32"; };
  };
  mingw_w64_cc = pkgsCrossMingw.stdenv.cc;
  mingw_w64 = pkgsCrossMingw.windows.mingw_w64;
  mingw_w64_pthreads_w_static = pkgsCrossMingw.windows.pthreads.overrideAttrs (oldAttrs: {
    configureFlags = (oldAttrs.configureFlags or []) ++ [ "--enable-static" ];
  });

  wine = pkgs.wineWow64Packages.stable;

  obsSandbox = pkgs.writeShellScriptBin "obs-sandbox" ''
    set -euo pipefail

    root="$(pwd)/.obs-sandbox"
    mkdir -p "$root/config" "$root/data" "$root/plugins"

    export XDG_CONFIG_HOME="$root/config"
    export XDG_DATA_HOME="$root/data"
    export OBS_PLUGIN_PATH="$root/plugins"

    echo "OBS sandbox:"
    echo "  XDG_CONFIG_HOME=$XDG_CONFIG_HOME"
    echo "  XDG_DATA_HOME=$XDG_DATA_HOME"
    echo "  OBS_PLUGIN_PATH=$OBS_PLUGIN_PATH"
    echo "Drop any custom plugin .so files into $OBS_PLUGIN_PATH"
    exec ${pkgs.obs-studio}/bin/obs "$@"
  '';
in
pkgs.mkShell {
  packages = with pkgs; [
    rustup
    clang
    llvmPackages.bintools
    cargo-deb
    rpm
    obs-studio
    obsSandbox
    yq
    zip
    python3
    mingw_w64_cc
    wine
    ripgrep
  ]
  ++ pkgs.lib.optionals (pkgs ? gcc_multi) [
    pkgs.gcc_multi
  ]
  ++ pkgs.lib.optionals (pkgs ? glibc_multi) [
    pkgs.glibc_multi
  ]
  ++ pkgs.lib.optionals (pkgs ? pkgsCross) [
    pkgs.pkgsCross.mingwW64.stdenv.cc
  ]
  ++ pkgs.lib.optionals (pkgs ? cargo-generate-rpm) [
    pkgs.cargo-generate-rpm
  ];

  RUSTUP_HOME = toString ./.rustup;
  CARGO_HOME = toString ./.cargo;
  WINEPREFIX = toString ./.wine;

  CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS =
    builtins.concatStringsSep " " (map (a: "-L ${a}/lib") [
      mingw_w64
      mingw_w64_pthreads_w_static
    ]) + " -L ${toString ./.mingw-libs}";

  shellHook = ''
    export RUSTC_VERSION="${rustChannel}"
    export PATH="$PATH:''${CARGO_HOME:-$HOME/.cargo}/bin"
    export PATH="$PATH:''${RUSTUP_HOME:-$HOME/.rustup}/toolchains/${rustChannel}-x86_64-unknown-linux-gnu/bin"

    mkdir -p ${toString ./.mingw-libs}
    ln -sf ${mingw_w64_pthreads_w_static}/lib/libwinpthread.a ${toString ./.mingw-libs}/libpthread.a

  '';
}
