{
  description = "Linux tools for packaging and visually checking Gewu";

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
            imagemagick
            rustc
            xdotool
            xvfb-run
          ];
        };

        ui-capture = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            pkg-config
            rustc
            alsa-lib
            fontconfig
            libxkbcommon
            libxcb
            libX11
            wayland
            vulkan-loader
          ];
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (with pkgs; [
            libxkbcommon
            wayland
            vulkan-loader
          ]);
          # Mesa's Vulkan software driver works without a display server or GPU.
          VK_DRIVER_FILES = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${pkgs.stdenv.hostPlatform.parsed.cpu.name}.json";
          FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts ]; };
        };
      }
    );
  };
}
