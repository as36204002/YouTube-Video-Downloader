fn main() {
    println!("cargo:rerun-if-changed=app.ico");
    println!("cargo:rerun-if-changed=build.rs");

    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("app.ico");
        res.set("ProductName", "YT 下載器");
        res.set("FileDescription", "免安裝 YouTube / Bilibili 多平台影音下載工具 (yt-dlp 圖形介面)");
        res.set("OriginalFilename", "YT-Downloader.exe");
        if let Err(err) = res.compile() {
            panic!("無法編譯 Windows 資源檔 (app.ico): {err}");
        }
    }
}
