use rand::{
    CryptoRng, RngCore,
    distributions::{Distribution, Uniform},
    rngs::OsRng,
};

const BIP39_WORDLIST: &str = include_str!("bip39-english.txt");

pub fn generate_random_passphrase() -> String {
    generate_random_passphrase_with_rng(OsRng)
}

pub fn generate_random_passphrase_with_rng<R: RngCore + CryptoRng>(mut rng: R) -> String {
    let words: Vec<&str> = BIP39_WORDLIST.lines().collect();
    let between = Uniform::from(0..words.len());
    (0..10)
        .map(|_| words[between.sample(&mut rng)])
        .fold(String::new(), |acc, word| {
            if acc.is_empty() {
                acc + word
            } else {
                acc + "-" + word
            }
        })
}

#[cfg(test)]
mod tests {
    use super::generate_random_passphrase;

    #[test]
    fn generates_non_empty_passphrase() {
        let passphrase = generate_random_passphrase();
        assert!(passphrase.contains('-'));
        assert!(!passphrase.is_empty());
    }
}
