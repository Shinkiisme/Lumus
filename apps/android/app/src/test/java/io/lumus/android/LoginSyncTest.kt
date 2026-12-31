package io.lumus.android

import java.util.Base64
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.yield
import org.junit.Assert.*
import org.junit.Test
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.SiteFailure

class LoginSyncTest {
    private class MemoryPendingStore(
        private val corruptKeys: MutableSet<String> = LinkedHashSet(),
    ) : PendingStore {
        private val map = LinkedHashMap<String, PendingLogin>()
        override fun put(entry: PendingLogin) {
            corruptKeys.remove(entry.siteKey)
            map[entry.siteKey] = entry
        }
        override fun get(siteKey: String): PendingLogin? =
            if (siteKey in corruptKeys) null else map[siteKey]
        override fun remove(siteKey: String, expectedId: String?) {
            if (expectedId == null) {
                corruptKeys.remove(siteKey)
                map.remove(siteKey)
            } else if (map[siteKey]?.id == expectedId) {
                map.remove(siteKey)
            }
        }
        override fun clearAll() {
            corruptKeys.clear()
            map.clear()
        }
        override fun activeKeys(): Set<String> = (map.keys + corruptKeys).toSet()
    }

    private val expected = "0123456789abcdef0123456789abcdef"
    private val token = "abcdef0123456789abcdef0123456789"

    private fun encodePayload(value: String): String =
        Base64.getEncoder().encodeToString(value.toByteArray(Charsets.UTF_8))

    @Test
    fun validLoginCallbackAcceptsExpectedPayloadForms() {
        val encoded = encodePayload("$expected:::$token:::unused")
        val uri = "lumus://token=$encoded"
        assertTrue(validLoginCallback(uri, "lumus", expected))
        assertTrue(validLoginCallback("$uri/", "lumus", expected))
        val escaped = "lumus://token=" + encoded.replace("=", "%3D")
        assertTrue(validLoginCallback(escaped, "lumus", expected))

        val forced = "moodlemobile://token=$encoded"
        assertTrue(validLoginCallback(forced, "moodlemobile", expected))
    }

    @Test
    fun validLoginCallbackPreservesPlusInBase64() {
        // 70-byte prefix leaves 1 byte in the last triplet; ">>" places 0x3E ('+') at byte 3.
        val encoded = encodePayload("$expected:::$token:::>>")
        assertTrue("Expected '+' in Base64: $encoded", '+' in encoded)
        assertTrue(validLoginCallback("lumus://token=$encoded", "lumus", expected))
        assertTrue(validLoginCallback("lumus://token=${encoded.replace("=", "%3D")}", "lumus", expected))
    }

    @Test
    fun validLoginCallbackRejectsBadInputs() {
        val encoded = encodePayload("$expected:::$token:::unused")
        assertFalse(validLoginCallback("lumus://token=$encoded", "moodlemobile", expected))
        assertFalse(validLoginCallback("lumus://token=$encoded", "lumus", "different"))
        assertFalse(validLoginCallback("other://token=$encoded", "lumus", expected))
        assertFalse(validLoginCallback("lumus://token=${encodePayload("$expected:::short")}", "lumus", expected))
        assertFalse(validLoginCallback("lumus://token=${encodePayload("$expected:::${"z".repeat(32)}")}", "lumus", expected))
        assertFalse(validLoginCallback("lumus://token=bad%ZZ", "lumus", expected))
        assertFalse(validLoginCallback("lumus://token=" + "a".repeat(2049), "lumus", expected))
    }

    @Test
    fun shouldRetryLoginErrorDistinguishesTransientAndPermanentFailures() {
        assertTrue(shouldRetryLoginError("Không kết nối được mạng.", attempt = 0))
        assertTrue(shouldRetryLoginError(null, attempt = 1))
        assertFalse(shouldRetryLoginError("Không kết nối được mạng.", attempt = 2))
        assertFalse(shouldRetryLoginError("Phiên đăng nhập đã hết hạn.", attempt = 0))
        assertFalse(shouldRetryLoginError("Moodle chưa trả về phiên hợp lệ cho Lumus.", attempt = 0))
        assertFalse(shouldRetryLoginError("Yêu cầu bị từ chối.", attempt = 0))
        assertFalse(shouldRetryLoginError("Không có trang Courses này.", attempt = 0))
        assertFalse(shouldRetryLoginError("Token đã bị thu hồi.", attempt = 0))
    }

    @Test
    fun isSyncSupersededErrorMatchesCoreMessage() {
        assertTrue(isSyncSupersededError("Phiên đồng bộ đã đổi."))
        assertFalse(isSyncSupersededError("Không có mạng."))
        assertFalse(isSyncSupersededError(null))
    }

