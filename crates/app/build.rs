//! Builds the logo into the Windows program file, so Explorer and the
//! Start menu show it.

fn main() {
    println!("cargo:rerun-if-changed=../../branding/logo.ico");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("../../branding/logo.ico");
        if let Err(why) = resource.compile() {
            println!("cargo:warning=the program's icon wasn't built in: {why}");
        }
    }
}
