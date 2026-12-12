//! How long the Rust rules take to find private values in lines of text (no model involved).
use std::time::Instant;
fn main() {
    let samples = [
        "Please confirm your details before Friday's run. We have your PAN ABCDE1234F and bank card 5555 5555 5555 4444 on file.",
        "If anything changed, call payroll at (415) 555-0137.",
        "The portal login is temporary: password: Tr0ub4dor&3",
        "Kabir key: sk_live_51HfQ2Kx9TzR8wLm",
        "Invoice 2291 is overdue",
        "Standup moved to 4:30",
        "Reply to maya.r@northwind.io about the Q3 numbers",
        "Aadhaar 2345 6789 0123",
    ];
    let kinds = veil::pii::Kinds::default();
    let n = 200_000;
    let t = Instant::now();
    let mut hits = 0;
    for i in 0..n {
        hits += veil::pii::scan(samples[i % samples.len()], &kinds, None).len();
    }
    let per_line = t.elapsed().as_secs_f64() / n as f64;
    println!("{n} lines in {:.0} ms → {:.1} µs per line, {:.2} ms for a 60-line screen ({hits} hits)",
        t.elapsed().as_secs_f64() * 1e3, per_line * 1e6, per_line * 60.0 * 1e3);
}
