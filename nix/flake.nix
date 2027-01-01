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
      testPostgres = pkgs.writeShellApplication {
        name = "test-postgres";
        runtimeInputs = [
          pkgs.coreutils
          pkgs.python315
          pg.out
        ];
        text = builtins.readFile ./test-postgres.sh;
      };
      commonPackages = [
        pkgs.python315
        pg.out
        testPostgres
      ];
      plotLibs = pkgs.lib.makeLibraryPath [
        pkgs.stdenv.cc.cc.lib
        pkgs.zlib
      ];
    in
    {
      devShells.x86_64-linux.default = pkgs.mkShell {
        packages = commonPackages ++ [
          fenix.packages.x86_64-linux.minimal.toolchain
          pkgs.uv
          pkgs.util-linux
          pg.dev
          pg.pg_config
        ];

        PQ_LIB_DIR = "${pg.lib}/lib";
        UV_PYTHON = "${pkgs.python315}/bin/python3";
        shellHook = ''
          export LD_LIBRARY_PATH="$PQ_LIB_DIR:${plotLibs}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
        '';
      };

      devShells.x86_64-linux.ci = pkgs.mkShell {
        packages = commonPackages ++ [
          (fenix.packages.x86_64-linux.stable.withComponents [
            "cargo"
            "rustc"
            "rustfmt"
            "clippy"
          ])
        ];
      };
    };
}
