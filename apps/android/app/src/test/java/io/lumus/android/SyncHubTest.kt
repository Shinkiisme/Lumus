package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.PortalInfo
import uniffi.lumus_core.SiteInfo
import uniffi.lumus_core.StudiesInfo

class SyncHubTest {
    private val readyStudies = StudiesInfo("cntt", "Khoa học máy tính", "tcta", true)

    @Test fun everyAvailableSourceIsListedBeforeAnyIsConnected() {
        val ready = syncSummaries(UiState(studies = readyStudies))
        assertEquals(SyncSource.entries.toList(), ready.filter { it.available }.map { it.source })
        assertTrue(ready.none { it.connected })

        // Classroom cannot be connected from the sample data.
        val sample = syncSummaries(UiState(studies = readyStudies, sample = true))
        assertEquals(SyncSource.entries - SyncSource.CLASSROOM, sample.filter { it.available }.map { it.source })
    }

    @Test fun connectedCoursesAndClassroomSaySo() {
        val ui = UiState(
            studies = readyStudies,
            sites = listOf(SiteInfo("fit", "FIT", "https://courses.fit.hcmus.edu.vn", true, true)),
            classroom = ClassroomData(email = "student@example.org"),
        )
        val summaries = syncSummaries(ui)
        assertEquals(listOf(SyncSource.COURSES, SyncSource.CLASSROOM), summaries.filter { it.connected }.map { it.source })
    }

    @Test fun errorsAndInProgressOperationsShow() {
        val ui = UiState(
            studies = readyStudies,
            connectingSites = setOf("fit"),
            classroomError = "Mất mạng",
            google = GoogleData(error = "Cần kết nối lại"),
            portalPhase = PortalPhase.Reading,
        )
        val summaries = syncSummaries(ui).associateBy { it.source }
        assertEquals("Đang kết nối và đồng bộ ở nền…", summaries.getValue(SyncSource.COURSES).summary)
        assertTrue(summaries.getValue(SyncSource.CLASSROOM).alert)
        assertTrue(summaries.getValue(SyncSource.GOOGLE_CALENDAR).alert)
        assertEquals("Đang tải từ Portal…", summaries.getValue(SyncSource.PORTAL).summary)
        assertFalse(summaries.getValue(SyncSource.PORTAL).connected)
    }

    @Test fun fetchedPortalIsConnected() {
        val ui = UiState(
            studies = readyStudies,
            portal = PortalInfo(fetched = 1_700_000_000L, terms = listOf("26-27/1"), classes = 14u, ctda = false),
        )
        val portal = syncSummaries(ui).first { it.source == SyncSource.PORTAL }
        assertTrue(portal.connected)
        assertFalse(portal.alert)
    }
}
