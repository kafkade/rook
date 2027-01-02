import XCTest

/// Xcode's accessibility audit (the checks of Accessibility Inspector: element descriptions,
/// contrast, hit regions, clipped text, Dynamic Type, traits) on the screens spec 002 added or
/// changed (History, the workout detail, the history editor, and the delete and discard
/// confirmations) and spec 003 added (barbell rows' plate lines, the plate calculator, and
/// Plates and bars), spec 004 added (generated warm-up rows and Settings → Warm-ups), and spec
/// 005 added (record lines and records), and spec 006 added (the Progress list and the exercise
/// page), and spec 007 added (folders on Routines, Organize, and the folder name sheet), and spec 011
/// added (the unencrypted export screen and its warning), and spec 012 added (the Strong import
/// preview, Imported history, and the removal confirmation), at the default
/// and the largest accessibility text size. Modeled on toku's
/// `AccessibilityUITests`. Issues that come from system controls are allowed one by one in
/// `isSystemIssue`, each with its reason; anything else fails with the element and the issue.
///
/// Its verdicts vary from run to run, so CI runs it nightly and by hand, never to decide on a pull
/// request (docs/ci.md). Locally: `bash scripts/check-accessibility.sh`.
final class AccessibilityUITests: XCTestCase {
    private var app: XCUIApplication!
    /// Whether this run uses the largest accessibility text size.
    private var largestText = false

    override func setUpWithError() throws {
        continueAfterFailure = true
    }

    override func tearDownWithError() throws {
        app?.terminate()
    }

    @MainActor
    func testHistoryEditingScreensPassTheAccessibilityAudit() throws {
        try auditHistoryScreens(largestText: false)
    }

    /// The same screens at the largest accessibility text size: text reflows instead of being
    /// clipped, and controls stay reachable.
    @MainActor
    func testHistoryEditingScreensAtAccessibilityTextSize() throws {
        try auditHistoryScreens(largestText: true)
    }

    @MainActor
    func testPlateCalculatorScreensPassTheAccessibilityAudit() throws {
        try auditPlateScreens(largestText: false)
    }

    @MainActor
    func testPlateCalculatorScreensAtAccessibilityTextSize() throws {
        try auditPlateScreens(largestText: true)
    }

    @MainActor
    func testWarmUpScreensPassTheAccessibilityAudit() throws {
        try auditWarmupScreens(largestText: false)
    }

    @MainActor
    func testWarmUpScreensAtAccessibilityTextSize() throws {
        try auditWarmupScreens(largestText: true)
    }

    @MainActor
    func testRecordScreensPassTheAccessibilityAudit() throws {
        try auditRecordScreens(largestText: false)
    }

    @MainActor
    func testRecordScreensAtAccessibilityTextSize() throws {
        try auditRecordScreens(largestText: true)
    }

    @MainActor
    func testRoutineOrganizationScreensPassTheAccessibilityAudit() throws {
        try auditRoutineOrganization(largestText: false)
    }

    @MainActor
    func testRoutineOrganizationScreensAtAccessibilityTextSize() throws {
        try auditRoutineOrganization(largestText: true)
    }

    @MainActor
    func testUnencryptedExportScreensPassTheAccessibilityAudit() throws {
        try auditUnencryptedExport(largestText: false)
    }

    @MainActor
    func testUnencryptedExportScreensAtAccessibilityTextSize() throws {
        try auditUnencryptedExport(largestText: true)
    }

    @MainActor
    func testBackupSettingsPassTheAccessibilityAudit() throws {
        try auditBackupSettings(largestText: false)
    }

    @MainActor
    func testBackupSettingsAtAccessibilityTextSize() throws {
        try auditBackupSettings(largestText: true)
    }

    /// Settings' Backups section with reminders on and notifications denied, so every row shows
    /// (spec 015, contracts/settings-backups.md).
    @MainActor
    private func auditBackupSettings(largestText: Bool) throws {
        self.largestText = largestText
        launch(fixture: "history-correction", largestText: largestText, notifications: "denied")
        let settings = app.tabBars.buttons["Settings"]
        try waitFor(settings, timeout: 30)
        settings.tap()
        let toggle = app.switches["backup-reminders"]
        try scrollTo(toggle)
        try raiseAboveTabBar(toggle)
        toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
        let status = app.descendants(matching: .any)["backup-reminders-status"]
        try scrollTo(status)
        try raiseAboveTabBar(status)
        try audit("backups with reminders on")
    }

