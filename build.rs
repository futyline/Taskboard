fn main() {
    slint_build::compile("ui/app.slint").unwrap();
    println!("cargo:rerun-if-changed=assets/taskboard.ico");
    println!("cargo:rerun-if-changed=assets/taskboard.svg");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let icon = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap())
            .join("assets/taskboard.ico")
            .to_string_lossy()
            .replace('\\', "/");
        let version = std::env::var("CARGO_PKG_VERSION").unwrap();
        let parts: Vec<_> = version.split('.').take(3).collect();
        let numeric = format!("{},{},{},0", parts[0], parts[1], parts[2]);
        let resource =
            std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("taskboard.rc");
        std::fs::write(
            &resource,
            format!(
                r#"
#pragma code_page(65001)
1 ICON "{icon}"
1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "FileDescription", "Taskboard"
            VALUE "FileVersion", "{version}"
            VALUE "ProductName", "Taskboard"
            VALUE "ProductVersion", "{version}"
            VALUE "OriginalFilename", "Taskboard.exe"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x0409, 1200
    END
END
"#
            ),
        )
        .unwrap();
        embed_resource::compile(&resource, embed_resource::NONE)
            .manifest_required()
            .unwrap();
    }
}
