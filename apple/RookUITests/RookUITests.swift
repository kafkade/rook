import XCTest

final class RookUITests: XCTestCase {
    // One test per boundary: each scenario needs two cold launches, so a single
    // loop over every boundary exceeds the per-test execution allowance on CI.
    @MainActor
    func testInterruptedRestoreAfterMetadataWriteRequiresRetry() throws {
        try assertInterruptedRestore(at: "metadata.afterWrite", committed: false)
    }

    @MainActor
    func testInterruptedRestoreAfterMetadataSyncRequiresRetry() throws {
        try assertInterruptedRestore(at: "metadata.afterSync", committed: false)
    }

    @MainActor
    func testInterruptedRestoreAfterPrepareRequiresRetry() throws {
        try assertInterruptedRestore(at: "restore.afterPrepare", committed: false)
    }

    @MainActor
    func testInterruptedRestoreAfterKeySaveRequiresRetry() throws {
        try assertInterruptedRestore(at: "key.afterSave", committed: false)
    }

    @MainActor
    func testInterruptedRestoreBeforeSelectorActivationRequiresRetry() throws {
        try assertInterruptedRestore(at: "selector.beforeActivate", committed: false)
    }

    @MainActor
    func testInterruptedRestoreAfterSelectorRenameOpensCommittedStore() throws {
        try assertInterruptedRestore(at: "selector.afterRename", committed: true)
    }

    @MainActor
    func testInterruptedRestoreAfterReopenOpensCommittedStore() throws {
        try assertInterruptedRestore(at: "restore.afterReopen", committed: true)
    }

    @MainActor
    func testInterruptedRestoreAfterTransactionCommitOpensCommittedStore() throws {
        try assertInterruptedRestore(at: "restore.afterCommit", committed: true, transaction: true)
    }