    @MainActor
    func testStrongImportScreensPassTheAccessibilityAudit() throws {
        try auditStrongImport(largestText: false)
    }

    @MainActor
    func testStrongImportScreensAtAccessibilityTextSize() throws {
        try auditStrongImport(largestText: true)
    }

    // MARK: - Screens

    /// The Strong import preview with units, exercises and problems, Imported history, and the
    /// removal confirmation (spec 012). The synthetic file stands in for the system picker.
    @MainActor
    private func auditStrongImport(largestText: Bool) throws {
        self.largestText = largestText
        let file = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("crates/rook-core/tests/fixtures/strong/bad-rows.csv")
        launch(fixture: "history-correction", largestText: largestText, importFile: file.path)
        let settings = app.tabBars.buttons["Settings"]
        try waitFor(settings, timeout: 30)
        settings.tap()
        let entry = app.buttons["import-workouts"]
        try scrollTo(entry)
        try raiseAboveTabBar(entry)
        entry.tap()
        let choose = app.buttons["import-choose"]
        try scrollTo(choose)
        try audit("Strong import start")
        choose.tap()
        // The toolbar's Cancel is always on screen; the lazy list may open scrolled past "Found".
        try waitFor(app.buttons["import-cancel"], timeout: 20)
        try audit("Strong import preview")
        // The list is lazy: the Import button exists only once scrolled to, and at the largest
        // text size the preview is longer than one scrollTo reaches.
        let confirm = app.buttons["import-confirm"]
        for _ in 0..<12 where !(confirm.exists && confirm.isHittable) { app.swipeUp() }
        try scrollTo(confirm)
        try audit("Strong import preview, problems")
        // The audit may scroll the lazy list; bring the button back before tapping it.
        for _ in 0..<12 where !(confirm.exists && confirm.isHittable) { app.swipeUp() }
        try scrollTo(confirm)
        confirm.tap()
        let done = app.alerts["Import complete"]
        try waitFor(done, timeout: 20)
        done.buttons["OK"].tap()
        let list = app.buttons["import-batches"]
        try scrollTo(list)
        try raiseAboveTabBar(list)
        list.tap()
        let remove = app.buttons["import-remove-0"]
        try waitFor(remove)
        try audit("Imported history")
        remove.tap()
        let item = app.buttons["Remove Import"]
        try waitFor(item)
        item.tap()
        try waitFor(app.buttons.matching(identifier: "import-remove-confirm").firstMatch)
        try audit("Remove import confirmation")
    }

    @MainActor
    private func auditUnencryptedExport(largestText: Bool) throws {
        self.largestText = largestText
        launch(fixture: "history-correction", largestText: largestText)
        let settings = app.tabBars.buttons["Settings"]
        try waitFor(settings, timeout: 30)
        settings.tap()
        let entry = app.buttons["export-data"]
        try scrollTo(entry)
        try raiseAboveTabBar(entry)
        entry.tap()
        // Audited from the top, as it opens: scrolled, the long footers pass under the bars.
        let json = app.buttons.matching(NSPredicate(format: "label == %@", "JSON archive")).firstMatch
        try waitFor(json)
        try audit("unencrypted export, CSV")
        json.tap()
        try audit("unencrypted export, JSON")
        let start = app.buttons["export-start"]
        try scrollTo(start)
        start.tap()
        try waitFor(app.alerts["This file isn't encrypted"])
        try audit("unencrypted export warning")
    }

    /// Routines with folders, a collapsed one included, then Organize and the folder name sheet.
    @MainActor
    private func auditRoutineOrganization(largestText: Bool) throws {
        self.largestText = largestText
        launch(fixture: "routine-folders", largestText: largestText)
        let heading = app.buttons.matching(NSPredicate(format: "identifier == %@ AND label BEGINSWITH %@", "folder-heading", "Strength block")).firstMatch
        try waitFor(heading, timeout: 30)
        try audit("routines with folders")
        heading.tap()
        let travel = app.buttons.matching(NSPredicate(format: "identifier == %@ AND label BEGINSWITH %@", "folder-heading", "Travel")).firstMatch
        try scrollTo(travel)
        try raiseAboveTabBar(travel)
        try audit("routines with a collapsed folder")
        app.buttons["organize-routines"].tap()
        try waitFor(app.buttons["organize-done"])
        try audit("organize")
        app.buttons["new-folder"].tap()
        try waitFor(app.textFields["folder-name"])
        try audit("folder name")
    }

