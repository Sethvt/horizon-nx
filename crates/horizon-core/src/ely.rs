//! Ely.by in place of Mojang's services (this fork signs in with Ely.by only).
//!
//! Every part of Horizon that talks to the account services finds its endpoints in a services
//! discovery document (`HORIZON_API_DISCOVERY`, authlib's discovery host). Ely.by publishes no
//! such document, so its endpoints are built in: [`DISCOVERY_URL`] is the default discovery
//! "URL", and [`builtin_discovery`] answers it without a request. Setting `HORIZON_API_DISCOVERY`
//! to a real document still works as before.
//!
//! Endpoints: https://docs.ely.by/en/minecraft-auth.html (session) and the authlib-injector
//! adapter at https://authserver.ely.by/api/authlib-injector (chat certificates).

/// The default discovery "URL": not fetched, [`builtin_discovery`] answers it.
pub const DISCOVERY_URL: &str = "ely:builtin-discovery";

/// Ely.by's auth server.
pub const AUTH_SERVER: &str = "https://authserver.ely.by";

/// Where Ely.by publishes its texture-signing key (`signaturePublickey`, PEM).
pub const AUTHLIB_INJECTOR_META: &str = "https://authserver.ely.by/api/authlib-injector";

/// The `authentication` / `getPublicKeys` "URL" the built-in document names: not fetched, answered
/// by [`public_keys_answer`]. Ely.by has no Mojang-shaped key endpoint; it publishes the key it
/// signs `textures` properties with in its authlib-injector metadata instead.
pub const PUBLIC_KEYS_URL: &str = "ely:builtin-public-keys";

/// Ely.by's texture-signing key (`signaturePublickey` at [`AUTHLIB_INJECTOR_META`], fetched
/// 2026-12-15): it signs the `textures` property of `/session/hasJoined` and
/// `/session/profile/{uuid}?unsigned=false` answers (SHA1withRSA). Built in so other players'
/// skins verify even when the metadata can't be fetched; a fetched key is used beside it.
pub const SIGNATURE_PUBLIC_KEY_PEM: &str = "-----BEGIN PUBLIC KEY-----\nMIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAxgFJRb0e9fRyVG5+JlCg\nh0hccRIcgO5yxEVkMJajAI12Ev/Pc7lpTt6OtKTEcUNfjYgBnEhIKbdLD0Z+B5Bx\nSg9DQmozgzZcesScpASQb4Kt6P8itowdbgbUm4v+6x1QUKJjjmhHq93m9OIEbxQL\nCq+SrEMZpDrXRgd9DhNPjZv/95ximP8otvh7+bmEl8jwINgfJx0PAeJFYlceQcsh\niYh+LHtaIwzbTTqkDibDm7QiEc+/qGab3mABtVTpqw/refwFoR0M8+xkWF+1/D8k\nH0WFa+rBhdjLyLG+2hdOpKXoH/fMH0tQMPHU78J17JVKWwIWCwEWXp8HiWSbIt3a\ncmBYtyW3tqarFFMMECx2wmJP6FVOvYVThZxq9qc9/f3yeTGz3g7zU1YljHSVRP16\niEbEnHQBKxmrj2cdZgosJej4YppV7f3iZ8o8PF6UY51LSqvaCteXuWeYSJJESGAs\nUoV7ihJfWL8DymHamywB2Cahx7EiDGS3/iBcQUmpk4TTg2FrZPuKGItn1QfIRieO\nknnj9CPKiWdfOtJBr3i1FXLEfExgcJhQ00Y6B08QVvgiCzUF3t+VAG3Ef2YINYyG\nAXcW0TIgMalwwgGzdhQRhItODXptWigy0DNTUAgKQT9PS8N09yPBGxIq64T9A3/z\nFqC/k2bMLWUSVtIlilIItn0CAwEAAQ==\n-----END PUBLIC KEY-----\n";

