//! Builds SQLCipher, the SQLite that encrypts its file.
//!
//! `rusqlite` would build it with OpenSSL, which cannot be built for Windows on Linux. So its feature `in_gecko` leaves SQLite
//! to this script, which takes libtomcrypt, as SQLCipher does on Android.

use std::env;

/// The part of libtomcrypt that SQLCipher uses. The rest has known holes (PEM and SSH keys, CCM, PBES) and stays out.
const CRYPTO: &[&str] = &[
    "ciphers/aes/",
    "hashes/helper/hash_memory.c",
    "hashes/sha1.c",
    "hashes/sha2/sha256.c",
    "hashes/sha2/sha512.c",
    "mac/hmac/hmac_done.c",
    "mac/hmac/hmac_init.c",
    "mac/hmac/hmac_memory.c",
    "mac/hmac/hmac_process.c",
    "misc/burn_stack.c",
    "misc/compare_testvector.c",
    "misc/crypt/crypt_argchk.c",
    "misc/crypt/crypt_cipher_descriptor.c",
    "misc/crypt/crypt_cipher_is_valid.c",
    "misc/crypt/crypt_find_cipher.c",
    "misc/crypt/crypt_find_hash.c",
    "misc/crypt/crypt_hash_descriptor.c",
    "misc/crypt/crypt_hash_is_valid.c",
    "misc/crypt/crypt_prng_descriptor.c",
    "misc/crypt/crypt_register_cipher.c",
    "misc/crypt/crypt_register_hash.c",
    "misc/crypt/crypt_register_prng.c",
    "misc/pkcs5/pkcs_5_2.c",
    "misc/zeromem.c",
    "modes/cbc/",
    "prngs/fortuna.c",
    "prngs/rng_get_bytes.c",
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let folder = sqlcipher_src::source_dir();
    let is_windows = env::var_os("CARGO_CFG_WINDOWS").is_some();

    let mut build = cc::Build::new();
    // unoptimised, every page would take its time also while developing
    build.opt_level(2).warnings(false).include(folder.join(sqlcipher_src::LIBTOMCRYPT_INCLUDE_DIR));

    let mut crypto = build.clone();
    let is_used = |file: &&&str| CRYPTO.iter().any(|used| file.trim_start_matches("libtomcrypt/").starts_with(used));
    crypto.define("LTC_SOURCE", None).files(sqlcipher_src::LIBTOMCRYPT_SOURCES.iter().filter(is_used).map(|file| folder.join(file)));

    build.file(folder.join(sqlcipher_src::SOURCE_FILE));
    for (name, value) in [
        ("SQLCIPHER_CRYPTO_LIBTOMCRYPT", "1"),
        ("SQLITE_HAS_CODEC", "1"),
        ("SQLITE_EXTRA_INIT", "sqlcipher_extra_init"),
        ("SQLITE_EXTRA_SHUTDOWN", "sqlcipher_extra_shutdown"),
        // what does not fit into the cache must not land in a readable temporary file
        ("SQLITE_TEMP_STORE", "2"),
        ("SQLITE_THREADSAFE", "1"),
        ("SQLITE_DEFAULT_FOREIGN_KEYS", "1"),
        ("SQLITE_ENABLE_API_ARMOR", "1"),
        ("SQLITE_ENABLE_FTS5", "1"),
        ("HAVE_STDINT_H", "1"),
    ] {
        build.define(name, value);
    }
    if !is_windows {
        build.define("HAVE_USLEEP", "1").define("HAVE_LOCALTIME_R", "1");
    }
    build.compile("sqlcipher");
    crypto.compile("tomcrypt");
    if is_windows {
        // the system's random numbers
        println!("cargo:rustc-link-lib=advapi32");
    }
}
