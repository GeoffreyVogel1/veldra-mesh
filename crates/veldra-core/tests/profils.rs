use veldra_core::vault::KdfParams;
use veldra_core::{OfflineRegistry, ProfileError, ProfileStore};

const FAST: KdfParams = KdfParams {
    memory_kib: 64,
    iterations: 1,
    parallelism: 1,
};

fn store(dir: &tempfile::TempDir) -> ProfileStore {
    ProfileStore::new(dir.path().join("profiles")).with_kdf(FAST)
}

#[test]
fn inscription_puis_connexion() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let created = store
        .register("Alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    let session = store.login("alice", "motdepasse-solide").unwrap();
    assert_eq!(session.pseudo, "Alice");
    assert_eq!(
        session.identity.public_key_hex(),
        created.identity.public_key_hex()
    );
    assert_eq!(store.list().unwrap().len(), 1);
}

#[test]
fn refuse_un_pseudo_sosie_deja_pris() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    for p in ["Alice", "Al1ce", "al_ice"] {
        let err = store
            .register(p, "motdepasse-solide", &OfflineRegistry)
            .err()
            .unwrap();
        assert!(matches!(err, ProfileError::PseudoTaken), "{p}");
    }
}

#[test]
fn meme_message_pour_pseudo_inconnu_et_mauvais_mot_de_passe() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    let a = store
        .login("alice", "mauvais-mot-de-passe")
        .err()
        .unwrap()
        .to_string();
    let b = store
        .login("inconnu", "motdepasse-solide")
        .err()
        .unwrap()
        .to_string();
    assert_eq!(a, b);
}

#[test]
fn refuse_un_mot_de_passe_trop_court() {
    let dir = tempfile::tempdir().unwrap();
    let err = store(&dir)
        .register("alice", "court", &OfflineRegistry)
        .err()
        .unwrap();
    assert!(matches!(err, ProfileError::WeakPassword));
}

#[test]
fn le_fichier_ne_contient_ni_mot_de_passe_ni_cle_privee() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    let file = std::fs::read_dir(dir.path().join("profiles"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let raw = std::fs::read_to_string(file).unwrap();
    assert!(!raw.contains("motdepasse-solide"));
    assert!(raw.contains("ciphertext"));
}

#[test]
fn un_pseudo_modifie_dans_le_fichier_rend_le_profil_inutilisable() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    let file = std::fs::read_dir(dir.path().join("profiles"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let raw = std::fs::read_to_string(&file)
        .unwrap()
        .replace("\"alice\"", "\"pirate\"");
    std::fs::write(&file, raw).unwrap();
    assert!(store.login("pirate", "motdepasse-solide").is_err());
}

#[test]
fn changement_de_pseudo() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let alice = store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    store
        .register("bob", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    let key = alice.identity.public_key_hex();

    let taken = store.rename(&key, "B0b", "motdepasse-solide", &OfflineRegistry);
    assert!(matches!(taken, Err(ProfileError::PseudoTaken)));
    let wrong = store.rename(&key, "alicia", "mauvais-mot-de-passe", &OfflineRegistry);
    assert!(matches!(wrong, Err(ProfileError::WrongPassword)));

    // Changer seulement la casse de son propre pseudo est permis.
    let renamed = store
        .rename(&key, "Alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    assert_eq!(renamed.pseudo, "Alice");
    let renamed = store
        .rename(&key, "alicia", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    assert_eq!(renamed.identity.public_key_hex(), key);
    assert!(store.login("alice", "motdepasse-solide").is_err());
    assert_eq!(
        store.login("alicia", "motdepasse-solide").unwrap().pseudo,
        "alicia"
    );
}

#[test]
fn changement_de_mot_de_passe_et_suppression() {
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let s = store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    let key = s.identity.public_key_hex();

    assert!(matches!(
        store.change_password(&key, "mauvais-mot-de-passe", "nouveau-mot-de-passe"),
        Err(ProfileError::WrongPassword)
    ));
    assert!(matches!(
        store.change_password(&key, "motdepasse-solide", "court"),
        Err(ProfileError::WeakPassword)
    ));
    store
        .change_password(&key, "motdepasse-solide", "nouveau-mot-de-passe")
        .unwrap();
    assert!(store.login("alice", "motdepasse-solide").is_err());
    assert!(store.login("alice", "nouveau-mot-de-passe").is_ok());

    assert!(store.delete(&key, "motdepasse-solide").is_err());
    store.delete(&key, "nouveau-mot-de-passe").unwrap();
    assert!(store.list().unwrap().is_empty());
}

#[test]
fn se_souvenir_de_moi() {
    use veldra_core::secrets::{MemorySecrets, Remembered, SecretStore};
    let dir = tempfile::tempdir().unwrap();
    let store = store(&dir);
    let secrets = MemorySecrets::default();
    let remembered = Remembered::new(dir.path().join("remembered"));
    assert!(remembered.restore(&store, &secrets).is_none());

    let s = store
        .register("alice", "motdepasse-solide", &OfflineRegistry)
        .unwrap();
    remembered.remember(&s, &secrets).unwrap();
    let back = remembered.restore(&store, &secrets).unwrap();
    assert_eq!(back.identity.public_key_hex(), s.identity.public_key_hex());
    // Le fichier ne contient que la clé publique, jamais la clé privée.
    let raw = std::fs::read_to_string(dir.path().join("remembered")).unwrap();
    assert_eq!(raw, s.identity.public_key_hex());

    remembered.forget(&secrets).unwrap();
    assert!(!remembered.is_set());
    assert!(secrets.get(&format!("session:{raw}")).unwrap().is_none());
    assert!(remembered.restore(&store, &secrets).is_none());
}
