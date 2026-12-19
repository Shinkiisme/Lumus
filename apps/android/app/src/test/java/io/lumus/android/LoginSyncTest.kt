package io.lumus.android

import java.util.Base64
import org.junit.Assert.*
import org.junit.Test

class LoginSyncTest {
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
}
