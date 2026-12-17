// This test is in its own file (process) because the mode is a global setting.
use mcl_rust::*;

fn hex(buf: &[u8]) -> String {
    buf.iter().map(|b| format!("{:02x}", b)).collect()
}

// the generators of BLS12-381 and their compressed forms in the standard format
const G1_STR: &str = "1 \
    17f1d3a73197d7942695638c4fa9ac0fc3688c4f9774b905a14e3a3f171bac586c55e83ff97a1aeffb3af00adb22c6bb \
    08b3f481e3aaa0f1a09e30ed741d8ae4fcf5e095d5d00af600db18cb2c04b3edd03cc744a2888ae40caa232946c5e7e1";
const G1_HEX: &str =
    "97f1d3a73197d7942695638c4fa9ac0fc3688c4f9774b905a14e3a3f171bac586c55e83ff97a1aeffb3af00adb22c6bb";
const G2_STR: &str = "1 \
    024aa2b2f08f0a91260805272dc51051c6e47ad4fa403b02b4510b647ae3d1770bac0326a805bbefd48056c8c121bdb8 \
    13e02b6052719f607dacd3a088274f65596bd0d09920b61ab5da61bbdc7f5049334cf11213945d57e5ac7d055d042b7e \
    0ce5d527727d6e118cc9cdc6da2e351aadfd9baa8cbdd3a76d429a695160d12c923ac9cc3baca289e193548608b82801 \
    0606c4a02ea734cc32acd2b02bc28b99cb3e287e85a763af267492ab572e99ab3f370d275cec1da1aaa9075ff05f79be";
const G2_HEX: &str = "\
    93e02b6052719f607dacd3a088274f65596bd0d09920b61ab5da61bbdc7f5049334cf11213945d57e5ac7d055d042b7e\
    024aa2b2f08f0a91260805272dc51051c6e47ad4fa403b02b4510b647ae3d1770bac0326a805bbefd48056c8c121bdb8";

// hash-to-curve of "asdf" with the DST BLS_SIG_BLS12381G1_XMD:SHA-256_SSWU_RO_POP_ (test/mapto_wb19_test.cpp of mcl)
const G1_ASDF: &str = "1 \
    a72df17570d0eb81260042edbea415ad49bdb94a1bc1ce9d1bf147d0d48268170764bb513a3b994d662e1faba137106 \
    122b77eca1ed58795b7cd456576362f4f7bd7a572a29334b4817898a42414d31e9c0267f2dc481a4daf8bcf4a460322";

// a test vector of the BLS signature of Ethereum (the message is 32 zero bytes)
const SEC_HEX: &str = "263dbd792f5b1be47ed85f8938c0f29586af0d3ac7b977f21c278fe1462040e3";
const PUB_HEX: &str =
    "a491d1b0ecd9bb917989f0e74f0dea0422eac4a873e5e2644f368dffb9a6e20fd6e10c1b77654d067c0618f6e5a7f79a";
const SIG_HEX: &str = "\
    b6ed936746e01f8ecf281f020953fbf1f01debd5657c4a383940b020b26507f6076334f91e2366c96e9ab279fb515809\
    0352ea1c5b0c9274504f4f0e7053af24802e51e4568d164fe986834f41e55c8e850ce1f98458c0cfc9ab380b55285a55";

fn unhex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

fn hash_g1(msg: &[u8]) -> G1 {
    let mut p = G1::zero();
    assert!(p.set_hash_of(msg));
    p
}

fn hash_g2(msg: &[u8]) -> G2 {
    let mut q = G2::zero();
    assert!(q.set_hash_of(msg));
    q
}

macro_rules! round_trip {
    ($t:ty, $x:expr) => {{
        let buf = $x.serialize();
        let mut y = <$t>::zero();
        assert!(y.deserialize(&buf));
        assert_eq!(y, $x);
        buf
    }};
}

#[test]
fn eth_mode() {
    // BLS12-381 only
    assert!(init(CurveType::BN254));
    assert!(!set_eth_mode(true));
    assert_eq!(Fr::from_int(1).serialize()[0], 1);

    assert!(init(CurveType::BLS12_381));
    let one = Fr::one();
    let p = G1::from_str(G1_STR, 16).unwrap();
    let q = G2::from_str(G2_STR, 16).unwrap();
    let fr_mcl = round_trip!(Fr, one);
    let p_mcl = round_trip!(G1, p);
    let q_mcl = round_trip!(G2, q);
    assert_eq!(fr_mcl[0], 1);
    assert_ne!(hex(&p_mcl), G1_HEX);
    let h1_mcl = hash_g1(b"asdf");
    let h2_mcl = hash_g2(b"asdf");
    let h1_eth = G1::from_str(G1_ASDF, 16).unwrap();
    assert_ne!(h1_mcl, h1_eth);

    assert!(set_eth_mode(true));
    assert_eq!(hex(&round_trip!(G1, p)), G1_HEX);
    assert_eq!(hex(&round_trip!(G2, q)), G2_HEX);
    // the a-flag of the other sign of y
    assert_eq!(hex(&round_trip!(G1, -p)), G1_HEX.replacen('9', "b", 1));
    assert_eq!(hex(&round_trip!(G2, -q)), G2_HEX.replacen('9', "b", 1));
    // the point at infinity
    assert_eq!(
        hex(&round_trip!(G1, G1::zero())),
        format!("c0{}", "00".repeat(47))
    );
    assert_eq!(
        hex(&round_trip!(G2, G2::zero())),
        format!("c0{}", "00".repeat(95))
    );
    let fr_eth = round_trip!(Fr, one);
    assert!(fr_eth.iter().rev().eq(fr_mcl.iter()));

    // hash-to-curve
    assert_eq!(hash_g1(b"asdf"), h1_eth);
    assert_ne!(hash_g2(b"asdf"), h2_mcl);
    // the BLS signature of Ethereum: pub = sec G1, sig = sec H(msg)
    let mut sec = Fr::zero();
    assert!(sec.deserialize(&unhex(SEC_HEX)));
    let mut public = G1::zero();
    G1::mul(&mut public, &p, &sec);
    assert_eq!(hex(&public.serialize()), PUB_HEX);
    let mut sig = G2::zero();
    G2::mul(&mut sig, &hash_g2(&[0; 32]), &sec);
    assert_eq!(hex(&sig.serialize()), SIG_HEX);

    assert!(set_eth_mode(false));
    assert_eq!(p.serialize(), p_mcl);
    assert_eq!(q.serialize(), q_mcl);
    assert_eq!(hash_g1(b"asdf"), h1_mcl);
    assert_eq!(hash_g2(b"asdf"), h2_mcl);

    // init resets the mode
    assert!(set_eth_mode(true));
    assert!(init(CurveType::BLS12_381));
    assert_eq!(p.serialize(), p_mcl);
    assert_eq!(one.serialize(), fr_mcl);
    assert_eq!(hash_g1(b"asdf"), h1_mcl);
    assert_eq!(hash_g2(b"asdf"), h2_mcl);
}
