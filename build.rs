fn main() {
    println!("cargo:rerun-if-changed=Micc.ico");
    println!("cargo:rerun-if-changed=Micc.rc");
    embed_resource::compile("Micc.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
