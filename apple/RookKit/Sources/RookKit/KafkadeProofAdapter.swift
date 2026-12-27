import Foundation
import KafkadeProof

/// The binding proof for kafkade-core spec 002, never merged: the only code that knows both
/// KafkadeKit's prototype types and rook's UniFFI binding.
public enum KafkadeProofAdapter {
    /// Sends a record to Rust and back.
    public static func echo(_ record: SealedRecord) throws(KafkadeFailure) -> SealedRecord {
        let returned = try call { try proofEchoRecord(record: rust(record)) }
        return try kafkade(returned)
    }

    /// Sends a failure to Rust, which returns it.
    public static func echo(_ failure: KafkadeFailure) -> KafkadeFailure {
        do {
            try call { try proofEchoFailure(failure: rust(failure)) }
            return .unavailable
        } catch {
            return error
        }
    }

    /// Saves a record, or fails with `failure` when one is given.
    public static func save(_ record: SealedRecord, failingWith failure: KafkadeFailure?) -> SaveResult {
        Result { () throws(KafkadeFailure) -> ChangeToken in
            let bytes = try call { try proofSave(record: rust(record), failWith: failure.map(rust)) }
            guard let token = ChangeToken(bytes) else { throw .refused(.wrongKind) }
            return token
        }
    }

    /// Sends bytes one way and returns how many arrived.
    public static func size(_ payload: Data) -> Int {
        Int(proofSize(payload: payload))
    }

    /// Calls a Rust function that panics on purpose.
    public static func panicForTest() throws(KafkadeFailure) {
        try call { try proofPanic() }
    }

    // MARK: Conversions

    private static func rust(_ record: SealedRecord) -> ProofRecord {
        ProofRecord(id: record.id.text, payload: record.payload, token: record.token?.bytes)
    }

    private static func kafkade(_ record: ProofRecord) throws(KafkadeFailure) -> SealedRecord {
        guard let id = KafkadeID(record.id) else { throw .refused(.wrongKind) }
        var token: ChangeToken?
        if let bytes = record.token {
            guard let value = ChangeToken(bytes) else { throw .refused(.tooLarge) }
            token = value
        }
        guard let sealed = SealedRecord(id: id, payload: record.payload, token: token) else {
            throw .refused(.tooLarge)
        }
        return sealed
    }

    private static func rust(_ failure: KafkadeFailure) -> ProofFailure {
        switch failure {
        case .notFound(let id): .notFound(id: id.text)
        case .conflict(let current): .conflict(current: current.bytes)
        case .refused(let reason): .refused(reason: rust(reason))
        case .unavailable: .unavailable
        }
    }

    private static func rust(_ reason: RefusalReason) -> ProofRefusal {
        switch reason {
        case .tooLarge: .tooLarge
        case .wrongKind: .wrongKind
        case .notAllowed: .notAllowed
        }
    }

    private static func kafkade(_ error: ProofError) -> KafkadeFailure {
        switch error {
        case .NotFound(let text):
            KafkadeID(text).map { .notFound($0) } ?? .refused(.wrongKind)
        case .Conflict(let current):
            ChangeToken(current).map { .conflict(current: $0) } ?? .refused(.tooLarge)
        case .Refused(let reason):
            switch reason {
            case .tooLarge: .refused(.tooLarge)
            case .wrongKind: .refused(.wrongKind)
            case .notAllowed: .refused(.notAllowed)
            }
        case .Unavailable:
            .unavailable
        }
    }

    /// Runs a binding call. Rust's failures become KafkadeKit's; anything else, such as a
    /// Rust panic, becomes `unavailable`.
    private static func call<T>(_ body: () throws -> T) throws(KafkadeFailure) -> T {
        do {
            return try body()
        } catch let error as ProofError {
            throw kafkade(error)
        } catch {
            throw .unavailable
        }
    }
}
