fn main() {
    println!("cargo:rerun-if-changed=../proto/nemo.proto");
    tonic_prost_build::configure()
        .build_server(false)
        .compile_protos(&["../proto/nemo.proto"], &["../proto"])
        .expect("compile nemo.proto");
}
