use sha1::Digest;
use std::{
    env,
    error::Error,
    fs::File,
    io::{BufRead, BufReader},
};

const SHA1_HEX_STRING_LENGTH: usize = 40;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!(
            "Usage: {} sha1_cracker: <workdlist.txt> <sha1_hash>",
            args[0]
        );
        return Err("Invalid number of arguments".into());
    }

    let hash_to_crack = &args[2];
    if hash_to_crack.len() != SHA1_HEX_STRING_LENGTH {
        eprintln!("Error: The provided SHA1 hash must be a 40-character hexadecimal string.");
        return Err("Invalid SHA1 hash length".into());
    }

    let wordlist_file = File::open(&args[1])?;
    let reader = BufReader::new(wordlist_file);
    for line in reader.lines() {
        let word = line?;
        let hash = hex::encode(sha1::Sha1::digest(word.as_bytes()));
        if hash == *hash_to_crack {
            println!("Found matching word: {}", word);
            return Ok(());
        }
    }
    eprintln!("No matching word found.");

    Ok(())
}
