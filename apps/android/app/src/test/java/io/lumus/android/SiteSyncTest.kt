package io.lumus.android

import org.junit.Assert.assertEquals
import org.junit.Test
import uniffi.lumus_core.SiteInfo

class SiteSyncTest {
    private fun site(key: String, signedIn: Boolean, enabled: Boolean) = SiteInfo(
        key = key,
        name = key.uppercase(),
        url = "https://courses.$key.hcmus.edu.vn",
        signedIn = signedIn,
        enabled = enabled,
    )

    @Test
    fun siteStatusSubtitleCoversAllStates() {
        assertEquals(
            "Đang kết nối và đồng bộ ở nền…",
            siteStatusSubtitle(signedIn = false, enabled = true, connecting = true),
        )
        assertEquals(
            "Đã tắt đồng bộ · Giữ phiên",
            siteStatusSubtitle(signedIn = true, enabled = false, connecting = false),
        )
        assertEquals(
            "Đã tắt đồng bộ",
            siteStatusSubtitle(signedIn = false, enabled = false, connecting = false),
        )
        assertEquals(
            "Đang đồng bộ",
            siteStatusSubtitle(signedIn = true, enabled = true, connecting = false),
        )
        assertEquals(
            "Chưa đăng nhập",
            siteStatusSubtitle(signedIn = false, enabled = true, connecting = false),
        )
    }

    @Test
    fun pendingSignInSitesSkipsDisabledSites() {
        val sites = listOf(
            site("fit", signedIn = false, enabled = false),
            site("hcmus", signedIn = false, enabled = true),
            site("ctda", signedIn = true, enabled = true),
        )
        assertEquals(listOf("hcmus"), pendingSignInSites(sites).map { it.key })
    }

    @Test
    fun deadlinesEmptyTextReflectsFilterAndSiteState() {
        val disabled = listOf(site("fit", signedIn = true, enabled = false))
        val enabled = listOf(site("fit", signedIn = true, enabled = true))
        assertEquals("Không tìm thấy kết quả.", deadlinesEmptyText(disabled, hasQueryOrFilter = true))
        assertEquals(
            "Đã tắt đồng bộ Courses. Bật lại trong Cài đặt nếu cần.",
            deadlinesEmptyText(disabled, hasQueryOrFilter = false),
        )
        assertEquals("Không có hạn nộp nào sắp tới.", deadlinesEmptyText(enabled, hasQueryOrFilter = false))
    }

    @Test
    fun subjectsEmptyTextReflectsQueryAndSiteState() {
        val disabled = listOf(site("fit", signedIn = true, enabled = false))
        val signedOut = listOf(site("fit", signedIn = false, enabled = true))
        val signedIn = listOf(site("fit", signedIn = true, enabled = true))
        assertEquals("Không tìm thấy kết quả.", subjectsEmptyText(disabled, hasQuery = true))
        assertEquals(
            "Đã tắt đồng bộ Courses. Bật lại trong Cài đặt để xem môn học.",
            subjectsEmptyText(disabled, hasQuery = false),
        )
        assertEquals("Đăng nhập Courses để xem môn học.", subjectsEmptyText(signedOut, hasQuery = false))
        assertEquals("Không có môn nào trong kỳ này.", subjectsEmptyText(signedIn, hasQuery = false))
    }
}
