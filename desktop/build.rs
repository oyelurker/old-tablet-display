fn main() {
    println!("cargo:rerun-if-changed=../assets/windows/app.ico");
    winresource::WindowsResource::new()
        .set_icon("../assets/windows/app.ico")
        .set("ProductName", "Old Tablet Display")
        .compile()
        .expect("embed Windows application icon");
}
