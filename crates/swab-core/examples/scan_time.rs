//! Times a read-only scan of this Mac's catalogue and prints each category's size.
//!   cargo run --release -p swab-core --example scan_time
use std::time::Instant;

fn main() {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME"));
    let start = Instant::now();
    let scan = swab_core::scan(swab_core::catalog::for_this_platform(&home));
    let elapsed = start.elapsed();
    for category in &scan.categories {
        println!(
            "{:<16} {:>14} bytes  {:>4} items",
            category.rule.id,
            category.size(),
            category.items.len()
        );
        for item in &category.items {
            if item.path.ends_with("pnpm/store") {
                println!("  pnpm store      {:>14} bytes", item.size);
            }
        }
    }
    println!("scan: {} ms", elapsed.as_millis());
}
