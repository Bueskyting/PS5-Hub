fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon("icon.ico");
    resource.set("FileDescription", "PS5 Hub").set("ProductName", "PS5 Hub");
    resource.compile().expect("the program's icon and details");
}
