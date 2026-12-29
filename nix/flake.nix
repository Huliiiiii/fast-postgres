{
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
  inputs.fenix = {
    url = "github:nix-community/fenix";
    inputs.nixpkgs.follows = "nixpkgs";
  };

  outputs =
    { nixpkgs, fenix, ... }:
    let
      pkgs = nixpkgs.legacyPackages.x86_64-linux;
      pg = pkgs.postgresql_19;
      plotLibs = pkgs.lib.makeLibraryPath [
        pkgs.stdenv.cc.cc.lib
        pkgs.zlib
      ];
    in
    {
      devShells.x86_64-linux.default = pkgs.mkShell {
        packages = [
          fenix.packages.x86_64-linux.minimal.toolchain
          pkgs.python315
          pkgs.uv
          pkgs.util-linux
          pg.out
          pg.dev
          pg.pg_config
        ];

        PQ_LIB_DIR = "${pg.lib}/lib";
        UV_PYTHON = "${pkgs.python315}/bin/python3";
        shellHook = ''
          export LD_LIBRARY_PATH="$PQ_LIB_DIR:${plotLibs}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        '';
      };
    };
}