    @Test
    fun executeLoginSyncCompletesAfterConsumingPendingStore() = runBlocking {
        val store = MemoryPendingStore()
        val tracker = LoginSyncTracker(store)
        val events = mutableListOf<LoginSyncEvent>()
        val collector = launch(start = CoroutineStart.UNDISPATCHED) { tracker.events.collect { events.add(it) } }
        val entry = tracker.prepare("fit", "FIT", "lumus://token=abc", expected)
        assertTrue(tracker.commitQueued(entry))
        assertEquals(setOf("fit"), tracker.connecting.value)

        var deadlinesCalled = 0
        var alarmScheduled = 0
        val emptyDeadlines = Deadlines(0L, emptyList(), emptyList(), false)
        val outcome = executeLoginSync(
            tracker = tracker,
            siteKey = "fit",
            siteName = "FIT",
            id = entry.id,
            runAttemptCount = 0,
            doFinishLogin = { s, _, _, reqId ->
                assertEquals("fit", s)
                assertEquals(entry.id, reqId)
            },
            doDeadlines = {
                deadlinesCalled++
                assertNull(store.get("fit"))
                emptyDeadlines
            },
            doSchedule = { alarmScheduled++ },
        )
        yield()
        assertEquals(LoginWorkOutcome.Success, outcome)
        assertEquals(1, deadlinesCalled)
        assertEquals(1, alarmScheduled)
        assertTrue(tracker.connecting.value.isEmpty())
        assertTrue(events.any { it is LoginSyncEvent.Authenticated && it.siteKey == "fit" })
        assertTrue(events.any { it is LoginSyncEvent.Completed && it.siteKey == "fit" && it.deadlines == emptyDeadlines })
        collector.cancel()
    }

    @Test
    fun executeLoginSyncRespectsCancellationReplacementAndConcurrentSites() = runBlocking {
        val store = MemoryPendingStore()
        val tracker = LoginSyncTracker(store)
        val events = mutableListOf<LoginSyncEvent>()
        val collector = launch(start = CoroutineStart.UNDISPATCHED) { tracker.events.collect { events.add(it) } }

        // Cancelled mid-finishLogin emits nothing and never schedules alarms.
        val e1 = tracker.prepare("fit", "FIT", "lumus://token=1", expected)
        tracker.commitQueued(e1)
        var scheduled = 0
        val out1 = executeLoginSync(
            tracker = tracker,
            siteKey = "fit",
            siteName = "FIT",
            id = e1.id,
            runAttemptCount = 0,
            doFinishLogin = { _, _, _, _ -> tracker.cancelSite("fit") },
            doDeadlines = { error("must not run") },
            doSchedule = { scheduled++ },
        )
        assertEquals(LoginWorkOutcome.Success, out1)
        assertEquals(0, scheduled)
        assertTrue(events.isEmpty())

        // Cancelled mid-deadlines skips alarm and Completed emission.
        val e2 = tracker.prepare("fit", "FIT", "lumus://token=2", expected)
        tracker.commitQueued(e2)
        val emptyDeadlines = Deadlines(0L, emptyList(), emptyList(), false)
        executeLoginSync(
            tracker = tracker,
            siteKey = "fit",
            siteName = "FIT",
            id = e2.id,
            runAttemptCount = 0,
            doFinishLogin = { _, _, _, _ -> },
            doDeadlines = {
                tracker.cancelSite("fit")
                emptyDeadlines
            },
            doSchedule = { scheduled++ },
        )
        assertEquals(0, scheduled)
        assertTrue(events.none { it is LoginSyncEvent.Completed })

        // Replacement login ignores old worker; concurrent logins to two sites both complete.
        val oldFit = tracker.prepare("fit", "FIT", "lumus://token=old", expected)
        tracker.commitQueued(oldFit)
        val newFit = tracker.prepare("fit", "FIT", "lumus://token=new", expected)
        tracker.commitQueued(newFit)
        val hcmus = tracker.prepare("hcmus", "HCMUS", "moodlemobile://token=h", expected)
        tracker.commitQueued(hcmus)

        executeLoginSync(
            tracker = tracker,
            siteKey = "fit",
            siteName = "FIT",
            id = oldFit.id,
            runAttemptCount = 0,
            doFinishLogin = { _, _, _, _ -> error("old worker must be skipped") },
            doDeadlines = { error("old worker must be skipped") },
            doSchedule = { scheduled++ },
        )
        executeLoginSync(
            tracker = tracker,
            siteKey = "fit",
            siteName = "FIT",
            id = newFit.id,
            runAttemptCount = 0,
            doFinishLogin = { _, _, _, _ -> },
            doDeadlines = { emptyDeadlines },
            doSchedule = { scheduled++ },
        )
        executeLoginSync(
            tracker = tracker,
            siteKey = "hcmus",
            siteName = "HCMUS",
            id = hcmus.id,
            runAttemptCount = 0,
            doFinishLogin = { _, _, _, _ -> },
            doDeadlines = { emptyDeadlines },
            doSchedule = { scheduled++ },
        )
        yield()
        assertEquals(2, scheduled)
        assertEquals(
            setOf("fit", "hcmus"),
            events.filterIsInstance<LoginSyncEvent.Completed>().map { it.siteKey }.toSet(),
        )
        assertTrue(tracker.connecting.value.isEmpty())
        collector.cancel()
    }

