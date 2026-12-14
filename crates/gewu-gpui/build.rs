fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let assets = std::path::Path::new("../../assets/windows");
        println!("cargo:rerun-if-changed={}", assets.display());
        let version = [
            format!(
                "GEWU_VERSION={},{},{},0",
                env!("CARGO_PKG_VERSION_MAJOR"),
                env!("CARGO_PKG_VERSION_MINOR"),
                env!("CARGO_PKG_VERSION_PATCH")
            ),
            format!("GEWU_VERSION_TEXT=\"{}\"", env!("CARGO_PKG_VERSION")),
        ];
        // GPUI supplies the DPI manifest. Only the application needs our icon and version.
        embed_resource::compile_for(
            assets.join("Gewu.rc"),
            ["gewu-gpui"],
            embed_resource::ParamsMacrosAndIncludeDirs(version, [assets]),
        )
        .manifest_required()?;
    }
    Ok(())
}
