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
import java.util.concurrent.atomic.AtomicLong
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
import uniffi.lumus_core.Deadline
import uniffi.lumus_core.DeadlineStatus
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

internal interface PendingStore {
    fun put(entry: PendingLogin)
    fun get(siteKey: String): PendingLogin?
    fun remove(siteKey: String, expectedId: String? = null)
    fun clearAll()
    fun activeKeys(): Set<String>
}

/**
 * Holds pending Moodle callback URIs encrypted with the app's Android Keystore AES/GCM key
 * so secrets are never written into WorkManager's plaintext SQLite input data.
 */
internal class PendingLoginStore(context: Context) : PendingStore {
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

    override fun put(entry: PendingLogin) {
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

    override fun get(siteKey: String): PendingLogin? {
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

    override fun remove(siteKey: String, expectedId: String?) {
        synchronized(this) {
            if (expectedId != null) {
                val current = get(siteKey) ?: return
                if (current.id != expectedId) return
            }
            cache.remove(siteKey)
            prefs.edit().remove(siteKey).commit()
        }
    }

    override fun clearAll() {
        synchronized(this) {
            cache.clear()
            prefs.edit().clear().commit()
        }
    }

    override fun activeKeys(): Set<String> {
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

internal data class SubmittedStatus(val seq: Long, val status: DeadlineStatus)

/** A site that could not be read keeps what it already showed, and the time it was last read. */
internal fun mergeDeadlines(
    previous: Deadlines?,
    loaded: Deadlines,
    startedStatusSeq: Long,
    submitted: Map<Pair<String, ULong>, SubmittedStatus>,
): Deadlines {
    val before = previous?.items.orEmpty()
    val prevByKey = before.associateBy { it.site to it.id }
    val failed = loaded.failures.map { it.site }.toSet()
    return loaded.copy(
        synced = if (failed.isEmpty() || previous == null) loaded.synced else previous.synced,
        items = loaded.items.map { item ->
            val key = item.site to item.id
            val commit = submitted[key]
            val old = prevByKey[key]
            when {
                commit != null && commit.seq > startedStatusSeq -> item.copy(status = commit.status)
                item.status == DeadlineStatus.PENDING && old?.due == item.due -> item.copy(status = old.status)
                else -> item
            }
        }.plus(before.filter { it.site in failed }).sortedBy { it.due },
    )
}

sealed interface LoginSyncEvent {
    data class Authenticated(val siteKey: String, val siteName: String) : LoginSyncEvent
    data class Completed(
        val siteKey: String,
        val siteName: String,
        val deadlines: Deadlines?,
        val startedStatusSeq: Long = 0L,
    ) : LoginSyncEvent
    data class Failed(val siteKey: String, val siteName: String, val message: String) : LoginSyncEvent
}

internal enum class LoginWorkOutcome { Success, Retry, Failure }

/**
 * Tracks active login request IDs independently of the consumed PendingStore entry so
 * post-authentication deadline sync, alarm scheduling, and Completed emission run once.
 */
internal class LoginSyncTracker(private val store: PendingStore) {
    private val lock = Any()
    private val activeIds = HashMap<String, String>()
    private val _connecting = MutableStateFlow(emptySet<String>())
    val connecting: StateFlow<Set<String>> = _connecting.asStateFlow()
    private val _events = MutableSharedFlow<LoginSyncEvent>(extraBufferCapacity = 16)
    val events: SharedFlow<LoginSyncEvent> = _events.asSharedFlow()
    private val statusSeq = AtomicLong(0L)
    private val submitted = ConcurrentHashMap<Pair<String, ULong>, SubmittedStatus>()

    init {
        for (k in store.activeKeys()) {
            val entry = store.get(k)
            if (entry != null) {
                activeIds[k] = entry.id
            } else {
                // Purge undecryptable/corrupt entries so site controls never stay stuck disabled.
                store.remove(k)
            }
        }
        _connecting.value = activeIds.keys.toSet()
    }

    fun currentStatusSeq(): Long = statusSeq.get()

    fun noteStatusCommit(siteKey: String, id: ULong, status: DeadlineStatus): Long {
        val seq = statusSeq.incrementAndGet()
        submitted[siteKey to id] = SubmittedStatus(seq, status)
        return seq
    }

    fun submittedStatus(siteKey: String, id: ULong): SubmittedStatus? = submitted[siteKey to id]

    fun submittedSnapshot(): Map<Pair<String, ULong>, SubmittedStatus> = submitted.toMap()

    fun startupPendingIds(): Map<String, String> = synchronized(lock) { activeIds.toMap() }

    /**
     * Reconciles startup entries against active WorkManager work without touching logins started
     * after `snapshot` was taken. Returns usable entries missing work so they can be re-enqueued.
     */
    fun reconcileActiveWork(snapshot: Map<String, String>, activeWorkSites: Set<String>): List<PendingLogin> {
        val recover = mutableListOf<PendingLogin>()
        synchronized(lock) {
            for ((siteKey, id) in snapshot) {
                if (activeIds[siteKey] != id || siteKey in activeWorkSites) continue
                val entry = store.get(siteKey)
                if (entry != null && entry.id == id) {
                    recover += entry
                } else {
                    activeIds.remove(siteKey)
                    store.remove(siteKey, expectedId = id)
                }
            }
            _connecting.value = activeIds.keys.toSet()
        }
        return recover
    }

    fun abandonPrepared(entry: PendingLogin): Boolean = synchronized(lock) {
        if (activeIds[entry.siteKey] != entry.id) return false
        activeIds.remove(entry.siteKey)
        _connecting.value = _connecting.value - entry.siteKey
        store.remove(entry.siteKey, expectedId = entry.id)
        true
    }

    fun prepare(siteKey: String, siteName: String, uri: String, expected: String): PendingLogin {
        val entry = PendingLogin(
            id = UUID.randomUUID().toString(),
            siteKey = siteKey,
            siteName = siteName,
            uri = uri,
            expected = expected,
        )
        synchronized(lock) {
            activeIds[siteKey] = entry.id
            _connecting.value = _connecting.value + siteKey
        }
        return entry
    }

    fun commitQueued(entry: PendingLogin): Boolean = synchronized(lock) {
        if (activeIds[entry.siteKey] != entry.id) return false
        store.put(entry)
        true
    }

    fun pending(siteKey: String): PendingLogin? = store.get(siteKey)

    fun isActive(siteKey: String, id: String): Boolean = synchronized(lock) {
        activeIds[siteKey] == id
    }

    fun markAuthenticated(siteKey: String, id: String, siteName: String): Boolean {
        store.remove(siteKey, expectedId = id)
        val emit = synchronized(lock) {
            if (activeIds[siteKey] == id) {
                true
            } else {
                false
            }
        }
        if (emit) _events.tryEmit(LoginSyncEvent.Authenticated(siteKey, siteName))
        return emit
    }

    fun finishCompleted(
        siteKey: String,
        id: String,
        siteName: String,
        loaded: Deadlines?,
        startedStatusSeq: Long = 0L,
    ): Boolean {
        val emit = synchronized(lock) {
            if (activeIds[siteKey] == id) {
                activeIds.remove(siteKey)
                _connecting.value = _connecting.value - siteKey
                true
            } else {
                false
            }
        }
        if (emit) _events.tryEmit(LoginSyncEvent.Completed(siteKey, siteName, loaded, startedStatusSeq))
        return emit
    }

    fun finishFailed(siteKey: String, id: String, siteName: String, message: String): Boolean {
        store.remove(siteKey, expectedId = id)
        val emit = synchronized(lock) {
            if (activeIds[siteKey] == id) {
                activeIds.remove(siteKey)
                _connecting.value = _connecting.value - siteKey
                true
            } else {
                false
            }
        }
        if (emit) _events.tryEmit(LoginSyncEvent.Failed(siteKey, siteName, message))
        return emit
    }

    fun cancelSite(siteKey: String) {
        synchronized(lock) {
            activeIds.remove(siteKey)
            _connecting.value = _connecting.value - siteKey
            store.remove(siteKey)
        }
    }

    fun cancelAll() {
        synchronized(lock) {
            activeIds.clear()
            _connecting.value = emptySet()
            store.clearAll()
        }
    }
}

internal suspend fun executeLoginSync(
    tracker: LoginSyncTracker,
    siteKey: String,
    siteName: String,
    id: String,
    runAttemptCount: Int,
    doFinishLogin: (siteKey: String, uri: String, expected: String, requestId: String) -> Unit,
    doDeadlines: () -> Deadlines,
    doSchedule: () -> Unit,
): LoginWorkOutcome {
    val pending = tracker.pending(siteKey)
    if (pending == null || pending.id != id || !tracker.isActive(siteKey, id)) {
        return LoginWorkOutcome.Success
    }
    try {
        doFinishLogin(siteKey, pending.uri, pending.expected, id)
    } catch (e: LumusException) {
        if (shouldRetryLoginError(e.message, runAttemptCount) && tracker.isActive(siteKey, id)) {
            return LoginWorkOutcome.Retry
        }
        tracker.finishFailed(siteKey, id, siteName, e.message ?: "Không đăng nhập được Courses $siteName.")
        return LoginWorkOutcome.Failure
    }
    if (!tracker.isActive(siteKey, id)) {
        return LoginWorkOutcome.Success
    }
    if (!tracker.markAuthenticated(siteKey, id, siteName)) {
        return LoginWorkOutcome.Success
    }
    if (!tracker.isActive(siteKey, id)) {
        return LoginWorkOutcome.Success
    }
    val startedStatusSeq = tracker.currentStatusSeq()
    val loaded = try {
        doDeadlines()
    } catch (e: LumusException) {
        if (!isSyncSupersededError(e.message)) {
            Log.w("Lumus", "Post-login sync failed: ${e.message}")
        }
        null
    }
    if (!tracker.isActive(siteKey, id)) {
        return LoginWorkOutcome.Success
    }
    runCatching { doSchedule() }
    tracker.finishCompleted(siteKey, id, siteName, loaded, startedStatusSeq)
    return LoginWorkOutcome.Success
}

class LoginSyncCoordinator(context: Context) {
    private val app = context.applicationContext
    internal val store = PendingLoginStore(app)
    internal val tracker = LoginSyncTracker(store)
    val connecting: StateFlow<Set<String>> = tracker.connecting
    val events: SharedFlow<LoginSyncEvent> = tracker.events

    init {
        val snapshot = tracker.startupPendingIds()
        if (snapshot.isNotEmpty()) {
            Thread {
                runCatching {
                    val infos = WorkManager.getInstance(app).getWorkInfosByTag(LoginSyncWorker.TAG).get()
                    val unfinished = infos.filter { !it.state.isFinished }
                    val hasLegacyUntagged = unfinished.any { info ->
                        info.tags.none { it.startsWith(LoginSyncWorker.SITE_TAG_PREFIX) }
                    }
                    if (!hasLegacyUntagged) {
                        val activeSites = unfinished.flatMap { info ->
                            info.tags
                                .filter { it.startsWith(LoginSyncWorker.SITE_TAG_PREFIX) }
                                .map { it.removePrefix(LoginSyncWorker.SITE_TAG_PREFIX) }
                        }.toSet()
                        for (entry in tracker.reconcileActiveWork(snapshot, activeSites)) {
                            if (!runCatching { enqueuePrepared(entry) }.getOrDefault(false)) {
                                tracker.abandonPrepared(entry)
                            }
                        }
                    }
                }.onFailure { e ->
                    Log.w("Lumus", "Cannot reconcile pending login work", e)
                }
            }.apply { isDaemon = true }.start()
        }
    }

    internal fun currentStatusSeq(): Long = tracker.currentStatusSeq()

    internal fun noteStatusCommit(siteKey: String, id: ULong, status: DeadlineStatus): Long =
        tracker.noteStatusCommit(siteKey, id, status)

    internal fun submittedStatus(siteKey: String, id: ULong): SubmittedStatus? =
        tracker.submittedStatus(siteKey, id)

    internal fun submittedSnapshot(): Map<Pair<String, ULong>, SubmittedStatus> =
        tracker.submittedSnapshot()

    internal fun prepare(siteKey: String, siteName: String, uri: String, expected: String): PendingLogin =
        tracker.prepare(siteKey, siteName, uri, expected)

    internal fun isActive(siteKey: String, id: String): Boolean = tracker.isActive(siteKey, id)

    internal fun abandonPrepared(entry: PendingLogin): Boolean = tracker.abandonPrepared(entry)

    internal fun enqueuePrepared(entry: PendingLogin): Boolean {
        if (!tracker.commitQueued(entry)) return false
        val work = OneTimeWorkRequestBuilder<LoginSyncWorker>()
            .addTag(LoginSyncWorker.TAG)
            .addTag("${LoginSyncWorker.SITE_TAG_PREFIX}${entry.siteKey}")
            .setExpedited(OutOfQuotaPolicy.RUN_AS_NON_EXPEDITED_WORK_REQUEST)
            .setInputData(
                workDataOf(
                    LoginSyncWorker.KEY_SITE to entry.siteKey,
                    LoginSyncWorker.KEY_NAME to entry.siteName,
                    LoginSyncWorker.KEY_ID to entry.id,
                ),
            )
            .build()
        WorkManager.getInstance(app)
            .enqueueUniqueWork(uniqueName(entry.siteKey), ExistingWorkPolicy.REPLACE, work)
        return true
    }

    internal fun failPrepared(entry: PendingLogin, message: String) {
        tracker.finishFailed(entry.siteKey, entry.id, entry.siteName, message)
    }

    fun cancelSite(siteKey: String) {
        tracker.cancelSite(siteKey)
        WorkManager.getInstance(app).cancelUniqueWork(uniqueName(siteKey))
    }

    fun cancelAll() {
        tracker.cancelAll()
        WorkManager.getInstance(app).cancelAllWorkByTag(LoginSyncWorker.TAG)
    }

    private fun uniqueName(siteKey: String) = "login-sync-$siteKey"
}

/** Completes Courses authentication and runs initial deadline sync in the background. */
class LoginSyncWorker(context: Context, params: WorkerParameters) : CoroutineWorker(context, params) {
    override suspend fun doWork(): Result = withContext(Dispatchers.IO) {
        val app = applicationContext as LumusApp
        val coordinator = app.loginSync
        val siteKey = inputData.getString(KEY_SITE) ?: return@withContext Result.failure()
        val siteName = inputData.getString(KEY_NAME) ?: siteKey.uppercase()
        val id = inputData.getString(KEY_ID) ?: return@withContext Result.failure()
        when (
            executeLoginSync(
                tracker = coordinator.tracker,
                siteKey = siteKey,
                siteName = siteName,
                id = id,
                runAttemptCount = runAttemptCount,
                doFinishLogin = { s, u, e, reqId ->
                    finishLogin(s, u, e, reqId)?.let { url ->
                        app.inboxStore.pruneAccountNotices(siteUrl = url)
                    }
                },
                doDeadlines = { deadlines() },
                doSchedule = { ReminderAlarm.schedule(applicationContext) },
            )
        ) {
            LoginWorkOutcome.Success -> Result.success()
            LoginWorkOutcome.Retry -> Result.retry()
            LoginWorkOutcome.Failure -> Result.failure()
        }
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
        const val SITE_TAG_PREFIX = "login-sync-site:"
        const val KEY_SITE = "site"
        const val KEY_NAME = "name"
        const val KEY_ID = "id"
        private const val FOREGROUND_ID = 7302
    }
}
