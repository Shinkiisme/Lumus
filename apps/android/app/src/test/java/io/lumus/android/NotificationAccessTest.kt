package io.lumus.android

import android.app.NotificationManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class NotificationAccessTest {
    private val on = NotificationManager.IMPORTANCE_HIGH
    private val off = NotificationManager.IMPORTANCE_NONE

    @Test
    fun warnsAboutABlockedAppOrChannel() {
        assertEquals(NotificationBlock.APP, notificationBlock(false, true, false, on))
        assertEquals(NotificationBlock.APP, notificationBlock(false, true, false, off))
        assertEquals(NotificationBlock.CHANNEL, notificationBlock(false, true, true, off))
    }

    @Test
    fun staysQuietWhenAllowedOffInLumusOrShowingSamples() {
        assertNull(notificationBlock(false, true, true, on))
        assertNull(notificationBlock(false, true, true, NotificationManager.IMPORTANCE_LOW))
        assertNull(notificationBlock(false, true, true, null))
        assertNull(notificationBlock(false, false, false, off))
        assertNull(notificationBlock(true, true, false, off))
    }
}
