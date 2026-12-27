fn main() {
    println!("cargo:rerun-if-changed=assets/seedcat.ico");
    println!("cargo:rerun-if-changed=assets/seedcat.manifest");
    let mut resources = winresource::WindowsResource::new();
    resources.set_icon_with_id("assets/seedcat.ico", "1").set_manifest_file("assets/seedcat.manifest").set("ProductName", "SeedCat").set("FileDescription", "SeedCat");
    resources.compile().expect("the Windows resources should compile");
}
