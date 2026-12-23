#![allow(
    non_snake_case,
    clippy::clone_on_copy,
    clippy::needless_range_loop,
    clippy::op_ref
)]

use mcl_rust::*;
use std::mem;

macro_rules! field_test {
    ($t:ty) => {{
        let mut x = <$t>::zero();
        assert!(x.is_valid());
        assert!(x.is_zero());
        assert!(!x.is_one());
        x.set_int(1);
        assert!(!x.is_zero());
        assert!(x.is_one());
        let mut y = <$t>::from_int(1);
        assert!(y.is_valid());
        assert_eq!(x, y);
        y.set_int(2);
        assert!(x != y);
        x.set_str("65535", 10);
        y.set_str("ffff", 16);
        assert!(x.is_valid());
        assert_eq!(x, y);
        x.set_int(123);
        assert!(x.is_odd());
        x.set_int(124);
        assert!(!x.is_odd());
        assert!(!x.is_negative());
        x.set_int(-124);
        assert!(x.is_negative());
        x.set_int(5);
        y.set_int(2);
        assert_eq!(x.cmp(&y), 1);
        assert_eq!(x.cmp(&x), 0);
        assert_eq!(y.cmp(&x), -1);
        y.set_int(-2); // unsigned large number
        assert_eq!(x.cmp(&y), -1);
        assert_eq!(y.cmp(&x), 1);

        let mut z = <$t>::zero();
        let mut w = <$t>::zero();

        let a = 256;
        let b = 8;
        x.set_int(a);
        y.set_int(b);
        <$t>::add(&mut z, &x, &y);
        w.set_int(a + b);
        assert_eq!(z, w);
        assert_eq!(w, (&x + &y));
        z = x.clone();
        z += &y;
        assert_eq!(z, w);

        <$t>::sub(&mut z, &x, &y);
        w.set_int(a - b);
        assert_eq!(z, w);
        assert_eq!(w, (&x - &y));
        z = x.clone();
        z -= &y;
        assert_eq!(z, w);

        <$t>::mul(&mut z, &x, &y);
        w.set_int(a * b);
        assert_eq!(z, w);
        assert_eq!(w, (&x * &y));
        z = x.clone();
        z *= &y;
        assert_eq!(z, w);

        <$t>::div(&mut z, &x, &y);
        w.set_int(a / b);
        assert_eq!(z, w);
        assert_eq!(z, (&x / &y));
        z = x.clone();
        z /= &y;
        assert_eq!(z, w);

        assert!(x.set_little_endian_mod(&[1, 2, 3, 4, 5]));
        assert_eq!(x.get_str(16), "504030201");
        <$t>::sqr(&mut y, &x);
        <$t>::mul(&mut z, &x, &x);
        assert_eq!(y, z);

        assert!(<$t>::square_root(&mut w, &y));
        if w != x {
            <$t>::neg(&mut z, &w);
            assert_eq!(x, z);
        }
    }};
}

macro_rules! ec_test {
    ($t:ty, $f:ty, $P:expr) => {
        assert!($P.is_valid());
        assert!(!$P.is_zero());
        let mut P1 = <$t>::zero();
        assert!(P1.is_zero());
        assert_ne!(P1, $P);
        <$t>::neg(&mut P1, &$P);
        let mut x: $f = <$f>::zero();
        <$f>::neg(&mut x, &P1.y);
        assert_eq!(&x, &$P.y);

        <$t>::dbl(&mut P1, &$P);
        let mut P2: $t = <$t>::zero();
        let mut P3: $t = <$t>::zero();
        <$t>::add(&mut P2, &$P, &$P);
        assert_eq!(P2, P1);
        <$t>::add(&mut P3, &P2, &$P);
        assert_eq!(P3, (&P2 + &$P));
        assert_eq!(P2, (&P3 - &$P));
        let mut y: Fr = Fr::from_int(1);
        <$t>::mul(&mut P2, &$P, &y);
        assert_eq!(P2, $P);
        y.set_int(2);
        <$t>::mul(&mut P2, &$P, &y);
        assert_eq!(P2, P1);
        y.set_int(3);
        <$t>::mul(&mut P2, &$P, &y);
        assert_eq!(P2, P3);
        P2 = P1.clone();
        P2 += &$P;
        assert_eq!(P2, P3);

        P2 -= &$P;
        assert_eq!(P2, P1);
        P1.set_hash_of(b"abcd");
        assert!(P1.is_valid());

        // mul_vec test
        let tbl = [0, 1, 2, 3, 4, 15, 16, 50, 300];
        for n in tbl {
            let mut xs: Vec<$t> = Vec::new();
            let mut ys: Vec<Fr> = Vec::new();
            xs.resize_with(n, Default::default);
            ys.resize_with(n, Default::default);
            let mut y = <Fr>::zero();
            for i in 0..n {
                ys[i].set_by_csprng();
                <$t>::mul(&mut xs[i], &$P, &ys[i]);
                let mut yy = Fr::zero();
                <Fr>::sqr(&mut yy, &ys[i]);
                y += &yy;
            }
            let mut g1 = <$t>::zero();
            let mut g2 = <$t>::zero();
            <$t>::mul_vec(&mut g1, &xs, &ys);
            <$t>::mul(&mut g2, &$P, &y);
            assert_eq!(g1.get_str(16), g2.get_str(16));
            for cpu_n in [0, 1, 2] {
                let mut g3 = <$t>::zero();
                <$t>::mul_vec_mt(&mut g3, &xs, &ys, cpu_n);
                assert_eq!(g1, g3);
            }
        }
    };
}

