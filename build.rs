// Windows only: embed the app icon into the .exe. Never fails the build.
fn main() {
    #[cfg(windows)]
    if let Err(e) = winresource::WindowsResource::new()
        .set_icon("assets/Siphon.ico")
        .compile()
    {
        println!("cargo:warning=could not embed icon: {e}");
    }
}
