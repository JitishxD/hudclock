fn main() {
    println!("cargo:rerun-if-changed=assets/hudclock.rc");
    println!("cargo:rerun-if-changed=assets/hudclock.ico");
    embed_resource::compile("assets/hudclock.rc", embed_resource::NONE)
        .manifest_required()
        .expect("could not embed the HudClock icon");
}
