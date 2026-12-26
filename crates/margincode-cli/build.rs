//! Gives `margincode.exe` and `av.exe` their version in Windows' file properties.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Margincode");
        res.set("FileDescription", "Margincode");
        // Without the Windows SDK's rc.exe the program still builds.
        if let Err(e) = res.compile() {
            println!("cargo:warning=no version in the .exe files: {e}");
        }
    }
}
