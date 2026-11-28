use std::os::unix::fs::MetadataExt as _;

fn main() {
    for path in std::env::args().skip(1) {
        let meta = std::fs::symlink_metadata(&path).unwrap();

        println!(
            "{:>12} blocks*512  {:>12?} private  links {}  {}",
            meta.blocks() * 512,
            swab_core::scan::private_bytes(path.as_ref()),
            meta.nlink(),
            path
        );
    }
}
