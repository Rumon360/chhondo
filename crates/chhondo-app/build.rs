//! Embeds the Chhondo logo as the Windows executable icon (resource id 1, which GPUI uses for its windows).
fn main() {
    println!("cargo:rerun-if-changed=../../assets/logo/chhondo.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../assets/logo/chhondo.ico");
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed the app icon: {e}");
        }
    }
}
