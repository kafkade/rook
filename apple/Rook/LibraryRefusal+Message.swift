import Foundation
import RookKit

/// What the person sees when the shared library code refuses to create or open the library
/// (spec 008, contracts/ffi.md). Each names the likely cause and the next step; none suggests
/// deleting anything, because nothing was changed.
extension LibraryRefusal {
    var message: String {
        switch self {
        case .unsafeDatabaseCode:
            String(localized: "This build of rook can’t protect your data, so it didn’t open it. Install an official build.")
        case .notFound:
            String(localized: "Your library is missing. No blank library was created. Restore an encrypted backup.")
        case .notEncrypted:
            String(localized: "The library file isn’t an encrypted rook library. It was left as it is. Restore an encrypted backup.")
        case .probablyWrongKey:
            String(localized: "Your library didn’t open: the device key is probably not the one it was made with. Nothing was changed. Restore an encrypted backup.")
        case .probablyDamaged:
            String(localized: "Your library didn’t open: it’s probably damaged. It was kept as it is. Restore an encrypted backup.")
        case .wrongKeyOrDamaged:
            String(localized: "Your library didn’t open: either the device key is wrong or the library is damaged. Nothing was changed. Restore an encrypted backup.")
        case .needsRepair:
            String(localized: "An interrupted save needs a repair that rook can’t safely make. Nothing was changed. Restore an encrypted backup.")
        case .busy:
            String(localized: "Your library is busy. Try again.")
        case .cantWrite:
            String(localized: "Your library can be read but not saved to. Free some space or restart the phone, then try again.")
        case .outOfSpace:
            String(localized: "Your phone is out of space. Free some space, then open rook again.")
        case .earlierBuild:
            String(localized: "This library was made by an earlier test build of rook, which this version can’t open. It was left as it is. Restore an encrypted backup.")
        case .newerBuild:
            String(localized: "This library was made by a newer version of rook. Update rook to open it.")
        case .notRook:
            String(localized: "This file isn’t a rook library. It was left as it is. Restore an encrypted backup.")
        case .unfinished:
            String(localized: "This library was never finished, so rook didn’t open it. It was left as it is. Restore an encrypted backup.")
        case .createdNotOpened:
            String(localized: "rook set up your library but couldn’t open it. Nothing was lost. Try again.")
        case .alreadyExists, .failed:
            String(localized: "rook couldn’t set up your library. Nothing was changed. Try again, or restore an encrypted backup.")
        }
    }

    /// Shown once when opening undid a save that a crash interrupted (vault format L13).
    static let journalRepairedNote = String(
        localized: "rook undid a save that was interrupted. Your last completed change is kept."
    )
}