    @MainActor
    private func auditRecordScreens(largestText: Bool) throws {
        self.largestText = largestText
        launch(fixture: "records-history", largestText: largestText)
        let resume = app.buttons["resume-workout"]
        try waitFor(resume, timeout: 30)
        resume.tap()
        let complete = app.buttons["complete-0-1"]
        try scrollTo(complete)
        complete.tap()
        // Rest starts on completion; skip it so its controls aren't audited under the navigation bar.
        let skip = app.buttons["skip-rest"]
        // The rest block is the list's first section; at large sizes it may be scrolled away.
        for _ in 0..<6 where !(skip.exists && skip.isHittable) {
            app.swipeDown()
            RunLoop.current.run(until: Date().addingTimeInterval(0.5))
        }
        try waitFor(skip)
        skip.tap()
        try waitForGone(skip)
        let recorded = app.buttons.matching(NSPredicate(format: "identifier == %@ AND value CONTAINS %@", "complete-0-1", "Record:")).firstMatch
        try scrollTo(recorded)
        try audit("workout with a record")

        app.buttons["finish-workout"].tap()
        let history = app.tabBars.buttons["History"]
        try waitFor(history)
        history.tap()
        let session = app.staticTexts.matching(NSPredicate(format: "label == %@", "Squat day")).firstMatch
        try waitFor(session)
        session.tap()
        let marked = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", "Record: Heaviest weight")).firstMatch
        try scrollTo(marked)
        try raiseAboveTabBar(marked)
        try audit("history detail with a record")

        app.tabBars.buttons["Progress"].tap()
        let exercise = app.buttons["progress-rook:barbell-back-squat-weightReps"]
        try scrollTo(exercise)
        try raiseAboveTabBar(exercise)
        try audit("progress list")
        exercise.tap()
        let chart = app.descendants(matching: .any)["progress-chart"]
        try waitFor(chart)
        try audit("exercise page, chart")
        let heaviest = app.descendants(matching: .any)["record-heaviestWeight"]
        try scrollTo(heaviest)
        try audit("exercise page, records")
        try scrollTo(app.descendants(matching: .any)["reps-at-1"])
        try audit("exercise page, most reps")
        let workout = app.buttons["session-0"]
        try scrollTo(workout)
        try raiseAboveTabBar(workout)
        try audit("exercise page, workouts")
    }

    @MainActor
    private func auditWarmupScreens(largestText: Bool) throws {
        self.largestText = largestText
        launch(fixture: "warmup-workout", largestText: largestText)
        let resume = app.buttons["resume-workout"]
        try waitFor(resume, timeout: 30)
        resume.tap()
        let actions = app.buttons["exercise-actions-0"]
        try scrollTo(actions)
        actions.tap()
        let add = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Add warm-ups")).firstMatch
        try waitFor(add)
        // Menu items accept taps only once the menu finishes opening.
        for _ in 0..<25 where add.exists {
            if add.isHittable { add.tap() } else { RunLoop.current.run(until: Date().addingTimeInterval(0.2)) }
        }
        // The first warm-up is near the top at every size; later rows may be below the fold.
        try waitFor(app.buttons.matching(NSPredicate(format: "identifier == %@ AND label == %@", "set-kind-0-0", "Set 1, Warm-up")).firstMatch)
        try scrollTo(app.buttons["set-kind-0-0"])
        try audit("workout with warm-ups")

        app.buttons["Close"].tap()
        app.tabBars.buttons["Settings"].tap()
        let link = app.buttons["warmup-scheme"]
        try scrollTo(link)
        link.tap()
        try waitFor(app.buttons["warmup-step-0-load"])
        try audit("warm-up scheme")
    }

