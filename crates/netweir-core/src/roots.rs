// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! The root certificates each profile's browser trusts out of the box:
//! the Chrome Root Store for Chrome and Safari, Mozilla's for Firefox
//! (docs/design/roots.md).

use btls::asn1::Asn1Time;
use btls::stack::StackRef;
use btls::x509::{X509, X509StoreContextRef, X509VerifyError};

use crate::profile::Roots;

#[path = "distrust_after.rs"]
mod table;

/// Roots (DER) and, for each, the date (seconds since the Unix epoch)
/// after which a certificate issued under it isn't trusted.
pub(crate) type DistrustAfter = [(Vec<u8>, i64)];

/// Roots in webpki-root-certs 1.0.11 (NSS 3.133's list) that NSS 3.134
/// (Firefox 162) no longer trusts for servers, by the SHA-256 of their
/// DER. 1.0.12 drops these and DigiCert Trusted Root G4 too, which 3.134
/// still trusts, with a distrust-after date.
const NO_LONGER_TRUSTED: [[u8; 32]; 5] = [
    // Buypass Class 2 Root CA
    [
        0x9a, 0x11, 0x40, 0x25, 0x19, 0x7c, 0x5b, 0xb9, 0x5d, 0x94, 0xe6, 0x3d, 0x55, 0xcd, 0x43,
        0x79, 0x08, 0x47, 0xb6, 0x46, 0xb2, 0x3c, 0xdf, 0x11, 0xad, 0xa4, 0xa0, 0x0e, 0xff, 0x15,
        0xfb, 0x48,
    ],
    // Buypass Class 3 Root CA
    [
        0xed, 0xf7, 0xeb, 0xbc, 0xa2, 0x7a, 0x2a, 0x38, 0x4d, 0x38, 0x7b, 0x7d, 0x40, 0x10, 0xc6,
        0x66, 0xe2, 0xed, 0xb4, 0x84, 0x3e, 0x4c, 0x29, 0xb4, 0xae, 0x1d, 0x5b, 0x93, 0x32, 0xe6,
        0xb2, 0x4d,
    ],
    // Certigna Root CA
    [
        0xd4, 0x8d, 0x3d, 0x23, 0xee, 0xdb, 0x50, 0xa4, 0x59, 0xe5, 0x51, 0x97, 0x60, 0x1c, 0x27,
        0x77, 0x4b, 0x9d, 0x7b, 0x18, 0xc9, 0x4d, 0x5a, 0x05, 0x95, 0x11, 0xa1, 0x02, 0x50, 0xb9,
        0x31, 0x68,
    ],
    // QuoVadis Root CA 1 G3
    [
        0x8a, 0x86, 0x6f, 0xd1, 0xb2, 0x76, 0xb5, 0x7e, 0x57, 0x8e, 0x92, 0x1c, 0x65, 0x82, 0x8a,
        0x2b, 0xed, 0x58, 0xe9, 0xf2, 0xf2, 0x88, 0x05, 0x41, 0x34, 0xb7, 0xf1, 0xf4, 0xbf, 0xc9,
        0xcc, 0x74,
    ],
    // QuoVadis Root CA 3 G3
    [
        0x88, 0xef, 0x81, 0xde, 0x20, 0x2e, 0xb0, 0x18, 0x45, 0x2e, 0x43, 0xf8, 0x64, 0x72, 0x5c,
        0xea, 0x5f, 0xbd, 0x1f, 0xc2, 0xd9, 0xd2, 0x05, 0x73, 0x07, 0x09, 0xc5, 0xd8, 0xb8, 0x69,
        0x0f, 0x46,
    ],
];

/// The bundled roots of `roots`, DER.
pub(crate) fn bundled(roots: Roots) -> impl Iterator<Item = &'static [u8]> {
    let certs = match roots {
        Roots::Chromium => chromium_roots::TLS_SERVER_ROOT_CERTS,
        Roots::Mozilla => webpki_root_certs::TLS_SERVER_ROOT_CERTS,
    };
    certs.iter().map(|c| c.as_ref()).filter(move |der| {
        roots != Roots::Mozilla || !NO_LONGER_TRUSTED.contains(&btls::sha::sha256(der))
    })
}

/// `roots` as a trust store for TCP connections, with `extra` (DER) in
/// it too: None when that is wreq's own default, the Chrome Root Store.
pub(crate) fn store(
    roots: Roots,
    extra: &[Vec<u8>],
) -> Result<Option<wreq::tls::trust::CertStore>, String> {
    if roots == Roots::Chromium && extra.is_empty() {
        return Ok(None);
    }
    let mut certs: Vec<&[u8]> = extra.iter().map(Vec::as_slice).collect();
    for der in bundled(roots) {
        certs.push(der);
    }
    wreq::tls::trust::CertStore::from_der_certs(certs)
        .map(Some)
        .map_err(|e| format!("the bundled root certificates: {e}"))
}

