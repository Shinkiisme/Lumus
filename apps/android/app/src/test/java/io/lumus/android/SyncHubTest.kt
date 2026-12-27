package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.PortalInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.StudiesInfo

class SyncHubTest {
    private val readyStudies = StudiesInfo("cntt", "Khoa học máy tính", "tcta", true)

    @Test fun emptyStateCountsUnconnectedAvailableSources() {
        val ready = syncSummaries(UiState(studies = readyStudies))
        assertTrue(ready.none { it.visibleInCard })
        assertEquals(4, unconnectedSyncCount(ready))

        val sample = syncSummaries(UiState(studies = readyStudies, sample = true))
        assertTrue(sample.none { it.visibleInCard })
        assertEquals(3, unconnectedSyncCount(sample))
    }

    @Test fun connectedCoursesAndClassroomAppearAndLeaveRemainingCount() {
        val ui = UiState(
            studies = readyStudies,
            sites = listOf(SiteInfo("fit", "FIT", "https://courses.fit.hcmus.edu.vn", true, true)),
            classroom = ClassroomData(email = "student@example.org"),
        )
        val summaries = syncSummaries(ui)
        assertEquals(listOf(SyncSource.COURSES, SyncSource.CLASSROOM), summaries.filter { it.visibleInCard }.map { it.source })
        assertEquals(2, unconnectedSyncCount(summaries))
    }

    @Test fun errorsAndInProgressOperationsStayVisible() {
        val ui = UiState(
            studies = readyStudies,
            connectingSites = setOf("fit"),
            classroomError = "Mất mạng",
            google = GoogleData(error = "Cần kết nối lại"),
            portalPhase = PortalPhase.Reading,
        )
        val summaries = syncSummaries(ui).associateBy { it.source }
        assertTrue(summaries.getValue(SyncSource.COURSES).visibleInCard)
        assertTrue(summaries.getValue(SyncSource.CLASSROOM).visibleInCard)
        assertTrue(summaries.getValue(SyncSource.CLASSROOM).alert)
        assertTrue(summaries.getValue(SyncSource.GOOGLE_CALENDAR).visibleInCard)
        assertTrue(summaries.getValue(SyncSource.GOOGLE_CALENDAR).alert)
        assertTrue(summaries.getValue(SyncSource.PORTAL).visibleInCard)
        assertFalse(summaries.getValue(SyncSource.PORTAL).connected)
    }

    @Test fun fetchedPortalShowsInCardAsConnected() {
        val ui = UiState(
            studies = readyStudies,
            portal = PortalInfo(fetched = 1_700_000_000L, terms = listOf("26-27/1"), classes = 14u, ctda = false),
        )
        val portal = syncSummaries(ui).first { it.source == SyncSource.PORTAL }
        assertTrue(portal.visibleInCard)
        assertTrue(portal.connected)
        assertFalse(portal.alert)
    }
}
