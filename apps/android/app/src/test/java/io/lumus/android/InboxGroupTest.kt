package io.lumus.android

import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.NoticeInfo

class InboxGroupTest {
    @Test fun pinnedAliasAndSessionChange() {
        val old = NoticeInfo(1L, "Tin trường", "Tin", "https://fit.hcmus.edu.vn/a", "", null)
        val head = old.copy(at = 2L, link = "https://hcmus.edu.vn/b")
        val members = listOf(head, old)
        assertTrue(members.hasLink(old.link))
        assertFalse(members.hasLink(""))
        assertNull(inboxForSession(3L, 4L, Inbox(members)))
        assertEquals(members, inboxForSession(4L, 4L, Inbox(members))?.items)
    }
}
