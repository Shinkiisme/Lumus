package io.lumus.android

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PortalTest {
    @Test fun portalStaysOnSchoolPagesAndRecaptcha() {
        assertTrue(allowedPortalUrl("https://new-portal4.hcmus.edu.vn/login.aspx"))
        assertTrue(allowedPortalUrl("https://HCMUS.edu.vn/"))
        assertTrue(allowedPortalUrl("https://WWW.google.com/recaptcha/api2/anchor?k=x"))
        assertTrue(allowedPortalUrl("https://www.recaptcha.net/recaptcha/api2/bframe"))
        assertTrue(allowedPortalUrl("about:blank"))
        assertFalse(allowedPortalUrl("http://new-portal4.hcmus.edu.vn/"))
        assertFalse(allowedPortalUrl("https://www.google.com/search?q=x"))
        assertFalse(allowedPortalUrl("https://hcmus.edu.vn.evil.example/"))
        assertFalse(allowedPortalUrl("https://evilhcmus.edu.vn/"))
        assertFalse(allowedPortalUrl("https://user@new-portal4.hcmus.edu.vn/"))
        assertFalse(allowedPortalUrl("javascript:alert(1)"))
    }
}
