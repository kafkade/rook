import Foundation

/// UniFFI describes errors with `String(reflecting:)`, which would show
/// "RookKit.RookError.Operation(message: …)" to people. Rust writes each message
/// for display, so the description is that message alone.
extension RookError: CustomStringConvertible {
    public var description: String {
        switch self {
        case .Operation(let message), .Backup(let message), .Storage(let message),
             .ExistingStore(let message), .Conflict(let message), .Library(_, let message),
             .NothingToExport(let message), .ImportRefused(let message), .NothingToImport(let message):
            message
        }
    }
}