    /// The workout screen is audited at its top and, scrolled, at its end, so rows below the
    /// fold are audited where they show.
    @MainActor
    private func auditPlateScreens(largestText: Bool) throws {
        self.largestText = largestText
        launch(fixture: "plates", largestText: largestText)
        let resume = app.buttons["resume-workout"]
        try waitFor(resume, timeout: 30)
        resume.tap()
        // The first row's line is near the top at every size; the sheet's own target field
        // reaches the unreachable state without scrolling long accessibility-size rows.
        let line = app.buttons["plate-summary-0-0"]
        try scrollTo(line)
        line.tap()
        try waitFor(app.descendants(matching: .any)["plates-result"])
        try audit("plate calculator")

        let target = app.textFields["plates-target"]
        target.tap()
        target.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 2) + "141")
        try waitFor(app.descendants(matching: .any)["plates-unreachable"])
        app.buttons["keyboard-done"].tap()
        try waitForGone(app.keyboards.firstMatch)
        try audit("plate calculator, unreachable")
        let edit = app.buttons["edit-plates-and-bars"]
        try scrollTo(edit)
        edit.tap()
        try waitFor(app.steppers["plate-count-25"])
        try audit("plates and bars")
        app.navigationBars["Plates and bars"].buttons.element(boundBy: 0).tap()
        try waitFor(app.buttons["plates-done"])
        app.buttons["plates-done"].tap()
        try waitForGone(app.buttons["plates-done"])

        try scrollTo(app.buttons["plate-summary-0-0"])
        try audit("workout with plate lines")
        try scrollTo(app.buttons["Add set"])
        try audit("workout with plate lines, end")
    }

    @MainActor
    private func auditHistoryScreens(largestText: Bool) throws {
        self.largestText = largestText
        // A never-edited workout: History, its detail, the editor, and deleting.
        launch(fixture: "history-correction", largestText: largestText)
        let history = app.tabBars.buttons["History"]
        try waitFor(history, timeout: 30)
        history.tap()
        let row = app.staticTexts["Synthetic correction"]
        try waitFor(row)
        try audit("history")

        row.tap()
        let edit = app.buttons["edit-history-workout"]
        try waitFor(edit)
        try audit("workout detail")

        edit.tap()
        try waitFor(app.buttons["history-save"])
        try audit("history editor")
        // At the largest text size the set rows start below the timing section.
        try scrollTo(app.textFields["history-weight-0-0"])
        try audit("history editor, set rows")
        app.buttons["history-cancel"].tap()
        try waitForGone(app.buttons["history-save"])

        app.navigationBars.buttons.element(boundBy: 0).tap()
        try waitFor(row)
        row.swipeLeft()
        let delete = app.buttons.matching(NSPredicate(format: "label == %@", "Delete")).firstMatch
        try waitFor(delete)
        delete.tap()
        let alert = app.alerts["Delete this workout?"]
        try waitFor(alert)
        try audit("delete confirmation")
        alert.buttons["Cancel"].tap()
        try waitForGone(alert)
        app.terminate()

        // An edited workout with timing: the Edited row, pause rows, and discarding changes.
        launch(fixture: "history-long-session", largestText: largestText)
        try waitFor(history, timeout: 30)
        history.tap()
        try waitFor(row)
        row.tap()
        try waitFor(app.descendants(matching: .any)["history-edited"])
        try audit("edited workout detail")

        edit.tap()
        let addPause = app.buttons["history-add-pause"]
        try waitFor(addPause)
        addPause.tap()
        try waitFor(app.descendants(matching: .any)["history-pause-0"])
        try audit("history editor with a pause")

        app.buttons["history-cancel"].tap()
        let discard = app.buttons.matching(NSPredicate(format: "label == %@", "Discard changes")).firstMatch
        try waitFor(discard)
        try audit("discard confirmation")
        discard.tap()
        try waitForGone(app.buttons["history-save"])
    }

    @MainActor
    private func launch(
        fixture: String, largestText: Bool, importFile: String? = nil, notifications: String? = nil
    ) {
        app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_FIXTURE"] = fixture
        if let importFile { app.launchEnvironment["ROOK_TEST_IMPORT_FILE"] = importFile }
        if let notifications { app.launchEnvironment["ROOK_TEST_NOTIFICATIONS"] = notifications }
        app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
        if largestText {
            app.launchArguments += [
                "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL",
            ]
        }
        app.launch()
    }

    @MainActor
    private func waitFor(_ element: XCUIElement, timeout: TimeInterval = 10,
                         file: StaticString = #filePath, line: UInt = #line) throws {
        let deadline = Date().addingTimeInterval(timeout)
        while !element.exists {
            guard Date() < deadline else {
                attachTree()
                XCTFail("Not found: \(element)", file: file, line: line)
                throw NavigationFailure()
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
    }

    /// Scrolls the list until `element` is on screen.
    @MainActor
    private func scrollTo(_ element: XCUIElement, file: StaticString = #filePath, line: UInt = #line) throws {
        for _ in 0..<8 where !(element.exists && element.isHittable) {
            app.swipeUp()
            RunLoop.current.run(until: Date().addingTimeInterval(0.5))
        }
        try waitFor(element, file: file, line: line)
    }

    /// Drags a found element up from under the tab bar's glass, so the audit sees it in full.
    @MainActor
    private func raiseAboveTabBar(_ element: XCUIElement) throws {
        let tabBar = app.tabBars.firstMatch
        guard tabBar.exists else { return }
        let overlap = element.frame.maxY - (tabBar.frame.minY - 24)
        guard overlap > 0 else { return }
        let start = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.6))
        start.press(forDuration: 0.1, thenDragTo: start.withOffset(CGVector(dx: 0, dy: -overlap)))
        RunLoop.current.run(until: Date().addingTimeInterval(0.5))
        try waitFor(element)
    }

    @MainActor
    private func waitForGone(_ element: XCUIElement, timeout: TimeInterval = 10,
                             file: StaticString = #filePath, line: UInt = #line) throws {
        let deadline = Date().addingTimeInterval(timeout)
        while element.exists {
            guard Date() < deadline else {
                XCTFail("Still on screen: \(element)", file: file, line: line)
                throw NavigationFailure()
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
    }

    @MainActor
    private func attachTree() {
        let tree = XCTAttachment(string: app.debugDescription)
        tree.name = "accessibility tree"
        tree.lifetime = .keepAlways
        add(tree)
    }

    // MARK: - Audit

    @MainActor
    private func audit(_ screen: String, file: StaticString = #filePath, line: UInt = #line) throws {
        // Let presentations and lists settle, so the audit sees still content.
        Thread.sleep(forTimeInterval: 1.5)
        let shot = XCTAttachment(screenshot: app.screenshot())
        shot.name = "\(screen) screenshot"
        shot.lifetime = .keepAlways
        add(shot)
        var found: [String] = []
        var skipped: [String] = []
        let tabBar = app.tabBars.firstMatch.exists ? app.tabBars.firstMatch.frame : CGRect.null
        // Every bar: with a sheet up, the screen behind it has one too.
        let navigationBars = app.navigationBars.allElementsBoundByIndex.filter(\.exists).map(\.frame)
        let keyboard = app.keyboards.firstMatch.exists ? app.keyboards.firstMatch.frame : CGRect.null
        let window = app.windows.firstMatch.exists ? app.windows.firstMatch.frame : CGRect.null
        // System alerts and confirmation dialogs on screen.
        let dialogs = (app.alerts.allElementsBoundByIndex + app.sheets.allElementsBoundByIndex)
            .filter(\.exists).map(\.frame)
        let largestText = self.largestText
        var toMeasure: [(XCUIElement, AuditElement, String)] = []
        try app.performAccessibilityAudit(for: .all) { issue in
            let element = issue.element.map(AuditElement.init)
            // Content scrolled outside the window can't be measured; it's audited where it shows.
            if Self.measuresPixels(issue.auditType), let element,
               !window.isNull, !window.contains(element.frame) {
                skipped.append("off-screen \(issue.auditType.rawValue): \(issue.compactDescription)")
                return true
            }
            // Content under the keyboard scrolls into view when needed.
            if Self.measuresPixels(issue.auditType), let element,
               !keyboard.isNull, keyboard.intersects(element.frame) {
                skipped.append("under the keyboard \(issue.compactDescription)")
                return true
            }
            if Self.isSystemIssue(
                issue.auditType, element: element, tabBar: tabBar, navigationBars: navigationBars,
                dialogs: dialogs, largestText: largestText
            ) || Self.isDefaultSizeNoise(issue.auditType, element: element, largestText: largestText) {
                let described = element.map(Self.describe) ?? "no element"
                skipped.append("\(issue.auditType.rawValue): \(issue.compactDescription) — \(described)")
                return true
            }
            // The simulator audit's contrast verdicts vary from run to run (toku saw the same):
            // the text's own pixels decide.
            if issue.auditType == .contrast, let element, let onScreen = issue.element,
               [.staticText, .button].contains(element.elementType) {
                toMeasure.append((onScreen, element, issue.compactDescription))
                return true
            }
            found.append("\(issue.auditType): \(issue.compactDescription) — \(element.map(Self.describe) ?? "no element")")
            return true
        }
        for (onScreen, element, description) in toMeasure {
            let ratio = Self.measuredContrast(of: onScreen)
            let measured = ratio.map { String(format: "%.1f:1", $0) } ?? "unmeasured"
            if let ratio, ratio >= 4.5 {
                skipped.append("measured \(measured) in its screenshot: \(description)")
            } else {
                found.append("contrast \(measured) (measured in its screenshot): \(description) — "
                    + "'\(element.label)' at \(element.frame)")
            }
        }
        if !skipped.isEmpty {
            let note = XCTAttachment(string: skipped.joined(separator: "\n"))
            note.name = "\(screen): allowed audit issues"
            note.lifetime = .keepAlways
            add(note)
        }
        if !found.isEmpty {
            // For scripts/run-audits.py.
            for finding in found {
                print("AUDIT FINDING: \(screen): \(finding.replacingOccurrences(of: "\n", with: " "))")
            }
            attachTree()
            XCTFail("\(screen): \(found.count) accessibility issues\n" + found.joined(separator: "\n"),
                    file: file, line: line)
        }
    }

    /// The contrast of an element's text as drawn: its most common colour is the background,
    /// and the pixel farthest from it in luminance is the text (WCAG relative luminance).
    @MainActor
    private static func measuredContrast(of element: XCUIElement) -> Double? {
        guard element.exists, let image = element.screenshot().image.cgImage,
              let sRGB = CGColorSpace(name: CGColorSpace.sRGB) else { return nil }
        let width = image.width, height = image.height
        var pixels = [UInt8](repeating: 0, count: width * height * 4)
        let drawn = pixels.withUnsafeMutableBytes { buffer -> Bool in
            guard let context = CGContext(
                data: buffer.baseAddress, width: width, height: height, bitsPerComponent: 8,
                bytesPerRow: width * 4, space: sRGB, bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue
            ) else { return false }
            context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
            return true
        }
        guard drawn else { return nil }
        func luminance(_ rgb: Int) -> Double {
            func channel(_ byte: Int) -> Double {
                let v = Double(byte) / 255
                return v <= 0.03928 ? v / 12.92 : pow((v + 0.055) / 1.055, 2.4)
            }
            return 0.2126 * channel(rgb >> 16 & 0xFF) + 0.7152 * channel(rgb >> 8 & 0xFF)
                + 0.0722 * channel(rgb & 0xFF)
        }
        var counts: [Int: Int] = [:]
        for offset in stride(from: 0, to: pixels.count, by: 4) {
            let rgb = Int(pixels[offset]) << 16 | Int(pixels[offset + 1]) << 8 | Int(pixels[offset + 2])
            counts[rgb, default: 0] += 1
        }
        guard let background = counts.max(by: { $0.value < $1.value })?.key else { return nil }
        let backgroundLuminance = luminance(background)
        return counts.keys.map { luminance($0) }.map {
            (max($0, backgroundLuminance) + 0.05) / (min($0, backgroundLuminance) + 0.05)
        }.max()
    }

    /// Audits that read pixels, which content outside the window doesn't have.
    private static func measuresPixels(_ type: XCUIAccessibilityAuditType) -> Bool {
        [.contrast, .textClipped].contains(type)
    }

    @MainActor
    private static func describe(_ e: AuditElement) -> String {
        "\(e.elementType.rawValue) '\(e.identifier)' '\(e.label)' '\(e.value as? String ?? "")' at \(e.frame)"
    }

    /// Reports at the default text size that the screens contradict (checked in this run's
    /// screenshots, 2026-12-11). Dynamic Type support is what the largest-size test checks: it
    /// renders and audits the same screens at the largest size, where this text scales and
    /// reflows, and passes. At the default size the audit still reports section headers,
    /// footers, and row labels as partly unscalable, a verdict that varies by run (toku saw the
    /// same). Likewise "Text clipped" on static text at the default size is the audit's
    /// prediction that it "may be clipped at larger Dynamic Type sizes": the largest-size run
    /// renders that size and audits it. Seen on "Add pause", "Add set", "Add exercise", and the
    /// exercise rest footer, all drawn in full at XXXL and at the largest size (2026-12-16).
    /// Text fields are still enforced: their predicted clipping was real (reps placeholders).
    /// Dynamic Type reports without an element come from list rows below the fold; the same
    /// screen passes with them scrolled into view and at the largest size.
    @MainActor
    private static func isDefaultSizeNoise(
        _ auditType: XCUIAccessibilityAuditType, element: AuditElement?, largestText: Bool
    ) -> Bool {
        if !largestText, element == nil, auditType == .dynamicType { return true }
        guard !largestText, let element, element.elementType == .staticText else { return false }
        return [.dynamicType, .textClipped].contains(auditType)
    }

    /// Issues that belong to system-drawn controls, not to the app. Keep this list short and
    /// explain each entry.
    @MainActor
    private static func isSystemIssue(
        _ auditType: XCUIAccessibilityAuditType, element: AuditElement?, tabBar: CGRect,
        navigationBars: [CGRect], dialogs: [CGRect], largestText: Bool = false
    ) -> Bool {
        guard let element else {
            // Contrast and clipping the audit can't resolve to an element: on iOS 26 that is
            // content scrolled under the Liquid Glass tab bar. Logged, not failed.
            if [.contrast, .textClipped].contains(auditType) { return true }
            // Progress's footer fading under the tab bar intermittently came back as
            // "potentially inaccessible text" with no element (2026-12-23, spec 005; the
            // screenshot shows only that footer beneath the glass). Still logged.
            if auditType == .elementDetection, !tabBar.isNull { return true }
            // At the largest text size the top of the Strong import preview (spec 012) came back
            // as "Dynamic Type font sizes are unsupported" with no element in three runs, while
            // the same screen scrolled by one swipe passed: the finding follows the section
            // header under the glass, not the app's text (2026-12-31). Still logged.
            if auditType == .dynamicType, largestText, !tabBar.isNull { return true }
            // With a system alert or confirmation dialog up, the screen behind it is
            // deliberately out of reach (it's audited on its own); the audit reports its text as
            // "potentially inaccessible" and the dialog's own text scaling without an element.
            return !dialogs.isEmpty && [.elementDetection, .dynamicType].contains(auditType)
        }
        // A system alert or confirmation dialog draws and sizes its own title and message.
        if [.dynamicType, .textClipped].contains(auditType),
           dialogs.contains(where: { $0.insetBy(dx: -1, dy: -1).contains(element.frame) }) {
            return true
        }
        // The inline navigation title is the system's: it truncates long titles to fit the
        // bar beside its buttons (the full title is the History row the user tapped).
        if [.dynamicType, .textClipped].contains(auditType), element.elementType == .staticText,
           navigationBars.contains(where: { $0.insetBy(dx: -1, dy: -1).contains(element.frame) }) {
            return true
        }
        // A sheet's Cancel and Save are system bar buttons on the navigation bar's glass; the
        // bar sizes them itself and doesn't grow them past its height.
        if [.contrast, .dynamicType, .textClipped].contains(auditType),
           element.elementType == .button,
           navigationBars.contains(where: { $0.insetBy(dx: -1, dy: -1).contains(element.frame) }) {
            return true
        }
        // The same scroll edge effect fades list content scrolled up under the navigation bar.
        if [.contrast, .dynamicType, .textClipped].contains(auditType),
           navigationBars.contains(where: { element.frame.minY < $0.maxY && element.frame.maxY > $0.minY }) {
            return true
        }
        // iOS 26 fades content scrolling under the Liquid Glass tab bar (the scroll edge
        // effect), so text passing beneath it measures low contrast or partly hidden.
        if [.contrast, .dynamicType, .textClipped].contains(auditType),
           !tabBar.isNull, element.frame.maxY > tabBar.minY - 40 {
            return true
        }
        return false
    }
}

/// Stops a test whose navigation failed; the failure itself is already recorded.
private struct NavigationFailure: Error {}

/// An audit issue's element, each attribute read from the app at most once: every read on an
/// `XCUIElement` is a query to the app.
@MainActor
private final class AuditElement {
    private let element: XCUIElement
    init(_ element: XCUIElement) { self.element = element }
    lazy var frame: CGRect = element.frame
    lazy var elementType: XCUIElement.ElementType = element.elementType
    lazy var identifier: String = element.identifier
    lazy var label: String = element.label
    lazy var value: Any? = element.value
}
