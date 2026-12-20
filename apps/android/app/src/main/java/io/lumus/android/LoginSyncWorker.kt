package io.lumus.android

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64 as AndroidBase64
import android.util.Log
import androidx.core.app.NotificationCompat
import androidx.work.CoroutineWorker
import androidx.work.ExistingWorkPolicy
import androidx.work.ForegroundInfo
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.OutOfQuotaPolicy
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import androidx.work.workDataOf
import java.security.KeyStore
import java.util.Base64
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableSharedFlow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharedFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asSharedFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.withContext
import org.json.JSONObject
import uniffi.lumus_core.Deadlines
import uniffi.lumus_core.LumusException
import uniffi.lumus_core.deadlines
import uniffi.lumus_core.finishLogin

/** Decodes %XX escapes without converting '+' to space, matching Rust's percent-decoding for Base64. */
internal fun percentDecode(raw: String): ByteArray? {
    val out = ArrayList<Byte>(raw.length)
    var i = 0
    while (i < raw.length) {
        val ch = raw[i]
        if (ch == '%') {
            if (i + 2 >= raw.length) return null
            val hi = raw[i + 1].digitToIntOrNull(16) ?: return null
            val lo = raw[i + 2].digitToIntOrNull(16) ?: return null
            out.add(((hi shl 4) or lo).toByte())
            i += 3
        } else {
            val code = ch.code
            if (code > 0x7f) {
                for (b in ch.toString().toByteArray(Charsets.UTF_8)) out.add(b)
            } else {
                out.add(code.toByte())
            }
            i++
        }
    }
    return ByteArray(out.size) { out[it] }
}

/** Local check mirroring `apps/desktop/src/login.rs:callback` before dismissing LoginScreen. */
fun validLoginCallback(uri: String, scheme: String, expected: String): Boolean {
    if (uri.length > 2048) return false
    val prefix = "$scheme://token="
    if (!uri.startsWith(prefix)) return false
    var encoded = uri.substring(prefix.length)
    if (encoded.endsWith('/')) encoded = encoded.dropLast(1)
    val decoded = percentDecode(encoded) ?: return false
    val rawBytes = try {
        Base64.getDecoder().decode(decoded)
    } catch (_: IllegalArgumentException) {
        return false
    }
    val fields = String(rawBytes, Charsets.UTF_8).split(":::")
    if (fields.size < 2 || fields[0] != expected) return false
    val token = fields[1]
    return token.length == 32 && token.all { it in '0'..'9' || it in 'a'..'f' || it in 'A'..'F' }
}

fun shouldRetryLoginError(message: String?, attempt: Int): Boolean {
    if (attempt >= 2) return false
    val lower = message?.lowercase().orEmpty()
    val permanent = listOf(
        "không hợp lệ",
        "hết hạn",
        "từ chối",
        "không có trang",
        "chưa trả về",
        "đã bị thu hồi",
    )
    return permanent.none { it in lower }
}

fun isSyncSupersededError(message: String?): Boolean =
    message?.contains("Phiên đồng bộ đã đổi") == true

data class PendingLogin(
    val id: String,
    val siteKey: String,
    val siteName: String,
    val uri: String,
    val expected: String,
)

/**
 * Holds pending Moodle callback URIs encrypted with the app's Android Keystore AES/GCM key
 * so secrets are never written into WorkManager's plaintext SQLite input data.
 */
internal class PendingLoginStore(context: Context) {
    private val app = context.applicationContext
    private val prefs = app.getSharedPreferences("pending_logins", Context.MODE_PRIVATE)
    private val cache = ConcurrentHashMap<String, PendingLogin>()

