{
  description = "Linux tools for packaging Gewu as a Flatpak";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs = { nixpkgs, ... }: {
    devShells = nixpkgs.lib.genAttrs [ "x86_64-linux" "aarch64-linux" ] (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
      in
      {
        flatpak = pkgs.mkShellNoCC {
          packages = with pkgs; [
            appstream
            cargo
            dbus
            desktop-file-utils
            flatpak
            flatpak-builder
            rustc
          ];
        };
      }
    );
  };
}
