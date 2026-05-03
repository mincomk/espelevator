{
  description = "ESP32 Development Environment";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";

    # The ESP32 Nix environment
    esp-dev.url = "github:mirrexagon/nixpkgs-esp-dev";
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      esp-dev,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        # 1. Configure nixpkgs to allow insecure dependencies required by ESP-IDF
        pkgs = import nixpkgs {
          inherit system;
          config = {
            allowUnfree = true;
            permittedInsecurePackages = [
              "python3.10-ecdsa-0.19.1"
              "python3.11-ecdsa-0.19.1"
            ];
          };
        };
      in
      {
        devShells.default = pkgs.mkShell rec {
          name = "esp32-project-shell";

          # 2. Inherit everything from the mirrexagon flake's esp32-idf shell
          # This pulls in idf.py, the toolchains, and necessary environment variables
          inputsFrom = [
            esp-dev.devShells.${system}.esp32-idf
          ];

          nativeBuildInputs = with pkgs; [
            pkg-config
            libxkbcommon
            wayland
            libGL
          ];

          # 3. Add any additional tools you need for your specific project
          buildInputs = with pkgs; [
            wayland
            pkg-config
            openssl

            cmake
            ninja
            ccache
            udev

            libGL
            libxkbcommon
            vulkan-loader
          ];

          shellHook = ''
            #export LD_LIBRARY_PATH="$LD_LIBRARY_PATH:${builtins.toString (pkgs.lib.makeLibraryPath buildInputs)}";

            echo "--- ESP32-IDF Development Environment ---"
            echo "Target: ESP32"
            echo "Run 'idf.py --version' to verify."
          '';
        };
      }
    );
}