    @MainActor
    private func assertInterruptedRestore(at boundary: String, committed: Bool, transaction: Bool = false) throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_RESTORE_TEST_RUN"] = "true"
        app.launchEnvironment["ROOK_RESTORE_TEST_BOUNDARY"] = boundary
        app.launchEnvironment["ROOK_RESTORE_TEST_MODE"] = transaction ? "transaction" : "generation"
        app.launch()
        XCTAssertTrue(app.staticTexts["recovery-test-boundary"].waitForExistence(timeout: 20), "Boundary was not reached: \(boundary)")
        app.terminate()
        app.launchEnvironment.removeValue(forKey: "ROOK_RESTORE_TEST_RUN")
        app.launchEnvironment.removeValue(forKey: "ROOK_RESTORE_TEST_BOUNDARY")
        app.launch()
        if committed {
            XCTAssertTrue(app.staticTexts["Synthetic restored"].waitForExistence(timeout: 20), "Committed store did not reopen at \(boundary)")
        } else {
            XCTAssertTrue(app.buttons["Restore a backup"].waitForExistence(timeout: 20), "Interrupted recovery did not require retry at \(boundary)")
            XCTAssertFalse(app.buttons["add-example"].exists, "Recovery silently initialized an empty store")
        }
        app.terminate()
    }

    @MainActor
    func testExampleWorkoutPersistsAndFinishesIntoHistory() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        let example = app.buttons["add-example"]
        XCTAssertTrue(example.waitForExistence(timeout: 20))
        example.tap()
        let start = app.buttons["start-workout"]
        XCTAssertTrue(start.waitForExistence(timeout: 10))
        start.tap()
        let complete = app.buttons["complete-0-0"]
        XCTAssertTrue(complete.waitForExistence(timeout: 10))
        complete.tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].waitForExistence(timeout: 10))
        app.terminate()
        app.launch()
        let resume = app.buttons["resume-workout"]
        XCTAssertTrue(resume.waitForExistence(timeout: 20))
        resume.tap()
        XCTAssertTrue(app.buttons["complete-0-0"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.buttons["complete-0-0"].value as? String, "Completed")
        app.buttons["finish-workout"].tap()
        XCTAssertTrue(app.tabBars.buttons["History"].waitForExistence(timeout: 10))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Upper body"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "1 sets")).firstMatch.exists)
    }

    @MainActor
    func testEmptyFirstRunHasNoFabricatedHistory() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["add-example"].waitForExistence(timeout: 20))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Your story starts with a session"].exists)
        app.tabBars.buttons["Progress"].tap()
        XCTAssertTrue(app.staticTexts["Progress needs a starting point"].exists)
    }

    @MainActor
    func testInvalidRoutineShowsAnActionableErrorAboveTheEditor() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].waitForExistence(timeout: 20))
        app.buttons["create-first-routine"].tap()
        XCTAssertTrue(app.buttons["save-routine"].waitForExistence(timeout: 10))
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.alerts.firstMatch.waitForExistence(timeout: 10))
    }

    @MainActor
    func testLibraryPickerSearchesAliasesAndLinksAnExercise() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].waitForExistence(timeout: 20))
        app.buttons["create-first-routine"].tap()
        let name = app.textFields["routine-name"]
        XCTAssertTrue(name.waitForExistence(timeout: 10))
        name.tap()
        name.typeText("Synthetic library")
        app.buttons["choose-exercise"].firstMatch.tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 10))
        search.tap()
        search.typeText("OHP")
        let option = app.buttons["exercise-option-rook:overhead-press"]
        XCTAssertTrue(option.waitForExistence(timeout: 10))
        option.tap()
        let exercise = app.textFields["exercise-name"].firstMatch
        XCTAssertTrue(exercise.waitForExistence(timeout: 10))
        XCTAssertEqual(exercise.value as? String, "Overhead press")
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic library"].waitForExistence(timeout: 10))
    }

    @MainActor
    func testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].waitForExistence(timeout: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.waitForExistence(timeout: 10))
        routineName.tap()
        routineName.typeText("Synthetic tidy")
        app.buttons["choose-exercise"].firstMatch.tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 10))
        search.tap()
        search.typeText("Synthetic sled")
        app.buttons["create-exercise"].tap()
        XCTAssertTrue(app.buttons["save-exercise"].waitForExistence(timeout: 10))
        app.buttons["save-exercise"].tap()
        XCTAssertTrue(app.textFields["exercise-name"].firstMatch.waitForExistence(timeout: 10))
        XCTAssertEqual(app.textFields["exercise-name"].firstMatch.value as? String, "Synthetic sled")
        app.buttons["save-routine"].tap()

        XCTAssertTrue(app.buttons["start-workout"].waitForExistence(timeout: 10))
        app.buttons["start-workout"].tap()
        XCTAssertTrue(app.buttons["complete-0-0"].waitForExistence(timeout: 10))
        app.buttons["complete-0-0"].tap()
        app.buttons["finish-workout"].tap()

        XCTAssertTrue(app.tabBars.buttons["Settings"].waitForExistence(timeout: 10))
        app.tabBars.buttons["Settings"].tap()
        reveal(app.buttons["manage-exercises"], in: app)
        app.buttons["manage-exercises"].tap()
        XCTAssertTrue(app.buttons["new-exercise"].waitForExistence(timeout: 10))
        app.buttons["new-exercise"].tap()
        let editorName = app.textFields["exercise-editor-name"]
        XCTAssertTrue(editorName.waitForExistence(timeout: 10))
        editorName.tap()
        editorName.typeText("Synthetic sled push")
        app.buttons["save-exercise"].tap()

        let sled = app.descendants(matching: .any)["exercise-row-Synthetic sled"].firstMatch
        let push = app.descendants(matching: .any)["exercise-row-Synthetic sled push"].firstMatch
        XCTAssertTrue(push.waitForExistence(timeout: 10))
        app.buttons["edit-exercises"].tap()
        sled.tap()
        push.tap()
        XCTAssertEqual(app.buttons["merge-selected"].label, "Merge 2…")
        app.buttons["merge-selected"].tap()
        let keep = app.buttons["merge-keep-Synthetic sled push"]
        XCTAssertTrue(keep.waitForExistence(timeout: 10))
        keep.tap()
        XCTAssertTrue(app.staticTexts["What moves"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.buttons["merge-backup"].exists, "A backup is recommended before merging")
        reveal(app.buttons["confirm-merge"], in: app)
        app.buttons["confirm-merge"].tap()
        let confirm = app.sheets.buttons["Merge"].exists ? app.sheets.buttons["Merge"] : app.buttons["Merge"].firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 10))
        confirm.tap()
        XCTAssertTrue(push.waitForExistence(timeout: 10))
        XCTAssertFalse(sled.exists, "The merged exercise is removed")

        app.buttons["edit-exercises"].tap()
        push.tap()
        XCTAssertTrue(app.buttons["archive-selected"].isEnabled)
        app.buttons["archive-selected"].tap()
        XCTAssertTrue(app.buttons["Restore Synthetic sled push"].waitForExistence(timeout: 10))

        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic tidy"].waitForExistence(timeout: 10))
        app.staticTexts["Synthetic tidy"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic sled"].waitForExistence(timeout: 10), "History keeps the performed name")
    }

    @MainActor
    func testMergingFromAnOpenRoutineEditorKeepsItsEntryLinked() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].waitForExistence(timeout: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.waitForExistence(timeout: 10))
        routineName.tap()
        routineName.typeText("Synthetic open")
        // Create both exercises from the editor's picker; the last one created stays linked.
        // (Settings creation is covered by testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept.)
        for name in ["Synthetic curl new", "Synthetic curl old"] {
            app.buttons["choose-exercise"].firstMatch.tap()
            searchPicker(app, for: name)
            app.buttons["create-exercise"].tap()
            XCTAssertTrue(app.buttons["save-exercise"].waitForExistence(timeout: 10))
            app.buttons["save-exercise"].tap()
        }
        let old = NSPredicate(format: "label BEGINSWITH %@", "Synthetic curl old")
        XCTAssertTrue(app.textFields["exercise-name"].firstMatch.waitForExistence(timeout: 10))
        XCTAssertEqual(app.textFields["exercise-name"].firstMatch.value as? String, "Synthetic curl old")

        app.buttons["choose-exercise"].firstMatch.tap()
        searchPicker(app, for: "Synthetic curl old")
        let row = app.buttons.matching(old).firstMatch
        XCTAssertTrue(row.waitForExistence(timeout: 10))
        row.swipeLeft()
        app.buttons["Edit"].firstMatch.tap()
        XCTAssertTrue(app.buttons["merge-into"].waitForExistence(timeout: 10))
        app.buttons["merge-into"].tap()
        app.buttons["choose-merge-target"].tap()
        // The routine editor's picker stays beneath; type into the newest search field.
        let fields = app.searchFields.matching(NSPredicate(format: "value != %@", "Synthetic curl old"))
        let search = fields.element(boundBy: max(fields.count - 1, 0))
        XCTAssertTrue(search.waitForExistence(timeout: 10))
        search.tap()
        search.typeText("Synthetic curl new")
        let target = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Synthetic curl new")).firstMatch
        XCTAssertTrue(target.waitForExistence(timeout: 10))
        target.tap()
        XCTAssertTrue(app.staticTexts["What moves"].waitForExistence(timeout: 10))
        reveal(app.buttons["confirm-merge"], in: app)
        app.buttons["confirm-merge"].tap()
        let confirm = app.sheets.buttons["Merge"].exists ? app.sheets.buttons["Merge"] : app.buttons["Merge"].firstMatch
        XCTAssertTrue(confirm.waitForExistence(timeout: 10))
        confirm.tap()

        let cancel = app.navigationBars["Choose exercise"].buttons["Cancel"]
        let closes = app.buttons.matching(identifier: "Close")
        // The pickers beneath may still be searching, which shows Close instead of
        // Cancel. Poll without failing waits: each failed wait costs seconds of
        // debug capture, which pushed this test past its time allowance.
        func until(_ condition: @escaping () -> Bool) {
            let met = XCTNSPredicateExpectation(predicate: NSPredicate { _, _ in condition() }, object: nil)
            XCTAssertEqual(XCTWaiter().wait(for: [met], timeout: 10), .completed)
        }
        until { cancel.exists || closes.count > 0 }
        for _ in 0..<3 where !cancel.exists {
            let before = closes.count
            closes.firstMatch.tap()
            until { cancel.exists || closes.count < before }
        }
        XCTAssertTrue(cancel.waitForExistence(timeout: 5))
        cancel.tap()
        let entry = app.textFields["exercise-name"].firstMatch
        XCTAssertTrue(entry.waitForExistence(timeout: 10))
        XCTAssertEqual(entry.value as? String, "Synthetic curl new", "The open draft follows the merge")
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic open"].waitForExistence(timeout: 10))

        app.tabBars.buttons["Settings"].tap()
        reveal(app.buttons["manage-exercises"], in: app)
        app.buttons["manage-exercises"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["exercise-row-Synthetic curl new"].firstMatch.waitForExistence(timeout: 10))
        XCTAssertFalse(
            app.descendants(matching: .any)["exercise-row-Synthetic curl old"].firstMatch.exists,
            "Saving the open routine must not recreate the merged exercise"
        )
    }

    @MainActor
    func testSetKindEffortAndNotesAreRecordedWhileLogging() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.tabBars.buttons["Settings"].waitForExistence(timeout: 20))
        app.tabBars.buttons["Settings"].tap()
        let scale = app.buttons["effort-scale"].firstMatch
        XCTAssertTrue(scale.waitForExistence(timeout: 20))
        scale.tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "RPE")), "The effort choices open")
        app.tabBars.buttons["Routines"].tap()
        XCTAssertTrue(app.buttons["add-example"].waitForExistence(timeout: 10))
        app.buttons["add-example"].tap()
        XCTAssertTrue(app.buttons["start-workout"].waitForExistence(timeout: 10))
        app.buttons["start-workout"].tap()

        let marker = app.buttons["set-kind-0-0"]
        XCTAssertTrue(marker.waitForExistence(timeout: 10))
        marker.tap()
        let warmup = app.buttons["Warm-up"].firstMatch
        XCTAssertTrue(warmup.waitForExistence(timeout: 10), "One tap opens the set type choices")
        warmup.tap()
        XCTAssertTrue(app.staticTexts["W"].waitForExistence(timeout: 10))

        marker.tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "RPE")), "The effort submenu is offered")
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "RPE 8")), "RPE values are offered")

        marker.tap()
        let addNote = app.buttons["Add note…"].firstMatch
        XCTAssertTrue(addNote.waitForExistence(timeout: 10))
        addNote.tap()
        let editor = app.textViews["note-editor"]
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        editor.typeText("Synthetic grip")
        app.buttons["save-note"].tap()
        XCTAssertTrue(
            app.staticTexts["RPE 8 · Note"].waitForExistence(timeout: 10),
            "The row shows the effort and note beside the W marker"
        )

        app.buttons["workout-note"].tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 10))
        editor.typeText("Synthetic session")
        app.buttons["save-note"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic session"].waitForExistence(timeout: 10))

        app.buttons["complete-0-0"].tap()
        app.buttons["complete-0-1"].tap()
        app.buttons["finish-workout"].tap()
        XCTAssertTrue(app.tabBars.buttons["History"].waitForExistence(timeout: 10))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Upper body"].waitForExistence(timeout: 10))
        app.staticTexts["Upper body"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic session"].waitForExistence(timeout: 10))
        XCTAssertTrue(app.staticTexts["Synthetic grip"].exists, "History keeps the set note")
    }

    @MainActor
    func testTimedAndAssistedSetsUseTailoredRowsAndReadBackAsEntered() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].waitForExistence(timeout: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.waitForExistence(timeout: 10))
        routineName.tap()
        routineName.typeText("Synthetic measures")
        choose("Plank", id: "rook:plank", row: 0, in: app)
        app.buttons["Add exercise"].firstMatch.tap()
        choose("Pull-up", id: "rook:pull-up", row: 1, in: app)
        app.buttons["save-routine"].tap()

        XCTAssertTrue(app.buttons["start-workout"].waitForExistence(timeout: 10))
        app.buttons["start-workout"].tap()
        let time = app.textFields["time-0-0"]
        XCTAssertTrue(time.waitForExistence(timeout: 10), "Duration sets show a time field")
        XCTAssertFalse(app.textFields["reps-0-0"].exists, "Duration sets have no reps field")
        replace(time, with: "1:15")
        app.toolbars.buttons["Done"].tap()
        app.buttons["complete-0-0"].tap()

        let sign = app.buttons["load-sign-1-0"]
        reveal(sign, in: app)
        XCTAssertTrue(sign.waitForExistence(timeout: 10), "Bodyweight sets offer added or assisted load")
        sign.tap()
        replace(app.textFields["weight-1-0"], with: "20")
        app.toolbars.buttons["Done"].tap()
        reveal(app.buttons["complete-1-0"], in: app)
        app.buttons["complete-1-0"].tap()
        app.buttons["finish-workout"].tap()

        XCTAssertTrue(app.tabBars.buttons["History"].waitForExistence(timeout: 10))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic measures"].waitForExistence(timeout: 10))
        app.staticTexts["Synthetic measures"].tap()
        let shown = { (text: String) in
            app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
        }
        XCTAssertTrue(shown("1:15").waitForExistence(timeout: 10), "The time reads back as entered")
        XCTAssertTrue(shown("−20 kg × 8").exists, "Assisted load reads back as entered")
    }

    @MainActor
    func testRenamingATimedRowKeepsTheNewRepTargets() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].waitForExistence(timeout: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.waitForExistence(timeout: 10))
        routineName.tap()
        routineName.typeText("Synthetic rename")
        choose("Plank", id: "rook:plank", row: 0, in: app)
        let time = app.textFields["target-time"]
        replace(time, with: "1:30")
        let exerciseName = app.textFields["exercise-name"]
        exerciseName.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5)).withOffset(CGVector(dx: -1, dy: 0)).tap()
        exerciseName.typeText("x" + XCUIKeyboardKey.delete.rawValue)
        XCTAssertEqual(time.value as? String, "1:30", "Reverting a name edit keeps the targets")
        replace(exerciseName, with: "Synthetic hold row")
        let reps = app.textFields["target-reps"]
        XCTAssertTrue(reps.waitForExistence(timeout: 10), "A typed name is weight × reps")
        replace(reps, with: "12")
        app.buttons["save-routine"].tap()

        XCTAssertTrue(app.buttons["start-workout"].waitForExistence(timeout: 10))
        app.buttons["start-workout"].tap()
        let logged = app.textFields["reps-0-0"]
        XCTAssertTrue(logged.waitForExistence(timeout: 10))
        XCTAssertEqual(logged.value as? String, "12", "The entered target is kept")
    }

    @MainActor
    private func choose(_ query: String, id: String, row: Int, in app: XCUIApplication) {
        // Form rows load lazily; a new row is the last one after scrolling down.
        if row > 0 { app.swipeUp() }
        let buttons = app.buttons.matching(identifier: "choose-exercise").allElementsBoundByIndex
        let button = row > 0 ? buttons.last ?? buttons[0] : buttons[0]
        reveal(button, in: app)
        button.tap()
        searchPicker(app, for: query)
        let option = app.buttons["exercise-option-\(id)"]
        XCTAssertTrue(option.waitForExistence(timeout: 10))
        option.tap()
    }

    @MainActor
    private func replace(_ field: XCUIElement, with text: String) {
        XCTAssertTrue(field.waitForExistence(timeout: 10))
        // Narrow trailing-aligned fields put the cursor mid-text unless tapped at the edge.
        field.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5)).withOffset(CGVector(dx: -1, dy: 0)).tap()
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 10) + text)
    }

    @MainActor
    func testEditedSetValuesAutosaveBeforeCompletion() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["add-example"].waitForExistence(timeout: 20))
        app.buttons["add-example"].tap()
        XCTAssertTrue(app.buttons["start-workout"].waitForExistence(timeout: 10))
        app.buttons["start-workout"].tap()
        let weight = app.textFields["weight-0-0"]
        XCTAssertTrue(weight.waitForExistence(timeout: 10))
        // Tap beyond the centered value so deletion starts after its last digit.
        weight.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        weight.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 12) + "62.5")
        XCTAssertEqual(weight.value as? String, "62.5")
        app.toolbars.buttons["Done"].tap()
        sleep(1)
        app.terminate()
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].waitForExistence(timeout: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.textFields["weight-0-0"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.textFields["weight-0-0"].value as? String, "62.5")
    }

    @MainActor
    func testCaptureRouteMarkersLightDarkAndLargeText() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "light"
        app.launch()
        XCTAssertTrue(app.buttons["add-example"].waitForExistence(timeout: 20))
        capture(app, name: "phone-empty")
        app.buttons["add-example"].tap()
        XCTAssertTrue(app.buttons["start-workout"].waitForExistence(timeout: 10))
        app.buttons["start-workout"].tap()
        XCTAssertTrue(app.buttons["complete-0-0"].waitForExistence(timeout: 10))
        app.buttons["complete-0-0"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].waitForExistence(timeout: 10))
        capture(app, name: "phone-light")
        app.terminate()
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "dark"
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].waitForExistence(timeout: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].waitForExistence(timeout: 10))
        capture(app, name: "phone-dark")
        app.terminate()
        app.launchArguments = [
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"
        ]
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].waitForExistence(timeout: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].waitForExistence(timeout: 10))
        capture(app, name: "phone-large")
    }

    @MainActor
    private func searchPicker(_ app: XCUIApplication, for text: String) {
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.waitForExistence(timeout: 10))
        search.tap()
        search.typeText(text)
    }

    /// Taps the first hittable match, waiting for menus to finish opening.
    private func tapHittable(
        _ query: XCUIElementQuery, _ message: String, timeout: TimeInterval = 10,
        file: StaticString = #filePath, line: UInt = #line
    ) {
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if let element = query.allElementsBoundByIndex.first(where: { $0.exists && $0.isHittable }) {
                element.tap()
                return
            }
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
        XCTFail(message, file: file, line: line)
    }

    private func reveal(_ element: XCUIElement, in app: XCUIApplication) {
        var attempts = 0
        while !(element.exists && element.isHittable) && attempts < 6 {
            app.swipeUp()
            attempts += 1
        }
    }

    private func capture(_ app: XCUIApplication, name: String) {
        let attachment = XCTAttachment(screenshot: app.screenshot())
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }
}