/// `root`'s server distrust-after date: from `extra`, or from NSS's
/// builtins (src/distrust_after.rs, made by
/// scripts/gen-distrust-after.py from certdata.txt's
/// CKA_NSS_SERVER_DISTRUST_AFTER).
fn distrust_after(root: &[u8], extra: &DistrustAfter) -> Option<i64> {
    if let Some((_, at)) = extra.iter().find(|(der, _)| der == root) {
        return Some(*at);
    }
    let digest = btls::sha::sha256(root);
    table::SERVER_DISTRUST_AFTER
        .iter()
        .find(|(d, ..)| *d == digest)
        .map(|(_, at, _)| *at)
}

/// Whether Firefox refuses `chain`, as verified (leaf first, the root it
/// ends at last), because the root has a server distrust-after date and
/// the leaf's notBefore is later (NSSCertDBTrustDomain::IsChainValid and
/// IsDistrustedCertificateChain: ERROR_ISSUER_NO_LONGER_TRUSTED). Only
/// Mozilla's roots carry the dates, and Firefox skips them for a
/// third-party root, so callers apply it to the bundled store alone.
pub(crate) fn distrusted(chain: &StackRef<X509>, extra: &DistrustAfter) -> bool {
    let (Some(leaf), Some(root)) = (chain.iter().next(), chain.iter().next_back()) else {
        return false;
    };
    let Some(after) = root
        .to_der()
        .ok()
        .and_then(|der| distrust_after(&der, extra))
    else {
        return false;
    };
    #[allow(
        clippy::useless_conversion,
        reason = "time_t is narrower on some targets"
    )]
    let after = after
        .try_into()
        .ok()
        .and_then(|at| Asn1Time::from_unix(at).ok());
    after.is_some_and(|after| leaf.not_before() > after)
}

/// BoringSSL's check of each certificate of a TCP connection's chain with
/// Firefox's distrust-after dates on top: the leaf, checked last, fails
/// when its root is distrusted for it. What it returns replaces
/// BoringSSL's verdict, so it only ever adds a refusal: a certificate
/// BoringSSL failed stays failed.
pub(crate) fn verify_step(ok: bool, ctx: &mut X509StoreContextRef, extra: &DistrustAfter) -> bool {
    if !ok {
        return false;
    }
    if ctx.error_depth() != 0 {
        return true;
    }
    let refused = ctx.chain().is_some_and(|chain| distrusted(chain, extra));
    if refused {
        ctx.set_error(Err(X509VerifyError::APPLICATION_VERIFICATION));
    }
    !refused
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mozillas_roots_are_nss_3_134s() {
        // NSS 3.134 (Firefox 162) has 113 server-auth trust anchors in
        // certdata.txt: webpki-root-certs 1.0.11's 118, less the five
        // 3.134 stopped trusting.
        assert_eq!(bundled(Roots::Mozilla).count(), 113);
        // chromium-roots 0.1.3: Chrome Root Store version 45, the one
        // Chrome 159 builds in.
        assert_eq!(bundled(Roots::Chromium).count(), 110);
        // The two stores differ: some of each are the other's not.
        let mozilla: Vec<&[u8]> = bundled(Roots::Mozilla).collect();
        let chromium: Vec<&[u8]> = bundled(Roots::Chromium).collect();
        assert!(mozilla.iter().any(|m| !chromium.contains(m)));
        assert!(chromium.iter().any(|c| !mozilla.contains(c)));
    }

    #[test]
    fn izenpe_is_distrusted_after_15_april_2026() {
        // NSS 3.134's trusted roots with a server distrust-after date:
        // Izenpe.com, and three dated in 2026 since 3.133, DigiCert
        // Trusted Root G4, emSign Root CA - G1 and Firmaprofesional.
        let dated: Vec<String> = bundled(Roots::Mozilla)
            .filter(|der| distrust_after(der, &[]).is_some())
            .map(|der| format!("{:?}", X509::from_der(der).unwrap().subject_name()))
            .collect();
        assert_eq!(dated.len(), 4, "{dated:?}");
        let izenpe: Vec<&[u8]> = bundled(Roots::Mozilla)
            .filter(|der| {
                distrust_after(der, &[]).is_some()
                    && format!("{:?}", X509::from_der(der).unwrap().subject_name())
                        .contains("Izenpe")
            })
            .collect();
        assert_eq!(izenpe.len(), 1);
        // 260415235959Z
        assert_eq!(distrust_after(izenpe[0], &[]), Some(1_776_297_599));
        // A date given for a root comes first.
        assert_eq!(
            distrust_after(izenpe[0], &[(izenpe[0].to_vec(), 7)]),
            Some(7)
        );
    }
}
