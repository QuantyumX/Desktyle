fn main() {
    println!("cargo:rerun-if-changed=recursos");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        for n in ["desktyle", "fondos"] {
            embed_resource::compile_for(format!("recursos/{n}.rc"), [n], embed_resource::NONE).manifest_required().unwrap();
        }
    }
}
