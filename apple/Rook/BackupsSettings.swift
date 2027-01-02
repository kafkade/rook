import SwiftUI
import UniformTypeIdentifiers
import RookKit

private struct EncryptedBackupDocument: FileDocument {
    static let readableContentTypes: [UTType] = [.data]
    var data: Data

    init(data: Data) { self.data = data }

    init(configuration: ReadConfiguration) throws {
        guard let data = configuration.file.regularFileContents else {
            throw StorageFailure.message("The backup is not a regular file.")
        }
        self.data = data
    }

    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: data)
    }
}

struct SettingsView: View {
    @EnvironmentObject private var model: RookModel

    var body: some View {
        Form {
            Section {
                Picker("Weight unit", selection: Binding(
                    get: { model.unit },
                    set: { value in
                        Task { _ = await model.perform(.preferences(PreferencesPatch(unit: value))) }
                    }
                )) {
                    Text("Kilograms").tag(WeightUnit.kg)
                    Text("Pounds").tag(WeightUnit.lb)
                }
                Picker("Effort", selection: Binding(
                    get: { model.snapshot?.effortScale ?? .off },
                    set: { value in
                        Task { _ = await model.perform(.preferences(PreferencesPatch(effortScale: value))) }
                    }
                )) {
                    Text("Off").tag(EffortScale.off)
                    Text("RPE").tag(EffortScale.rpe)
                    Text("RIR").tag(EffortScale.rir)
                }
                .accessibilityIdentifier("effort-scale")
                NavigationLink("Plates and bars") { PlatesAndBarsView(initialUnit: model.unit) }
                    .accessibilityIdentifier("plates-and-bars")
                NavigationLink("Warm-ups") { WarmupSchemeView() }
                    .accessibilityIdentifier("warmup-scheme")
            } header: {
                Text("Training")
            } footer: {
                Text("Effort is optional and never inferred.")
            }
            .listRowBackground(RookColor.surface)
            Section {
                Toggle("Start rest automatically", isOn: preference(\.autoStartRest) { PreferencesPatch(autoStartRest: $0) })
                    .accessibilityIdentifier("auto-start-rest")
                Toggle("Rest alerts", isOn: Binding(
                    get: { model.snapshot?.restAlerts == true },
                    set: { value in Task { await model.changeAlerts(value) } }
                ))
                Toggle("Rest on Lock Screen", isOn: preference(\.restLiveActivity) { PreferencesPatch(restLiveActivity: $0) })
                Toggle("Show exercise on Lock Screen", isOn: preference(\.lockScreenDetail) { PreferencesPatch(lockScreenDetail: $0) })
                    .accessibilityIdentifier("lock-screen-detail")
            } header: {
                Text("Rest timer")
            } footer: {
                Text("Rest deadlines are saved, so the timer survives locking and relaunch. The Lock Screen countdown and rest alerts say only “Rest” unless you choose to show the exercise.")
            }
            .listRowBackground(RookColor.surface)
            Section {
                NavigationLink("Exercises") { ExercisesView() }
                    .accessibilityIdentifier("manage-exercises")
            } footer: {
                Text("Create, rename, archive, and merge your own exercises.")
            }
            .listRowBackground(RookColor.surface)
            BackupsSection()
            Section {
                NavigationLink("Export unencrypted copy") { ExportDataView() }
                    .accessibilityIdentifier("export-data")
                NavigationLink("Import workouts") { ImportWorkoutsView() }
                    .accessibilityIdentifier("import-workouts")
                if !(model.snapshot?.imports.isEmpty ?? true) {
                    NavigationLink("Imported history") { ImportedHistoryView() }
                        .accessibilityIdentifier("import-batches")
                }
            } header: {
                Text("Your data")
            }
            .listRowBackground(RookColor.surface)
            Section("Your data is yours") {
                Text("It stays on your device, encrypted. No account, no servers, no tracking: there's nothing for us to see, and we'll never sell it.")
                LabeledContent("Database", value: "SQLCipher · AES-256")
                LabeledContent("Backup", value: "age · passphrase")
                LabeledContent("Account", value: "Not required")
                Text("Your working database is encrypted and excluded from ordinary iCloud Backup. Losing the device and all backups/passphrases means losing the data.")
                    .font(.footnote).foregroundStyle(RookColor.secondary)
            }.listRowBackground(RookColor.surface)
            Section {
                Text("rook · Prototype 0.1")
                Text("Eternal rookies. Always learning.")
                    .foregroundStyle(RookColor.secondary)
                Text("Not independently security-audited. Back up before updating this prototype.")
                    .font(.footnote).foregroundStyle(RookColor.secondary)
            }.listRowBackground(RookColor.surface)
        }
        .rookList().navigationTitle("Settings")
        // On the Form, not a Section: a Section with a destination collapses into one row.
        .navigationDestination(for: SettingsRoute.self) { route in
            switch route {
            case .backup: ExportBackupView()
            }
        }
        .disabled(model.busy)
    }

