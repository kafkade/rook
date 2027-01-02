import XCTest

final class RookUITests: XCTestCase {
    /// Pays a freshly booted simulator's first-launch cost once per run (#126). On
    /// hosted CI the first test's launch took 26 s and its first menu tap 16 s while
    /// later tests took 5–9 s and about 1 s; on a never-used simulator the first tap
    /// timed out after 60 s querying SpringBoard. Done here, it is not charged to
    /// whichever test runs first alphabetically.
    ///
    /// One launch isn't enough: on a slow runner the next launch stalled for another
    /// 60 s, inside the first test's allowance. So this repeats until a round takes
    /// a normal time, and gives up after a few so the tests report what's wrong.
    override class func setUp() {
        super.setUp()
        MainActor.assumeIsolated {
            for round in 1...4 {
                let started = Date()
                let app = XCUIApplication()
                app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
                app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
                app.launch()
                let history = app.tabBars.buttons["History"]
                var responded = history.appears(within: 60)
                if responded {
                    history.tap()
                    responded = app.staticTexts["Your story starts with a session"].appears(within: 60)
                }
                let seconds = Date().timeIntervalSince(started)
                app.terminate()
                print("Simulator warm-up \(round): \(String(format: "%.1f", seconds)) s")
                if responded && seconds < 15 { break }
            }
        }
    }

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
    private func assertInterruptedRestore(at boundary: String, committed: Bool) throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_RESTORE_TEST_RUN"] = "true"
        app.launchEnvironment["ROOK_RESTORE_TEST_BOUNDARY"] = boundary
        app.launch()
        XCTAssertTrue(app.staticTexts["recovery-test-boundary"].appears(within: 20), "Boundary was not reached: \(boundary)")
        app.terminate()
        app.launchEnvironment.removeValue(forKey: "ROOK_RESTORE_TEST_RUN")
        app.launchEnvironment.removeValue(forKey: "ROOK_RESTORE_TEST_BOUNDARY")
        app.launch()
        if committed {
            XCTAssertTrue(app.staticTexts["Synthetic restored"].appears(within: 20), "Committed store did not reopen at \(boundary)")
        } else {
            XCTAssertTrue(app.buttons["Restore a backup"].appears(within: 20), "Interrupted recovery did not require retry at \(boundary)")
            XCTAssertFalse(app.buttons["add-example"].exists, "Recovery silently initialized an empty store")
        }
        app.terminate()
    }

    @MainActor
    func testTheAppSwitcherShowsRooksCover() throws {
        // Pulling down Notification Center makes the scene inactive while its picture is still
        // queryable, which is when iOS takes the app-switcher picture (spec 009, FR-006).
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_FIXTURE"] = "resting-workout"
        app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        let clock = app.staticTexts["rest-clock"]
        XCTAssertTrue(clock.appears(within: 10))
        let top = app.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.001))
        top.press(forDuration: 0.1, thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.2, dy: 0.7)))
        let cover = app.staticTexts["Your data is yours."]
        // Hiding the content behind the cover is kafkade-core's `coverScenesWhenInactive` (its
        // CoverWindowTests); here, rook's cover must show over the open workout. XCUITest still lists a
        // hidden List's rows.
        XCTAssertTrue(cover.appears(within: 5), "the cover is shown")
        XCTAssertEqual(
            app.staticTexts.matching(NSPredicate(format: "label == %@", "Your data is yours.")).count, 1,
            "one cover above the whole scene, the presented workout included (spec 013, FR-007)"
        )
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.999))
            .press(forDuration: 0.1, thenDragTo: springboard.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.3)))
        XCTAssertTrue(clock.appears(within: 10), "the workout returns when rook is active again")
        XCTAssertTrue(cover.disappears(within: 5), "the cover leaves")
        app.terminate()
    }

    /// Spec 007: order without folders, then folders, Move to folder, a refused name, deleting a
    /// folder, Duplicate, and one relaunch that keeps the arrangement and a collapsed folder.
    @MainActor
    func testRoutinesAreOrganizedIntoFoldersAndDuplicated() throws {
        // Without folders: no headings, and a move through the ••• menu shows in the list.
        let plain = launch(fixture: "routines-unfiled", animations: false)
        XCTAssertTrue(plain.buttons["organize-routines"].appears(within: 20))
        XCTAssertTrue(plain.staticTexts.matching(NSPredicate(format: "label ==[c] %@", "Your routines")).firstMatch.exists)
        XCTAssertFalse(plain.buttons["folder-heading"].exists, "no folder headings without folders")
        plain.buttons["organize-routines"].tap()
        tapHittable(plain.buttons.matching(identifier: "Arrange Mobility"), "Mobility's menu opens")
        tapHittable(plain.buttons.matching(identifier: "Move up"), "Move up is offered")
        XCTAssertTrue(plain.buttons["organize-done"].appears(within: 5))
        plain.buttons["organize-done"].tap()
        let mobility = plain.staticTexts["Mobility"]
        reveal(mobility, in: plain)
        XCTAssertTrue(mobility.appears(within: 5))
        let fullBody = plain.staticTexts["Full body"]
        reveal(fullBody, in: plain)
        XCTAssertLessThan(mobility.frame.minY, fullBody.frame.minY, "Mobility moved above Full body")
        plain.terminate()

        let app = launch(fixture: "routine-folders", animations: false)
        XCTAssertTrue(app.buttons["organize-routines"].appears(within: 20))
        app.buttons["organize-routines"].tap()
        XCTAssertTrue(app.buttons["organize-done"].appears(within: 10))
        // Drag Bands only down onto the empty Deload's heading: it lands just below it, in Deload.
        let handle = app.buttons["Reorder Bands only"]
        let deloadRow = app.staticTexts["Deload"]
        XCTAssertTrue(handle.appears(within: 5) && deloadRow.exists)
        handle.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
            .press(forDuration: 0.6, thenDragTo: deloadRow.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.6)))
        XCTAssertTrue(app.staticTexts["Bands only"].appears(within: 5))
        XCTAssertTrue(app.buttons["Reorder Deload"].appears(within: 5))
        XCTAssertGreaterThan(app.staticTexts["Bands only"].frame.minY, app.staticTexts["Deload"].frame.minY, "Bands only is in Deload")
        // Move Lower B to No folder without dragging.
        tapHittable(app.buttons.matching(identifier: "Arrange Lower B"), "Lower B's menu opens")
        tapHittable(app.buttons.matching(identifier: "Move to folder"), "Move to folder is offered")
        tapHittable(app.buttons.matching(identifier: "No folder"), "No folder is offered")
        // A repeated name is refused, and the typed text stays.
        app.buttons["new-folder"].tap()
        let name = app.textFields["folder-name"]
        XCTAssertTrue(name.appears(within: 5))
        name.typeText("travel")
        app.buttons["save-folder"].tap()
        XCTAssertTrue(app.staticTexts["folder-name-error"].appears(within: 5), "the repeated name is refused")
        XCTAssertEqual(name.value as? String, "travel", "the typed name stays")
        app.buttons["Cancel"].tap()
        XCTAssertTrue(name.disappears(within: 5))
        // Delete Travel: Cancel first, then Keep routines.
        tapHittable(app.buttons.matching(identifier: "Arrange folder Travel"), "Travel's menu opens")
        tapHittable(app.buttons.matching(identifier: "Delete folder"), "Delete folder is offered")
        XCTAssertTrue(app.alerts.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "1 routine")).firstMatch.appears(within: 5),
                      "the confirmation states the count")
        app.alerts.buttons["Cancel"].tap()
        XCTAssertTrue(app.staticTexts["Travel"].exists, "Cancel changes nothing")
        tapHittable(app.buttons.matching(identifier: "Arrange folder Travel"), "Travel's menu opens again")
        tapHittable(app.buttons.matching(identifier: "Delete folder"), "Delete folder is offered again")
        XCTAssertTrue(app.alerts.buttons["Keep routines"].appears(within: 5))
        app.alerts.buttons["Keep routines"].tap()
        XCTAssertTrue(app.staticTexts["Travel"].disappears(within: 5))
        app.buttons["organize-done"].tap()

        // Duplicate puts the copy directly below its original.
        tapHittable(app.buttons.matching(identifier: "Actions for Upper A"), "Upper A's menu opens")
        tapHittable(app.buttons.matching(identifier: "Duplicate"), "Duplicate is offered")
        let copy = app.staticTexts["Upper A copy"]
        XCTAssertTrue(copy.appears(within: 10))
        XCTAssertGreaterThan(copy.frame.minY, app.staticTexts["Upper A"].frame.minY)
        XCTAssertLessThan(copy.frame.minY, app.staticTexts["Lower A"].frame.minY)

        // Collapse Strength block, then relaunch.
        let strength = app.buttons.matching(identifier: "folder-heading").matching(NSPredicate(format: "label BEGINSWITH %@", "Strength block")).firstMatch
        XCTAssertTrue(strength.appears(within: 5))
        strength.tap()
        XCTAssertTrue(app.staticTexts["Upper A"].disappears(within: 5), "a collapsed folder hides its routines")
        app.terminate()
        app.launch()
        XCTAssertTrue(strength.appears(within: 20))
        XCTAssertEqual(strength.value as? String, "Collapsed", "the folder stays collapsed")
        XCTAssertFalse(app.staticTexts["Upper A"].exists)
        let deload = app.buttons.matching(identifier: "folder-heading").matching(NSPredicate(format: "label BEGINSWITH %@", "Deload")).firstMatch
        let unfiled = app.buttons.matching(identifier: "folder-heading").matching(NSPredicate(format: "label BEGINSWITH %@", "No folder")).firstMatch
        XCTAssertTrue(deload.exists && app.staticTexts["Bands only"].exists && unfiled.exists)
        XCTAssertLessThan(deload.frame.minY, app.staticTexts["Bands only"].frame.minY)
        XCTAssertLessThan(app.staticTexts["Bands only"].frame.minY, unfiled.frame.minY)
        XCTAssertFalse(app.staticTexts["Travel"].exists)
        let hotel = app.staticTexts["Hotel gym"]
        reveal(hotel, in: app)
        XCTAssertTrue(hotel.exists)
        let lowerB = app.staticTexts["Lower B"]
        XCTAssertTrue(lowerB.exists)
        XCTAssertLessThan(lowerB.frame.minY, hotel.frame.minY, "No folder: Lower B, then the kept Hotel gym")
        app.terminate()
    }

    @MainActor
    func testExampleWorkoutPersistsAndFinishesIntoHistory() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        let example = app.buttons["add-example"]
        XCTAssertTrue(example.appears(within: 20))
        example.tap()
        let start = app.buttons["start-workout"]
        XCTAssertTrue(start.appears(within: 10))
        start.tap()
        let complete = app.buttons["complete-0-0"]
        XCTAssertTrue(complete.appears(within: 10))
        complete.tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))
        app.terminate()
        app.launch()
        let resume = app.buttons["resume-workout"]
        XCTAssertTrue(resume.appears(within: 20))
        resume.tap()
        XCTAssertTrue(app.buttons["complete-0-0"].appears(within: 10))
        XCTAssertEqual(app.buttons["complete-0-0"].value as? String, "Completed")
        app.buttons["finish-workout"].tap()
        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 10))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Upper body"].appears(within: 10))
        XCTAssertTrue(app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "1 sets")).firstMatch.exists)
    }

    @MainActor
    func testEmptyFirstRunHasNoFabricatedHistory() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["add-example"].appears(within: 20))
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
        XCTAssertTrue(app.buttons["create-first-routine"].appears(within: 20))
        app.buttons["create-first-routine"].tap()
        XCTAssertTrue(app.buttons["save-routine"].appears(within: 10))
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.alerts.firstMatch.appears(within: 10))
    }

    @MainActor
    func testLibraryPickerSearchesAliasesAndLinksAnExercise() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].appears(within: 20))
        app.buttons["create-first-routine"].tap()
        let name = app.textFields["routine-name"]
        XCTAssertTrue(name.appears(within: 10))
        name.tap()
        name.typeText("Synthetic library")
        app.buttons["choose-exercise"].firstMatch.tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.appears(within: 10))
        search.tap()
        search.typeText("OHP")
        let option = app.buttons["exercise-option-rook:overhead-press"]
        XCTAssertTrue(option.appears(within: 10))
        option.tap()
        XCTAssertTrue(exerciseName("Overhead press", in: app).appears(within: 10))
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic library"].appears(within: 10))
    }

    @MainActor
    func testCustomExercisesAreCreatedMergedAndArchivedWithHistoryKept() throws {
        // Seeds "Synthetic sled" with a finished workout; picker creation is covered by
        // testMergingFromAnOpenRoutineEditorKeepsItsEntryLinked.
        let app = launch(fixture: "custom-exercise-history", animations: false)
        XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
        app.tabBars.buttons["Settings"].tap()
        reveal(app.buttons["manage-exercises"], in: app)
        app.buttons["manage-exercises"].tap()
        XCTAssertTrue(app.buttons["new-exercise"].appears(within: 10))
        app.buttons["new-exercise"].tap()
        let editorName = app.textFields["exercise-editor-name"]
        XCTAssertTrue(editorName.appears(within: 10))
        editorName.tap()
        editorName.typeText("Sled push")
        app.buttons["save-exercise"].tap()

        let sled = app.descendants(matching: .any)["exercise-row-Synthetic sled"].firstMatch
        let push = app.descendants(matching: .any)["exercise-row-Sled push"].firstMatch
        XCTAssertTrue(push.appears(within: 10))
        app.buttons["edit-exercises"].tap()
        sled.tap()
        push.tap()
        XCTAssertEqual(app.buttons["merge-selected"].label, "Merge 2…")
        app.buttons["merge-selected"].tap()
        let keep = app.buttons["merge-keep-Sled push"]
        XCTAssertTrue(keep.appears(within: 10))
        keep.tap()
        XCTAssertTrue(app.staticTexts["What moves"].appears(within: 10))
        XCTAssertTrue(app.buttons["merge-backup"].exists, "A backup is recommended before merging")
        reveal(app.buttons["confirm-merge"], in: app)
        app.buttons["confirm-merge"].tap()
        let confirm = app.sheets.buttons["Merge"].exists ? app.sheets.buttons["Merge"] : app.buttons["Merge"].firstMatch
        XCTAssertTrue(confirm.appears(within: 10))
        confirm.tap()
        XCTAssertTrue(sled.disappears(within: 10), "The merged exercise is removed")
        XCTAssertTrue(push.exists)

        app.buttons["edit-exercises"].tap()
        push.tap()
        XCTAssertTrue(app.buttons["archive-selected"].isEnabled)
        app.buttons["archive-selected"].tap()
        XCTAssertTrue(app.buttons["Restore Sled push"].appears(within: 10))

        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic tidy"].appears(within: 10))
        app.staticTexts["Synthetic tidy"].tap()
        // The exercise header links to its page (spec 006), so the name reads as a button.
        XCTAssertTrue(app.buttons["Synthetic sled"].appears(within: 10), "History keeps the performed name")
    }

    @MainActor
    func testExerciseCreatedFromTheEditorPickerStaysLinked() throws {
        // Split from the merge test (#122): creation from the picker, then save.
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].appears(within: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.appears(within: 10))
        routineName.tap()
        routineName.typeText("Synthetic made")
        app.buttons["choose-exercise"].firstMatch.tap()
        searchPicker(app, for: "Synthetic curl")
        app.buttons["create-exercise"].tap()
        XCTAssertTrue(app.buttons["save-exercise"].appears(within: 10))
        app.buttons["save-exercise"].tap()
        XCTAssertTrue(exerciseName("Synthetic curl", in: app).appears(within: 10), "The new exercise is linked to the entry")
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.buttons["save-routine"].disappears(within: 10), "The routine saved")
        XCTAssertTrue(app.staticTexts["Synthetic made"].appears(within: 10))
    }

    @MainActor
    func testMergingFromAnOpenRoutineEditorKeepsItsEntryLinked() throws {
        // Seeds "0 Synthetic curl old" and "0 Synthetic curl new", which pickers list
        // first; creating from the picker is covered by
        // testExerciseCreatedFromTheEditorPickerStaysLinked.
        let app = launch(fixture: "editor-merge", animations: false)
        XCTAssertTrue(app.buttons["create-first-routine"].appears(within: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.appears(within: 10))
        routineName.tap()
        routineName.typeText("Synthetic open")
        // A new, unsaved entry links the exercise that is then merged away.
        let old = app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "0 Synthetic curl old")).firstMatch
        app.buttons["choose-exercise"].firstMatch.tap()
        XCTAssertTrue(old.appears(within: 10))
        old.tap()
        XCTAssertTrue(exerciseName("0 Synthetic curl old", in: app).appears(within: 10))

        app.buttons["choose-exercise"].firstMatch.tap()
        XCTAssertTrue(old.appears(within: 10))
        old.swipeLeft()
        app.buttons["Edit"].firstMatch.tap()
        XCTAssertTrue(app.buttons["merge-into"].appears(within: 10))
        app.buttons["merge-into"].tap()
        app.buttons["choose-merge-target"].tap()
        // The editor's picker beneath lists it too; tap the merge target picker's row.
        tapHittable(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "0 Synthetic curl new")), "The merge target is listed")
        XCTAssertTrue(app.staticTexts["What moves"].appears(within: 10))
        reveal(app.buttons["confirm-merge"], in: app)
        app.buttons["confirm-merge"].tap()
        let confirm = app.sheets.buttons["Merge"].exists ? app.sheets.buttons["Merge"] : app.buttons["Merge"].firstMatch
        XCTAssertTrue(confirm.appears(within: 10))
        confirm.tap()

        let cancel = app.navigationBars["Choose exercise"].buttons["Cancel"]
        XCTAssertTrue(cancel.appears(within: 10))
        cancel.tap()
        XCTAssertTrue(exerciseName("0 Synthetic curl new", in: app).appears(within: 10), "The open draft follows the merge")
        app.buttons["save-routine"].tap()
        XCTAssertTrue(app.buttons["save-routine"].disappears(within: 10), "The routine saved with the merged exercise")
        XCTAssertTrue(app.staticTexts["Synthetic open"].appears(within: 10))

        app.tabBars.buttons["Settings"].tap()
        reveal(app.buttons["manage-exercises"], in: app)
        app.buttons["manage-exercises"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["exercise-row-0 Synthetic curl new"].firstMatch.appears(within: 10))
        XCTAssertFalse(
            app.descendants(matching: .any)["exercise-row-0 Synthetic curl old"].firstMatch.exists,
            "Saving the open routine must not recreate the merged exercise"
        )
    }

    @MainActor
    func testRestAdjustsAndPausingStopsTheWorkoutClock() throws {
        // Seeds the example routine with its first set completed, so rest is running.
        let app = launch(fixture: "resting-workout", animations: false)
        XCTAssertTrue(app.buttons["start-workout"].appears(within: 20) || app.buttons["resume-workout"].exists)
        (app.buttons["resume-workout"].exists ? app.buttons["resume-workout"] : app.buttons["start-workout"]).tap()
        let clock = app.staticTexts["rest-clock"]
        XCTAssertTrue(clock.appears(within: 10), "Completing a set started rest")
        func seconds() -> Int {
            let parts = clock.label.split(separator: ":").compactMap { Int($0) }
            return parts.count == 2 ? parts[0] * 60 + parts[1] : -1
        }
        let before = seconds()
        app.buttons["rest-plus"].tap()
        XCTAssertGreaterThanOrEqual(seconds(), before + 10, "+15 extends rest")
        app.buttons["rest-minus"].tap()
        app.buttons["rest-minus"].tap()
        XCTAssertLessThanOrEqual(seconds(), before - 10, "−15 shortens rest")
        // Pause, rest, and completion rules are covered in Rust; this checks the controls.
        app.buttons["skip-rest"].tap()
        XCTAssertTrue(clock.disappears(within: 10), "Skip ends rest")

        tapHittable(app.buttons.matching(identifier: "exercise-actions-0"), "The exercise menu opens")
        tapHittable(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Rest timer")), "Rest timer is offered")
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "2:00")), "Rest choices are offered")
        // Barbell rows carry a plate line (spec 003), so the footer can start below the fold.
        let footer = app.staticTexts.matching(NSPredicate(format: "label BEGINSWITH %@", "Rest 2:00")).firstMatch
        reveal(footer, in: app)
        XCTAssertTrue(footer.appears(within: 10), "The footer shows the chosen rest")
        // Revealing the footer can scroll set 2 out of the lazy list (run 50517156261).
        reveal(app.buttons["complete-0-1"], in: app, towardTop: true)
        app.buttons["complete-0-1"].tap()
        XCTAssertTrue(clock.appears(within: 10))
        XCTAssertGreaterThan(seconds(), 100, "The next rest uses the chosen time")

        app.buttons["pause-workout"].tap()
        let paused = app.staticTexts["paused-clock"]
        XCTAssertTrue(paused.appears(within: 10))
        XCTAssertFalse(clock.exists, "Pausing ends rest")
        reveal(app.buttons["complete-0-2"], in: app)
        app.buttons["complete-0-2"].tap()
        // The rest block is the list's first section, so reaching set 3 can scroll it out.
        reveal(clock, in: app, towardTop: true)
        XCTAssertTrue(clock.appears(within: 10))
        XCTAssertFalse(paused.exists, "Completing a set resumes the workout")
        app.buttons["pause-workout"].tap()
        XCTAssertTrue(paused.appears(within: 10))
        app.buttons["resume-workout-clock"].tap()
        XCTAssertTrue(paused.disappears(within: 10), "Resume closes the pause")
    }

    @MainActor
    func testSetKindEffortAndNotesAreRecordedWhileLogging() throws {
        // Seeds the example routine with RPE tracking on.
        let app = launch(fixture: "example-rpe", animations: false)
        XCTAssertTrue(app.buttons["start-workout"].appears(within: 20))
        app.buttons["start-workout"].tap()

        let marker = app.buttons["set-kind-0-0"]
        XCTAssertTrue(marker.appears(within: 10))
        marker.tap()
        let warmup = app.buttons["Warm-up"].firstMatch
        XCTAssertTrue(warmup.appears(within: 10), "One tap opens the set type choices")
        warmup.tap()
        XCTAssertTrue(app.staticTexts["W"].appears(within: 10))

        marker.tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "RPE")), "The effort submenu is offered")
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "RPE 8")), "RPE values are offered")

        marker.tap()
        let addNote = app.buttons["Add note…"].firstMatch
        XCTAssertTrue(addNote.appears(within: 10))
        addNote.tap()
        let editor = app.textViews["note-editor"]
        XCTAssertTrue(editor.appears(within: 10))
        editor.tap()
        editor.typeText("Synthetic grip")
        app.buttons["save-note"].tap()
        XCTAssertTrue(
            text("RPE 8 · Note", in: app).appears(within: 10),
            "The row shows the effort and note beside the W marker"
        )

        app.buttons["workout-note"].tap()
        XCTAssertTrue(editor.appears(within: 10))
        editor.tap()
        editor.typeText("Synthetic session")
        app.buttons["save-note"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic session"].appears(within: 10))

        app.buttons["complete-0-0"].tap()
        app.buttons["finish-workout"].tap()
        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 10))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Upper body"].appears(within: 10))
        app.staticTexts["Upper body"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic session"].appears(within: 10))
        XCTAssertTrue(app.staticTexts["Synthetic grip"].exists, "History keeps the set note")
    }

    @MainActor
    func testTimedAndAssistedSetsUseTailoredRowsAndReadBackAsEntered() throws {
        // Seeds a Plank + Pull-up routine; editor linking is covered by the library and rename tests.
        let app = launch(fixture: "measures-routine")
        XCTAssertTrue(app.buttons["start-workout"].appears(within: 20))
        app.buttons["start-workout"].tap()
        let time = app.textFields["time-0-0"]
        XCTAssertTrue(time.appears(within: 10), "Duration sets show a time field")
        XCTAssertFalse(app.textFields["reps-0-0"].exists, "Duration sets have no reps field")
        replace(time, with: "1:15")
        app.toolbars.buttons["Done"].tap()
        app.buttons["complete-0-0"].tap()

        let sign = app.buttons["load-sign-1-0"]
        reveal(sign, in: app)
        XCTAssertTrue(sign.appears(within: 10), "Bodyweight sets offer added or assisted load")
        sign.tap()
        replace(app.textFields["weight-1-0"], with: "20")
        app.toolbars.buttons["Done"].tap()
        reveal(app.buttons["complete-1-0"], in: app)
        app.buttons["complete-1-0"].tap()
        app.buttons["finish-workout"].tap()

        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 10))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Synthetic measures"].appears(within: 10))
        app.staticTexts["Synthetic measures"].tap()
        let shown = { (text: String) in
            app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", text)).firstMatch
        }
        XCTAssertTrue(shown("1:15").appears(within: 10), "The time reads back as entered")
        XCTAssertTrue(shown("−20 kg × 8").exists, "Assisted load reads back as entered")
    }

    @MainActor
    func testRenamingATimedRowKeepsTheNewRepTargets() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["create-first-routine"].appears(within: 20))
        app.buttons["create-first-routine"].tap()
        let routineName = app.textFields["routine-name"]
        XCTAssertTrue(routineName.appears(within: 10))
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
        XCTAssertTrue(reps.appears(within: 10), "A typed name is weight × reps")
        replace(reps, with: "12")
        app.buttons["save-routine"].tap()

        XCTAssertTrue(app.buttons["start-workout"].appears(within: 10))
        app.buttons["start-workout"].tap()
        let logged = app.textFields["reps-0-0"]
        XCTAssertTrue(logged.appears(within: 10))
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
        XCTAssertTrue(option.appears(within: 10))
        option.tap()
    }

    @MainActor
    private func replace(_ field: XCUIElement, with text: String) {
        XCTAssertTrue(field.appears(within: 10))
        // Narrow trailing-aligned fields put the cursor mid-text unless tapped at the edge.
        field.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5)).withOffset(CGVector(dx: -1, dy: 0)).tap()
        field.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 10) + text)
    }

    @MainActor
    func testEditedSetValuesAutosaveBeforeCompletion() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launch()
        XCTAssertTrue(app.buttons["add-example"].appears(within: 20))
        app.buttons["add-example"].tap()
        XCTAssertTrue(app.buttons["start-workout"].appears(within: 10))
        app.buttons["start-workout"].tap()
        let weight = app.textFields["weight-0-0"]
        XCTAssertTrue(weight.appears(within: 10))
        // Tap beyond the centered value so deletion starts after its last digit.
        weight.coordinate(withNormalizedOffset: CGVector(dx: 0.95, dy: 0.5)).tap()
        weight.typeText(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 12) + "62.5")
        XCTAssertEqual(weight.value as? String, "62.5")
        app.toolbars.buttons["Done"].tap()
        sleep(1)
        app.terminate()
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.textFields["weight-0-0"].appears(within: 10))
        XCTAssertEqual(app.textFields["weight-0-0"].value as? String, "62.5")
    }

    @MainActor
    func testCaptureRouteMarkersLightDarkAndLargeText() throws {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "light"
        app.launch()
        XCTAssertTrue(app.buttons["add-example"].appears(within: 20))
        capture(app, name: "phone-empty")
        app.buttons["add-example"].tap()
        XCTAssertTrue(app.buttons["start-workout"].appears(within: 10))
        app.buttons["start-workout"].tap()
        XCTAssertTrue(app.buttons["complete-0-0"].appears(within: 10))
        app.buttons["complete-0-0"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))
        capture(app, name: "phone-light")
        app.terminate()
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "dark"
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))
        capture(app, name: "phone-dark")
        app.terminate()
        app.launchArguments = [
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"
        ]
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))
        capture(app, name: "phone-large")
    }

    @MainActor
    func testCaptureRestTimerPauseAndLockScreen() throws {
        // Seeds a running rest; captures block B, the rest timer menu, the Live
        // Activity, the paused block, and large text for design review.
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_FIXTURE"] = "resting-workout"
        app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "light"
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))
        capture(app, name: "rest-light")
        tapHittable(app.buttons.matching(identifier: "exercise-actions-0"), "The exercise menu opens")
        tapHittable(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Rest timer")), "Rest timer is offered")
        settle()
        capture(app, name: "rest-menu-light")
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "2:00")), "Rest choices are offered")
        XCUIDevice.shared.press(.home)
        settle()
        capture(XCUIScreen.main, name: "rest-island")
        // Locking leaves the simulator locked for later tests, so the Lock Screen
        // capture runs only on request (TEST_RUNNER_ROOK_CAPTURE_LOCK_SCREEN=1).
        let lock = NSSelectorFromString("pressLockButton")
        if ProcessInfo.processInfo.environment["ROOK_CAPTURE_LOCK_SCREEN"] == "1",
           XCUIDevice.shared.responds(to: lock) {
            XCUIDevice.shared.perform(lock)
            sleep(2)
            capture(XCUIScreen.main, name: "rest-lock-screen")
            return
        }
        app.terminate()
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "dark"
        app.launchArguments = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))
        capture(app, name: "rest-large-dark")
        // Paused in the same launch: each relaunch costs about 6 s of automation setup.
        reveal(app.buttons["pause-workout"], in: app)
        app.buttons["pause-workout"].tap()
        XCTAssertTrue(app.staticTexts["paused-clock"].appears(within: 10))
        capture(app, name: "paused-large-dark")
    }

    @MainActor
    func testEmptyWorkoutIsBuiltLiveSurvivesRelaunchAndSavesAsARoutine() throws {
        let app = XCUIApplication()
        let store = UUID().uuidString
        app.launchEnvironment["ROOK_TEST_ID"] = store
        app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
        app.launch()
        let startEmpty = app.buttons["start-empty-workout"]
        XCTAssertTrue(startEmpty.appears(within: 20))
        reveal(startEmpty, in: app)
        capture(app, name: "adhoc-routines")
        startEmpty.tap()
        let add = app.buttons["add-exercise"]
        XCTAssertTrue(add.appears(within: 10), "An empty workout invites the first exercise")
        settle()
        capture(app, name: "adhoc-empty")
        add.tap()
        // The library's first rows need no search, which the picker test covers;
        // each search cost about 3.5 s on hosted runners (#126).
        let first = app.buttons["exercise-option-rook:ab-wheel-rollout"]
        XCTAssertTrue(first.appears(within: 10))
        first.tap()
        XCTAssertTrue(app.buttons["complete-0-0"].appears(within: 10))
        app.buttons["add-exercise"].tap()
        let next = app.buttons["exercise-option-rook:arnold-press"]
        XCTAssertTrue(next.appears(within: 10))
        next.tap()
        let second = app.buttons["exercise-actions-1"]
        XCTAssertTrue(second.appears(within: 10))
        second.tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "Move up")), "Exercises move up")
        XCTAssertTrue(
            app.buttons.matching(NSPredicate(format: "identifier == %@ AND label CONTAINS %@", "exercise-actions-0", "Arnold press"))
                .firstMatch.appears(within: 10),
            "The moved exercise is first"
        )
        app.buttons["complete-0-0"].tap()
        XCTAssertTrue(app.staticTexts["rest-clock"].appears(within: 10))

        app.terminate()
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.buttons["exercise-actions-0"].appears(within: 10))
        XCTAssertTrue(app.buttons["exercise-actions-0"].label.contains("Arnold press"), "The order survives relaunch")
        XCTAssertEqual(app.buttons["complete-0-0"].value as? String, "Completed")

        app.buttons["finish-workout"].tap()
        let name = app.textFields["save-routine-name"]
        XCTAssertTrue(name.appears(within: 10), "Finishing a workout started empty offers a routine")
        let title = name.value as? String ?? ""
        XCTAssertTrue(title.hasSuffix("workout"), "The offer starts from the workout's title")
        settle()
        capture(app, name: "adhoc-offer")
        // Appending keeps typing short (about 0.4 s per key on hosted runners).
        let routine = title + " pull"
        typeAtEnd(name, " pull")
        // The field's value can trail the last key by a moment on hosted runners (run 52819998772).
        XCTAssertTrue(
            app.textFields.matching(NSPredicate(format: "identifier == %@ AND value == %@", "save-routine-name", routine))
                .firstMatch.appears(within: 5),
            "Every key reached the name"
        )
        app.buttons["save-workout-routine"].tap()
        let saved = app.alerts["Routine saved"]
        XCTAssertTrue(saved.appears(within: 10))
        saved.buttons["OK"].tap()
        XCTAssertTrue(app.staticTexts[routine].appears(within: 10))
        app.tabBars.buttons["History"].tap()
        let record = app.staticTexts[title]
        XCTAssertTrue(record.appears(within: 10), "History keeps the workout's own title")
        record.tap()
        XCTAssertTrue(app.buttons["save-as-routine"].appears(within: 10))
    }

    @MainActor
    func testCaptureEmptyStartedWorkoutLightDarkAndLargeText() throws {
        let app = launch(fixture: "empty-started-workout", animations: false)
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.buttons["exercise-actions-1"].appears(within: 10))
        settle()
        capture(app, name: "adhoc-light")
        app.buttons["exercise-actions-0"].tap()
        XCTAssertTrue(app.buttons["Remove exercise"].appears(within: 10))
        capture(app, name: "adhoc-actions")
        // Menu items exist before the menu accepts touches; a bare tap during its opening
        // was ignored on the hosted runner (PR #136, run 49864813529).
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "Remove exercise")), "The exercise menu offers Remove")
        XCTAssertTrue(app.alerts.firstMatch.appears(within: 10), "Removing an exercise asks first")
        capture(app, name: "adhoc-remove")
        app.alerts.buttons["Keep exercise"].tap()
        // Dark and large text share one relaunch: each costs about 6 s of automation setup.
        app.terminate()
        app.launchEnvironment["ROOK_FIXTURE"] = nil
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "dark"
        app.launchArguments = [
            "-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"
        ]
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.buttons["exercise-actions-0"].appears(within: 10))
        capture(app, name: "adhoc-large-dark")
    }

    @MainActor
    func testPlateCalculatorLoadsTheBarFromTheSetRow() throws {
        let app = launch(fixture: "plates", animations: false)
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        let line = { (index: Int) in app.buttons["plate-summary-0-\(index)"] }
        XCTAssertTrue(line(1).appears(within: 10), "Barbell rows show plates without a tap")
        XCTAssertEqual(line(0).label, "Plates per side: 20 kilograms")
        XCTAssertEqual(line(1).label, "Plates per side: 25, 25, 10 kilograms")
        XCTAssertTrue(line(3).label.hasPrefix("Can’t make 141 kilograms."), line(3).label)

        // One tap opens the sheet at the row's weight; editing its target changes nothing.
        line(2).tap()
        let target = app.textFields["plates-target"]
        XCTAssertTrue(target.appears(within: 10))
        XCTAssertEqual(target.value as? String, "140")
        XCTAssertTrue(app.descendants(matching: .any)["plates-result"].label.contains("25, 25, 10"))
        typeAtEnd(target, XCUIKeyboardKey.delete.rawValue)  // 140 → 14, lighter than the bar
        XCTAssertTrue(app.descendants(matching: .any)["plates-unreachable"].appears(within: 10))
        app.buttons["plates-done"].tap()
        XCTAssertTrue(target.disappears(within: 10))
        XCTAssertEqual(app.textFields["weight-0-2"].value as? String, "140", "The sheet never writes its target")
        XCTAssertEqual(app.buttons["complete-0-2"].value as? String, "Not completed")

        // Unreachable: Use this weight sets the nearest load without completing the set.
        line(3).tap()
        XCTAssertTrue(app.descendants(matching: .any)["plates-unreachable"].appears(within: 10))
        app.buttons["use-weight-142.5"].tap()
        XCTAssertTrue(target.disappears(within: 10))
        XCTAssertTrue(app.textFields.matching(NSPredicate(format: "identifier == %@ AND value == %@", "weight-0-3", "142.5")).firstMatch.appears(within: 10))
        XCTAssertEqual(app.buttons["complete-0-3"].value as? String, "Not completed")
        XCTAssertEqual(line(3).label, "Plates per side: 25, 25, 10, 1.25 kilograms")

        // A row without a weight still opens the calculator.
        reveal(line(4), in: app)
        XCTAssertEqual(line(4).label, "Plate calculator")
        line(4).tap()
        XCTAssertTrue(text("Enter a target weight to see the plates.", in: app).appears(within: 10))
        app.buttons["plates-done"].tap()
        XCTAssertTrue(target.disappears(within: 10))

        // The chosen bar is remembered for the exercise across relaunch.
        line(2).tap()
        XCTAssertTrue(target.appears(within: 10))
        app.buttons["plates-bar"].tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Technique bar")), "The bar menu lists the Technique bar")
        XCTAssertTrue(app.descendants(matching: .any).matching(NSPredicate(format: "identifier == %@ AND label CONTAINS %@", "plates-result", "25, 25, 10, 2.5")).firstMatch.appears(within: 10))
        app.buttons["plates-done"].tap()
        XCTAssertTrue(target.disappears(within: 10))
        app.terminate()
        app.launchEnvironment["ROOK_FIXTURE"] = nil
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(line(2).appears(within: 10))
        XCTAssertEqual(line(2).label, "Plates per side: 25, 25, 10, 2.5 kilograms", "Back squat keeps the Technique bar")

        // SC-004: change one plate count in Settings and see the row follow.
        let started = Date()
        app.buttons["Close"].tap()
        app.tabBars.buttons["Settings"].tap()
        tapHittable(app.buttons.matching(identifier: "plates-and-bars"), "Settings links to Plates and bars")
        let tens = app.steppers["plate-count-10"]
        XCTAssertTrue(tens.appears(within: 10))
        let count = { (weight: String, value: Int) in
            app.steppers.matching(NSPredicate(format: "identifier == %@ AND value == %@", "plate-count-\(weight)", "\(value)")).firstMatch
        }
        for remaining in [3, 2, 1, 0] {
            app.buttons["plate-count-10-Decrement"].tap()
            XCTAssertTrue(count("10", remaining).appears(within: 5), "Each step saves")
        }
        app.buttons["lb"].tap()
        XCTAssertTrue(count("45", 10).appears(within: 10), "The lb inventory is separate and unchanged")
        XCTAssertLessThan(Date().timeIntervalSince(started), 60, "SC-004: under a minute")
        app.tabBars.buttons["Routines"].tap()
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(line(2).appears(within: 10))
        XCTAssertEqual(line(2).label, "Plates per side: 25, 25, 5, 5, 2.5 kilograms")
    }

    @MainActor
    func testWarmUpsAreAddedFromTheExerciseMenu() throws {
        let app = launch(fixture: "warmup-workout", animations: false)
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.textFields["weight-0-0"].appears(within: 10))
        let weight = { (index: Int, value: String) in
            app.textFields.matching(NSPredicate(format: "identifier == %@ AND value == %@", "weight-0-\(index)", value)).firstMatch
        }
        let item = { (title: String) in app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", title)) }

        // SC-001: the menu, then its warm-up item; no typing.
        tapHittable(app.buttons.matching(identifier: "exercise-actions-0"), "The exercise menu opens")
        XCTAssertTrue(item("Add warm-ups").firstMatch.appears(within: 10))
        XCTAssertEqual(item("Add warm-ups").firstMatch.label, "Add warm-ups, to 140 kg", "The item names its target")
        tapHittable(item("Add warm-ups"), "Add warm-ups is offered")
        for (index, load) in ["20", "55", "85", "112.5"].enumerated() {
            XCTAssertTrue(weight(index, load).appears(within: 10), "Warm-up \(index + 1) is \(load) kg")
            XCTAssertEqual(app.buttons["set-kind-0-\(index)"].label, "Set \(index + 1), Warm-up")
            XCTAssertEqual(app.buttons["complete-0-\(index)"].value as? String, "Not completed")
        }
        reveal(weight(4, "140"), in: app)
        XCTAssertTrue(weight(4, "140").exists, "The working sets follow the warm-ups")

        // Redo keeps the same rows for the same target.
        reveal(app.buttons["exercise-actions-0"], in: app, towardTop: true)
        tapHittable(app.buttons.matching(identifier: "exercise-actions-0"), "The exercise menu opens again")
        XCTAssertTrue(item("Redo warm-ups").firstMatch.appears(within: 10))
        XCTAssertEqual(item("Redo warm-ups").firstMatch.label, "Redo warm-ups, to 140 kg")
        tapHittable(item("Redo warm-ups"), "Redo warm-ups is offered")
        XCTAssertTrue(weight(3, "112.5").appears(within: 10))
        reveal(weight(4, "140"), in: app)
        XCTAssertTrue(weight(4, "140").exists, "Redo replaces the warm-ups instead of adding more")

        // SC-005 and FR-011: change one step, see a refused change, restore the default.
        let started = Date()
        app.buttons["Close"].tap()
        app.tabBars.buttons["Settings"].tap()
        tapHittable(app.buttons.matching(identifier: "warmup-scheme"), "Settings links to Warm-ups")
        let step = { (index: Int, value: String) in
            app.buttons.matching(NSPredicate(
                format: "identifier == %@ AND (label CONTAINS %@ OR value CONTAINS %@)", "warmup-step-\(index)-load", value, value
            )).firstMatch
        }
        XCTAssertTrue(step(3, "80%").appears(within: 10))
        tapHittable(app.buttons.matching(identifier: "warmup-step-3-load"), "The last step's load opens")
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "85%")), "85% is offered")
        XCTAssertTrue(step(3, "85%").appears(within: 10), "The change saves")
        tapHittable(app.buttons.matching(identifier: "warmup-step-2-load"), "The third step's load opens")
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "40%")), "40% is offered")
        XCTAssertTrue(text("Warm-up percentages must rise from step to step.", in: app).appears(within: 10))
        app.alerts.buttons["OK"].tap()
        XCTAssertTrue(step(2, "60%").appears(within: 10), "A refused change keeps the stored scheme")
        app.buttons["restore-warmup-default"].tap()
        XCTAssertTrue(step(3, "80%").appears(within: 10))
        XCTAssertTrue(app.buttons["restore-warmup-default"].disappears(within: 10), "The default needs no restore")
        XCTAssertLessThan(Date().timeIntervalSince(started), 60, "SC-005: under a minute")
    }

    @MainActor
    func testRecordIsMarkedWhenSetAndListedInProgress() throws {
        let app = launch(fixture: "records-history", animations: false)
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        // VoiceOver hears a record on the completion button that set it.
        let recorded = { (index: Int) in
            app.buttons.matching(NSPredicate(format: "identifier == %@ AND value CONTAINS %@", "complete-0-\(index)", "Record:")).firstMatch
        }
        XCTAssertTrue(app.buttons["complete-0-1"].appears(within: 10))
        XCTAssertFalse(recorded(1).exists, "No record before the set is completed")

        // SC-005: completing 145 × 5 marks it at once; 140 × 5 ties the baseline.
        app.buttons["complete-0-1"].tap()
        XCTAssertTrue(recorded(1).appears(within: 10))
        XCTAssertEqual(recorded(1).value as? String, "Completed. Record: Heaviest weight, Estimated 1RM")
        app.buttons["complete-0-0"].tap()
        XCTAssertEqual(app.buttons["complete-0-0"].value as? String, "Completed", "A tie is not a record")
        app.buttons["complete-0-1"].tap()
        XCTAssertTrue(recorded(1).disappears(within: 10), "Un-completing removes the record")
        app.buttons["complete-0-1"].tap()
        XCTAssertTrue(recorded(1).appears(within: 10))

        // D4: History keeps the marker on the set that set it, and the baseline has none.
        app.buttons["skip-rest"].tap()
        app.buttons["finish-workout"].tap()
        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 10))
        app.tabBars.buttons["History"].tap()
        let sessions = app.staticTexts.matching(NSPredicate(format: "label == %@", "Squat day"))
        XCTAssertTrue(sessions.firstMatch.appears(within: 10))
        XCTAssertEqual(sessions.count, 2)
        sessions.element(boundBy: 0).tap()
        let marked = app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", "Record: Heaviest weight"))
        XCTAssertTrue(marked.firstMatch.appears(within: 10))
        let row = { (load: String) in
            app.descendants(matching: .any).matching(NSPredicate(
                format: "label CONTAINS %@ AND label CONTAINS %@", load, "Record:"
            )).firstMatch
        }
        XCTAssertTrue(row("145 kg × 5").exists, "145 × 5 carries the record")
        XCTAssertFalse(row("140 kg × 5").exists, "Only 145 × 5 is marked")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssertTrue(sessions.element(boundBy: 1).appears(within: 10))
        sessions.element(boundBy: 1).tap()
        XCTAssertTrue(app.buttons["exercise-progress-rook:barbell-back-squat"].appears(within: 10))
        XCTAssertFalse(marked.firstMatch.exists, "The first session is a baseline")

        // FR-010: the exercise's page lists the records after the chart; a row opens its workout.
        app.tabBars.buttons["Progress"].tap()
        let exercise = app.buttons["progress-rook:barbell-back-squat-weightReps"]
        XCTAssertTrue(exercise.appears(within: 10))
        exercise.tap()
        let record = { (identifier: String, value: String) in
            app.descendants(matching: .any).matching(NSPredicate(format: "identifier == %@ AND label CONTAINS %@", identifier, value)).firstMatch
        }
        let heaviest = record("record-heaviestWeight", "145 kg")
        reveal(heaviest, in: app)
        XCTAssertTrue(heaviest.appears(within: 10))
        XCTAssertTrue(record("record-estimatedOneRepMax", "169.2 kg").exists)
        XCTAssertTrue(record("record-bestSetVolume", "100 × 12").exists, "100 × 12 still holds set volume")
        let session = record("record-bestSessionVolume", "1")
        reveal(session, in: app)
        XCTAssertTrue(session.label.contains("1900") || session.label.contains("1,900"), session.label)
        let reps = record("reps-at-1", "12 reps")
        reveal(reps, in: app)
        XCTAssertTrue(reps.exists && reps.label.contains("100 kg"), reps.label)
        reveal(heaviest, in: app, towardTop: true)
        heaviest.tap()
        XCTAssertTrue(app.descendants(matching: .any).matching(NSPredicate(format: "label CONTAINS %@", "Record: Heaviest weight")).firstMatch.appears(within: 10), "The row opens the workout that set it")
    }

    /// Spec 006. The fixture's workouts, oldest first: Leg day 2 × 100 × 8, Full body 285 lb × 6,
    /// started empty 80 × 15, and Leg day 140, 145, 140 × 5 after a warm-up.
    @MainActor
    func testExerciseHistoryCombinesRoutinesAndDescribesItsCharts() throws {
        let app = launch(fixture: "exercise-history", animations: false)
        XCTAssertTrue(app.tabBars.buttons["Progress"].appears(within: 20))
        app.tabBars.buttons["Progress"].tap()
        let row = app.buttons["progress-rook:barbell-back-squat-weightReps"]
        XCTAssertTrue(row.appears(within: 10))
        XCTAssertTrue(row.label.contains("4 workouts"), row.label)
        row.tap()

        // The page opens on Estimated 1RM; its summary gives the figures shown (FR-011).
        let chart = { (parts: [String]) in
            app.descendants(matching: .any).matching(NSCompoundPredicate(andPredicateWithSubpredicates:
                parts.map { NSPredicate(format: "label CONTAINS %@", $0) })).firstMatch
        }
        XCTAssertTrue(
            chart(["Estimated 1RM per workout, kilograms. 3 workouts, ", "Latest 169.2, highest 169.2."]).appears(within: 10)
        )
        XCTAssertTrue(text("Epley formula", in: app).exists, "The formula is named beside the chart")
        capture(app, name: "exercise-page-light")

        let session = { (index: Int) in app.buttons["session-\(index)"] }
        let expect = { (index: Int, parts: [String]) in
            self.reveal(session(index), in: app)
            for part in parts { XCTAssertTrue(session(index).label.contains(part), "\(part) in \(session(index).label)") }
        }
        expect(0, ["169.2 kg", "Leg day", "140 kg × 5, 145 kg × 5, 140 kg × 5"])
        XCTAssertFalse(session(0).label.contains("60 kg"), "The warm-up isn't listed")
        expect(1, ["No estimate", "Evening workout", "80 kg × 15"])
        expect(2, ["155.1 kg", "Full body", "285 lb × 6"])
        expect(3, ["126.7 kg", "Leg day", "2 × 100 kg × 8"])

        let picker = app.buttons["chart-metric"]
        reveal(picker, in: app, towardTop: true)
        // A row partly under the navigation bar reports as hittable, but the bar takes the tap.
        let bar = app.navigationBars.firstMatch
        for _ in 0..<3 where picker.frame.minY < bar.frame.maxY { app.swipeDown() }
        picker.tap()
        let choice = { (name: String) in app.buttons.matching(NSPredicate(format: "label == %@", name)) }
        XCTAssertTrue(choice("Session volume").firstMatch.appears(within: 10))
        for name in ["Heaviest weight", "Best set volume"] { XCTAssertTrue(choice(name).firstMatch.exists, name) }
        tapHittable(choice("Session volume"), "The chart menu offers session volume")
        let volume = chart(["Session volume per workout, kilograms. 4 workouts, ", "Latest 2125, highest 2125."])
        XCTAssertTrue(volume.appears(within: 10))
        XCTAssertTrue(
            volume.descendants(matching: .any).matching(NSPredicate(format: "value == %@", "775.64 kg")).firstMatch.exists,
            "Each point reads its value"
        )

        // A row opens its workout; the exercise's name there opens the same page (D2).
        reveal(session(0), in: app)
        session(0).tap()
        let link = app.buttons["exercise-progress-rook:barbell-back-squat"]
        XCTAssertTrue(link.appears(within: 10))
        XCTAssertGreaterThanOrEqual(link.frame.height, 44)
        link.tap()
        XCTAssertTrue(chart(["Estimated 1RM per workout"]).appears(within: 10), "The exercise's name opens its page")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssertTrue(app.buttons["edit-history-workout"].appears(within: 10), "Back returns to the workout")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        XCTAssertTrue(session(0).appears(within: 10))
        XCTAssertTrue(session(0).label.contains("2125 kg"), "Back returns to the same chart: \(session(0).label)")

        // The unit setting changes charted values, never what was entered (FR-010).
        app.tabBars.buttons["Settings"].tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Weight unit")), "Settings has a weight unit")
        tapHittable(choice("Pounds"), "Settings offers pounds")
        app.tabBars.buttons["Progress"].tap()
        XCTAssertTrue(session(0).appears(within: 10))
        expect(2, ["1710 lb", "285 lb × 6"])
        reveal(session(0), in: app, towardTop: true)
        expect(0, ["4684.82 lb", "140 kg × 5"])
        reveal(picker, in: app, towardTop: true)
        XCTAssertTrue(chart(["Session volume per workout, pounds.", "Latest 4684.82, highest 4684.82."]).appears(within: 10))
    }

    @MainActor
    func testCapturePlateCalculatorLightDarkAndLargeText() throws {
        let app = launch(fixture: "plates", animations: false)
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        XCTAssertTrue(app.buttons["plate-summary-0-3"].appears(within: 10))
        capture(app, name: "plates-rows-light")
        app.buttons["plate-summary-0-2"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["plates-result"].appears(within: 10))
        settle()
        capture(app, name: "plates-sheet-light")
        app.buttons["plates-done"].tap()
        XCTAssertTrue(app.buttons["plates-done"].disappears(within: 10))
        app.buttons["plate-summary-0-3"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["plates-unreachable"].appears(within: 10))
        settle()
        capture(app, name: "plates-unreachable-light")
        // Dark and large text share one relaunch: each costs about 6 s of automation setup.
        app.terminate()
        app.launchEnvironment["ROOK_FIXTURE"] = nil
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = "dark"
        app.launchArguments = ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXXXL"]
        app.launch()
        XCTAssertTrue(app.buttons["resume-workout"].appears(within: 20))
        app.buttons["resume-workout"].tap()
        let line = app.buttons["plate-summary-0-1"]
        XCTAssertTrue(app.buttons["plate-summary-0-0"].appears(within: 10) || app.buttons["complete-0-0"].appears(within: 10))
        reveal(line, in: app)
        XCTAssertTrue(line.isHittable, "The plate line is reachable at the largest text size")
        capture(app, name: "plates-rows-large-dark")
        line.tap()
        XCTAssertTrue(app.descendants(matching: .any)["plates-result"].appears(within: 10))
        settle()
        capture(app, name: "plates-sheet-large-dark")
    }

    @MainActor
    func testCompletedWorkoutIsCorrectedFromHistory() throws {
        let app = launch(fixture: "history-correction", animations: false)
        openHistoryWorkout(in: app)
        XCTAssertTrue(text("1000 kg × 5", in: app).appears(within: 10), "The mistyped set is shown as saved")
        XCTAssertFalse(app.descendants(matching: .any)["history-edited"].exists, "Never-edited workouts have no mark")

        app.buttons["edit-history-workout"].tap()
        // One keystroke each: typing costs about 0.4 s per key on hosted runners.
        typeAtEnd(app.textFields["history-weight-0-0"], XCUIKeyboardKey.delete.rawValue)  // 1000 → 100
        app.buttons["history-save"].tap()
        XCTAssertTrue(app.buttons["history-save"].disappears(within: 10), "Saving closes the editor")
        XCTAssertTrue(text("100 kg × 5", in: app).appears(within: 10), "The detail shows the correction")
        XCTAssertFalse(text("1000 kg × 5", in: app).exists)
        XCTAssertTrue(app.descendants(matching: .any)["history-edited"].appears(within: 10), "The workout is marked edited")

        app.buttons["edit-history-workout"].tap()
        typeAtEnd(app.textFields["history-weight-0-0"], "5")  // 100 → 1005
        app.buttons["history-cancel"].tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "Discard changes")), "Cancelling asks before discarding")
        XCTAssertTrue(app.buttons["history-cancel"].disappears(within: 10))
        XCTAssertTrue(text("100 kg × 5", in: app).appears(within: 10), "Discarded changes leave the workout unchanged")
        XCTAssertFalse(text("1005 kg × 5", in: app).exists)

        app.tabBars.buttons["Progress"].tap()
        tapHittable(app.buttons.matching(NSPredicate(format: "label BEGINSWITH %@", "Synthetic squat")), "Progress lists the exercise")
        let session = app.buttons["session-0"]
        reveal(session, in: app)
        XCTAssertTrue(session.label.contains("100 kg × 5"), "Progress uses the corrected value: \(session.label)")
        XCTAssertFalse(text("1000 kg", in: app).exists)
    }

    @MainActor
    func testDeletingAWorkoutAsksForConfirmation() throws {
        let app = launch(fixture: "history-correction", animations: false)
        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 20))
        app.tabBars.buttons["History"].tap()
        let row = app.staticTexts["Synthetic correction"]
        XCTAssertTrue(row.appears(within: 10))
        row.swipeLeft()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "Delete")), "The row offers Delete")
        let alert = app.alerts["Delete this workout?"]
        XCTAssertTrue(alert.appears(within: 10), "Deleting asks for confirmation")
        XCTAssertTrue(
            alert.staticTexts.matching(NSPredicate(format: "label CONTAINS %@", "Backups you made earlier still include it")).firstMatch.exists,
            "The confirmation says earlier backups keep the workout"
        )
        alert.buttons["Cancel"].tap()
        XCTAssertTrue(alert.disappears(within: 10))
        XCTAssertTrue(row.exists, "Cancelling keeps the workout")

        row.swipeLeft()
        tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "Delete")), "The row offers Delete again")
        XCTAssertTrue(alert.appears(within: 10))
        alert.buttons["Delete workout"].tap()
        XCTAssertTrue(row.disappears(within: 10), "Confirming removes the workout")

        app.terminate()
        app.launch()
        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 20))
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(app.staticTexts["Your story starts with a session"].appears(within: 10), "Still deleted after relaunch")
        XCTAssertFalse(app.staticTexts["Synthetic correction"].exists)
        app.tabBars.buttons["Progress"].tap()
        XCTAssertTrue(app.staticTexts["Progress needs a starting point"].appears(within: 10))
    }

    @MainActor
    func testEditedTimingChangesDuration() throws {
        let app = launch(fixture: "history-long-session", animations: false)
        openHistoryWorkout(in: app)
        XCTAssertTrue(text("300:00", in: app).appears(within: 10), "The session lasted five hours")
        app.buttons["edit-history-workout"].tap()
        let add = app.buttons["history-add-pause"]
        XCTAssertTrue(add.appears(within: 10))
        add.tap()
        XCTAssertTrue(text("295:00", in: app).appears(within: 10), "A five-minute pause shortens the duration")
        app.buttons["history-save"].tap()
        XCTAssertTrue(app.buttons["history-save"].disappears(within: 10))
        XCTAssertTrue(text("295:00", in: app).appears(within: 10), "The detail shows the new duration")
        XCTAssertTrue(text("05:00", in: app).appears(within: 10), "The detail shows the paused time")
    }

    /// Opens the fixture's only finished workout from History.
    @MainActor
    private func openHistoryWorkout(in app: XCUIApplication) {
        XCTAssertTrue(app.tabBars.buttons["History"].appears(within: 20))
        app.tabBars.buttons["History"].tap()
        let row = app.staticTexts["Synthetic correction"]
        XCTAssertTrue(row.appears(within: 10))
        row.tap()
        XCTAssertTrue(app.buttons["edit-history-workout"].appears(within: 10))
    }

    /// Types at the end of a trailing-aligned field (tapping its edge places the cursor there).
    @MainActor
    private func typeAtEnd(_ field: XCUIElement, _ text: String) {
        XCTAssertTrue(field.appears(within: 10))
        field.coordinate(withNormalizedOffset: CGVector(dx: 1, dy: 0.5)).withOffset(CGVector(dx: -1, dy: 0)).tap()
        field.typeText(text)
    }

    /// Any element whose label or value contains `text`.
    @MainActor
    private func text(_ text: String, in app: XCUIApplication) -> XCUIElement {
        app.descendants(matching: .any)
            .matching(NSPredicate(format: "label CONTAINS %@ OR value CONTAINS %@", text, text)).firstMatch
    }

    /// Unencrypted exports warn before any file and hand it to the share sheet (spec 011). Temporary
    /// files are checked by the app-hosted ExportFilesTests, which can see the app's tmp folder.
    @MainActor
    func testUnencryptedExportWarnsBeforeAnyFileAndShares() throws {
        let app = launch(fixture: "history-correction", animations: false, environment: ["ROOK_TEST_FILES": "1"])
        XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
        app.tabBars.buttons["Settings"].tap()
        let entry = app.buttons["export-data"]
        reveal(entry, in: app)
        XCTAssertTrue(entry.appears(within: 10), "Your data offers an unencrypted copy")
        XCTAssertLessThan(
            app.buttons["Create encrypted backup"].frame.minY, entry.frame.minY,
            "The encrypted backup stays first"
        )
        entry.tap()
        let start = app.buttons["export-start"]
        XCTAssertTrue(start.appears(within: 10))
        XCTAssertTrue(text("Kilograms and km", in: app).exists, "The units start from the lifter's")
        XCTAssertTrue(text("Hevy reads only kilograms.", in: app).exists)

        let warning = app.alerts["This file isn't encrypted"]
        start.tap()
        XCTAssertTrue(warning.appears(within: 10), "The warning comes before any file")
        tapHittable(warning.buttons.matching(NSPredicate(format: "label == %@", "Cancel")), "The warning can be cancelled")
        XCTAssertTrue(warning.disappears(within: 10))
        XCTAssertFalse(shareSheet(in: app).exists, "Cancel shares nothing")

        for format in ["Strong CSV", "JSON archive"] {
            tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", format)), "The screen offers \(format)")
            start.tap()
            XCTAssertTrue(warning.appears(within: 10), "The warning comes before \(format)")
            tapHittable(warning.buttons.matching(NSPredicate(format: "label == %@", "Export")), "The warning confirms \(format)")
            let sheet = shareSheet(in: app)
            XCTAssertTrue(sheet.appears(within: 20), "Confirming shares the \(format) file")
            let close = app.buttons["header.closeButton"]
            XCTAssertTrue(close.appears(within: 10), "The share sheet can be closed")
            close.tap()
            XCTAssertTrue(sheet.disappears(within: 10), "The share sheet closes")
            XCTAssertTrue(start.appears(within: 10), "Closing returns to the export screen")
            XCTAssertTrue(
                savedFiles(in: app, match: "staged:0"),
                "Closing the share sheet removes rook's copy of the \(format) file (spec 011, FR-005)"
            )
        }
    }

    /// A synthetic Strong file previews without writing, asks for units, and imports into
    /// History (spec 012, US1). `ROOK_TEST_IMPORT_FILE` stands in for the system file picker.
    @MainActor
    func testStrongImportPreviewsThenAddsWorkouts() throws {
        let app = launchForImport(file: "no-unit.csv")
        openImport(in: app)
        capture(app, name: "import-start")
        app.buttons["import-choose"].tap()
        let confirm = app.buttons["import-confirm"]
        XCTAssertTrue(app.descendants(matching: .any)["import-source"].appears(within: 20), "The file is previewed")
        XCTAssertTrue(text("2 workouts, 8 sets", in: app).exists, "The preview counts what it found")
        XCTAssertTrue(text("Kilograms and km", in: app).exists, "A file without units asks for them")
        XCTAssertTrue(text("Mystery Lift", in: app).exists, "The preview lists each exercise name")
        capture(app, name: "import-preview")

        app.buttons["import-cancel"].tap()
        XCTAssertTrue(app.buttons["import-choose"].appears(within: 10), "Cancel leaves the preview")
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(
            app.staticTexts["Your story starts with a session"].appears(within: 10),
            "Nothing was written before Import"
        )

        app.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(app.buttons["import-choose"].appears(within: 10))
        app.buttons["import-choose"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["import-source"].appears(within: 20))

        // US2: match "Mystery Lift" to a library exercise instead of creating one.
        let mystery = app.buttons["import-match-3"]
        reveal(mystery, in: app)
        XCTAssertTrue(mystery.label.contains("New exercise"), mystery.label)
        mystery.tap()
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.appears(within: 10), "The exercise picker opens")
        XCTAssertTrue(app.buttons["import-create-exercise"].exists, "The picker offers a new exercise")
        search.tap()
        search.typeText("Barbell curl")
        let curl = app.buttons["exercise-option-rook:barbell-curl"]
        XCTAssertTrue(curl.appears(within: 10))
        curl.tap()
        XCTAssertTrue(
            app.buttons.matching(NSPredicate(format: "identifier == %@ AND label CONTAINS %@", "import-match-3", "Barbell curl"))
                .firstMatch.appears(within: 20),
            "The preview follows the choice"
        )

        reveal(confirm, in: app)
        confirm.tap()
        let done = app.alerts["Import complete"]
        XCTAssertTrue(done.appears(within: 20), "The import finishes")
        tapHittable(done.buttons.matching(NSPredicate(format: "label == %@", "OK")), "The summary closes")
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(text("Synthetic Push", in: app).appears(within: 10), "Imported workouts are in History")
        XCTAssertTrue(text("Synthetic Run", in: app).exists)

        // US3: the same file again adds nothing.
        app.tabBars.buttons["Settings"].tap()
        let entry = app.buttons["import-workouts"]
        reveal(entry, in: app)
        entry.tap()
        XCTAssertTrue(app.buttons["import-choose"].appears(within: 10))
        app.buttons["import-choose"].tap()
        XCTAssertTrue(app.descendants(matching: .any)["import-source"].appears(within: 20))
        XCTAssertTrue(text("0 workouts, 0 sets", in: app).exists, "Nothing is new")
        XCTAssertTrue(text("Already imported", in: app).exists, "The preview says the file was imported")
        reveal(confirm, in: app)
        XCTAssertFalse(confirm.isEnabled, "Import is off when nothing is new")
    }

    /// A synthetic Hevy file imports from the same row: the preview names the app and the file's
    /// own units, asks for none, and the import is listed as Hevy (spec 014, US1).
    @MainActor
    func testHevyImportPreviewsThenAddsWorkouts() throws {
        let app = launchForImport(file: "kg-km.csv", folder: "hevy", appearance: "dark")
        openImport(in: app)
        capture(app, name: "import-start-dark")
        app.buttons["import-choose"].tap()
        let confirm = app.buttons["import-confirm"]
        XCTAssertTrue(app.descendants(matching: .any)["import-source"].appears(within: 20), "The file is previewed")
        XCTAssertTrue(text("Hevy", in: app).exists, "The preview names the app")
        XCTAssertTrue(text("4 workouts, 19 sets", in: app).exists, "The preview counts what it found")
        XCTAssertTrue(
            text("From the file: kilograms and kilometres", in: app).exists,
            "Hevy's units come from the file"
        )
        XCTAssertFalse(app.descendants(matching: .any)["import-unit"].exists, "No units are asked")
        capture(app, name: "import-hevy-preview-dark")
        reveal(confirm, in: app)
        confirm.tap()
        let done = app.alerts["Import complete"]
        XCTAssertTrue(done.appears(within: 20), "The import finishes")
        tapHittable(done.buttons.matching(NSPredicate(format: "label == %@", "OK")), "The summary closes")

        let list = app.buttons["import-batches"]
        reveal(list, in: app)
        XCTAssertTrue(list.appears(within: 10), "Your data lists the import")
        list.tap()
        XCTAssertTrue(
            app.descendants(matching: .any)
                .matching(NSPredicate(format: "label BEGINSWITH %@", "Hevy ·")).firstMatch
                .appears(within: 10),
            "Imported history names the app"
        )
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(text("Synthetic Push", in: app).appears(within: 10), "Imported workouts are in History")
    }

    /// Settings' Backups section: no backup yet, reminders off until turned on, Monthly first,
    /// and a denied permission keeps the choice with a note (spec 015, US1, US2, FR-010).
    /// `ROOK_TEST_NOTIFICATIONS` stands in for the system center, so no permission prompt appears.
    @MainActor
    func testBackupRemindersShowTheLastBackupAndTheirSetting() throws {
        for permission in ["granted", "denied"] {
            let app = XCUIApplication()
            app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
            app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
            app.launchEnvironment["ROOK_TEST_NOTIFICATIONS"] = permission
            // The denied run is dark, so the captures cover both appearances in two launches.
            let appearance = permission == "granted" ? "light" : "dark"
            app.launchEnvironment["ROOK_TEST_APPEARANCE"] = appearance
            app.launch()
            XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
            app.tabBars.buttons["Settings"].tap()
            let last = app.descendants(matching: .any)["backup-last"]
            reveal(last, in: app)
            XCTAssertTrue(last.appears(within: 10), "Settings shows the last backup")
            XCTAssertTrue(last.label.contains("None yet"), last.label)
            let toggle = app.switches["backup-reminders"]
            reveal(toggle, in: app)
            XCTAssertEqual(toggle.value as? String, "0", "reminders are off by default")
            XCTAssertFalse(app.descendants(matching: .any)["backup-cadence"].exists)
            capture(app, name: "backups-off-\(appearance)")
            toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
            let cadence = app.buttons["backup-cadence"]
            XCTAssertTrue(cadence.appears(within: 10), "the interval appears once reminders are on")
            XCTAssertTrue(text("Monthly", in: app).exists, "reminders start at Monthly")
            let status = app.descendants(matching: .any)["backup-reminders-status"]
            if permission == "granted" {
                XCTAssertFalse(status.exists)
                reveal(cadence, in: app)
                cadence.tap()
                tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", "Weekly")), "Weekly is offered")
                XCTAssertTrue(
                    app.buttons.matching(NSPredicate(format: "identifier == %@ AND label CONTAINS %@", "backup-cadence", "Weekly"))
                        .firstMatch.appears(within: 10),
                    "the interval changes"
                )
                capture(app, name: "backups-on-light")
            } else {
                XCTAssertTrue(status.appears(within: 10), "a denied permission is explained")
                XCTAssertEqual(toggle.value as? String, "1", "the choice stays on")
                capture(app, name: "backups-on-denied-dark")
            }
            app.terminate()
        }
    }

    /// The one-time nudge after a finished workout brings the library to three or more, with no
    /// backup and reminders off; "Remind me monthly" turns reminders on, and it never returns
    /// (spec 015, US4, FR-015, FR-016).
    /// A save goes through the app's own completion code, without the system's save dialog
    /// (`ROOK_TEST_SAVE`, #184; spec 015 quickstart 3.2, FR-002, SC-005, SC-006). One launch
    /// cancels, then fails, then saves.
    @MainActor
    func testSavingABackupRecordsItAndACancelOrFailureDoesNot() throws {
        let app = launch(
            fixture: "exercise-history", animations: false,
            environment: ["ROOK_TEST_SAVE": "cancel,fail,save", "ROOK_TEST_NOTIFICATIONS": "granted"]
        )
        XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
        app.tabBars.buttons["Settings"].tap()
        XCTAssertTrue(lastBackup(in: app).label.contains("None yet"), "No backup yet")

        createBackup(in: app)
        XCTAssertFalse(app.alerts["Backup saved"].appears(within: 3), "A cancelled save says nothing")
        XCTAssertTrue(savedFiles(in: app, match: "saved:0 "), "A cancelled save writes nothing")
        encryptAndSave(in: app)
        let failure = app.alerts["rook couldn't complete that"]
        XCTAssertTrue(failure.appears(within: 20), "A failed save is reported")
        failure.buttons.matching(NSPredicate(format: "label == %@", "OK")).firstMatch.tap()
        XCTAssertTrue(failure.disappears(within: 10))
        app.navigationBars.buttons.element(boundBy: 0).tap()
        let unchanged = lastBackup(in: app)
        XCTAssertTrue(unchanged.label.contains("None yet"), "A cancel or failure records nothing: \(unchanged.label)")

        createBackup(in: app)
        let done = app.alerts["Backup saved"]
        XCTAssertTrue(done.appears(within: 20), "A save is confirmed")
        done.buttons.matching(NSPredicate(format: "label == %@", "OK")).firstMatch.tap()
        XCTAssertTrue(done.disappears(within: 10))
        XCTAssertTrue(savedFiles(in: app, match: "saved:1 "), "The backup file is written")
        XCTAssertTrue(savedFiles(in: app, match: "age:yes"), "The saved file is an age-encrypted backup")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        let last = lastBackup(in: app)
        let today = Date().formatted(date: .abbreviated, time: .omitted)
        XCTAssertTrue(last.label.contains(today), "Settings shows today's backup: \(last.label)")
        XCTAssertFalse(last.label.contains("since"), "and no workouts since: \(last.label)")
        app.tabBars.buttons["Routines"].tap()
        finishOneSetWorkout(in: app)
        app.tabBars.buttons["Settings"].tap()
        let waiting = lastBackup(in: app)
        XCTAssertTrue(waiting.label.contains("1 workout since"), "A finished workout counts as waiting: \(waiting.label)")
    }

    /// Each format is saved without the share sheet, leaves no copy behind, and doesn't follow
    /// the device's region (spec 011 quickstart 3.4, FR-005, FR-009, SC-006; #184).
    @MainActor
    func testUnencryptedExportsAreSavedAndDontFollowTheRegion() throws {
        var csv: [String: [String]] = [:]
        for locale in ["en_US", "de_DE"] {
            let app = launch(
                fixture: "exercise-history", animations: false,
                environment: ["ROOK_TEST_SAVE": "save"], arguments: ["-AppleLocale", locale]
            )
            XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
            app.tabBars.buttons["Settings"].tap()
            let entry = app.buttons["export-data"]
            reveal(entry, in: app)
            entry.tap()
            let start = app.buttons["export-start"]
            XCTAssertTrue(start.appears(within: 10))
            let exports = [("Strong CSV", "Kilograms and km"), ("Strong CSV", "Pounds and miles"), ("JSON archive", nil)]
            for (index, (format, unit)) in exports.enumerated() {
                tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", format)), "\(locale): \(format) is offered")
                if let unit {
                    tapHittable(app.buttons.matching(NSPredicate(format: "label == %@", unit)), "\(locale): \(unit) is offered")
                }
                start.tap()
                let warning = app.alerts["This file isn't encrypted"]
                XCTAssertTrue(warning.appears(within: 10), "\(locale): the warning comes first")
                tapHittable(warning.buttons.matching(NSPredicate(format: "label == %@", "Export")), "\(locale): the warning confirms")
                XCTAssertTrue(warning.disappears(within: 10))
                XCTAssertTrue(savedFiles(in: app, match: "saved:\(index + 1) "), "\(locale): \(format) is saved")
                XCTAssertTrue(savedFiles(in: app, match: "staged:0"), "\(locale): rook keeps no copy of \(format)")
                XCTAssertTrue(savedFiles(in: app, match: "age:no"), "\(locale): the copy is unencrypted, as warned")
                let text = app.staticTexts["test-files-text"].label
                if let unit {
                    let lines = text.split(separator: "\n").map(String.init)
                    XCTAssertEqual(lines.first, "Date,Workout Name,Duration,Exercise Name,Set Order,Weight,Reps,Distance,Seconds,Notes,Workout Notes,RPE")
                    for line in lines.dropFirst() {
                        XCTAssertNotNil(
                            line.range(of: #"^\d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2},"#, options: .regularExpression),
                            "\(locale): dates are ISO, not the region's: \(line)"
                        )
                    }
                    XCTAssertTrue(text.contains(unit.hasPrefix("Kilograms") ? "129.27" : "220.46"), "\(locale): a point before decimals")
                    // Dates differ between launches by seconds; everything after them must match.
                    csv["\(locale) \(unit)"] = lines.map { $0.split(separator: ",", maxSplits: 1).last.map(String.init) ?? "" }
                } else {
                    XCTAssertTrue(text.hasPrefix("{"), "\(locale): the archive is JSON")
                }
            }
            app.terminate()
        }
        for unit in ["Kilograms and km", "Pounds and miles"] {
            XCTAssertEqual(csv["en_US \(unit)"], csv["de_DE \(unit)"], "The \(unit) CSV is the same in Germany (SC-006)")
        }
    }

    /// A real reminder, delivered by the system on the simulator and tapped from its banner,
    /// opens Create encrypted backup (spec 015 quickstart 3.3, FR-007; #184). The first
    /// reminder comes after a few seconds (`ROOK_TEST_REMINDER_AFTER`) instead of a month.
    @MainActor
    func testATappedBackupReminderOpensCreateEncryptedBackup() throws {
        let app = launch(fixture: "exercise-history", animations: false, environment: ["ROOK_TEST_REMINDER_AFTER": "8"])
        let springboard = XCUIApplication(bundleIdentifier: "com.apple.springboard")
        XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
        app.tabBars.buttons["Settings"].tap()
        let toggle = app.switches["backup-reminders"]
        reveal(toggle, in: app)
        toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
        // The system asks only the first time on this simulator.
        let allow = springboard.alerts.buttons["Allow"]
        if allow.appears(within: 5) { allow.tap() }
        XCTAssertTrue(app.buttons["backup-cadence"].appears(within: 10), "Reminders are on")
        XCTAssertFalse(
            app.descendants(matching: .any)["backup-reminders-status"].appears(within: 2),
            "Notifications are allowed; if this simulator once denied rook, allow it in Settings › Notifications"
        )
        XCUIDevice.shared.press(.home)
        let banner = springboard.descendants(matching: .any)
            .matching(NSPredicate(format: "label CONTAINS %@", "Time for a backup")).firstMatch
        XCTAssertTrue(banner.appears(within: 40), "The reminder is delivered")
        XCTAssertFalse(banner.label.contains("squat"), "It holds no training data: \(banner.label)")
        banner.tap()
        XCTAssertTrue(app.navigationBars["Encrypted backup"].appears(within: 20), "Tapping it opens Create encrypted backup")
        app.navigationBars.buttons.element(boundBy: 0).tap()
        reveal(toggle, in: app)
        toggle.coordinate(withNormalizedOffset: CGVector(dx: 0.93, dy: 0.5)).tap()
        XCTAssertTrue(app.buttons["backup-cadence"].disappears(within: 10), "Turning reminders off removes the rest")
    }

    @MainActor
    func testBackupNudgeAppearsOnceAfterTheThirdWorkout() throws {
        let app = launch(
            fixture: "exercise-history", animations: false,
            environment: ["ROOK_TEST_NOTIFICATIONS": "granted", "ROOK_TEST_APPEARANCE": "dark"]
        )
        let nudge = app.alerts["Keep your training safe"]
        for round in 0..<2 {
            let start = app.buttons.matching(identifier: "start-workout").firstMatch
            XCTAssertTrue(start.appears(within: 20))
            reveal(start, in: app)
            start.tap()
            let complete = app.buttons["complete-0-0"]
            XCTAssertTrue(complete.appears(within: 10))
            complete.tap()
            app.buttons["finish-workout"].tap()
            if round == 0 {
                XCTAssertTrue(nudge.appears(within: 20), "the nudge appears after the workout closes")
                capture(app, name: "backup-nudge-dark")
                nudge.buttons.matching(identifier: "backup-nudge-monthly").firstMatch.tap()
                XCTAssertTrue(nudge.disappears(within: 10))
                app.tabBars.buttons["Settings"].tap()
                let toggle = app.switches["backup-reminders"]
                reveal(toggle, in: app)
                XCTAssertEqual(toggle.value as? String, "1", "Remind me monthly turns reminders on")
                XCTAssertTrue(text("Monthly", in: app).exists)
                app.tabBars.buttons["Routines"].tap()
            } else {
                XCTAssertTrue(app.tabBars.buttons["Routines"].appears(within: 10))
                XCTAssertFalse(nudge.appears(within: 3), "the nudge never returns")
            }
        }
    }

    /// An import is listed and removed after confirming, leaving History as before (spec 012, US4).
    @MainActor
    func testStrongImportCanBeRemoved() throws {
        let app = launchForImport(file: "metric.csv")
        openImport(in: app)
        app.buttons["import-choose"].tap()
        let confirm = app.buttons["import-confirm"]
        XCTAssertTrue(confirm.appears(within: 20))
        XCTAssertTrue(text("From the file: kilograms and metres", in: app).exists, "Stated units aren't asked")
        reveal(confirm, in: app)
        confirm.tap()
        let done = app.alerts["Import complete"]
        XCTAssertTrue(done.appears(within: 20))
        tapHittable(done.buttons.matching(NSPredicate(format: "label == %@", "OK")), "The summary closes")

        let list = app.buttons["import-batches"]
        reveal(list, in: app)
        XCTAssertTrue(list.appears(within: 10), "Your data lists imports once there is one")
        list.tap()
        let remove = app.buttons["import-remove-0"]
        XCTAssertTrue(remove.appears(within: 10))
        XCTAssertTrue(text("2 workouts", in: app).exists)
        remove.tap()
        tapHittable(
            app.buttons.matching(NSPredicate(format: "label == %@", "Remove Import")),
            "The row's menu offers removal"
        )
        let removeImport = app.buttons.matching(identifier: "import-remove-confirm")
        XCTAssertTrue(removeImport.firstMatch.appears(within: 10), "Removal asks first")
        XCTAssertTrue(text("2 workouts will be deleted", in: app).exists)
        tapHittable(removeImport, "Removal can be confirmed")
        XCTAssertTrue(app.buttons["import-workouts"].appears(within: 10), "The empty list closes")
        XCTAssertFalse(app.buttons["import-batches"].exists, "No imports remain")
        app.tabBars.buttons["History"].tap()
        XCTAssertTrue(
            app.staticTexts["Your story starts with a session"].appears(within: 10),
            "History is as it was before the import"
        )
    }

    /// Launches an empty isolated store whose import reads the synthetic fixture `name` in
    /// `crates/rook-core/tests/fixtures/<folder>`.
    @MainActor
    private func launchForImport(
        file name: String, folder: String = "strong", appearance: String = "light"
    ) -> XCUIApplication {
        let fixtures = URL(fileURLWithPath: #filePath)
            .deletingLastPathComponent().deletingLastPathComponent().deletingLastPathComponent()
            .appendingPathComponent("crates/rook-core/tests/fixtures/\(folder)")
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off"
        app.launchEnvironment["ROOK_TEST_APPEARANCE"] = appearance
        app.launchEnvironment["ROOK_TEST_IMPORT_FILE"] = fixtures.appendingPathComponent(name).path
        app.launch()
        return app
    }

    @MainActor
    private func openImport(in app: XCUIApplication) {
        XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
        app.tabBars.buttons["Settings"].tap()
        let entry = app.buttons["import-workouts"]
        reveal(entry, in: app)
        XCTAssertTrue(entry.appears(within: 10), "Your data offers Import workouts")
        entry.tap()
        XCTAssertTrue(app.buttons["import-choose"].appears(within: 10))
    }

    @MainActor
    private func lastBackup(in app: XCUIApplication) -> XCUIElement {
        let last = app.descendants(matching: .any)["backup-last"]
        reveal(last, in: app)
        XCTAssertTrue(last.appears(within: 10), "Settings shows the last backup")
        return last
    }

    /// Settings › Create encrypted backup, then `encryptAndSave(in:)`.
    @MainActor
    private func createBackup(in app: XCUIApplication) {
        let create = app.buttons["Create encrypted backup"]
        reveal(create, in: app)
        create.tap()
        encryptAndSave(in: app)
    }

    /// Types a synthetic passphrase of the shortest length allowed (12) and saves.
    @MainActor
    private func encryptAndSave(in app: XCUIApplication) {
        for field in ["Backup passphrase", "Repeat passphrase"] {
            let input = app.secureTextFields[field]
            XCTAssertTrue(input.appears(within: 10), "\(field) is offered")
            input.tap()
            input.typeText("ui test pass")
        }
        let save = app.buttons["Encrypt and save"]
        reveal(save, in: app)
        save.tap()
    }

    /// Starts the first routine, completes its first set, and finishes.
    @MainActor
    private func finishOneSetWorkout(in app: XCUIApplication) {
        let start = app.buttons.matching(identifier: "start-workout").firstMatch
        XCTAssertTrue(start.appears(within: 20))
        reveal(start, in: app)
        start.tap()
        let complete = app.buttons["complete-0-0"]
        XCTAssertTrue(complete.appears(within: 10))
        complete.tap()
        app.buttons["finish-workout"].tap()
        XCTAssertTrue(app.tabBars.buttons["Settings"].appears(within: 20))
    }

    /// Waits for the Debug marker (`ROOK_TEST_FILES`, `TestSaves.swift`) to contain `match`.
    @MainActor
    private func savedFiles(in app: XCUIApplication, match: String, within timeout: TimeInterval = 10) -> Bool {
        let marker = app.staticTexts["test-files"]
        let deadline = Date().addingTimeInterval(timeout)
        while Date() < deadline {
            if marker.exists, marker.label.contains(match) { return true }
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
        print("test-files: \(marker.exists ? marker.label : "missing")")
        return false
    }

    private func shareSheet(in app: XCUIApplication) -> XCUIElement {
        app.otherElements["ActivityListView"]
    }

    /// Launches an isolated store seeded with a named synthetic fixture (see TestFixtures.swift).
    @MainActor
    /// `animations: false` skips UIKit animations to keep long flows fast (#122).
    private func launch(
        fixture: String, animations: Bool = true, environment: [String: String] = [:], arguments: [String] = []
    ) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchEnvironment["ROOK_TEST_ID"] = UUID().uuidString
        app.launchEnvironment["ROOK_FIXTURE"] = fixture
        if !animations { app.launchEnvironment["ROOK_TEST_ANIMATIONS"] = "off" }
        app.launchEnvironment.merge(environment) { _, new in new }
        app.launchArguments += arguments
        app.launch()
        return app
    }

    /// A routine entry showing `name`; the field may exist before it shows the value.
    @MainActor
    private func exerciseName(_ name: String, in app: XCUIApplication) -> XCUIElement {
        app.textFields.matching(NSPredicate(format: "identifier == %@ AND value == %@", "exercise-name", name)).firstMatch
    }

    @MainActor
    private func searchPicker(_ app: XCUIApplication, for text: String) {
        let search = app.searchFields.firstMatch
        XCTAssertTrue(search.appears(within: 10))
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

    /// Swipes are flings whose distance varies with runner speed, and lazy lists drop
    /// rows that scroll out, so scroll back toward the top for rows above the fold.
    private func reveal(_ element: XCUIElement, in app: XCUIApplication, towardTop: Bool = false) {
        var attempts = 0
        while !(element.exists && element.isHittable) && attempts < 6 {
            if towardTop { app.swipeDown() } else { app.swipeUp() }
            attempts += 1
        }
    }

    /// Lets a presentation animation finish before a capture.
    private func settle() {
        RunLoop.current.run(until: Date().addingTimeInterval(0.8))
    }

    private func capture(_ app: XCUIApplication, name: String) {
        capture(app.screenshot(), name: name)
    }

    private func capture(_ screen: XCUIScreen, name: String) {
        capture(screen.screenshot(), name: name)
    }

    private func capture(_ screenshot: XCUIScreenshot, name: String) {
        let attachment = XCTAttachment(screenshot: screenshot)
        attachment.name = name
        attachment.lifetime = .keepAlways
        add(attachment)
    }
}

extension XCUIElement {
    /// Polls every 0.2 s. `waitForExistence` first checks after a full second even
    /// when the element is already present, which added up across each test, and a
    /// failed XCTest wait triggers seconds of debug capture on CI.
    @MainActor
    func appears(within timeout: TimeInterval) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while true {
            if exists { return true }
            if Date() >= deadline { return false }
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
    }

    @MainActor
    func disappears(within timeout: TimeInterval) -> Bool {
        let deadline = Date().addingTimeInterval(timeout)
        while true {
            if !exists { return true }
            if Date() >= deadline { return false }
            RunLoop.current.run(until: Date().addingTimeInterval(0.2))
        }
    }
}
