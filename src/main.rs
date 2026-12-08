#![forbid(unsafe_code)]
use application_apis_2::*;

fn main() {
    let sys = live_system();
    let usr = live_user();
    println!(
        "system bus names: {} (well-known={}, unique={})",
        sys.len(),
        well_known(&sys).len(),
        unique(&sys).len()
    );
    println!("user bus names: {}", usr.len());
    let wk = well_known(&sys);
    for o in wk.iter().take(15) {
        println!("  {} -> {} (pid {})", o.name, o.process, o.pid);
    }
    let c = conflicts(&sys);
    println!("name conflicts: {}", c.len());
    println!("top units by name count:");
    for (u, n) in by_unit(&sys).iter().take(8) {
        if u != "-" {
            println!("  {u}: {n}");
        }
    }
}