    private func preference(
        _ value: KeyPath<Snapshot, Bool>, patch: @escaping (Bool) -> PreferencesPatch
    ) -> Binding<Bool> {
        Binding(
            get: { model.snapshot?[keyPath: value] ?? false },
            set: { new in Task { _ = await model.perform(.preferences(patch(new))) } }
        )
    }
}

struct ExportBackupView: View {
    @EnvironmentObject private var model: RookModel
    @State private var passphrase = ""
    @State private var confirmation = ""
    @State private var document: EncryptedBackupDocument?
    @State private var exporting = false
    @State private var error: String?

    var body: some View {
        Form {
            Section {
                SecureField("Backup passphrase", text: $passphrase)
                    .textContentType(.newPassword)
                SecureField("Repeat passphrase", text: $confirmation)
                    .textContentType(.newPassword)
            } header: {
                Text("A key you can take with you")
            } footer: {
                Text("Use at least 12 characters, preferably several random words. This passphrase protects the backup, not your normal app access. rook cannot reset it.")
            }.listRowBackground(RookColor.surface)
            Section {
                Button {
                    Task { await createBackup() }
                } label: {
                    HStack {
                        Text(model.busy ? "Encrypting backup…" : "Encrypt and save")
                        Spacer()
                        if model.busy { ProgressView() }
                    }
                }.frame(minHeight: 44)
            }.listRowBackground(RookColor.surface)
            Section {
                Text("Includes routines, settings, completed workouts, and any active workout. Only encrypted bytes are written to the exported file.")
                    .foregroundStyle(RookColor.secondary)
            }.listRowBackground(Color.clear)
        }
        .rookList().navigationTitle("Encrypted backup").navigationBarTitleDisplayMode(.inline)
        .disabled(model.busy)
        .fileExporter(
            isPresented: $exporting, document: document, contentType: .data,
            defaultFilename: "rook-\(Date().formatted(.iso8601.year().month().day().dateSeparator(.dash))).rook.age"
        ) { result in
            saved(result)
        }
        .alert("Backup not created", isPresented: Binding(
            get: { error != nil }, set: { if !$0 { error = nil } }
        )) { Button("OK") { error = nil } } message: { Text(error ?? "") }
    }

    private func createBackup() async {
        guard passphrase == confirmation else { error = "The passphrases do not match."; return }
        if let data = await model.export(passphrase: passphrase) {
            document = EncryptedBackupDocument(data: data)
            passphrase = ""
            confirmation = ""
            #if DEBUG
            if TestSaves.active {
                // A cancel completes nothing, as the file exporter doesn't call back (#184).
                if let result = TestSaves.shared.complete(data, named: "rook-backup.rook.age") { saved(result) }
                else { document = nil }
                return
            }
            #endif
            exporting = true
        }
    }

    /// The file exporter's outcome; it isn't called when the lifter cancels.
    private func saved(_ result: Result<URL, Error>) {
        switch result {
        case .success:
            // Only a confirmed save counts as a backup (spec 015, FR-002, research R7).
            Task { await model.recordBackup(.saved) }
            model.issue = RookIssue(title: "Backup saved", message: "Keep this encrypted file and its passphrase available outside this phone.")
        case .failure(let error):
            model.report(error)
        }
        document = nil
    }
}

struct RestoreBackupView: View {
    @EnvironmentObject private var model: RookModel
    @Environment(\.dismiss) private var dismiss
    let url: URL
    @State private var passphrase = ""
    @State private var confirm = false