    private fun key(): SecretKey {
        val store = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (store.getKey(ALIAS, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        return generator.generateKey()
    }

    fun put(entry: PendingLogin) {
        synchronized(this) {
            cache[entry.siteKey] = entry
            val payload = JSONObject()
                .put("id", entry.id)
                .put("siteKey", entry.siteKey)
                .put("siteName", entry.siteName)
                .put("uri", entry.uri)
                .put("expected", entry.expected)
                .toString()
            try {
                val cipher = Cipher.getInstance(AES)
                cipher.init(Cipher.ENCRYPT_MODE, key())
                val sealed = cipher.iv + cipher.doFinal(payload.toByteArray(Charsets.UTF_8))
                prefs.edit().putString(entry.siteKey, AndroidBase64.encodeToString(sealed, AndroidBase64.NO_WRAP)).commit()
            } catch (e: Exception) {
                Log.w(TAG, "Cannot persist pending login for ${entry.siteKey}", e)
            }
        }
    }

    fun get(siteKey: String): PendingLogin? {
        synchronized(this) {
            cache[siteKey]?.let { return it }
            val sealed = prefs.getString(siteKey, null) ?: return null
            return try {
                val bytes = AndroidBase64.decode(sealed, AndroidBase64.NO_WRAP)
                val cipher = Cipher.getInstance(AES)
                cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, IV))
                val obj = JSONObject(String(cipher.doFinal(bytes, IV, bytes.size - IV), Charsets.UTF_8))
                PendingLogin(
                    id = obj.getString("id"),
                    siteKey = obj.getString("siteKey"),
                    siteName = obj.getString("siteName"),
                    uri = obj.getString("uri"),
                    expected = obj.getString("expected"),
                ).also { cache[siteKey] = it }
            } catch (e: Exception) {
                Log.w(TAG, "Cannot open pending login for $siteKey", e)
                null
            }
        }
    }

    fun remove(siteKey: String, expectedId: String? = null) {
        synchronized(this) {
            if (expectedId != null) {
                val current = get(siteKey) ?: return
                if (current.id != expectedId) return
            }
            cache.remove(siteKey)
            prefs.edit().remove(siteKey).commit()
        }
    }

    fun clearAll() {
        synchronized(this) {
            cache.clear()
            prefs.edit().clear().commit()
        }
    }

    fun activeKeys(): Set<String> {
        synchronized(this) {
            return (cache.keys + prefs.all.keys).toSet()
        }
    }

    private companion object {
        const val TAG = "Lumus"
        const val ALIAS = "lumus-login"
        const val AES = "AES/GCM/NoPadding"
        const val IV = 12
    }
}

sealed interface LoginSyncEvent {
    data class Authenticated(val siteKey: String, val siteName: String) : LoginSyncEvent
    data class Completed(val siteKey: String, val siteName: String, val deadlines: Deadlines?) : LoginSyncEvent
    data class Failed(val siteKey: String, val siteName: String, val message: String) : LoginSyncEvent
}

class LoginSyncCoordinator(context: Context) {
    private val app = context.applicationContext
    internal val store = PendingLoginStore(app)
    private val lock = Any()
    private val activeIds = HashMap<String, String>()
    private val _connecting = MutableStateFlow(store.activeKeys())
    val connecting: StateFlow<Set<String>> = _connecting.asStateFlow()
    private val _events = MutableSharedFlow<LoginSyncEvent>(extraBufferCapacity = 16)
    val events: SharedFlow<LoginSyncEvent> = _events.asSharedFlow()

    fun enqueue(siteKey: String, siteName: String, uri: String, expected: String) {
        val entry = PendingLogin(
            id = UUID.randomUUID().toString(),
            siteKey = siteKey,
            siteName = siteName,
            uri = uri,
            expected = expected,
        )
        store.put(entry)
        synchronized(lock) {
            activeIds[siteKey] = entry.id
            _connecting.value = _connecting.value + siteKey
        }
        val work = OneTimeWorkRequestBuilder<LoginSyncWorker>()
            .addTag(LoginSyncWorker.TAG)
            .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
            .setInputData(
                workDataOf(
                    LoginSyncWorker.KEY_SITE to siteKey,
                    LoginSyncWorker.KEY_NAME to siteName,
                    LoginSyncWorker.KEY_ID to entry.id,
                ),
            )
            .build()
        WorkManager.getInstance(app)
            .enqueueUniqueWork(uniqueName(siteKey), ExistingWorkPolicy.REPLACE, work)
    }

