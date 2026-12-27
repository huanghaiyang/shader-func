use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let icon = manifest_dir.join("assets").join("icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon_128.rgba");

    // 图标尚未生成时跳过（先 `fragforge-cli icon` 生成图标再构建 release）
    if !icon.exists() {
        return;
    }

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon(icon.to_str().expect("图标路径包含非 UTF-8 字符"));
        res.set("ProductName", "FragForge Studio");
        res.set("FileDescription", "FragForge Studio — shaderFunc 片元着色语言可视化开发环境");
        res.set("CompanyName", "FragForge");
        res.set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            println!("cargo:warning=嵌入 Windows 资源失败（{e}），将不带 exe 图标继续构建");
        }
    }
}