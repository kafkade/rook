//! A throwaway proof for kafkade-core spec 002: KafkadeKit's planned value types cross
//! UniFFI and back unchanged. Lives only on the branch `proof/kafkadekit-types` and is
//! never merged. All data is made up.

use std::fmt;

const MAX_ID_BYTES: usize = 255;
const MAX_TOKEN_BYTES: usize = 1024;
const MAX_PAYLOAD_BYTES: usize = 1 << 20;

/// A record: an identifier, its bytes, and an optional change token.
#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct ProofRecord {
    pub id: String,
    pub payload: Vec<u8>,
    pub token: Option<Vec<u8>>,
}

impl fmt::Debug for ProofRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ProofRecord(id: {}, payload: {} bytes, token: {})",
            self.id,
            self.payload.len(),
            self.token
                .as_ref()
                .map_or_else(|| "none".to_owned(), |t| format!("{} bytes", t.len()))
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ProofRefusal {
    TooLarge,
    WrongKind,
    NotAllowed,
}

/// A failure Swift sends to Rust.
#[derive(Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ProofFailure {
    NotFound { id: String },
    Conflict { current: Vec<u8> },
    Refused { reason: ProofRefusal },
    Unavailable,
}

/// A failure Rust returns to Swift. Its text and debug output show sizes, never bytes.
#[derive(Clone, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum ProofError {
    #[error("not found: {id}")]
    NotFound { id: String },
    #[error("conflict: current token is {} bytes", current.len())]
    Conflict { current: Vec<u8> },
    #[error("refused: {reason:?}")]
    Refused { reason: ProofRefusal },
    #[error("unavailable")]
    Unavailable,
}

impl fmt::Debug for ProofError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ProofError({self})")
    }
}

impl From<ProofFailure> for ProofError {
    fn from(failure: ProofFailure) -> Self {
        match failure {
            ProofFailure::NotFound { id } => Self::NotFound { id },
            ProofFailure::Conflict { current } => Self::Conflict { current },
            ProofFailure::Refused { reason } => Self::Refused { reason },
            ProofFailure::Unavailable => Self::Unavailable,
        }
    }
}

fn check(record: &ProofRecord) -> Result<(), ProofError> {
    let too_large = record.id.len() > MAX_ID_BYTES
        || record.payload.len() > MAX_PAYLOAD_BYTES
        || record
            .token
            .as_ref()
            .is_some_and(|t| t.len() > MAX_TOKEN_BYTES);
    if too_large {
        return Err(ProofError::Refused {
            reason: ProofRefusal::TooLarge,
        });
    }
    if record.id.is_empty() {
        return Err(ProofError::Refused {
            reason: ProofRefusal::WrongKind,
        });
    }
    Ok(())
}

/// Returns the record unchanged.
#[uniffi::export]
pub fn proof_echo_record(record: ProofRecord) -> Result<ProofRecord, ProofError> {
    check(&record)?;
    Ok(record)
}

/// Returns the failure unchanged, so failures cross from Swift to Rust and back.
#[uniffi::export]
pub fn proof_echo_failure(failure: ProofFailure) -> Result<(), ProofError> {
    Err(failure.into())
}

/// Returns a new change token, or the failure the caller asks for.
#[uniffi::export]
pub fn proof_save(
    record: ProofRecord,
    fail_with: Option<ProofFailure>,
) -> Result<Vec<u8>, ProofError> {
    check(&record)?;
    if let Some(failure) = fail_with {
        return Err(failure.into());
    }
    let next = record
        .token
        .as_deref()
        .and_then(|t| t.get(..8))
        .map_or(0, |t| u64::from_le_bytes(t.try_into().unwrap_or([0; 8])));
    Ok((next + 1).to_le_bytes().to_vec())
}

/// Returns the payload's length, to time a crossing in one direction.
#[uniffi::export]
pub fn proof_size(payload: Vec<u8>) -> u64 {
    payload.len() as u64
}

/// Panics on purpose, to show a panic arrives in Swift as a thrown error.
#[uniffi::export]
pub fn proof_panic() -> Result<(), ProofError> {
    panic!("a deliberate panic for the binding proof");
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: &[u8] = b"KAFKADE-PROOF-SECRET-MARKER";

    fn record(id: &str, payload: Vec<u8>, token: Option<Vec<u8>>) -> ProofRecord {
        ProofRecord {
            id: id.to_owned(),
            payload,
            token,
        }
    }

    #[test]
    fn records_come_back_unchanged() {
        for id in ["note-1", "Café-ñ", "日本語-記録", "🙂"] {
            for payload in [Vec::new(), vec![7; MAX_PAYLOAD_BYTES]] {
                for token in [None, Some(vec![1; MAX_TOKEN_BYTES])] {
                    let r = record(id, payload.clone(), token);
                    assert_eq!(proof_echo_record(r.clone()).unwrap(), r);
                }
            }
        }
    }

    #[test]
    fn limits_are_refused() {
        let too_large = |r| {
            matches!(
                proof_echo_record(r),
                Err(ProofError::Refused {
                    reason: ProofRefusal::TooLarge
                })
            )
        };
        assert!(too_large(record(&"a".repeat(256), vec![], None)));
        assert!(too_large(record("n", vec![0; MAX_PAYLOAD_BYTES + 1], None)));
        assert!(too_large(record("n", vec![], Some(vec![0; 1025]))));
        assert!(matches!(
            proof_echo_record(record("", vec![], None)),
            Err(ProofError::Refused {
                reason: ProofRefusal::WrongKind
            })
        ));
    }

    #[test]
    fn failures_come_back_unchanged() {
        let failures = [
            ProofFailure::NotFound {
                id: "note-1".into(),
            },
            ProofFailure::Conflict {
                current: vec![1, 2, 3],
            },
            ProofFailure::Refused {
                reason: ProofRefusal::NotAllowed,
            },
            ProofFailure::Unavailable,
        ];
        for failure in failures {
            assert_eq!(
                proof_echo_failure(failure.clone()).unwrap_err(),
                failure.clone().into()
            );
            assert_eq!(
                proof_save(record("n", vec![], None), Some(failure.clone())).unwrap_err(),
                failure.into()
            );
        }
    }

    #[test]
    fn save_returns_the_next_token() {
        let first = proof_save(record("n", vec![], None), None).unwrap();
        let second = proof_save(record("n", vec![], Some(first)), None).unwrap();
        assert_eq!(second, 2u64.to_le_bytes());
    }

    #[test]
    fn size_counts_bytes() {
        assert_eq!(
            proof_size(vec![0; MAX_PAYLOAD_BYTES]),
            MAX_PAYLOAD_BYTES as u64
        );
    }

    #[test]
    fn the_marker_never_appears_in_text() {
        let marker = String::from_utf8_lossy(MARKER).into_owned();
        let error = ProofError::Conflict {
            current: MARKER.to_vec(),
        };
        let r = record("n", MARKER.to_vec(), Some(MARKER.to_vec()));
        for text in [error.to_string(), format!("{error:?}"), format!("{r:?}")] {
            assert!(!text.contains(&marker), "{text}");
            assert!(!text.contains("75, 65, 70"), "raw bytes in {text}");
        }
    }
}
