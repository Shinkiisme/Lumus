package io.lumus.android
import java.time.LocalDate
import org.junit.Assert.*
import org.junit.Test
class GoogleCalendarTest {
    @Test fun exclusiveEndAndOvernight() {
        val d = LocalDate.of(2024,2,29)
        assertTrue(googleOn("2024-02-28","2024-03-01",d))
        assertFalse(googleOn("2024-02-28","2024-03-01",d.plusDays(1)))
        assertTrue(googleOn("2024-02-28T23:00:00","2024-02-29T01:00:00",d))
        assertFalse(googleOn("2024-02-28T23:00:00","2024-02-29T00:00:00",d))
    }
}