/// Mojang's profile-property keys (`profilePropertyKeys` of
/// `https://api.minecraftservices.com/publickeys`, fetched 2026-12-15; the first is the
/// long-standing Yggdrasil session key). Ely.by players can still arrive with Mojang-signed
/// `textures`: servers running Ely.by's skins plugin pass on `skinsystem.ely.by/textures/signed`
/// answers, which keep Mojang's signature, and so do premium players on mixed servers.
pub const MOJANG_PROFILE_PROPERTY_KEYS: [&str; 2] = [
    "MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAylB4B6m5lz7jwrcFz6Fd/fnfUhcvlxsTSn5kIK/2aGG1C3kMy4VjhwlxF6BFUSnfxhNswPjh3ZitkBxEAFY25uzkJFRwHwVA9mdwjashXILtR6OqdLXXFVyUPIURLOSWqGNBtb08EN5fMnG8iFLgEJIBMxs9BvF3s3/FhuHyPKiVTZmXY0WY4ZyYqvoKR+XjaTRPPvBsDa4WI2u1zxXMeHlodT3lnCzVvyOYBLXL6CJgByuOxccJ8hnXfF9yY4F0aeL080Jz/3+EBNG8RO4ByhtBf4Ny8NQ6stWsjfeUIvH7bU/4zCYcYOq4WrInXHqS8qruDmIl7P5XXGcabuzQstPf/h2CRAUpP/PlHXcMlvewjmGU6MfDK+lifScNYwjPxRo4nKTGFZf/0aqHCh/EAsQyLKrOIYRE0lDG3bzBh8ogIMLAugsAfBb6M3mqCqKaTMAf/VAjh5FFJnjS+7bE+bZEV0qwax1CEoPPJL1fIQjOS8zj086gjpGRCtSy9+bTPTfTR/SJ+VUB5G2IeCItkNHpJX2ygojFZ9n5Fnj7R9ZnOM+L8nyIjPu3aePvtcrXlyLhH/hvOfIOjPxOlqW+O5QwSFP4OEcyLAUgDdUgyW36Z5mB285uKW/ighzZsOTevVUG2QwDItObIV6i8RCxFbN2oDHyPaO5j1tTaBNyVt8CAwEAAQ==",
    "MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEAra4Y2wu3rWEW7cDTDRRd4IvUD140Y12SaG3k4V3UwT/pDnnX5itOcYiZA0qf4VCpJDp2PifOL+Pr/ph/G9/6ZoIxkBeGENo+S7i9BqizJy9cmZocpyx+RkZaw9+frCGNLuYLrxziNWiXFACJSg2mHACR7+6NkGN8d/16/3PxMnvGSyLT7JKGUgqj1Q3oW7k+NLXR9sw6oRELOcnUvZVa2bcglv8vlcyPqqnBhydLfHI85Z5WnIYZviZ3Bb4dv5Fme726BGOtEY7kz40RfiwjT3xYKYKPJUS3/crPX6eugmWyrWdddKaePrW88bp17Z5NIStlJ5KJJk4coha8O+P7onDqmbHwLqPTeR51njkgZ+DJWT6fz8ku9OWQn6I/FxqN14iYIghDJijmKvEwsI7FJ5X2ttPXEvBYLmpj2j0lQQcUIqH7hkiZ+mCW0GYawJgbAeNAraM9sP+76MyAGITtAsXv1IQmah+7OeDJOToG2Kb1Dl0Va+HiP9MPpcnO7kbn6dqAyhNvRNmHnsUOiEcLhW9Rk7xz87IBV/cGKbUDgxu8cYY0P512DWt5+Jmr8W10FDFdLmkJt1taWxNxApM2CiFPCimk02koyLZDW9nqpWNw6qS/TOYPdz438qEuamtYUJ+u6WhBjK8xAJEAt5k3gDKX+nlTiG3N6se09D62fS8CAwEAAQ==",
];

/// The discovery document for Ely.by, in the shape of Mojang's.
pub const DISCOVERY_DOC: &str = r#"{
  "discovery": {
    "authentication": {
      "endpoints": {
        "getPublicKeys": { "uri": "ely:builtin-public-keys" }
      }
    },
    "session": {
      "endpoints": {
        "join": { "uri": "https://authserver.ely.by/session/join" },
        "verify": { "uri": "https://authserver.ely.by/session/hasJoined" },
        "getProfileById": { "uri": "https://authserver.ely.by/session/profile/{profileId}" }
      }
    },
    "profiles": {
      "endpoints": {
        "getByName": { "uri": "https://authserver.ely.by/api/users/profiles/minecraft/{name}" },
        "getTexture": {
          "uri": "http://ely.by/storage/{textureId}",
          "validUris": [
            "http://ely.by/{textureId}",
            "https://ely.by/{textureId}",
            "http://skinsystem.ely.by/{textureId}",
            "https://skinsystem.ely.by/{textureId}",
            "http://textures.minecraft.net/texture/{textureId}",
            "https://textures.minecraft.net/texture/{textureId}"
          ]
        }
      }
    },
    "player": {
      "endpoints": {
        "getCertificates": { "uri": "https://authserver.ely.by/api/authlib-injector/minecraftservices/player/certificates" }
      }
    }
  }
}"#;

/// The built-in document when `url` is [`DISCOVERY_URL`]; None for a real URL, to fetch.
pub fn builtin_discovery(url: &str) -> Option<&'static str> {
    (url == DISCOVERY_URL).then_some(DISCOVERY_DOC)
}