    @Test
    fun initPurgesCorruptKeysAndReconcileHandlesOrphansWithoutTouchingNewLogins() {
        val store = MemoryPendingStore(corruptKeys = mutableSetOf("bad"))
        val orphan = PendingLogin("id-orphan", "fit", "FIT", "lumus://token=1", expected)
        val running = PendingLogin("id-run", "hcmus", "HCMUS", "lumus://token=2", expected)
        store.put(orphan)
        store.put(running)

        val tracker = LoginSyncTracker(store)
        // Corrupt key was purged so controls are never stuck disabled.
        assertEquals(setOf("fit", "hcmus"), tracker.connecting.value)
        assertTrue("bad" !in store.activeKeys())

        val snapshot = tracker.startupPendingIds()
        // A new login started after snapshot must never be touched by reconciliation.
        val newer = tracker.prepare("ctda", "CTDA", "lumus://token=3", expected)
        assertTrue(tracker.commitQueued(newer))

        val recover = tracker.reconcileActiveWork(snapshot, activeWorkSites = setOf("hcmus"))
        assertEquals(listOf(orphan), recover)
        assertEquals(setOf("fit", "hcmus", "ctda"), tracker.connecting.value)

        // Abandoning a stale entry cannot remove a newer replacement for the same site.
        assertFalse(tracker.abandonPrepared(PendingLogin("stale", "ctda", "CTDA", "lumus://token=x", expected)))
        assertEquals(setOf("fit", "hcmus", "ctda"), tracker.connecting.value)
        assertTrue(tracker.abandonPrepared(newer))
        assertEquals(setOf("fit", "hcmus"), tracker.connecting.value)
        assertNull(store.get("ctda"))
    }

    @Test
    fun mergeDeadlinesPreservesSubmittedStatusEvenWhenRowAbsentFromPrevious() {
        val d = Deadline("fit", 42uL, false, false, "Lab 4", "CS", 1000L, DeadlineStatus.OPEN, "", "", emptyList(), null)
        val tracker = LoginSyncTracker(MemoryPendingStore())
        val started = tracker.currentStatusSeq()
        tracker.noteStatusCommit("fit", 42uL, DeadlineStatus.SUBMITTED)

        val loaded = Deadlines(0L, listOf(d), emptyList(), false, 1uL)
        val merged = mergeDeadlines(null, loaded, started, tracker.submittedSnapshot())
        assertEquals(DeadlineStatus.SUBMITTED, merged.items.single().status)

        // An older commit before startedStatusSeq does not override fresh server state.
        val after = tracker.currentStatusSeq()
        val fresh = mergeDeadlines(null, loaded, after, tracker.submittedSnapshot())
        assertEquals(DeadlineStatus.OPEN, fresh.items.single().status)
    }

    @Test
    fun aSiteThatCannotBeReadKeepsItsDeadlines() {
        fun item(site: String, id: ULong, due: Long) =
            Deadline(site, id, false, false, "Lab $id", "CS", due, DeadlineStatus.OPEN, "", "", emptyList(), null)
        val shown = Deadlines(100L, listOf(item("fit", 1uL, 3000L), item("hcmus", 2uL, 1000L)), emptyList(), false, 1uL)
        val offline = Deadlines(200L, emptyList(), listOf(SiteFailure("fit", "x"), SiteFailure("hcmus", "x")), false, 1uL)
        val kept = mergeDeadlines(shown, offline, 0L, emptyMap())
        assertEquals(setOf(1uL, 2uL), kept.items.map { it.id }.toSet())
        assertEquals(100L, kept.synced)

        // A site that answered replaces its own list, even with nothing.
        val half = offline.copy(failures = listOf(SiteFailure("fit", "x")))
        assertEquals(listOf(1uL), mergeDeadlines(shown, half, 0L, emptyMap()).items.map { it.id })
        assertEquals(200L, mergeDeadlines(shown, offline.copy(failures = emptyList()), 0L, emptyMap()).synced)
    }
}
