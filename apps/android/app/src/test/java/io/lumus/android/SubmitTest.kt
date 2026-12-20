package io.lumus.android

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SheetValue
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.FitNhomChoice
import uniffi.lumus_core.FitNhomInfo
import uniffi.lumus_core.FitNhomOption
import uniffi.lumus_core.SubmitInfo

class SubmitTest {
    private val fitUrl = "https://courses.fit.hcmus.edu.vn"

    @Test
    fun coursesOriginAndAllowlistRejectLookalikesAndNonDefaultPorts() {
        assertTrue(sameCoursesOrigin("$fitUrl/my/", fitUrl))
        assertTrue(sameCoursesOrigin("https://COURSES.FIT.HCMUS.EDU.VN:443/mod/assign/view.php?id=1", fitUrl))
        assertFalse(sameCoursesOrigin("http://courses.fit.hcmus.edu.vn/my/", fitUrl))
        assertFalse(sameCoursesOrigin("https://courses.fit.hcmus.edu.vn.evil.com/my/", fitUrl))
        assertFalse(sameCoursesOrigin("https://user@courses.fit.hcmus.edu.vn/my/", fitUrl))
        assertFalse(sameCoursesOrigin("https://courses.fit.hcmus.edu.vn:8443/my/", fitUrl))

        assertTrue(allowedCoursesUrl("about:blank", fitUrl))
        assertTrue(allowedCoursesUrl("$fitUrl/my/", fitUrl))
        assertTrue(allowedCoursesUrl("https://sso.hcmus.edu.vn/cas/login", fitUrl))
        assertTrue(allowedCoursesUrl("https://accounts.google.com/o/oauth2/v2/auth", fitUrl))
        assertTrue(allowedCoursesUrl("https://www.google.com/recaptcha/api2/anchor", fitUrl))
        assertTrue(allowedCoursesUrl("https://www.google.com/accounts/ServiceLogin", fitUrl))
        assertTrue(allowedCoursesUrl("https://login.microsoftonline.com/common", fitUrl))
        assertTrue(allowedCoursesUrl("https://aadcdn.msftauth.net/app.js", fitUrl))
        assertFalse(allowedCoursesUrl("https://evil.example/login", fitUrl))
        assertFalse(allowedCoursesUrl("https://www.google.com/search?q=x", fitUrl))
        assertFalse(allowedCoursesUrl("https://courses.fit.hcmus.edu.vn:8443/my/", fitUrl))
        assertFalse(allowedCoursesUrl("https://user:pass@accounts.google.com/", fitUrl))
    }

    @OptIn(ExperimentalMaterial3Api::class)
    @Test
    fun submitDirtyAndDismissTransitionsHandleBackSwipeScrimAndBusy() {
        val deadline = Deadline("fit", 1uL, false, false, "Lab", "CS", 0L, DeadlineStatus.OPEN, "", "", emptyList(), null)
        val info = SubmitInfo(
            webUrl = null,
            fitnhom = false,
            needsWebLogin = false,
            account = 15001uL,
            siteUrl = fitUrl,
            fitnhomInfo = FitNhomInfo(
                options = listOf(FitNhomOption(19682uL, "CQ-CNTT – A")),
                selectedKind = FitNhomChoice.SOLO,
                selectedMembers = emptyList(),
            ),
            status = DeadlineStatus.OPEN,
            group = false,
            draftEnabled = true,
            statement = null,
            text = "Saved",
            files = listOf("a.pdf"),
            maxFiles = 5uL,
            maxBytes = 0uL,
            extensions = "",
            allowText = true,
            maxWords = 0uL,
        )
        val clean = SubmitSession(
            deadline = deadline,
            text = "Saved",
            fitnhomKind = FitNhomChoice.SOLO,
        )
        assertFalse(isSubmitDirty(clean, info))
        assertTrue(isSubmitDirty(clean.copy(text = "Edited"), info))
        assertTrue(isSubmitDirty(clean.copy(removed = listOf("a.pdf")), info))
        assertTrue(isSubmitDirty(clean.copy(picked = listOf(SubmitPicked("b.pdf", "/tmp/b.pdf"))), info))
        assertTrue(isSubmitDirty(clean.copy(fitnhomKind = FitNhomChoice.GROUP, fitnhomMembers = listOf(19682uL)), info))

        // Non-Hidden transitions are always allowed.
        var backs = 0
        var confirms = 0
        assertTrue(
            shouldAllowSheetTransition(
                SheetValue.Expanded, busy = true, step = SubmitStep.Compose, dirty = true,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )
        assertEquals(0, backs)
        assertEquals(0, confirms)

        // Busy vetoes dismissal (swipe, scrim, Back).
        assertEquals(SubmitDismissAction.Ignore, submitDismissAction(true, SubmitStep.Compose, false))
        assertFalse(
            shouldAllowSheetTransition(
                SheetValue.Hidden, busy = true, step = SubmitStep.Compose, dirty = false,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )

        // Dirty Compose prompts confirmation instead of hiding.
        assertEquals(SubmitDismissAction.ConfirmDiscard, submitDismissAction(false, SubmitStep.Compose, true))
        assertFalse(
            shouldAllowSheetTransition(
                SheetValue.Hidden, busy = false, step = SubmitStep.Compose, dirty = true,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )
        assertEquals(1, confirms)

        // Clean Compose closes cleanly.
        assertEquals(SubmitDismissAction.Close, submitDismissAction(false, SubmitStep.Compose, false))
        assertTrue(
            shouldAllowSheetTransition(
                SheetValue.Hidden, busy = false, step = SubmitStep.Compose, dirty = false,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )

        // Review returns to Compose on Back/swipe/scrim; busy Review ignores dismissal.
        assertEquals(SubmitDismissAction.BackToCompose, submitDismissAction(false, SubmitStage.Review, false))
        assertFalse(
            shouldAllowSheetTransition(
                SheetValue.Hidden, busy = false, stage = SubmitStage.Review, dirty = false,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )
        assertEquals(1, backs)
        assertEquals(SubmitDismissAction.Ignore, submitDismissAction(true, SubmitStage.Review, false))
        assertFalse(
            shouldAllowSheetTransition(
                SheetValue.Hidden, busy = true, stage = SubmitStage.Review, dirty = false,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )
        assertEquals(1, backs)

        // Done closes cleanly.
        assertEquals(SubmitDismissAction.Close, submitDismissAction(false, SubmitStage.Done, false))
        assertTrue(
            shouldAllowSheetTransition(
                SheetValue.Hidden, busy = false, stage = SubmitStage.Done, dirty = true,
                onBackToCompose = { backs++ }, onConfirmDiscard = { confirms++ },
            ),
        )
    }
}
