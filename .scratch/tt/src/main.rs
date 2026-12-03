fn main() {
    // Comportement du parseur f64 de Rust sur des chaînes énormes
    let geant = "123456789012345678901234567890".repeat(4).to_string(); // 120 digits
    println!("parse 120 digits: {:?}", geant.parse::<f64>());
    println!("parse 1e400: {:?}", "1e400".parse::<f64>());
    let big = "1".to_string() + &"0".repeat(400);
    println!("parse 10^400: {:?}", big.parse::<f64>());
    // division exacte attendue pour entiers_illimites
    let q = "152415787532388367504953515625.361987875019051998750190521";
    println!("quotient exact parse: {:e}", q.parse::<f64>().unwrap());
    println!("repr attendu: 1.5241578753238838e49");
    // {:.0} sur un f64 entier énorme
    println!("{:.0}", 1e308f64);
}