    internal fun markAuthenticated(siteKey: String, id: String, siteName: String) {
        store.remove(siteKey, expectedId = id)
        _events.tryEmit(LoginSyncEvent.Authenticated(siteKey, siteName))
    }

    internal fun finishCompleted(siteKey: String, id: String, siteName: String, loaded: Deadlines?) {
        val emit = synchronized(lock) {
            val current = activeIds[siteKey]
            if (current == null || current == id) {
                activeIds.remove(siteKey)
                _connecting.value = _connecting.value - siteKey
                true
            } else {
                false
            }
        }
        if (emit) _events.tryEmit(LoginSyncEvent.Completed(siteKey, siteName, loaded))
    }

    internal fun finishFailed(siteKey: String, id: String, siteName: String, message: String) {
        store.remove(siteKey, expectedId = id)
        val emit = synchronized(lock) {
            val current = activeIds[siteKey]
            if (current == null || current == id) {
                activeIds.remove(siteKey)
                _connecting.value = _connecting.value - siteKey
                true
            } else {
                false
            }
        }
        if (emit) _events.tryEmit(LoginSyncEvent.Failed(siteKey, siteName, message))
    }

    fun cancelSite(siteKey: String) {
        store.remove(siteKey)
        synchronized(lock) {
            activeIds.remove(siteKey)
            _connecting.value = _connecting.value - siteKey
        }
        WorkManager.getInstance(app).cancelUniqueWork(uniqueName(siteKey))
    }

    fun cancelAll() {
        store.clearAll()
        synchronized(lock) {
            activeIds.clear()
            _connecting.value = emptySet()
        }
        WorkManager.getInstance(app).cancelAllWorkByTag(LoginSyncWorker.TAG)
    }

    private fun uniqueName(siteKey: String) = "login-sync-$siteKey"
}

/** Completes Courses authentication and runs initial deadline sync in the background. */
class LoginSyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val coordinator = (applicationContext as LumusApp).loginSync
        val siteKey = inputData.getString(KEY_SITE) ?: return@withContext Result.failure()
        val siteName = inputData.getString(KEY_NAME) ?: siteKey.uppercase()
        val id = inputData.getString(KEY_ID) ?: return@withContext Result.failure()
        val pending = coordinator.store.get(siteKey)
        if (pending == null || pending.id != id) {
            return@withContext Result.success()
        }
        try {
            finishLogin(siteKey, pending.uri, pending.expected)
        } catch (e: LumusException) {
            if (shouldRetryLoginError(e.message, runAttemptCount) && coordinator.store.get(siteKey)?.id == id) {
                return@withContext Result.retry()
            }
            coordinator.finishFailed(siteKey, id, siteName, e.message ?: "Không đăng nhập được Courses $siteName.")
            return@withContext Result.failure()
        }
        if (coordinator.store.get(siteKey)?.id != id) {
            return@withContext Result.success()
        }
        coordinator.markAuthenticated(siteKey, id, siteName)
        if (coordinator.store.get(siteKey)?.id != id) {
            return@withContext Result.success()
        }
        val loaded = try {
            deadlines()
        } catch (e: LumusException) {
            if (!isSyncSupersededError(e.message)) {
                Log.w("Lumus", "Post-login sync failed: ${e.message}")
            }
            null
        }
        runCatching { ReminderAlarm.schedule(applicationContext) }
        coordinator.finishCompleted(siteKey, id, siteName, loaded)
        Result.success()
    }

    override suspend fun getForegroundInfo() = ForegroundInfo(
        FOREGROUND_ID,
        NotificationCompat.Builder(applicationContext, LumusApp.CHANNEL)
            .setSmallIcon(R.drawable.ic_notification)
            .setContentTitle("Đang đồng bộ Courses")
            .setPriority(NotificationCompat.PRIORITY_LOW)
            .build(),
    )

    companion object {
        const val TAG = "login-sync"
        const val KEY_SITE = "site"
        const val KEY_NAME = "name"
        const val KEY_ID = "id"
        private const val FOREGROUND_ID = 7302
    }
}