/// Whether `url` is the built-in [`PUBLIC_KEYS_URL`], to answer with [`public_keys_answer`]
/// rather than fetch.
pub fn is_builtin_public_keys(url: &str) -> bool {
    url == PUBLIC_KEYS_URL
}

/// Ely.by's keys as Mojang's `getPublicKeys` answers: `{"profilePropertyKeys": [{"publicKey":
/// base64 DER}], "playerCertificateKeys": []}`. The profile-property keys are the built-in
/// [`SIGNATURE_PUBLIC_KEY_PEM`], Mojang's [`MOJANG_PROFILE_PROPERTY_KEYS`] and, when `meta` (the
/// body of [`AUTHLIB_INJECTOR_META`]) names a different `signaturePublickey`, that one too, so a
/// key Ely.by rotates to still verifies. No player-certificate keys: secure chat keeps treating
/// Ely.by profile keys as unvalidated, as before.
pub fn public_keys_answer(meta: Option<&str>) -> String {
    let mut keys = vec![pem_body(SIGNATURE_PUBLIC_KEY_PEM)];
    keys.extend(MOJANG_PROFILE_PROPERTY_KEYS.map(str::to_owned));
    let fetched = meta
        .and_then(|m| serde_json::from_str::<serde_json::Value>(m).ok())
        .and_then(|m| m.get("signaturePublickey")?.as_str().map(pem_body))
        .filter(|k| !k.is_empty());
    if let Some(key) = fetched
        && !keys.contains(&key)
    {
        keys.push(key);
    }
    let entries: Vec<_> = keys
        .into_iter()
        .map(|k| serde_json::json!({ "publicKey": k }))
        .collect();
    serde_json::json!({ "profilePropertyKeys": entries, "playerCertificateKeys": [] }).to_string()
}

/// The base64 DER inside a PEM public key (`-----BEGIN PUBLIC KEY-----` lines dropped), as
/// Mojang's `getPublicKeys` gives its keys.
pub fn pem_body(pem: &str) -> String {
    pem.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("-----"))
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_builtin_document_is_json_with_the_session_endpoints() {
        let doc: serde_json::Value = serde_json::from_str(super::DISCOVERY_DOC).unwrap();
        for e in ["join", "verify", "getProfileById"] {
            assert!(doc.pointer(&format!("/discovery/session/endpoints/{e}/uri")).is_some());
        }
        assert!(super::builtin_discovery(super::DISCOVERY_URL).is_some());
        assert!(super::builtin_discovery("https://example.com").is_none());
    }

    #[test]
    fn the_builtin_document_names_the_builtin_public_keys() {
        let doc: serde_json::Value = serde_json::from_str(super::DISCOVERY_DOC).unwrap();
        let uri = doc
            .pointer("/discovery/authentication/endpoints/getPublicKeys/uri")
            .and_then(|u| u.as_str())
            .unwrap();
        assert!(super::is_builtin_public_keys(uri));
    }

    #[test]
    fn public_keys_answer_has_the_builtin_key_and_a_new_fetched_one() {
        let keys = |answer: String| -> Vec<String> {
            let v: serde_json::Value = serde_json::from_str(&answer).unwrap();
            assert_eq!(v["playerCertificateKeys"], serde_json::json!([]));
            v["profilePropertyKeys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|k| k["publicKey"].as_str().unwrap().to_owned())
                .collect()
        };
        let builtin = super::pem_body(super::SIGNATURE_PUBLIC_KEY_PEM);
        assert!(builtin.starts_with("MIICIjANBgkqhkiG9w0BAQEFAAOCAg8AMIICCgKCAgEA"));
        let [mojang0, mojang1] = super::MOJANG_PROFILE_PROPERTY_KEYS.map(str::to_owned);
        let built_in = [builtin.clone(), mojang0, mojang1];
        assert_eq!(keys(super::public_keys_answer(None)), built_in);
        let same = serde_json::json!({ "signaturePublickey": super::SIGNATURE_PUBLIC_KEY_PEM });
        assert_eq!(
            keys(super::public_keys_answer(Some(&same.to_string()))),
            built_in
        );
        let other = r#"{"signaturePublickey":"-----BEGIN PUBLIC KEY-----\nQUJD\n-----END PUBLIC KEY-----\n"}"#;
        let mut with_other = built_in.to_vec();
        with_other.push("QUJD".to_owned());
        assert_eq!(keys(super::public_keys_answer(Some(other))), with_other);
        assert_eq!(keys(super::public_keys_answer(Some("not json"))), built_in);
    }

    #[test]
    fn pem_body_keeps_only_the_base64() {
        let pem = "-----BEGIN PUBLIC KEY-----\nAAA\nBBB\n-----END PUBLIC KEY-----\n";
        assert_eq!(super::pem_body(pem), "AAABBB");
    }
}
