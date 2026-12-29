//! Gives the Windows program its icon and name.
fn main() {
    println!("cargo:rerun-if-changed=pack/icon.ico");
    #[cfg(windows)]
    {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("pack/icon.ico")
            .set("ProductName", "Uniform Maker")
            .set("FileDescription", "Uniform Maker");
        r.compile().expect("the icon could not be added");
    }
}