    var body: some View {
        Form {
            Section("Selected backup") {
                Text(url.lastPathComponent).font(.body).textSelection(.enabled)
            }.listRowBackground(RookColor.surface)
            Section {
                SecureField("Backup passphrase", text: $passphrase).textContentType(.password)
            } footer: {
                Text("The backup is checked before any data is replaced. The original phone's device key is not needed.")
            }.listRowBackground(RookColor.surface)
            Section {
                Button {
                    confirm = true
                } label: {
                    HStack {
                        Text(model.busy ? "Restoring…" : "Restore this backup")
                        Spacer()
                        if model.busy { ProgressView() }
                    }
                }.frame(minHeight: 44)
            }.listRowBackground(RookColor.surface)
        }
        .rookList().navigationTitle("Restore backup").navigationBarTitleDisplayMode(.inline)
        .disabled(model.busy)
        .toolbar {
            ToolbarItem(placement: .cancellationAction) { Button("Cancel") { dismiss() }.disabled(model.busy) }
        }
        .interactiveDismissDisabled(model.busy)
        .confirmationDialog("Replace your current data?", isPresented: $confirm, titleVisibility: .visible) {
            Button("Replace and restore", role: .destructive) {
                Task {
                    if case .restored? = await model.restore(url: url, passphrase: passphrase) {
                        passphrase = ""
                    }
                }
            }
            Button("Cancel", role: .cancel) {}
        } message: {
            Text("This replaces all routines, history, settings, and any active workout with the backup. Export your current data first if you want to keep it.")
        }
    }
}

/// Settings' Backups section (spec 015, plan decision P1 = B, contracts/settings-backups.md): the
/// last backup and what's waiting, backing up and restoring, and the optional reminders.
private struct BackupsSection: View {
    @EnvironmentObject private var model: RookModel

    var body: some View {
        Section {
            LastBackupRow(
                last: model.backupRecord.lastBackup(for: model.backupLibrary),
                waiting: model.backupWaiting
            )
            NavigationLink("Create encrypted backup", value: SettingsRoute.backup)
            Button("Restore encrypted backup") { model.showsImport = true }
            Toggle("Backup reminders", isOn: Binding(
                get: { model.backupRecord.cadence != .off },
                set: { on in Task { await model.setBackupReminders(on ? .monthly : .off) } }
            ))
            .accessibilityIdentifier("backup-reminders")
            if model.backupRecord.cadence != .off {
                Picker("Remind me", selection: Binding(
                    get: { model.backupRecord.cadence },
                    set: { cadence in Task { await model.setBackupReminders(cadence) } }
                )) {
                    Text("Weekly").tag(BackupRecord.Cadence.weekly)
                    Text("Every two weeks").tag(BackupRecord.Cadence.fortnightly)
                    Text("Monthly").tag(BackupRecord.Cadence.monthly)
                }
                .accessibilityIdentifier("backup-cadence")
                if model.remindersBlocked {
                    Text("Reminders can't be delivered. Allow notifications for rook in iPhone Settings.")
                        .foregroundStyle(RookColor.secondary)
                        .accessibilityIdentifier("backup-reminders-status")
                }
            }
        } header: {
            Text("Backups")
        } footer: {
            Text("Only when you've trained since your last backup. The reminder never shows your workouts. The key stays on this device: a backup and its passphrase are how you recover.")
        }
        .listRowBackground(RookColor.surface)
    }
}

/// When the last backup was made, or none, and how many finished workouts aren't in one yet.
private struct LastBackupRow: View {
    let last: (ms: Int64, kind: BackupRecord.Kind)?
    let waiting: UInt32

    var body: some View {
        LabeledContent {
            Text(date).foregroundStyle(RookColor.secondary)
        } label: {
            Text("Last backup")
            if last != nil, waiting > 0 {
                Text(Counted.text(AttributedString(localized: "^[\(waiting) workout](inflect: true) since")))
                    .foregroundStyle(RookColor.secondary)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityIdentifier("backup-last")
    }

    private var date: String {
        guard let last else { return String(localized: "None yet") }
        let day = Date(timeIntervalSince1970: Double(last.ms) / 1_000).formatted(date: .abbreviated, time: .omitted)
        return last.kind == .restored ? String(localized: "Restored \(day)") : day
    }
}
