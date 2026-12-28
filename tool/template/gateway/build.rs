// @MARK@ Do not edit.
//! Makes the messages and the server traits from the compiled proto, descriptor.bin. No protobuf compiler is needed.
use prost::Message;

fn main() {
    println!("cargo:rerun-if-changed=descriptor.bin");
    let bytes = std::fs::read("descriptor.bin").expect("descriptor.bin, which fw generate writes");
    let set = prost_types::FileDescriptorSet::decode(bytes.as_slice()).expect("descriptor.bin is a compiled proto");
    tonic_prost_build::configure()
        .extern_path(".buf.validate", "::protovalidate_rules_unused") // rules, which no message has as a field
        .include_file("proto.rs")
        .compile_fds(set)
        .expect("Rust from the compiled proto");
}
