mod calc;
fn spare() -> i32 { 7 }
fn main() {
    let callback: fn(i32) -> i32 = calc::twice;
    println!("{}", callback(3));
}
