fn float(token: &str) -> f64 {
    f64::from_bits(token.parse::<i64>().expect("an Int").cast_unsigned())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let k = float(&args[0]);
    let out: Vec<String> = args[1..]
        .iter()
        .map(|a| format!("f{}", (float(a) * k + 0.25).to_bits().cast_signed()))
        .collect();
    println!("L{}", out.join("|"));
}
