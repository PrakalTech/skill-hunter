// The screens in `ui` are part of the program, so a change there needs a new build.
fn main() { println!("cargo:rerun-if-changed=../ui"); }
