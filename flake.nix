{
  description = "Native build environment for photo-book";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { nixpkgs, ... }:
    let
      supportedSystems = [
        "aarch64-darwin"
        "x86_64-darwin"
        "aarch64-linux"
        "x86_64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in
    {
      devShells = forAllSystems (system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              pkg-config
              libheif
            ];

            # Rust remains managed by rustup or another external toolchain.
            shellHook = ''
              if ! command -v cargo >/dev/null 2>&1; then
                echo "photo-book: cargo is not on PATH; install/select Rust separately." >&2
              fi
            '';
          };
        });
    };
}