macro_rules! serialize_test {
    ($t:ty, $x:expr) => {
        let buf = $x.serialize();
        let mut y: $t = <$t>::zero();
        assert!(y.deserialize(&buf));
        assert_eq!($x, y);
        // the length of the buffer must be exactly the serialized size
        let mut long = buf.clone();
        long.push(0);
        assert!(!y.deserialize(&long));
        assert!(!y.deserialize(&buf[..buf.len() - 1]));
        assert!(!y.deserialize(&[]));
    };
}

macro_rules! str_test {
    ($t:ty, $x:expr) => {
        for base in [10, 16] {
            let s = $x.get_str(base);
            let mut y: $t = <$t>::zero();
            assert!(y.set_str(&s, base));
            assert_eq!($x, y);
        }
    };
}

// Copy, Eq, the operators of the values, Neg and the traits of Fr
fn value_op_test() {
    macro_rules! field_value_test {
        ($t:ty) => {{
            let a = <$t>::from_int(12);
            let b = <$t>::from_int(4);
            assert_eq!(a + b, <$t>::from_int(16));
            assert_eq!(a - b, <$t>::from_int(8));
            assert_eq!(a * b, <$t>::from_int(48));
            assert_eq!(a / b, <$t>::from_int(3));
            assert_eq!(-a, <$t>::from_int(-12));
            let mut c = a;
            c += b;
            c -= a;
            c *= a;
            c /= b;
            assert_eq!(c, a);
        }};
    }
    field_value_test! {Fr};
    field_value_test! {Fp};

    macro_rules! ec_value_test {
        ($t:ty) => {{
            let mut P = <$t>::zero();
            P.set_hash_of(b"abc");
            let mut P2 = <$t>::zero();
            <$t>::dbl(&mut P2, &P);
            assert_eq!(P + P, P2);
            assert_eq!(P2 - P, P);
            assert!((P + -P).is_zero());
            let mut R = P;
            R += P;
            assert_eq!(R, P2);
            R -= P;
            assert_eq!(R, P);
        }};
    }
    ec_value_test! {G1};
    ec_value_test! {G2};

    let mut P = G1::zero();
    let mut Q = G2::zero();
    P.set_hash_of(b"abc");
    Q.set_hash_of(b"abc");
    let mut e = GT::zero();
    pairing(&mut e, &P, &Q);
    let mut e2 = GT::zero();
    GT::sqr(&mut e2, &e);
    assert_eq!(e * e, e2);
    assert_eq!(e2 / e, e);

    assert!(Fr::one().is_one());
    assert_eq!(Fr::from(37), Fr::from_int(37));
    assert_eq!(Fr::from_int(37).to_string(), "37");
}

fn testCurve(curve: CurveType) {
    assert_eq!(mem::size_of::<Fr>(), 32);
    assert_eq!(mem::size_of::<Fp>(), 48);
    assert_eq!(mem::size_of::<Fp2>(), 48 * 2);
    assert_eq!(mem::size_of::<G1>(), 48 * 3);
    assert_eq!(mem::size_of::<G2>(), 48 * 2 * 3);
    assert_eq!(mem::size_of::<GT>(), 48 * 12);
    assert!(init(curve));
    let b = match curve {
        CurveType::BN254 => 32,
        _ => 48,
    };
    assert_eq!(get_fp_serialized_size(), b);
    assert_eq!(get_g1_serialized_size(), b);
    assert_eq!(get_g2_serialized_size(), b * 2);
    assert_eq!(get_gt_serialized_size(), b * 12);
    assert_eq!(get_fr_serialized_size(), 32);

    field_test! {Fr};
    field_test! {Fp};

    let mut P = G1::zero();
    let mut Q = G2::zero();
    P.set_hash_of(b"abc");
    Q.set_hash_of(b"abc");

    match curve {
        CurveType::BN254 => {
            // Fp
            assert_eq!(
                get_field_order(),
                "16798108731015832284940804142231733909889187121439069848933715426072753864723"
            );
            // Fr
            assert_eq!(
                get_curve_order(),
                "16798108731015832284940804142231733909759579603404752749028378864165570215949"
            );
        }
        CurveType::BLS12_381 => {
            // Fp
            assert_eq!(get_field_order(), "4002409555221667393417789825735904156556882819939007885332058136124031650490837864442687629129015664037894272559787");
            // Fr
            assert_eq!(
                get_curve_order(),
                "52435875175126190479447740508185965837690552500527637822603658699938581184513"
            );
        }
        CurveType::BLS12_377 => {
            // Fp
            assert_eq!(get_field_order(), "258664426012969094010652733694893533536393512754914660539884262666720468348340822774968888139573360124440321458177");
            // Fr
            assert_eq!(
                get_curve_order(),
                "8444461749428370424248824938781546531375899335154063827935233455917409239041"
            );
        }
        _ => {
            //			panic!("not supported curve");
        }
    }

    ec_test! {G1, Fp, P};
    ec_test! {G2, Fp2, Q};

    let x = Fr::from_int(3);
    let y = Fp::from_int(-1);
    let mut e = GT::zero();
    pairing(&mut e, &P, &Q);
    serialize_test! {Fr, x};
    serialize_test! {Fp, y};
    serialize_test! {G1, P};
    serialize_test! {G2, Q};
    serialize_test! {GT, e};
    serialize_test! {Fp2, Q.x};

    str_test! {Fr,x};
    str_test! {Fp, y};
    str_test! {G1, P};
    str_test! {G2, Q};
    str_test! {GT, e};

    value_op_test();
}

#[test]
fn test_all() {
    testCurve(CurveType::BN254);
    testCurve(CurveType::BLS12_381);
    testCurve(CurveType::BLS12_377);
}
