use crate::base64::base64;
use sha2::{Digest, Sha256};

/// Answer to the server's challenge: `base64(sha256(base64(sha256(password + salt)) + challenge))`.
pub(super) fn authentication(password: &str, salt: &str, challenge: &str) -> String {
    let secret = hash_base64(password, salt);
    hash_base64(&secret, challenge)
}

fn hash_base64(first: &str, second: &str) -> String {
    let hash = Sha256::new()
        .chain_update(first)
        .chain_update(second)
        .finalize();
    base64(&hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Password, salt and challenge are the published protocol example; the expected answer
    /// was calculated separately with OpenSSL.
    #[test]
    fn answers_the_documented_challenge() {
        assert_eq!(
            authentication(
                "supersecretpassword",
                "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=",
                "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=",
            ),
            "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4="
        );
    }
}
